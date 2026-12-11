//! Edge Camera Discovery — Tauri backend: window, commands and events.

#[cfg(target_os = "linux")]
mod appimage;

use std::sync::{Arc, Mutex};

use ecm_discovery_core::actions::Actions;
use ecm_discovery_core::scanner::{self, Event, Scanner};
use ecm_discovery_core::trust::{self, TrustStore};
use ecm_discovery_core::types::{
    self, Camera, CameraStatus, FdpInfo, IdentifyResult, KeyTrust, PrepareSetIpResult, SetIpRequest, SetIpResult,
};
use fdp::{NetMode, NetState, StaticAddress};
use tauri::{AppHandle, Emitter, Manager, RunEvent, State};
use tauri_plugin_opener::OpenerExt;

const DEMO_ONLY: &str = "Not available in demo mode.";

struct AppState {
    demo: bool,
    scanner: Scanner,
    actions: Actions,
}

fn demo_camera(id: &str, hostname: &str, ip: &str, online: bool) -> Camera {
    Camera {
        id: id.into(),
        hostname: hostname.into(),
        ip: ip.into(),
        port: 443,
        scheme: "https".into(),
        last_seen: types::now_ms() - if online { 0 } else { 60_000 },
        online,
        status: if online { CameraStatus::Online } else { CameraStatus::Offline },
        fdp: None,
    }
}

fn demo_cameras() -> Vec<Camera> {
    let mut new_camera = demo_camera("demo-3", "ecm-244260001238", "192.168.1.100", false);
    new_camera.status = CameraStatus::OtherSubnet;
    new_camera.fdp = Some(FdpInfo {
        serial: "244260001238".into(),
        mac: "00:1b:c5:0a:0b:0c".into(),
        vendor: "3dvisionlabs".into(),
        model: "C7".into(),
        fw_version: "3.1.0".into(),
        net: NetState {
            interface: "eth0".into(),
            mode: NetMode::Dhcp,
            address: Some("192.168.1.100/24".into()),
            gateway: Some("192.168.1.1".into()),
            dns: vec![],
            fallback: Some(StaticAddress { address: "192.168.1.100/24".into(), gateway: Some("192.168.1.1".into()) }),
        },
        caps: vec!["set_ip".into(), "identify".into()],
        set_ip: "enabled".into(),
        key_fp: "SHA256:vXOB6rCNLWJnXCfHnpmCFX5xYXoJWIZR2Ku6xQPTmSM".into(),
        key_trust: KeyTrust::New,
        versions: vec![2],
        version: Some(2),
        local_address: "169.254.33.7".into(),
        local_cidr: "169.254.33.7/16".into(),
    });
    vec![
        demo_camera("demo-1", "ecm-00A1B2C3", "192.168.1.101", true),
        demo_camera("demo-2", "ecm-00D4E5F6", "192.168.1.102", true),
        new_camera,
        demo_camera("demo-4", "ecm-00DEF012", "192.168.1.104", false),
    ]
}

#[tauri::command]
fn get_cameras(state: State<AppState>) -> Vec<Camera> {
    if state.demo { demo_cameras() } else { state.scanner.get_all() }
}

/// Linux: the window button icons of the desktop's icon theme (Adwaita, Breeze,
/// ...) as SVG markup by name: close, minimize, maximize, restore. Designed for
/// 16px, so their lines match. Icons the theme lacks or has only as bitmap are
/// left out; the page keeps its own for those.
#[tauri::command]
fn window_icons() -> std::collections::HashMap<String, String> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        let Some(theme) = gtk::IconTheme::default() else {
            return Default::default();
        };
        ["close", "minimize", "maximize", "restore"]
            .into_iter()
            .filter_map(|name| {
                let icon =
                    theme.lookup_icon(&format!("window-{name}-symbolic"), 16, gtk::IconLookupFlags::FORCE_SVG)?;
                let path = icon.filename().filter(|path| path.extension().is_some_and(|ext| ext == "svg"))?;
                Some((name.to_owned(), std::fs::read_to_string(path).ok()?))
            })
            .collect()
    }
    #[cfg(not(target_os = "linux"))]
    Default::default()
}

