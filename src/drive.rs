//! The launcher driven by commands, for tests: no system's clicks (they
//! need the window in front, the screen unlocked, the right to post
//! events), the controls themselves told.
//!
//! `WC3_LAUNCHER_DRIVE=<port>`: the launcher listens on 127.0.0.1, one
//! command a connection (a JSON array of words), the answer its text; done
//! on the window's timer, the game's running too. Only with the variable
//! set. `wc3-launcher drive <command> ...` (the same variable) sends one:
//!
//! - `list`: every control seen: its number, kind, text (a nameless one's
//!   by the label beside it), what's in it, its place. A list's rows under
//!   it, the chosen one with `>`. Last, the launcher's other windows
//!   (`Window "Choose"`: a dialog).
//! - `press <name>`: a button, a switch.
//! - `choose <row>` or `choose <name> <row>`: a list's or a pop-up's row,
//!   the first that has it.
//! - `type <name> <text>`: a field's text, entered.
//! - `shot <file>`: the window's picture (without the game's: `game shot`).
//! - `game <step>`: the game's input and picture (wc3-run's
//!   `WC3RUN_SCRIPT` actions: `click 0.83 0.23`, `key 1b`, `type ...`,
//!   `shot <file.bmp>`).
//! - `close`: the window's close button.
//! - `wait <text> [seconds]`, `gone <text> [seconds]`: till `list` has it
//!   (a row, a text), or no longer (30 s else).
//!
//! A name: `#<number>` of `list`, else the text whole, else a part of it
//! if one control alone has it.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::Mutex;
use std::sync::mpsc::{Sender, channel};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Text,
    Button,
    /// A check box, a switch.
    Switch,
    /// Typed in.
    Field,
    Popup,
    List,
}

#[derive(Clone, Debug)]
pub struct Control {
    pub kind: Kind,
    /// Its own text (a field's what it asks for).
    pub name: String,
    /// What's typed in it; a switch's `on`.
    pub value: String,
    pub enabled: bool,
    /// x, y (from the window's top left), width, height.
    pub at: (i32, i32, i32, i32),
    pub rows: Vec<String>,
    pub chosen: Option<usize>,
}

/// A system's window (`ui/*.rs`): its controls, always walked in the same
/// order (`i`: one's place there).
pub trait Window {
    fn controls(&self) -> Vec<Control>;
    fn press(&self, i: usize);
    fn choose(&self, i: usize, row: usize);
    fn enter(&self, i: usize, text: &str);
    fn shot(&self, file: &Path) -> Result<(), String>;
    fn close(&self);
    /// The launcher's other windows seen, by their titles: a dialog, a
    /// question (the system's own, not walked).
    fn others(&self) -> Vec<String>;
}

static ASKED: Mutex<Vec<(Vec<String>, Sender<String>)>> = Mutex::new(Vec::new());

fn port() -> Option<u16> {
    std::env::var("WC3_LAUNCHER_DRIVE").ok()?.parse().ok()
}

/// Whether it's driven: the window doesn't take the keyboard from others.
#[cfg(target_os = "macos")]
pub fn driven() -> bool {
    port().is_some()
}

pub fn start() {
    let Some(p) = port() else { return };
    std::thread::spawn(move || {
        // The launcher before this one (it starts itself again) may still hold it.
        let l = loop {
            match TcpListener::bind(("127.0.0.1", p)) {
                Ok(l) => break l,
                Err(e) => {
                    eprintln!("wc3-launcher: WC3_LAUNCHER_DRIVE: {e}");
                    std::thread::sleep(Duration::from_secs(1));
                }
            }
        };
        for c in l.incoming().flatten() {
            std::thread::spawn(move || serve(c));
        }
    });
}

