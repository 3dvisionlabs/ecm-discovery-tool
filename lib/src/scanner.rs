//! Camera list: legacy mDNS discovery and FDP discovery, merging of both
//! (spec §9), TCP health checks and camera status (spec §8.3).

use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::net::Ipv4Addr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use fdp::Body;
use tokio::net::TcpStream;
use tokio::runtime::Handle;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinHandle;
use tokio::time::{Instant, MissedTickBehavior, interval, interval_at, sleep, timeout};

use crate::client::{self, Discovered, LocalInterface};
use crate::mdns;
use crate::trust::TrustStore;
use crate::types::{Camera, CameraStatus, FdpInfo, device_key, fdp_camera_id, now_ms};

/// Continuous scanning: how often to send an FDP `discover`
const FDP_POLL_INTERVAL: Duration = Duration::from_secs(2);
/// How often to check camera health via TCP connect
const HEALTH_CHECK_INTERVAL: Duration = Duration::from_secs(5);
/// TCP connect timeout per camera
const TCP_TIMEOUT: Duration = Duration::from_secs(3);
/// An FDP camera that has not answered for this long counts as offline
/// (if its web UI does not respond either)
const FDP_STALE_AFTER: Duration = Duration::from_secs(10);
/// The same for legacy cameras; continuous mDNS scanning reports a camera at
/// least once per session
const MDNS_STALE_AFTER: Duration = Duration::from_secs(2 * mdns::WATCH_SESSION.as_secs() + 5);
/// Continuous scanning: remove cameras that have been offline for this long
const REMOVE_OFFLINE_AFTER: Duration = Duration::from_secs(120);

pub enum Event {
    Found(Camera),
    Updated(Camera),
    /// Entry removed: a legacy mDNS entry merged into an FDP entry, or a
    /// camera that was offline for too long
    Removed(String),
}

pub type Emit = Arc<dyn Fn(Event) + Send + Sync>;

struct FdpMeta {
    local: LocalInterface,
    last_announce: Instant,
}

struct Entry {
    camera: Camera,
    /// Changes whenever the entry is replaced, so late probe results for an
    /// older entry are ignored
    generation: u64,
    meta: Option<FdpMeta>,
    /// Legacy cameras: when mDNS last reported them
    last_mdns: Option<Instant>,
    /// Since when the camera is offline
    offline_since: Option<Instant>,
}

impl Entry {
    /// Call after every status change.
    fn note_offline(&mut self) {
        if self.camera.status != CameraStatus::Offline {
            self.offline_since = None;
        } else if self.offline_since.is_none() {
            self.offline_since = Some(Instant::now());
        }
    }
}

#[derive(Default)]
struct State {
    cameras: HashMap<String, Entry>,
    /// Cameras removed for being offline. A legacy entry only comes back if it
    /// passes a TCP check, since mDNS may still report it from its cache; an
    /// FDP camera comes back with its next `announce`.
    dismissed: HashSet<String>,
    next_generation: u64,
    fdp_running: bool,
}

impl State {
    fn insert(&mut self, camera: Camera, meta: Option<FdpMeta>, last_mdns: Option<Instant>) {
        self.next_generation += 1;
        let mut entry = Entry { camera, generation: self.next_generation, meta, last_mdns, offline_since: None };
        entry.note_offline();
        self.cameras.insert(entry.camera.id.clone(), entry);
    }
}

/// Equal apart from `last_seen`, which changes with every successful check.
fn same_camera(a: &Camera, b: &Camera) -> bool {
    *a == Camera { last_seen: a.last_seen, ..b.clone() }
}

struct Inner {
    state: Mutex<State>,
    trust: Arc<Mutex<TrustStore>>,
    emit: Emit,
    rt: Handle,
    /// Number of running scan tasks (discovery, resolving, TCP checks)
    pending: watch::Sender<usize>,
    /// Continuous mDNS browse from `start`, for `shutdown`
    mdns_watch: Mutex<Option<JoinHandle<()>>>,
}