/// Right click on the page header: the window manager's window menu (minimize,
/// move, always on top, ...), like on a native title bar. `x`/`y`: position in
/// the page. Linux only; on macOS and Windows the page shows no menu there.
#[tauri::command]
fn show_window_menu(window: tauri::WebviewWindow, x: f64, y: f64) {
    #[cfg(target_os = "linux")]
    window_menu(&window, x, y);
    #[cfg(not(target_os = "linux"))]
    let _ = (window, x, y);
}

/// GTK opens the window menu from a mouse event, as for its own title bars. The
/// click arrived in the web view, so a right-button press at the same spot is
/// built here. The window manager takes the position from it (X11), or from the
/// seat's last press (Wayland).
#[cfg(target_os = "linux")]
fn window_menu(window: &tauri::WebviewWindow, x: f64, y: f64) {
    use gtk::gdk::ffi as gdk_ffi;
    use gtk::glib::translate::ToGlibPtr;
    use gtk::prelude::*;

    let (Ok(gtk_window), Ok(vbox)) = (window.gtk_window(), window.default_vbox()) else {
        return;
    };
    let Some(gdk_window) = gtk_window.window() else {
        return;
    };
    let Some(device) = gdk_window.display().default_seat().and_then(|seat| seat.pointer()) else {
        return;
    };
    // Page → window coordinates: the window also holds GTK's shadow
    let Some((wx, wy)) = vbox.translate_coordinates(&gtk_window, x as i32, y as i32) else {
        return;
    };
    let (_, ox, oy) = gdk_window.origin();
    // SAFETY: a fresh event, filled in as a button press and freed after use.
    // It holds its own reference to the window, which `gdk_event_free` releases.
    unsafe {
        let event = gdk_ffi::gdk_event_new(gdk_ffi::GDK_BUTTON_PRESS);
        let button = &mut (*event).button;
        button.window = gdk_window.to_glib_full();
        button.x = wx.into();
        button.y = wy.into();
        button.x_root = (ox + wx).into();
        button.y_root = (oy + wy).into();
        button.button = 3;
        gdk_ffi::gdk_event_set_device(event, device.to_glib_none().0);
        gdk_ffi::gdk_window_show_window_menu(gdk_window.to_glib_none().0, event);
        gdk_ffi::gdk_event_free(event);
    }
}

/// Linux: the title bar buttons set in the desktop, e.g. "appmenu:minimize,maximize,close"
/// (GNOME's button-layout). Sync command, so it runs on the main thread like GTK needs.
#[tauri::command]
fn decoration_layout() -> Option<String> {
    #[cfg(target_os = "linux")]
    {
        use gtk::prelude::*;
        gtk::Settings::default()?.gtk_decoration_layout().map(Into::into)
    }
    #[cfg(not(target_os = "linux"))]
    None
}

#[tauri::command]
fn open_camera(app: AppHandle, state: State<AppState>, id: String) {
    let Some(camera) = state.scanner.get_by_id(&id) else { return };
    let default_port = if camera.scheme == "https" { 443 } else { 80 };
    let port = if camera.port == default_port { String::new() } else { format!(":{}", camera.port) };
    let url = format!("{}://{}{port}", camera.scheme, camera.ip);
    #[cfg(target_os = "linux")]
    if let Some(appdir) = appimage::appdir() {
        if let Err(err) = appimage::open_url(&url, &appdir) {
            eprintln!("Cannot open {url}: {err}");
        }
        return;
    }
    if let Err(err) = app.opener().open_url(&url, None::<&str>) {
        eprintln!("Cannot open {url}: {err}");
    }
}

// Async commands that borrow state must return a Result; they never fail,
// errors are reported inside the result for the UI.

#[tauri::command]
async fn prepare_set_ip(state: State<'_, AppState>, id: String) -> Result<PrepareSetIpResult, ()> {
    if state.demo {
        return Ok(PrepareSetIpResult::error(DEMO_ONLY));
    }
    Ok(state.actions.prepare_set_ip(&id).await)
}

