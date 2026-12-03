//! The interface's words in the system's language: Russian (also for
//! Ukrainian and Belarusian), else English.

use std::sync::OnceLock;

#[derive(Clone, Copy)]
pub enum Key {
    Title,
    Folder,
    Choose,
    Play,
    ChooseFolder,
    NotTheGame,
    /// `{v}`: the version.
    OtherVersion,
    /// `{v}`: the version.
    Ready,
    NoWc3Run,
    Started,
}

/// The system's language (its first preferred), lowercase: `ru`, `en-us` ...
fn system_language() -> String {
    #[cfg(target_os = "macos")]
    {
        use objc2_foundation::NSLocale;
        if let Some(l) = NSLocale::preferredLanguages().firstObject() {
            return l.to_string().to_lowercase();
        }
    }
    #[cfg(windows)]
    {
        use windows::Win32::Globalization::GetUserDefaultLocaleName;
        let mut b = [0u16; 85];
        let n = unsafe { GetUserDefaultLocaleName(&mut b) };
        if n > 1 {
            return String::from_utf16_lossy(&b[..n as usize - 1]).to_lowercase();
        }
    }
    ["LC_ALL", "LC_MESSAGES", "LANG"].iter().find_map(|k| std::env::var(k).ok().filter(|v| !v.is_empty())).unwrap_or_default().to_lowercase()
}

fn russian() -> bool {
    static R: OnceLock<bool> = OnceLock::new();
    *R.get_or_init(|| ["ru", "uk", "be"].iter().any(|l| system_language().starts_with(l)))
}

pub fn t(k: Key) -> &'static str {
    let (en, ru) = match k {
        Key::Title => ("Warcraft III", "Warcraft III"),
        Key::Folder => ("Game folder:", "Папка игры:"),
        Key::Choose => ("Choose…", "Выбрать…"),
        Key::Play => ("Play", "Играть"),
        Key::ChooseFolder => ("Choose the folder of Warcraft III 1.26a.", "Выберите папку Warcraft III 1.26a."),
        Key::NotTheGame => ("No Warcraft III here: no Game.dll.", "Здесь нет Warcraft III: нет Game.dll."),
        Key::OtherVersion => ("Warcraft III {v}: only 1.26a runs.", "Warcraft III {v}: запускается только 1.26a."),
        Key::Ready => ("Warcraft III {v}.", "Warcraft III {v}."),
        Key::NoWc3Run => ("wc3-run isn't found.", "wc3-run не найден."),
        Key::Started => ("The game is started.", "Игра запущена."),
    };
    if russian() { ru } else { en }
}
