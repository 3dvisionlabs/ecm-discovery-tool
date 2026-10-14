//! Opening URLs from inside the AppImage.
//!
//! The AppImage's AppRun points `LD_LIBRARY_PATH`, `PATH`, `XDG_DATA_DIRS`,
//! the GTK/GIO module paths etc. at the bundled files (ubuntu-22.04). Host
//! programs inherit that: `xdg-open` → `kde-open` on Fedora 44 loads the
//! bundled libnghttp2 and aborts with a symbol lookup error, so "Open" did
//! nothing. The browser is therefore started with the host's environment.

use std::ffi::{OsStr, OsString};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{Command, Stdio};

/// Variables set by the AppImage runtime and the GTK hook without a path
/// into the AppImage (the hook overwrites `GTK_THEME`/`GDK_BACKEND` without
/// keeping the original values).
const APPIMAGE_ONLY: &[&str] = &["APPDIR", "APPIMAGE", "ARGV0", "OWD", "GTK_THEME", "GDK_BACKEND"];

/// The AppImage mount point, if the app runs from an AppImage.
pub fn appdir() -> Option<OsString> {
    std::env::var_os("APPIMAGE")?;
    std::env::var_os("APPDIR").filter(|dir| Path::new(dir).is_absolute() && Path::new(dir) != Path::new("/"))
}

/// Opens `url` with the host's `xdg-open`. Does not wait for the browser.
pub fn open_url(url: &str, appdir: &OsStr) -> std::io::Result<()> {
    let mut child = Command::new("xdg-open")
        .arg(url)
        .env_clear()
        .envs(host_env(std::env::vars_os(), Path::new(appdir)))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        // own process group: Ctrl+C in the terminal must not close the browser
        .process_group(0)
        .spawn()?;
    let url = url.to_owned();
    std::thread::spawn(move || match child.wait() {
        Ok(status) if !status.success() => eprintln!("Cannot open {url}: xdg-open {status}"),
        Err(err) => eprintln!("Cannot open {url}: {err}"),
        Ok(_) => {}
    });
    Ok(())
}

/// `vars` without the AppImage's additions: path list entries inside
/// `appdir` are dropped, variables left empty are removed.
fn host_env(vars: impl Iterator<Item = (OsString, OsString)>, appdir: &Path) -> Vec<(OsString, OsString)> {
    vars.filter(|(name, _)| !APPIMAGE_ONLY.iter().any(|n| name == n))
        .filter_map(|(name, value)| {
            if !std::env::split_paths(&value).any(|p| p.starts_with(appdir)) {
                return Some((name, value));
            }
            let kept: Vec<_> =
                std::env::split_paths(&value).filter(|p| !p.as_os_str().is_empty() && !p.starts_with(appdir)).collect();
            if kept.is_empty() {
                return None;
            }
            Some((name, std::env::join_paths(kept).ok()?))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(vars: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        vars.iter().map(|(n, v)| (n.into(), v.into())).collect()
    }

    fn strip(input: &[(&str, &str)]) -> Vec<(OsString, OsString)> {
        host_env(vars(input).into_iter(), Path::new("/tmp/.mount_ecm-abc"))
    }

    #[test]
    fn strips_appimage_paths() {
        let result = strip(&[
            ("LD_LIBRARY_PATH", "/tmp/.mount_ecm-abc/usr/lib/:/tmp/.mount_ecm-abc/lib64/:"),
            ("PATH", "/tmp/.mount_ecm-abc/usr/bin/:/home/u/.local/bin:/usr/bin"),
            ("XDG_DATA_DIRS", "/tmp/.mount_ecm-abc/usr/share:/usr/share:/var/lib/flatpak/exports/share"),
            ("GTK_PATH", "/tmp/.mount_ecm-abc//usr/lib/gtk-3.0"),
            ("GTK_THEME", "Adwaita:dark"),
            ("APPDIR", "/tmp/.mount_ecm-abc"),
            ("HOME", "/home/u"),
            ("XDG_CURRENT_DESKTOP", "KDE"),
        ]);
        let expected = vars(&[
            ("PATH", "/home/u/.local/bin:/usr/bin"),
            ("XDG_DATA_DIRS", "/usr/share:/var/lib/flatpak/exports/share"),
            ("HOME", "/home/u"),
            ("XDG_CURRENT_DESKTOP", "KDE"),
        ]);
        assert_eq!(result, expected);
    }

    #[test]
    fn keeps_paths_with_similar_prefix() {
        let input = [("PATH", "/tmp/.mount_ecm-abcdef/usr/bin:/usr/bin")];
        assert_eq!(strip(&input), vars(&input));
    }
}