#[tauri::command]
fn trust_camera(state: State<AppState>, id: String) -> bool {
    !state.demo && state.actions.trust_camera(&id)
}

#[tauri::command]
async fn set_ip(state: State<'_, AppState>, req: SetIpRequest) -> Result<SetIpResult, ()> {
    if state.demo {
        return Ok(SetIpResult::new("error", DEMO_ONLY));
    }
    Ok(state.actions.set_ip(req).await)
}

#[tauri::command]
async fn identify(state: State<'_, AppState>, id: String) -> Result<IdentifyResult, ()> {
    if state.demo {
        return Ok(IdentifyResult::failed(DEMO_ONLY));
    }
    Ok(state.actions.identify(&id).await)
}

/// macOS requires a menu bar: app menu (About, Hide, Quit) plus Edit, without
/// which copy/paste shortcuts do not work in text fields.
#[cfg(target_os = "macos")]
fn macos_menu(handle: &AppHandle) -> tauri::Result<tauri::menu::Menu<tauri::Wry>> {
    use tauri::menu::{Menu, PredefinedMenuItem as P, Submenu};
    let app_menu = Submenu::with_items(
        handle,
        "Edge Camera Discovery",
        true,
        &[
            &P::about(handle, None, None)?,
            &P::separator(handle)?,
            &P::hide(handle, None)?,
            &P::hide_others(handle, None)?,
            &P::show_all(handle, None)?,
            &P::separator(handle)?,
            &P::quit(handle, None)?,
        ],
    )?;
    let edit_menu = Submenu::with_items(
        handle,
        "Edit",
        true,
        &[
            &P::undo(handle, None)?,
            &P::redo(handle, None)?,
            &P::separator(handle)?,
            &P::cut(handle, None)?,
            &P::copy(handle, None)?,
            &P::paste(handle, None)?,
            &P::select_all(handle, None)?,
        ],
    )?;
    Menu::with_items(handle, &[&app_menu, &edit_menu])
}

/// Rounded like the page (`.os-linux #app` in styles.css), square where the
/// window touches the screen edges.
#[cfg(target_os = "linux")]
const CSD_CSS: &str = "
    decoration { border-radius: 12px; }
    .maximized decoration, .fullscreen decoration, .tiled decoration, .tiled-top decoration,
    .tiled-right decoration, .tiled-bottom decoration, .tiled-left decoration { border-radius: 0; }
";