/// Counts a scan task as finished when dropped, also if it panics.
struct TaskDone(Scanner);

impl Drop for TaskDone {
    fn drop(&mut self) {
        self.0.inner.pending.send_modify(|n| *n -= 1);
    }
}

#[derive(Clone)]
pub struct Scanner {
    inner: Arc<Inner>,
}

/// Status from the web UI check (`reachable`). If it fails, a camera that
/// still answers FDP or mDNS is running, only its web UI does not respond.
fn status_for(camera: &Camera, meta: Option<&FdpMeta>, last_mdns: Option<Instant>, reachable: bool) -> CameraStatus {
    if reachable {
        return CameraStatus::Online;
    }
    if camera.fdp.is_none() {
        return match last_mdns {
            Some(seen) if seen.elapsed() <= MDNS_STALE_AFTER => CameraStatus::Unreachable,
            _ => CameraStatus::Offline,
        };
    }
    match meta {
        Some(meta) if meta.last_announce.elapsed() <= FDP_STALE_AFTER => {
            if !camera.ip.is_empty() && fdp::in_subnet(&camera.ip, &meta.local.cidr) {
                CameraStatus::Unreachable
            } else {
                CameraStatus::OtherSubnet
            }
        }
        _ => CameraStatus::Offline,
    }
}

async fn probe(ip: &str, port: u16) -> bool {
    let Ok(ip) = ip.parse::<Ipv4Addr>() else { return false };
    matches!(timeout(TCP_TIMEOUT, TcpStream::connect((ip, port))).await, Ok(Ok(_)))
}

impl Scanner {
    /// `rt`: the runtime the background tasks run on.
    pub fn new(trust: Arc<Mutex<TrustStore>>, emit: Emit, rt: Handle) -> Self {
        let (pending, _) = watch::channel(0);
        Scanner {
            inner: Arc::new(Inner { state: Mutex::default(), trust, emit, rt, pending, mdns_watch: Mutex::default() }),
        }
    }

    fn spawn<F: Future + Send + 'static>(&self, task: F) -> JoinHandle<F::Output>
    where
        F::Output: Send + 'static,
    {
        self.inner.rt.spawn(task)
    }

    /// Spawn a task that belongs to a scan; `settled` waits for it.
    fn track(&self, task: impl Future<Output = ()> + Send + 'static) {
        self.inner.pending.send_modify(|n| *n += 1);
        let done = TaskDone(self.clone());
        self.spawn(async move {
            let _done = done;
            task.await;
        });
    }

    /// Wait until all scan tasks have finished, e.g. after `scan`: then the
    /// camera list reflects one complete scan.
    pub async fn settled(&self) {
        let mut rx = self.inner.pending.subscribe();
        let _ = rx.wait_for(|&n| n == 0).await;
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.inner.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn emit_all(&self, events: Vec<Event>) {
        for event in events {
            (self.inner.emit)(event);
        }
    }

    /// Scan continuously (app, `watch`) until the program ends.
    pub fn start(&self) {
        let s = self.clone();
        self.spawn(async move {
            let mut timer = interval(FDP_POLL_INTERVAL);
            timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                timer.tick().await;
                s.discover_fdp(client::POLL);
            }
        });
        let (tx, rx) = mpsc::unbounded_channel();
        let mdns_watch = self.spawn(mdns::watch(tx));
        *self.inner.mdns_watch.lock().unwrap_or_else(|e| e.into_inner()) = Some(mdns_watch);
        self.spawn(self.clone().receive_mdns(rx));
        let s = self.clone();
        self.spawn(async move {
            let mut timer = interval_at(Instant::now() + HEALTH_CHECK_INTERVAL, HEALTH_CHECK_INTERVAL);
            timer.set_missed_tick_behavior(MissedTickBehavior::Delay);
            loop {
                timer.tick().await;
                s.remove_offline();
                s.check_all_cameras();
            }
        });
    }

