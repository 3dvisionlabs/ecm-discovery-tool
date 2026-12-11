# Changelog

All notable changes to Edge Camera Discovery are documented here.
Format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

---

## [0.10.0] - 2026-12-11

All changes since 0.9.1, collected from the 0.10.0 pre-releases below.

### Added
- Cameras with a current firmware are found even if their IP address does not fit your network (e.g. a new camera on a direct cable), via the Ferndale Discovery Protocol. mDNS discovery for cameras with an older firmware stays as before.
- Serial number, model and firmware version for these cameras
- **Change IP**: set a static address, DHCP or the factory settings without the web interface, with a suggestion for your network. Confirmed with the web interface login, sent encrypted.
- The camera key is confirmed on first use and checked on every later change; a changed key shows a warning. Compare the key in the camera's web interface under **Admin → Network → Discovery Tool**.
- **Identify**: flash the camera's status LEDs
- Command line tool `ecm-discovery-cli`: list cameras, open the web interface, identify and change the IP address, with the same trusted camera keys as the app. Comes with the app: in `/usr/bin` with the `.deb` and `.rpm` packages, added to your `PATH` by the Windows installer, inside the app on macOS, and in the new portable Linux `.tar.gz`.
- Light and dark mode following the system setting
- macOS: Edit menu, so copy and paste work in text fields

