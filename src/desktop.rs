//! Linux: the desktop entries, written by the launcher itself at start
//! (no installer): the launcher in the desktop's applications, and the
//! game's window (wc3-run's `org.warraft.Game`) named. In
//! `$XDG_DATA_HOME/applications` (`~/.local/share/applications`); written
//! when what's there differs (the launcher moved).

use std::path::{Path, PathBuf};

const LAUNCHER: &str = "org.warraft.Launcher";
const GAME: &str = "org.warraft.Game";

fn applications() -> Option<PathBuf> {
    let var = |k: &str| std::env::var_os(k).filter(|v| !v.is_empty()).map(PathBuf::from);
    var("XDG_DATA_HOME").or_else(|| var("HOME").map(|h| h.join(".local/share"))).map(|d| d.join("applications"))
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

/// The two entries' text for the launcher at `exe`.
fn entries(exe: &Path) -> [(String, String); 2] {
    let launcher = format!(
        "[Desktop Entry]\nType=Application\nName=Warcraft III\nComment=Warcraft III 1.26a by wc3-run\nComment[ru]=Warcraft III 1.26a через wc3-run\nExec={}\nIcon=applications-games\nCategories=Game;StrategyGame;\nStartupWMClass={LAUNCHER}\n",
        exec_arg(exe)
    );
    // The game's window only: not in the applications.
    let game = format!("[Desktop Entry]\nType=Application\nName=Warcraft III\nIcon=applications-games\nNoDisplay=true\nStartupWMClass={GAME}\n");
    [(format!("{LAUNCHER}.desktop"), launcher), (format!("{GAME}.desktop"), game)]
}

/// Writes the entries where they differ; a failure is only said.
pub fn install() {
    let (Some(dir), Ok(exe)) = (applications(), std::env::current_exe()) else { return };
    for (name, text) in entries(&exe) {
        let file = dir.join(name);
        if std::fs::read_to_string(&file).is_ok_and(|t| t == text) {
            continue;
        }
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&file, text)) {
            eprintln!("wc3-launcher: {} not written: {e}", file.display());
        }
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