    /// Stop the mDNS browse from `start` and wait until its process
    /// (`avahi-browse`, `dns-sd`) is killed. Call before the program exits:
    /// `exit` skips destructors, so `kill_on_drop` would not run and the
    /// process would keep running.
    pub async fn shutdown(&self) {
        let mdns_watch = self.inner.mdns_watch.lock().unwrap_or_else(|e| e.into_inner()).take();
        if let Some(task) = mdns_watch {
            task.abort();
            let _ = task.await;
        }
    }

    /// Run one complete scan (FDP and mDNS) and check all known cameras;
    /// `settled` waits for it.
    pub fn scan(&self) {
        self.discover_fdp(client::SCAN);
        let (tx, rx) = mpsc::unbounded_channel();
        self.track(mdns::browse(tx));
        self.track(self.clone().receive_mdns(rx));
        self.check_all_cameras();
    }

    pub fn get_all(&self) -> Vec<Camera> {
        self.state().cameras.values().map(|e| e.camera.clone()).collect()
    }

    pub fn get_by_id(&self, id: &str) -> Option<Camera> {
        self.state().cameras.get(id).map(|e| e.camera.clone())
    }

    /// FDP data plus the PC interface the camera answered on — for targeted requests.
    pub fn get_fdp(&self, id: &str) -> Option<(FdpInfo, LocalInterface)> {
        let st = self.state();
        let entry = st.cameras.get(id)?;
        Some((entry.camera.fdp.clone()?, entry.meta.as_ref()?.local.clone()))
    }

    /// Run an FDP discovery cycle after `delay`, e.g. after an IP change.
    pub fn rediscover(&self, delay: Duration) {
        let s = self.clone();
        self.spawn(async move {
            sleep(delay).await;
            s.discover_fdp(client::SCAN);
        });
    }

    /// Re-evaluate the key trust state after the user trusted a key.
    pub fn update_key_trust(&self, id: &str) {
        let camera = {
            let mut st = self.state();
            let Some(entry) = st.cameras.get_mut(id) else { return };
            let Some(info) = entry.camera.fdp.as_mut() else { return };
            info.key_trust =
                self.inner.trust.lock().unwrap_or_else(|e| e.into_inner()).check(&info.key(), &info.key_fp);
            entry.camera.clone()
        };
        self.emit_all(vec![Event::Updated(camera)]);
    }

    async fn receive_mdns(self, mut rx: mpsc::UnboundedReceiver<mdns::Found>) {
        while let Some((hostname, ip)) = rx.recv().await {
            match ip {
                Some(ip) => self.add_camera(&hostname, ip),
                None => {
                    let s = self.clone();
                    self.track(async move {
                        if let Some(ip) = mdns::resolve(&hostname).await {
                            s.add_camera(&hostname, ip);
                        }
                    });
                }
            }
        }
    }

    /// Continuous scanning: drop cameras that have been offline for a while.
    fn remove_offline(&self) {
        let removed: Vec<String> = {
            let mut st = self.state();
            let ids: Vec<String> = st
                .cameras
                .values()
                .filter(|e| e.offline_since.is_some_and(|since| since.elapsed() >= REMOVE_OFFLINE_AFTER))
                .map(|e| e.camera.id.clone())
                .collect();
            for id in &ids {
                let Some(entry) = st.cameras.remove(id) else { continue };
                // mDNS may still report an FDP camera from its cache: as a
                // legacy entry it must pass the TCP check first
                if entry.camera.fdp.is_some() {
                    st.dismissed.insert(format!("{}-{}", entry.camera.hostname, entry.camera.ip));
                }
                st.dismissed.insert(entry.camera.id);
            }
            ids
        };
        self.emit_all(removed.into_iter().map(Event::Removed).collect());
    }

    // --- Discovery via FDP (discovery-protocol.md) ---