### Changed
- Rewritten with Tauri (Rust) instead of Electron: much smaller download (the `.deb` and `.rpm` packages are now about 2 MB)
- The app scans continuously: new cameras appear within a few seconds, and cameras that stay offline for 2 minutes are removed from the list automatically. The refresh button is gone.
- New look matching the camera's web interface. The header is the window's title bar on all platforms (on macOS with the traffic lights, on Linux following the desktop's button layout and icon theme).
- New app icon: the radar from the header
- Camera list: serial number, model, firmware and IP address on separate lines; the camera state is shown as a label next to the name. Cameras that are running but whose web interface does not respond are shown as "Web UI not responding" instead of "Offline".
- Cameras that report no serial number are told apart by their MAC address
- Windows: new installer, still per user without admin rights. **Uninstall version 0.9.x first** (Settings → Apps), it is not replaced automatically.
- Linux: the `.deb` and `.rpm` packages replace an installed version 0.9.x automatically
- Linux: the app runs natively on Wayland. Set `ECM_XWAYLAND=1` to run it via XWayland instead, e.g. for sharper text with fractional scaling on KDE.
- File names on the Releases page show the operating system, e.g. `ecm-discovery_0.10.0_windows_x64_setup.exe`

### Fixed
- Linux AppImage: empty window on newer distributions (e.g. Fedora 44)
- Linux AppImage: **Open** did nothing on KDE Plasma

---

## [0.10.0-rc.3] - 2026-10-20

### Changed
- The header is the window's title bar on all platforms: on Linux and Windows with the app's own window buttons, on macOS with the traffic lights in the header. On Linux, the buttons follow the desktop's button layout and icon theme, and right-clicking the header opens the window menu.
- New app icon: the radar from the header (round on Linux and Windows, rounded square on macOS)
- Slightly larger small text; the content sits directly on the window background instead of on an inset panel
- Linux: the app runs natively on Wayland, with window shadow, rounded corners and resizing like other GNOME apps. Set `ECM_XWAYLAND=1` to run it via XWayland instead, e.g. for sharper text with fractional scaling on KDE.
- Right-clicking no longer shows the browser menu (text fields keep their edit menu)
- The trust dialog (app and command line tool) says where to compare the camera key: in the camera's web interface under **Admin → Network → Discovery Tool**. Only trust a changed key if the web interface shows the new one.
- **Change IP**: the username field starts empty instead of with "admin"

### Fixed
- **Change IP** was sometimes highlighted like the main action, and it could be clicked for offline cameras
- **Change IP**: the **Static** option showed a focus outline when the dialog opened

---

## [0.10.0-rc.2] - 2026-10-14

### Changed
- New look matching the camera's web interface, with a light and a dark mode that follow the system setting

### Fixed
- **Open** did nothing in the AppImage on newer distributions (e.g. Fedora 44 with KDE Plasma)
- Closing the app left a background search process running on Linux and macOS (with the AppImage, this also kept the AppImage itself running)

---

## [0.10.0-rc.1] - 2026-10-13

### Changed
- The app scans continuously: new cameras appear within a few seconds, and cameras that stay offline for 2 minutes are removed from the list automatically. The refresh button is gone. A "Scanning" indicator in the header shows that the search is running.
- New icon for **Identify** (a flashing light)
- Better readable text: regular instead of light font weight, brighter secondary text

### Fixed
- Cameras that report no serial number show "unknown" with a warning and are told apart by their MAC address; before, several such cameras were merged into one entry

---

## [0.10.0-alpha.4] - 2026-09-29

### Changed
- The command line tool `ecm-discovery-cli` comes with the app instead of as a separate download: in `/usr/bin` with the `.deb` and `.rpm` packages, added to your `PATH` by the Windows installer, inside the app on macOS
- New Linux download: portable `.tar.gz` with app and command line tool
- File names on the Releases page show the operating system, e.g. `ecm-discovery_0.10.0_windows_x64_setup.exe`

---

## [0.10.0-alpha.3] - 2026-09-29

### Added
- Cameras with a current firmware are found even if their IP address does not fit your network (e.g. a new camera on a direct cable), via the Ferndale Discovery Protocol. mDNS discovery for cameras with an older firmware stays as before.
- Serial number, model and firmware version for these cameras
- **Change IP**: set a static address, DHCP or the factory settings without the web interface, with a suggestion for your network. Confirmed with the web interface login, sent encrypted.
- The camera key is confirmed on first use and checked on every later change; a changed key shows a warning
- **Identify**: flash the camera's status LEDs
- Command line tool `ecm-discovery-cli` (separate download): list cameras, open the web interface, identify and change the IP address, with the same trusted camera keys as the app

### Changed
- Camera list: serial number, model, firmware and IP address on separate lines; the camera state is shown as a label next to the name
- Cameras that are running but whose web interface does not respond are shown as "Web UI not responding" instead of "Offline"
- Larger window, so dialogs fit without scrolling

### Fixed
- Linux AppImage: empty window on newer distributions (e.g. Fedora 44)
- Linux AppImage: "Open" did nothing on KDE Plasma 6

---

## [0.10.0-alpha.1] - 2026-09-24

### Changed
- Rewritten with Tauri (Rust) instead of Electron: much smaller download (the `.deb` and `.rpm` packages are now about 2 MB). The interface and features stay the same.
- Windows: new installer (`…_x64-setup.exe`), still per user without admin rights. **Uninstall version 0.9.x first** (Settings → Apps), it is not replaced automatically.
- Linux: the `.deb` and `.rpm` packages replace an installed version 0.9.x automatically.
- Linux: text is sharp with fractional display scaling (e.g. 110 %) on Wayland

### Added
- macOS: Edit menu, so copy and paste work in text fields

---

## [0.9.1] - 2026-03-19

### Fixed
- Windows: cameras now appear reliably on first scan (no longer requires manual refresh)
- Windows: discovery no longer conflicts with other mDNS tools running on the same machine

### Changed
- Windows mDNS discovery rewritten to use raw UDP multicast instead of binding port 5353

---

## [0.9.0] - 2026-02-20

Initial public release — feature complete beta. Tested on macOS, Windows, and Linux.

### Added
- Automatic mDNS camera discovery on the local network
- Platform-native discovery: `dns-sd` (macOS), `avahi-browse` (Linux), `dns-packet` (Windows)
- TCP health monitoring on port 443 — online/offline status updated every 10 seconds
- Camera list showing hostname, IP address, and live status indicator
- One-click **Open** button to launch the camera web interface in the default browser
- Manual refresh to re-scan and remove offline cameras from the list
- Branded dark theme UI (Bebas Neue + Roboto Condensed fonts, 3dvisionlabs color palette)
- Platform packages:
  - macOS: `.dmg` + `.zip`
  - Windows: `Setup.exe` (Squirrel installer) + `.zip` (portable)
  - Linux: `.deb` (Debian/Ubuntu) + `.rpm` (Fedora/RHEL) + `.AppImage` (universal)
