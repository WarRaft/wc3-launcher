//! The launcher's colours to the site (`[launcher] colors_to_site=1`): the
//! look the launcher has (the system's theme: dark or light, the window's
//! background, the accent; a desktop's own colours on Linux) put in the
//! theme the signed-in user keeps with their warraft.org account
//! (`PUT /api/me/theme`; website-rs theme.js), so the site's pages are in
//! the launcher's colours: the scheme it's in gets its background and
//! accent, the other scheme and the mode stay as the account has them.

use serde_json::{Value, json};

/// The launcher's look, as each system's window reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    pub back: [u8; 3],
    pub accent: [u8; 3],
}

/// The site's own theme (theme.js's `defaults`).
const DEFAULTS: [(&str, &str); 4] = [("light", "#cccccc"), ("dark", "#18191a"), ("accent-light", "#2563eb"), ("accent-dark", "#60a5fa")];

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn is_hex(v: &Value) -> bool {
    v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

impl Look {
    /// `account`'s theme (`/api/me`'s, none: the site's own) with this
    /// look's colours in its scheme.
    pub fn theme(&self, account: &Value) -> Value {
        let mode = account["mode"].as_str().filter(|m| matches!(*m, "light" | "dark" | "auto")).unwrap_or("auto");
        let mut t = json!({ "mode": mode });
        for (k, d) in DEFAULTS {
            t[k] = if is_hex(&account[k]) { account[k].as_str().unwrap_or(d).to_ascii_lowercase().into() } else { d.into() };
        }
        let (back, accent) = if self.dark { ("dark", "accent-dark") } else { ("light", "accent-light") };
        t[back] = hex(self.back).into();
        t[accent] = hex(self.accent).into();
        t
    }

    /// Dark or light by the background's own lightness (a desktop that
    /// says neither).
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn of_colors(back: [u8; 3], accent: [u8; 3]) -> Look {
        let luma = 0.2126 * back[0] as f64 + 0.7152 * back[1] as f64 + 0.0722 * back[2] as f64;
        Look { dark: luma < 128.0, back, accent }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_its_in_takes_the_colours() {
        let look = Look::of_colors([0x2a, 0x18, 0x38], [0xb4, 0x8c, 0xff]);
        assert!(look.dark);
        // No theme kept yet: the site's own, the dark one the launcher's.
        assert_eq!(look.theme(&Value::Null), json!({"mode": "auto", "light": "#cccccc", "dark": "#2a1838", "accent-light": "#2563eb", "accent-dark": "#b48cff"}));
        // The account's light and mode kept.
        let kept = json!({"mode": "light", "light": "#EEDDCC", "dark": "#000000", "accent-light": "#ff0000", "accent-dark": "#00ff00"});
        assert_eq!(Look::of_colors([240, 240, 240], [0, 0x78, 0xd4]).theme(&kept), json!({"mode": "light", "light": "#f0f0f0", "dark": "#000000", "accent-light": "#0078d4", "accent-dark": "#00ff00"}));
    }
}
