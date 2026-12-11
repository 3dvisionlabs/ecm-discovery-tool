# Edge Camera Discovery

A lightweight desktop application for discovering **3dvisionlabs ECM cameras** on your local network. The app automatically finds cameras, displays their hostname and IP address, and lets you open the camera's web interface in one click. Cameras with a current firmware are found even if their IP address does not fit your network, and you can move them into your network with **Change IP**.

A command line version (`ecm-discovery-cli`) offers the same functions for scripts and headless machines.

Runs on **Windows**, **macOS**, and **Linux**.

---

## How It Works

The app uses two ways to find cameras at the same time:

- **Ferndale Discovery Protocol (FDP)** — cameras with a current firmware answer a broadcast on the local Ethernet segment (UDP port 27270), **regardless of their IP configuration**. A camera with factory settings on a direct cable (static fallback `192.168.1.100`, while the PC has a `169.254.x.x` address) shows up as well. These cameras also report serial number, model and firmware version, and support **Change IP** and **Identify**.
- **mDNS/Bonjour** — for cameras with an older firmware. They announce themselves under their hostname (`ecm-*`); this only works within the same subnet.

A camera that answers both ways is shown once.

- The app scans continuously: new cameras appear within a few seconds, no manual IP entry required
- The web interface of every camera is checked every 5 seconds; cameras that stay offline for 2 minutes are removed from the list
- Clicking **Open** launches the camera's web interface (`https://<IP>`) in your default browser

> The camera web interface default credentials are `admin` / `3dvl`.

---

## Requirements

### Runtime

| Platform | Requirement |
|---|---|
| Windows | Windows 10 or later with Microsoft Edge WebView2 (preinstalled on Windows 11 and current Windows 10; the installer adds it if missing) |
| macOS | macOS 10.15 (Catalina) or later |
| Linux (Debian/Ubuntu) | `avahi-utils` and WebKitGTK 4.1 (`sudo apt install avahi-utils libwebkit2gtk-4.1-0`) |
| Linux (Fedora/RHEL) | `avahi-tools` and WebKitGTK 4.1 (`sudo dnf install avahi-tools webkit2gtk4.1`) |

The Linux `.deb` and `.rpm` packages declare these as dependencies and install them automatically. They also replace an installed Electron-based version (0.9.x). For `.AppImage`, install `avahi-utils` / `avahi-tools` manually.

### Network

- The computer must be on the **same Ethernet segment** as the cameras (same switch or direct cable, no router in between). Cameras with an older firmware (mDNS only) must also be in the **same subnet**.
- FDP uses UDP broadcasts on port 27270, mDNS uses multicast UDP on port 5353 — ensure your firewall or managed switch does not block them. Windows may ask whether to allow network access on first start.

---

## Installation