    fn discover_fdp(&self, cycle: client::Cycle) {
        {
            let mut st = self.state();
            if st.fdp_running {
                return;
            }
            st.fdp_running = true;
        }
        let s = self.clone();
        self.track(async move {
            let checks: Vec<_> = client::discover(cycle)
                .await
                .into_iter()
                .map(|result| {
                    let s = s.clone();
                    // Runs inside a runtime task, so tokio::spawn finds the runtime
                    tokio::spawn(async move {
                        let reachable = s.fdp_reachable(&result).await;
                        s.add_fdp_camera(result, reachable);
                    })
                })
                .collect();
            for check in checks {
                let _ = check.await;
            }
            s.state().fdp_running = false;
        });
    }

    /// Web UI check for an `announce`, before the result is shown: a camera in
    /// another subnet may well be reachable through a router, so the address
    /// alone must not decide the status (spec §8.3). A known camera at the same
    /// address keeps the result of its health checks, so continuous scanning
    /// does not connect on every `announce`.
    async fn fdp_reachable(&self, discovered: &Discovered) -> bool {
        let Body::Announce { device, net, .. } = &discovered.message.body else { return false };
        let Some(ip) = net.address.as_deref().map(fdp::strip_prefix) else { return false };
        let known = self
            .state()
            .cameras
            .get(&fdp_camera_id(&device.serial, &device.mac))
            .filter(|e| e.camera.ip == ip && e.camera.port == device.web.port)
            .filter(|e| e.camera.status != CameraStatus::Offline)
            .map(|e| e.camera.online);
        match known {
            Some(online) => online,
            None => probe(ip, device.web.port).await,
        }
    }

    /// Add or update an FDP camera; `reachable` is the result of the TCP check.
    fn add_fdp_camera(&self, discovered: Discovered, reachable: bool) {
        let Body::Announce { device, net, caps, set_ip, versions } = discovered.message.body else { return };
        let id = fdp_camera_id(&device.serial, &device.mac);
        let ip = net.address.as_deref().map(fdp::strip_prefix).unwrap_or_default().to_string();
        let key_trust = self
            .inner
            .trust
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .check(&device_key(&device.serial, &device.mac), &device.key_fp);
        let mut events = Vec::new();

        {
            let mut st = self.state();
            st.dismissed.remove(&id);

            // A legacy mDNS entry with the same IP is the same camera (spec §9)
            let legacy: Vec<String> = st
                .cameras
                .values()
                .filter(|e| e.camera.fdp.is_none() && !ip.is_empty() && e.camera.ip == ip)
                .map(|e| e.camera.id.clone())
                .collect();
            for other in legacy {
                st.cameras.remove(&other);
                events.push(Event::Removed(other));
            }

            let info = FdpInfo {
                serial: device.serial,
                mac: device.mac,
                vendor: device.vendor,
                model: device.model,
                fw_version: device.fw_version,
                net,
                caps,
                set_ip,
                key_fp: device.key_fp,
                key_trust,
                version: fdp::negotiate_version(versions.as_deref()),
                versions: versions.unwrap_or_else(|| vec![1]),
                local_address: discovered.local.address.to_string(),
                local_cidr: discovered.local.cidr.clone(),
            };

            let existing = st.cameras.get(&id).map(|e| e.camera.last_seen);
            let meta = FdpMeta { local: discovered.local, last_announce: Instant::now() };
            let mut camera = Camera {
                id: id.clone(),
                hostname: device.hostname,
                ip,
                port: device.web.port,
                scheme: device.web.scheme,
                last_seen: if reachable { now_ms() } else { existing.unwrap_or_else(now_ms) },
                online: reachable,
                status: CameraStatus::Offline,
                fdp: Some(info),
            };
            camera.status = status_for(&camera, Some(&meta), None, reachable);

            match st.cameras.get_mut(&id) {
                // Same address: update in place, so running health checks still count
                Some(entry) if entry.camera.ip == camera.ip && entry.camera.port == camera.port => {
                    if !same_camera(&entry.camera, &camera) {
                        events.push(Event::Updated(camera.clone()));
                    }
                    entry.camera = camera;
                    entry.meta = Some(meta);
                    entry.note_offline();
                }
                Some(_) => {
                    events.push(Event::Updated(camera.clone()));
                    st.insert(camera, Some(meta), None);
                }
                None => {
                    events.push(Event::Found(camera.clone()));
                    st.insert(camera, Some(meta), None);
                }
            }
        }

        self.emit_all(events);
    }