fn serve(mut c: TcpStream) {
    let mut s = String::new();
    if c.read_to_string(&mut s).is_err() {
        return;
    }
    let Ok(words) = serde_json::from_str::<Vec<String>>(&s) else { return };
    // The game's picture is written at its next frame: waited for.
    let picture = (words.len() > 2 && words[0] == "game" && words[1] == "shot").then(|| std::path::PathBuf::from(&words[2]));
    if let Some(f) = &picture {
        let _ = std::fs::remove_file(f);
    }
    let (say, said) = channel();
    ASKED.lock().unwrap().push((words, say));
    let mut answer = said.recv_timeout(Duration::from_secs(20)).unwrap_or_else(|_| "error: the window doesn't answer (its timer stands)".into());
    if let Some(f) = picture.filter(|_| !answer.starts_with("error")) {
        let t = Instant::now();
        while std::fs::metadata(&f).map_or(0, |m| m.len()) == 0 {
            if t.elapsed() > Duration::from_secs(10) {
                answer = "error: no picture: the game draws no frames".into();
                break;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    let _ = c.write_all(answer.as_bytes());
}

/// The commands asked for done: from the window's timer, with nothing of
/// the window's borrowed.
pub fn step(w: &dyn Window) {
    loop {
        // (Let go before it's done: a press can run the timer again.)
        let Some((words, say)) = Some(&mut *ASKED.lock().unwrap()).filter(|a| !a.is_empty()).map(|a| a.remove(0)) else { return };
        run(w, &words, &say);
    }
}

fn run(w: &dyn Window, words: &[String], say: &Sender<String>) {
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let mut all = w.controls();
    name_by_labels(&mut all);
    // Said before it's done: what it opens may hold the window's timer.
    let done = |i: usize| {
        let _ = say.send(line(i, &all[i]));
    };
    let r = match words[..] {
        ["list"] => Ok(list(&all) + &w.others().iter().map(|t| format!("Window {t:?}\n")).collect::<String>()),
        ["press", name] => find(&all, name, &[Kind::Button, Kind::Switch]).and_then(|i| {
            if !all[i].enabled {
                return Err(format!("{} is off", line(i, &all[i])));
            }
            done(i);
            w.press(i);
            Ok(String::new())
        }),
        ["choose", row] => {
            let lists = |i: &usize| matches!(all[*i].kind, Kind::List | Kind::Popup);
            match (0..all.len()).filter(lists).find_map(|i| find_row(&all[i], row).map(|r| (i, r))) {
                Some((i, r)) => {
                    done(i);
                    w.choose(i, r);
                    Ok(String::new())
                }
                None => Err(format!("no list has the row {row:?}")),
            }
        }
        ["choose", name, row] => find(&all, name, &[Kind::List, Kind::Popup]).and_then(|i| {
            let r = find_row(&all[i], row).ok_or(format!("it has no row {row:?}: {:?}", all[i].rows))?;
            done(i);
            w.choose(i, r);
            Ok(String::new())
        }),
        ["type", name, text] => find(&all, name, &[Kind::Field]).map(|i| {
            done(i);
            w.enter(i, text);
            String::new()
        }),
        ["shot", file] => w.shot(Path::new(file)).map(|()| file.to_string()),
        ["game", ..] if !crate::game::running() => Err("no game runs in the window".into()),
        ["game", ref step @ ..] if !step.is_empty() => {
            wc3_run::win::host::act(&step.join(" "));
            Ok("ok".into())
        }
        ["close"] => {
            let _ = say.send("ok".into());
            w.close();
            return;
        }
        _ => Err(format!("{words:?}: not a command (list, press, choose, type, shot, game, close, wait, gone)")),
    };
    let _ = say.send(r.unwrap_or_else(|e| format!("error: {e}")));
}

/// The nameless ones named by the label on their row: the nearest at their
/// left, else at their right.
fn name_by_labels(all: &mut [Control]) {
    let labels: Vec<(String, (i32, i32, i32, i32))> = all.iter().filter(|c| c.kind == Kind::Text && !c.name.is_empty()).map(|c| (c.name.clone(), c.at)).collect();
    for c in all.iter_mut().filter(|c| c.name.is_empty() && !matches!(c.kind, Kind::Text | Kind::List)) {
        let (x, y, w, h) = c.at;
        let mid = y + h / 2;
        let on_row = |l: &&(String, (i32, i32, i32, i32))| (l.1.1..l.1.1 + l.1.3).contains(&mid);
        let left = labels.iter().filter(on_row).filter(|l| l.1.0 < x).max_by_key(|l| l.1.0 + l.1.2);
        let right = labels.iter().filter(on_row).filter(|l| l.1.0 >= x + w - 4).min_by_key(|l| l.1.0);
        if let Some(l) = left.or(right) {
            c.name = l.0.clone();
        }
    }
}

fn find_row(c: &Control, row: &str) -> Option<usize> {
    if let Some(n) = row.strip_prefix('#').and_then(|n| n.parse().ok()) {
        return (n < c.rows.len()).then_some(n);
    }
    let cell = |r: &String| r == row || r.split(" | ").any(|c| c == row);
    c.rows.iter().position(cell).or_else(|| c.rows.iter().position(|r| r.contains(row)))
}

fn find(all: &[Control], name: &str, kinds: &[Kind]) -> Result<usize, String> {
    let is = |i: &usize| kinds.contains(&all[*i].kind);
    if let Some(n) = name.strip_prefix('#').and_then(|n| n.parse::<usize>().ok()) {
        return Some(n).filter(|n| *n < all.len() && is(n)).ok_or(format!("#{n} isn't a {kinds:?}"));
    }
    if let Some(i) = (0..all.len()).filter(is).find(|i| all[*i].name == name) {
        return Ok(i);
    }
    let low = name.to_lowercase();
    let part: Vec<usize> = (0..all.len()).filter(is).filter(|i| all[*i].name.to_lowercase().contains(&low)).collect();
    match part[..] {
        [i] => Ok(i),
        _ => {
            let there: Vec<String> = (0..all.len()).filter(is).filter(|i| part.is_empty() || part.contains(i)).map(|i| line(i, &all[i])).collect();
            Err(format!("{} {kinds:?} {name:?}:\n{}", if part.is_empty() { "no" } else { "several" }, there.join("\n")))
        }
    }
}

fn line(i: usize, c: &Control) -> String {
    let one = |s: &str| s.replace("\r\n", "\n").replace(['\n', '\r'], " ⏎ ");
    let mut s = format!("#{i} {:?} {:?}", c.kind, one(&c.name));
    if !c.value.is_empty() {
        s += &format!(" = {:?}", one(&c.value));
    }
    if !c.enabled {
        s += " (off)";
    }
    let (x, y, w, h) = c.at;
    s + &format!("  {x},{y} {w}x{h}")
}

fn list(all: &[Control]) -> String {
    let mut out = String::new();
    for (i, c) in all.iter().enumerate().filter(|(_, c)| c.kind != Kind::Text || !c.name.is_empty()) {
        out += &line(i, c);
        out.push('\n');
        for (j, r) in c.rows.iter().enumerate().take(60) {
            out += &format!("   {} {r}\n", if c.chosen == Some(j) { '>' } else { ' ' });
        }
        if c.rows.len() > 60 {
            out += &format!("     ... {} in all\n", c.rows.len());
        }
    }
    out
}

/// `wc3-launcher drive ...`: a command sent, its answer printed; the exit
/// code 1 for an error.
pub fn client(words: &[String]) -> i32 {
    let Some(p) = port() else {
        eprintln!("WC3_LAUNCHER_DRIVE: the launcher's port");
        return 2;
    };
    if let [what, text, rest @ ..] = words
        && (what == "wait" || what == "gone")
    {
        let secs: f64 = rest.first().and_then(|s| s.parse().ok()).unwrap_or(30.0);
        let t = Instant::now();
        let mut last = String::new();
        while t.elapsed().as_secs_f64() < secs {
            if let Ok(a) = send(p, &["list".to_string()]) {
                if a.contains(text.as_str()) == (what == "wait") && !a.starts_with("error") {
                    println!("{:.1} s", t.elapsed().as_secs_f64());
                    return 0;
                }
                last = a;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        println!("error: {what} {text:?}: not in {secs} s; there:\n{last}");
        return 1;
    }
    match send(p, words) {
        Ok(a) => {
            println!("{}", a.trim_end());
            i32::from(a.starts_with("error"))
        }
        Err(e) => {
            println!("error: no launcher at {p}: {e}");
            1
        }
    }
}

fn send(port: u16, words: &[String]) -> std::io::Result<String> {
    // (Just started: some seconds till it listens.)
    let t = Instant::now();
    let mut c = loop {
        match TcpStream::connect(("127.0.0.1", port)) {
            Ok(c) => break c,
            Err(e) if t.elapsed() > Duration::from_secs(10) => return Err(e),
            Err(_) => std::thread::sleep(Duration::from_millis(200)),
        }
    };
    c.write_all(serde_json::to_string(words).unwrap_or_default().as_bytes())?;
    c.shutdown(std::net::Shutdown::Write)?;
    let mut s = String::new();
    c.read_to_string(&mut s)?;
    Ok(s)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn control(kind: Kind, name: &str, x: i32) -> Control {
        Control { kind, name: name.into(), value: String::new(), enabled: true, at: (x, 10, 50, 20), rows: Vec::new(), chosen: None }
    }

    #[test]
    fn named_by_the_label_beside() {
        let mut all = vec![control(Kind::Text, "Shadows", 0), control(Kind::Switch, "", 100), control(Kind::Button, "Play", 200), control(Kind::Button, "Play all", 260)];
        name_by_labels(&mut all);
        assert_eq!(all[1].name, "Shadows");
        assert_eq!(find(&all, "shad", &[Kind::Switch]), Ok(1));
        assert_eq!(find(&all, "Play", &[Kind::Button]), Ok(2));
        assert!(find(&all, "pl", &[Kind::Button]).unwrap_err().starts_with("several"));
        assert!(find(&all, "#0", &[Kind::Button]).is_err());
    }

    #[test]
    fn a_row_by_its_cell() {
        let mut c = control(Kind::List, "", 0);
        c.rows = vec!["Lost Temple 2 | 4".into(), "Lost Temple | 4".into()];
        assert_eq!(find_row(&c, "Lost Temple"), Some(1));
        assert_eq!(find_row(&c, "Temple 2"), Some(0));
        assert_eq!(find_row(&c, "#5"), None);
    }
}