Download the file for your operating system from the [Releases](../../releases) page. Every file except the AppImage also contains the command line tool `ecm-discovery-cli` (see [Command Line](#command-line)).

| Platform | File | Notes |
|---|---|---|
| Windows | `ecm-discovery_x.x.x_windows_x64_setup.exe` | Installs to user profile, no admin rights needed. Adds the command line tool to your `PATH` |
| Windows (portable) | `ecm-discovery_x.x.x_windows_x64_portable.zip` | Extract and run, no installation (needs WebView2) |
| macOS | `ecm-discovery_x.x.x_macos_arm64.dmg` | Apple Silicon. Drag to Applications |
| macOS (zip) | `ecm-discovery_x.x.x_macos_arm64.zip` | Apple Silicon. Extract and run |
| Linux | `ecm-discovery_x.x.x_linux_amd64.deb` | Debian/Ubuntu |
| Linux | `ecm-discovery_x.x.x_linux_x86_64.rpm` | Fedora/RHEL/openSUSE |
| Linux | `ecm-discovery_x.x.x_linux_x86_64.AppImage` | Universal (any distro), app only |
| Linux (portable) | `ecm-discovery_x.x.x_linux_x86_64.tar.gz` | App and command line tool, no installation (needs the runtime packages above) |

---

## Security Warning on First Launch

The distributed binaries are **not code-signed**. macOS and Windows will show a security warning the first time you run the app.

### macOS — Gatekeeper

macOS will block the app the first time you open it (*"Edge Camera Discovery" Not Opened* / *cannot be opened because it is from an unidentified developer*).

**To open it:**
1. Open the app once and dismiss the warning (click **Done** / **OK**)
2. Open **System Settings → Privacy & Security** and scroll down to the **Security** section
3. Next to *"Edge Camera Discovery" was blocked…*, click **Open Anyway** and confirm with your password
4. Click **Open Anyway** in the dialog that follows

> On macOS 14 and earlier, right-click (or Control-click) the app → **Open** also works.

You only need to do this once. After that, the app opens normally.

Alternatively, remove the quarantine attribute via Terminal:
```bash
xattr -dr com.apple.quarantine "/Applications/Edge Camera Discovery.app"
```

### Windows — SmartScreen

Windows may show *"Windows protected your PC"* when running the installer.

**To proceed:**
1. Click **More info**
2. Click **Run anyway**

### Build from source

If you prefer not to bypass OS security warnings, you can build the app yourself from source — the build instructions are below. You get a binary built on your own machine that macOS and Windows treat as locally built (no warning).

---

## Usage

1. Launch **Edge Camera Discovery**
2. The app immediately begins scanning — cameras appear within a few seconds
3. Each row shows the camera hostname and IP address; cameras with a current firmware also show serial number, model and firmware version
   - **Green dot** — the web interface is reachable
   - **Amber dot, "Not reachable"** — the camera answers, but its address is outside your PC's network. Use **Change IP**.
   - **Amber dot, "Web UI not responding"** — the camera answers, but its web interface does not
   - **Grey dot, "Offline"** — the camera no longer answers
4. Click **Open** to launch the camera's web interface in your browser

### Change IP

For cameras with a current firmware, **Change IP** sets the camera's network configuration without the web interface: a static address, DHCP (with an optional fallback address), or the camera's factory settings (**Factory default**). If the camera is not reachable from your PC, the dialog suggests a suitable setting that you can take over with **Use**.

- You confirm the change with the user name and password of the camera's web interface (default `admin` / `3dvl`). They are sent encrypted and are not stored.
- The first time you change a camera, the app shows the camera's key fingerprint and asks whether to trust it. If the key changes later, the app warns you: this is expected after a factory reset of the camera, otherwise another device may be pretending to be the camera.
- Changing the IP address from the app can be disabled in the camera's web interface.

### Identify

The **flashing light button** makes the camera's status LEDs flash for 10 seconds, so you can tell which camera in the list is which. Only shown for cameras that support it.

---

## Command Line

`ecm-discovery-cli` offers the same functions without a window, e.g. for scripts or headless machines. It is a single executable without further dependencies (on Linux, mDNS discovery uses `avahi-browse` like the app) and comes with the app:

| Installed from | Command line tool |
|---|---|
| Linux `.deb` / `.rpm` | `/usr/bin/ecm-discovery-cli`, ready to use |
| Linux `.tar.gz` | next to the app in the extracted folder; copy it to e.g. `/usr/local/bin` or `~/.local/bin` |
| Windows setup | installed next to the app and added to your `PATH` (open a new terminal after installing) |
| Windows portable `.zip` | `ecm-discovery-cli.exe` next to the app |
| macOS `.dmg` / `.zip` | inside the app; make it available once with the commands below |

On macOS (after moving the app to Applications):

```bash
xattr -dr com.apple.quarantine "/Applications/Edge Camera Discovery.app"
sudo mkdir -p /usr/local/bin
sudo ln -sf "/Applications/Edge Camera Discovery.app/Contents/MacOS/ecm-discovery-cli" /usr/local/bin/ecm-discovery-cli
```

```bash
ecm-discovery-cli list                      # scan once and list all cameras
ecm-discovery-cli watch                     # keep scanning and print changes
ecm-discovery-cli open ecm-244260001238     # open the web interface in the browser
ecm-discovery-cli open 244260001238 --print # only print the URL
ecm-discovery-cli identify 244260001238     # flash the camera LED
```

A camera can be given by serial number, hostname, IP address or MAC address. Add `--json` for machine-readable output (`watch --json` prints one JSON object per line).

**Change IP** (cameras with a current firmware), the same as the **Change IP** dialog of the app:

```bash
ecm-discovery-cli set-ip 244260001238 --suggested              # settings suggested for this PC's network
ecm-discovery-cli set-ip 244260001238 --static 192.168.1.50/24 --gateway 192.168.1.1 --dns 192.168.1.1
ecm-discovery-cli set-ip 244260001238 --dhcp --fallback 192.168.1.100/24
ecm-discovery-cli set-ip 244260001238 --default                # factory network settings
```

The tool asks for the password of the camera's web interface (user `admin` unless `--user` is given) and for confirmation. The first time you change a camera, it shows the camera's key fingerprint and asks whether to trust it; if the key changes later, it warns you. Trusted keys are shared with the app.

In scripts, pass the password on stdin and confirm the key explicitly:

```bash
echo "$PASSWORD" | ecm-discovery-cli set-ip 244260001238 --dhcp \
    --password-stdin --fingerprint SHA256:vXOB6rCNLWJnXCfHnpmCFX5xYXoJWIZR2Ku6xQPTmSM --yes
```

The exit code is 0 on success and 1 on any error. `ecm-discovery-cli <command> --help` lists all options.

---

## Building from Source

### Prerequisites

- [Node.js](https://nodejs.org/) 24 or later (version in `.nvmrc`) with npm
- [Rust](https://www.rust-lang.org/tools/install) (stable)
- Platform build dependencies for Tauri, see [Tauri prerequisites](https://v2.tauri.app/start/prerequisites/). On Debian/Ubuntu:
  ```bash
  sudo apt install libwebkit2gtk-4.1-dev build-essential curl wget file libxdo-dev libssl-dev libayatana-appindicator3-dev librsvg2-dev
  ```

Clone the repository and install dependencies:

```bash
git clone <repo-url>
cd ecm-discovery-tool
npm install
```

### Development

```bash
npm start          # app with hot-reload of the UI
npm test           # Rust unit tests (protocol test vectors, parsers)
npm run lint       # ESLint for the TypeScript UI
```

### Build

```bash
npm run make
```

Builds the app, the command line tool and the packages for the platform you are on (cross-compilation is not supported) in `target/release/bundle/`. To get the files with the names used on the Releases page (and the portable archives):

```bash
./scripts/collect-release-files.sh    # → target/release/upload/
```

### Command line tool

```bash
cargo build --release -p ecm-discovery-cli    # → target/release/ecm-discovery-cli
```

Only the command line tool; needs only Rust, no Node.js or WebKitGTK.

### Linux with fractional display scaling

On Wayland, the app runs natively. GTK3 only supports integer scale factors there, so text can look slightly grainy at e.g. 110 % scaling. On KDE Plasma, which lets XWayland apps render at fractional scales themselves, set `ECM_XWAYLAND=1` to run the app via XWayland with sharp text.

---

## Tech Stack

- [Tauri 2](https://v2.tauri.app/): Rust backend, system web view for the UI (WebView2, WKWebView, WebKitGTK)
- Plain HTML/CSS/TypeScript UI, bundled with [Vite](https://vite.dev/) — no UI framework
- Ferndale Discovery Protocol (FDP): own UDP discovery; Change IP encrypted with X25519 + HKDF-SHA256 + AES-256-GCM ([RustCrypto](https://github.com/RustCrypto))
- Platform-native mDNS: `dns-sd` (macOS), `avahi-browse` (Linux), raw mDNS query via UDP multicast (Windows)
- Command line tool with [clap](https://github.com/clap-rs/clap), sharing the discovery code with the app

---

## License

MIT © [3dvisionlabs GmbH](https://www.3dvisionlabs.com)