/// Client-side decorations like GNOME apps: with an own (invisible) title bar,
/// GTK draws the window frame itself, with shadow, resize borders and cursors.
/// The page header acts as the title bar. GTK only switches to this before the
/// window is shown, so it starts hidden (tauri.linux.conf.json). Its background
/// is transparent there, so the page's rounded corners show.
///
/// Not via Tauri's `transparent`: that makes the window app-paintable, and GTK
/// then skips drawing the frame and its shadow.
#[cfg(target_os = "linux")]
fn client_side_decorations(window: &tauri::WebviewWindow) {
    use gtk::prelude::*;

    match window.gtk_window() {
        Ok(gtk_window) => {
            if let Some(screen) = GtkWindowExt::screen(&gtk_window) {
                // Transparent corners and shadow need an RGBA visual (None without compositor)
                gtk_window.set_visual(screen.rgba_visual().as_ref());
                let css = gtk::CssProvider::new();
                if css.load_from_data(CSD_CSS.as_bytes()).is_ok() {
                    gtk::StyleContext::add_provider_for_screen(&screen, &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
                }
            }
            let titlebar = gtk::Box::new(gtk::Orientation::Horizontal, 0);
            // Stays hidden, also when the window is shown with `show_all`
            titlebar.set_no_show_all(true);
            gtk_window.set_titlebar(Some(&titlebar));
        }
        Err(err) => eprintln!("Cannot set up the window frame: {err}"),
    }
    // Title bar buttons changed in the desktop settings: the page updates its buttons
    if let Some(settings) = gtk::Settings::default() {
        let window = window.clone();
        settings.connect_gtk_decoration_layout_notify(move |settings| {
            let layout: Option<String> = settings.gtk_decoration_layout().map(Into::into);
            if let Err(err) = window.emit("window:decoration-layout", layout) {
                eprintln!("Cannot send event to the window: {err}");
            }
        });
    }
    if let Err(err) = window.show() {
        eprintln!("Cannot show the window: {err}");
    }
}

/// Native Wayland, also in the AppImage, whose GTK hook sets `GDK_BACKEND=x11`.
/// GTK3 (and so WebKitGTK in Tauri 2) only knows integer scales on Wayland: at
/// a desktop scale of e.g. 1.1 it renders at 2 and the compositor shrinks the
/// image, which can make thin text grainy. KDE lets XWayland apps render at the
/// fractional scale themselves (default "apply scaling themselves"), so there
/// `ECM_XWAYLAND=1` gives sharper text. GNOME scales XWayland apps up from 1,
/// which is blurrier than native Wayland.
#[cfg(target_os = "linux")]
fn choose_display_backend() {
    if std::env::var_os("WAYLAND_DISPLAY").is_none() {
        return;
    }
    let xwayland = std::env::var("ECM_XWAYLAND").is_ok_and(|v| v == "1") && std::env::var_os("DISPLAY").is_some();
    let backend = if xwayland {
        "x11"
    } else if appimage::appdir().is_some() {
        "wayland,x11"
    } else {
        return; // GTK's default (Wayland first), or the user's GDK_BACKEND
    };
    // SAFETY: called first thing in `run`, before any other thread exists
    unsafe { std::env::set_var("GDK_BACKEND", backend) };
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    #[cfg(target_os = "linux")]
    choose_display_backend();

    let demo = std::env::args().any(|a| a == "--demo") || std::env::var("ECM_DEMO").is_ok_and(|v| v == "1");

    let builder = tauri::Builder::default().plugin(tauri_plugin_opener::init());
    #[cfg(target_os = "macos")]
    let builder = builder.menu(macos_menu);

    builder
        .setup(move |app| {
            #[cfg(target_os = "linux")]
            if let Some(window) = app.get_webview_window("main") {
                client_side_decorations(&window);
            }

            // The configured background is the dark one; in light mode it
            // would flash before the page paints (--bg in styles.css).
            // Not on Linux: its background is transparent for the rounded corners (tauri.linux.conf.json)
            if !cfg!(target_os = "linux")
                && let Some(window) = app.get_webview_window("main")
                && let Ok(tauri::Theme::Light) = window.theme()
            {
                let _ = window.set_background_color(Some(tauri::window::Color(0xf6, 0xf6, 0xf6, 0xff)));
            }

            let trust_file = trust::default_file().ok_or("no config directory")?;
            let trust = Arc::new(Mutex::new(TrustStore::load(trust_file)));

            let handle = app.handle().clone();
            let emit: scanner::Emit = Arc::new(move |event| {
                let result = match event {
                    Event::Found(camera) => handle.emit("cameras:found", camera),
                    Event::Updated(camera) => handle.emit("cameras:updated", camera),
                    Event::Removed(id) => handle.emit("cameras:removed", id),
                };
                if let Err(err) = result {
                    eprintln!("Cannot send event to the window: {err}");
                }
            });

            let scanner = Scanner::new(trust.clone(), emit, tauri::async_runtime::handle().inner().clone());
            if demo {
                println!("[DEMO] Running with fake cameras — no network scanning");
            } else {
                scanner.start();
            }
            let actions = Actions::new(scanner.clone(), trust);
            app.manage(AppState { demo, scanner, actions });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_cameras,
            decoration_layout,
            window_icons,
            show_window_menu,
            open_camera,
            prepare_set_ip,
            trust_camera,
            set_ip,
            identify
        ])
        .build(tauri::generate_context!())
        .expect("error while running Edge Camera Discovery")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                tauri::async_runtime::block_on(app.state::<AppState>().scanner.shutdown());
            }
        });
}