    // --- Legacy cameras (mDNS) ---

    fn add_camera(&self, hostname: &str, ip: Ipv4Addr) {
        let ip = ip.to_string();
        let id = format!("{hostname}-{ip}");
        let new_camera = || Camera {
            id: id.clone(),
            hostname: hostname.to_string(),
            ip: ip.clone(),
            port: 443,
            scheme: "https".into(),
            last_seen: now_ms(),
            online: false,
            status: CameraStatus::Offline,
            fdp: None,
        };

        {
            let mut st = self.state();
            // Already known via FDP — that entry wins (spec §9)
            if st.cameras.values().any(|e| e.camera.fdp.is_some() && e.camera.ip == ip) {
                return;
            }
            if let Some(entry) = st.cameras.get_mut(&id) {
                // Already known — note that it is still announced, verify the web UI
                entry.last_mdns = Some(Instant::now());
                drop(st);
                return self.check_camera(&id);
            }
            if st.dismissed.contains(&id) {
                // Removed while offline — silently check if it's back online
                drop(st);
                return self.check_camera_dismissed(new_camera());
            }
        }

        // New camera — check the web UI first, then show it (like FDP cameras)
        let mut camera = new_camera();
        let s = self.clone();
        self.track(async move {
            let reachable = probe(&camera.ip, camera.port).await;
            let seen = Instant::now();
            camera.online = reachable;
            camera.status = status_for(&camera, None, Some(seen), reachable);
            s.state().insert(camera.clone(), None, Some(seen));
            s.emit_all(vec![Event::Found(camera)]);
        });
    }

    /// Check a dismissed camera — only re-add it if it's actually reachable.
    fn check_camera_dismissed(&self, mut camera: Camera) {
        let s = self.clone();
        self.track(async move {
            if !probe(&camera.ip, camera.port).await {
                return;
            }
            camera.online = true;
            camera.status = CameraStatus::Online;
            camera.last_seen = now_ms();
            {
                let mut st = s.state();
                st.dismissed.remove(&camera.id);
                st.insert(camera.clone(), None, Some(Instant::now()));
            }
            s.emit_all(vec![Event::Found(camera)]);
        });
    }

    // --- TCP health checks ---

    fn check_all_cameras(&self) {
        let ids: Vec<String> = self.state().cameras.keys().cloned().collect();
        for id in ids {
            self.check_camera(&id);
        }
    }

    fn check_camera(&self, id: &str) {
        let Some((ip, port, generation)) =
            self.state().cameras.get(id).map(|e| (e.camera.ip.clone(), e.camera.port, e.generation))
        else {
            return;
        };
        let s = self.clone();
        let id = id.to_string();
        self.track(async move {
            let reachable = probe(&ip, port).await;
            let updated = {
                let mut st = s.state();
                // Ignore results for entries that were replaced or removed meanwhile
                let Some(entry) = st.cameras.get_mut(&id).filter(|e| e.generation == generation) else { return };
                if reachable {
                    entry.camera.last_seen = now_ms();
                }
                let status = status_for(&entry.camera, entry.meta.as_ref(), entry.last_mdns, reachable);
                if status == entry.camera.status && reachable == entry.camera.online {
                    return;
                }
                entry.camera.status = status;
                entry.camera.online = reachable;
                entry.note_offline();
                entry.camera.clone()
            };
            s.emit_all(vec![Event::Updated(updated)]);
        });
    }
}
