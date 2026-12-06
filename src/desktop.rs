//! Linux: the desktop entries, written by the launcher itself at start
//! when no package put them (deb.sh's; an AppImage, appimage.sh, has
//! none installed): the launcher in the desktop's applications, and the
//! game's window (wc3-run's `org.warraft.Game`) named, with the site's
//! raft for their icon. In `$XDG_DATA_HOME` (`~/.local/share`):
//! `applications/` and `icons/hicolor/scalable/apps/`; written when what's
//! there differs (the launcher moved).

use std::path::{Path, PathBuf};

const LAUNCHER: &str = "org.warraft.Launcher";
const GAME: &str = "org.warraft.Game";

/// `$XDG_DATA_HOME` (`~/.local/share`).
fn data_home() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share")))
}

/// An `Exec` argument: quoted (`"`, `` ` ``, `$`, `\` escaped inside),
/// then the string value's own escape of `\`.
fn exec_arg(path: &Path) -> String {
    let mut quoted = String::from("\"");
    for c in path.to_string_lossy().chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            quoted.push('\\');
        }
        quoted.push(c);
    }
    quoted.push('"');
    quoted.replace('\\', "\\\\")
}

/// The two entries' text for the launcher at `exe`, with `icon`'s file.
fn entries(exe: &Path, icon: &Path) -> [(String, String); 2] {
    let launcher = format!(
        "[Desktop Entry]\nType=Application\nName=Warcraft III\nComment=Warcraft III 1.26a by wc3-run\nComment[ru]=Warcraft III 1.26a через wc3-run\nExec={}\nIcon={}\nCategories=Game;StrategyGame;\nStartupWMClass={LAUNCHER}\n",
        exec_arg(exe),
        icon.display()
    );
    // The game's window only: not in the applications.
    let game = format!("[Desktop Entry]\nType=Application\nName=Warcraft III\nIcon={}\nNoDisplay=true\nStartupWMClass={GAME}\n", icon.display());
    [(format!("{LAUNCHER}.desktop"), launcher), (format!("{GAME}.desktop"), game)]
}

/// The icon: the site's raft, in the user's icon theme.
const ICON: &[u8] = include_bytes!("../icon/launcher.svg");

/// `file` made `bytes` where it differs; a failure is only said.
fn write(file: &Path, bytes: &[u8]) {
    if std::fs::read(file).is_ok_and(|b| b == bytes) {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(file.parent().unwrap()).and_then(|()| std::fs::write(file, bytes)) {
        eprintln!("wc3-launcher: {} not written: {e}", file.display());
    }
}

/// The entries and the icon, where they differ. Installed by a package
/// (under `/usr`): the package's own are there, and the user's would hide
/// them, so ours from an earlier run without it go.
pub fn install() {
    // An AppImage runs from a mount made anew each run: the entry names
    // the AppImage's own file (`$APPIMAGE`).
    let appimage = std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file());
    let (Some(data), Some(exe)) = (data_home(), appimage.or_else(|| std::env::current_exe().ok())) else { return };
    if exe.starts_with("/usr") {
        for file in [format!("applications/{LAUNCHER}.desktop"), format!("applications/{GAME}.desktop"), format!("icons/hicolor/scalable/apps/{LAUNCHER}.svg")] {
            let _ = std::fs::remove_file(data.join(file));
        }
        return;
    }
    // Named by its path: a theme's folder made now isn't seen by a running
    // GNOME Shell until the next login.
    let icon = data.join(format!("icons/hicolor/scalable/apps/{LAUNCHER}.svg"));
    write(&icon, ICON);
    for (name, text) in entries(&exe, &icon) {
        write(&data.join("applications").join(name), text.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exec_quoting() {
        assert_eq!(exec_arg(Path::new("/opt/wc3/wc3-launcher")), r#""/opt/wc3/wc3-launcher""#);
        // A space, a quote, a dollar, a backslash: quoted, escaped, then
        // the backslashes doubled for the string value.
        assert_eq!(exec_arg(Path::new(r#"/a b/"x"$y\z"#)), r#""/a b/\\"x\\"\\$y\\\\z""#);
    }
}
