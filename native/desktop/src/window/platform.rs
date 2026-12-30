//! Desktop integration. Keep user settings and history outside the project.
use super::*;
use std::{ffi::OsStr, process::Command};

pub(super) fn refresh_pressed(ctx: &egui::Context) -> bool {
    ctx.input_mut(|i| {
        i.key_pressed(egui::Key::F5)
            || (cfg!(target_os = "macos") && i.consume_key(egui::Modifiers::COMMAND, egui::Key::R))
    })
}

pub(super) fn data_dir() -> Option<PathBuf> {
    data_dir_from(|name| std::env::var_os(name).map(PathBuf::from))
}

fn data_dir_from(get: impl Fn(&str) -> Option<PathBuf>) -> Option<PathBuf> {
    // A relative or empty environment variable must never cause a write into
    // the current working directory (which may be a user's manual).
    let dir = |name: &str| get(name).filter(|p| p.is_absolute());
    #[cfg(windows)]
    let base = dir("LOCALAPPDATA")?;
    #[cfg(target_os = "macos")]
    let base = dir("HOME")?.join("Library/Application Support");
    #[cfg(target_os = "linux")]
    let base = dir("XDG_DATA_HOME").or_else(|| dir("HOME").map(|p| p.join(".local/share")))?;
    Some(base.join("Tora"))
}

// Only pass a validated absolute folder or a confirmed HTTP(S) URL. No shell
// parses the argument, so spaces and query punctuation remain literal.
pub(super) fn open(target: impl AsRef<OsStr>) -> Result<()> {
    #[cfg(windows)]
    let mut launcher = {
        use std::os::windows::process::CommandExt;
        let root = std::env::var_os("SystemRoot").ok_or("Windows 폴더를 찾지 못했습니다.")?;
        let mut cmd = Command::new(PathBuf::from(root).join("explorer.exe"));
        cmd.creation_flags(0x08000000);
        cmd
    };
    #[cfg(target_os = "macos")]
    let mut launcher = Command::new("/usr/bin/open");
    #[cfg(target_os = "linux")]
    let mut launcher = Command::new("xdg-open");
    let mut child = launcher.arg(target).spawn()?;
    // xdg-open may remain alive until the viewer exits. Reap it off the UI thread.
    thread::spawn(move || {
        let _ = child.wait();
    });
    Ok(())
}

#[cfg(windows)]
pub(super) use super::frame::system_motion;

#[cfg(unix)]
pub(super) fn system_motion() -> bool {
    #[cfg(target_os = "macos")]
    let (helper, args, off) = (
        "/usr/bin/defaults",
        ["read", "com.apple.universalaccess", "reduceMotion"],
        "1",
    );
    #[cfg(target_os = "linux")]
    let (helper, args, off) = (
        "gsettings",
        ["get", "org.gnome.desktop.interface", "enable-animations"],
        "false",
    );
    Command::new(helper)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .is_none_or(|o| String::from_utf8_lossy(&o.stdout).trim() != off)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_are_independent_of_the_manual() {
        assert_eq!(data_dir_from(|_| None), None);
        assert_eq!(data_dir_from(|_| Some("relative".into())), None);
        #[cfg(windows)]
        assert_eq!(
            data_dir_from(|key| (key == "LOCALAPPDATA").then(|| "C:/User".into())),
            Some("C:/User/Tora".into())
        );
        #[cfg(target_os = "macos")]
        assert_eq!(
            data_dir_from(|key| (key == "HOME").then(|| "/Users/A".into())),
            Some("/Users/A/Library/Application Support/Tora".into())
        );
        #[cfg(target_os = "linux")]
        for (xdg, expected) in [
            ("relative", "/home/a/.local/share/Tora"),
            ("/tmp/data", "/tmp/data/Tora"),
        ] {
            assert_eq!(
                data_dir_from(|key| match key {
                    "HOME" => Some("/home/a".into()),
                    "XDG_DATA_HOME" => Some(xdg.into()),
                    _ => None,
                }),
                Some(expected.into())
            );
        }
    }
}
