//! The launcher's colours to the site (`[launcher] colors_to_site=1`): the
//! look the launcher has (the system's theme: dark or light, and its
//! palette: the window's background, the panels', the text, the accent,
//! the borders; a desktop's own colours on Linux) put in the theme the
//! signed-in user keeps with their warraft.org account (`PUT
//! /api/me/theme`; website-rs theme.js): the scheme it's in gets the
//! palette, shown on the site as it is (`palette-dark` / `palette-light`,
//! not made of the background like the site's own), its background and
//! accent too; the other scheme and the mode stay as the account has them.
//!
//! Also the desktop's colours as a theme's CSS says them (`css_colors`):
//! GTK before 4.16 reads neither libadwaita 1.6's `--window-bg-color`
//! nor its newer syntax, so the launcher reads them itself.

use serde_json::{Value, json};
use std::collections::HashMap;

/// The launcher's look, as each system's window reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub dark: bool,
    /// The window's background.
    pub back: [u8; 3],
    /// The panels' (a sidebar, a list, a card).
    pub block: [u8; 3],
    /// The text.
    pub text: [u8; 3],
    /// The accent (a selection, a link).
    pub accent: [u8; 3],
    /// The borders, the separators.
    pub border: [u8; 3],
}

/// The site's own theme (theme.js's `defaults`).
const DEFAULTS: [(&str, &str); 4] = [("light", "#cccccc"), ("dark", "#18191a"), ("accent-light", "#2563eb"), ("accent-dark", "#60a5fa")];

fn hex(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn is_hex(v: &Value) -> bool {
    v.as_str().is_some_and(|s| s.len() == 7 && s.starts_with('#') && s[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

/// `a` and `b` mixed: `t` of `b`.
pub fn mix(a: [u8; 3], b: [u8; 3], t: f64) -> [u8; 3] {
    [0, 1, 2].map(|i| (a[i] as f64 + (b[i] as f64 - a[i] as f64) * t).round() as u8)
}

#[cfg_attr(target_os = "macos", allow(dead_code))]
fn luma(c: [u8; 3]) -> f64 {
    0.2126 * c[0] as f64 + 0.7152 * c[1] as f64 + 0.0722 * c[2] as f64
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
        let (scheme, other) = if self.dark { ("dark", "light") } else { ("light", "dark") };
        t[scheme] = hex(self.back).into();
        t[format!("accent-{scheme}")] = hex(self.accent).into();
        t[format!("palette-{scheme}")] = json!({"background": hex(self.back), "block": hex(self.block), "text": hex(self.text), "link": hex(self.accent), "border": hex(self.border)});
        let kept = &account[format!("palette-{other}")];
        if kept.is_object() {
            t[format!("palette-{other}")] = kept.clone();
        }
        t
    }

    /// Dark or light by the background's own lightness (a desktop that
    /// says neither); what's not said made of the rest: the panels a
    /// little off the background, the text near black or white, the
    /// borders between.
    #[cfg_attr(target_os = "macos", allow(dead_code))]
    pub fn of_colors(back: [u8; 3], accent: [u8; 3], block: Option<[u8; 3]>, text: Option<[u8; 3]>, border: Option<[u8; 3]>) -> Look {
        let dark = luma(back) < 128.0;
        let text = text.unwrap_or(if dark { [0xf0; 3] } else { [0x1e; 3] });
        let block = block.unwrap_or(mix(back, text, 0.05));
        let border = border.unwrap_or(mix(back, text, 0.18));
        Look { dark, back, block, text, accent, border }
    }
}

/// A CSS colour: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, `rgb()` /
/// `rgba()` (commas or spaces, an alpha left out), black and white; one
/// made of another (`@name`, `var(--name)`) by `known`. Alpha is dropped:
/// `alpha(c, a)` taken as `c`; `mix(a, b, t)` and `shade(c, s)` worked out.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn css_color(v: &str, known: &dyn Fn(&str) -> Option<[u8; 3]>) -> Option<[u8; 3]> {
    let v = v.trim().trim_end_matches("!important").trim();
    if let Some(h) = v.strip_prefix('#') {
        let d: Vec<u8> = h.chars().map(|c| c.to_digit(16).map(|d| d as u8)).collect::<Option<_>>()?;
        return match d.len() {
            3 | 4 => Some([d[0] * 17, d[1] * 17, d[2] * 17]),
            6 | 8 => Some([d[0] << 4 | d[1], d[2] << 4 | d[3], d[4] << 4 | d[5]]),
            _ => None,
        };
    }
    if let Some(n) = v.strip_prefix('@') {
        return known(n);
    }
    let call = |name: &str| v.strip_prefix(name).and_then(|r| r.trim_start().strip_prefix('(')).and_then(|r| r.strip_suffix(')'));
    // The arguments of a call, split at its top level's commas.
    let args = |a: &str| -> Vec<String> {
        let (mut out, mut depth, mut cur) = (Vec::new(), 0, String::new());
        for c in a.chars() {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                ',' if depth == 0 => {
                    out.push(std::mem::take(&mut cur));
                    continue;
                }
                _ => {}
            }
            cur.push(c);
        }
        out.push(cur);
        out
    };
    if let Some(a) = call("var") {
        let a = args(a);
        return known(a.first()?.trim().trim_start_matches("--")).or_else(|| a.get(1).and_then(|f| css_color(f, known)));
    }
    if let Some(a) = call("rgba").or_else(|| call("rgb")) {
        let parts: Vec<&str> = a.split(|c: char| c == ',' || c == '/' || c.is_whitespace()).filter(|s| !s.is_empty()).collect();
        let channel = |s: &str| -> Option<u8> {
            if let Some(p) = s.strip_suffix('%') {
                return Some((p.parse::<f64>().ok()?.clamp(0.0, 100.0) * 2.55).round() as u8);
            }
            Some(s.parse::<f64>().ok()?.clamp(0.0, 255.0).round() as u8)
        };
        return Some([channel(parts.first()?)?, channel(parts.get(1)?)?, channel(parts.get(2)?)?]);
    }
    if let Some(a) = call("alpha") {
        return css_color(args(a).first()?, known);
    }
    if let Some(a) = call("mix") {
        let a = args(a);
        let t: f64 = a.get(2)?.trim().parse().ok()?;
        return Some(mix(css_color(a.first()?, known)?, css_color(a.get(1)?, known)?, t));
    }
    if let Some(a) = call("shade") {
        let a = args(a);
        let s: f64 = a.get(1)?.trim().parse().ok()?;
        return Some(css_color(a.first()?, known)?.map(|c| (c as f64 * s).clamp(0.0, 255.0).round() as u8));
    }
    match v.to_ascii_lowercase().as_str() {
        "white" => Some([255; 3]),
        "black" => Some([0; 3]),
        _ => None,
    }
}

/// The colours a theme's CSS names: `@define-color name value;` and
/// `--name: value;` (libadwaita 1.6's: `--window-bg-color` as
/// `window_bg_color`), the last of each; inside `@media
/// (prefers-color-scheme: …)` only the `dark` or light one's. `@import`s
/// read by `read` (the path as written: `url("x")` or `"x"`), each once.
/// One made of another worked out after.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub fn css_colors(css: &str, dark: bool, read: &dyn Fn(&str) -> Option<String>) -> HashMap<String, [u8; 3]> {
    let mut raw: Vec<(String, String)> = Vec::new();
    let mut seen = std::collections::HashSet::new();
    collect(css, dark, read, &mut raw, &mut seen, 0);
    let last: HashMap<String, String> = raw.into_iter().collect();
    let mut out: HashMap<String, [u8; 3]> = HashMap::new();
    // As many rounds as one is made of another.
    for _ in 0..8 {
        let mut more = false;
        for (k, v) in &last {
            if out.contains_key(k) {
                continue;
            }
            if let Some(c) = css_color(v, &|n: &str| out.get(&n.replace('-', "_")).copied()) {
                out.insert(k.clone(), c);
                more = true;
            }
        }
        if !more {
            break;
        }
    }
    out
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn collect(css: &str, dark: bool, read: &dyn Fn(&str) -> Option<String>, raw: &mut Vec<(String, String)>, seen: &mut std::collections::HashSet<String>, depth: usize) {
    let css = strip_comments(css);
    // The blocks a statement is in: whether each is for the other scheme.
    let mut blocks: Vec<bool> = Vec::new();
    let mut start = 0;
    for (i, c) in css.char_indices() {
        if !matches!(c, ';' | '{' | '}') {
            continue;
        }
        let s = css[start..i].trim();
        start = i + 1;
        match c {
            '{' => {
                let other = if dark { "prefers-color-scheme: light" } else { "prefers-color-scheme: dark" };
                blocks.push(s.starts_with("@media") && s.replace(" :", ":").replace(":  ", ": ").contains(other));
                continue;
            }
            '}' => {
                blocks.pop();
            }
            _ => {}
        }
        if blocks.iter().any(|&o| o) {
            continue;
        }
        if let Some(rest) = s.strip_prefix("@import") {
            let path = rest.trim().trim_start_matches("url(").trim_end_matches(')').trim().trim_matches(['"', '\'']).to_string();
            if depth < 8
                && seen.insert(path.clone())
                && let Some(text) = read(&path)
            {
                collect(&text, dark, read, raw, seen, depth + 1);
            }
        } else if let Some(rest) = s.strip_prefix("@define-color") {
            if let Some((name, value)) = rest.trim().split_once(char::is_whitespace) {
                raw.push((name.to_string(), value.trim().to_string()));
            }
        } else if let Some(rest) = s.strip_prefix("--")
            && let Some((name, value)) = rest.split_once(':')
        {
            raw.push((name.trim().replace('-', "_"), value.trim().to_string()));
        }
    }
}

#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn strip_comments(css: &str) -> String {
    let mut out = String::with_capacity(css.len());
    let mut rest = css;
    while let Some(i) = rest.find("/*") {
        out.push_str(&rest[..i]);
        rest = rest[i + 2..].find("*/").map_or("", |j| &rest[i + 2 + j + 2..]);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scheme_its_in_takes_the_palette() {
        let look = Look::of_colors([0x2a, 0x18, 0x38], [0xb4, 0x8c, 0xff], Some([0x33, 0x22, 0x44]), Some([0xee, 0xdd, 0xff]), Some([0x55, 0x44, 0x66]));
        assert!(look.dark);
        // No theme kept yet: the site's own, the dark one the launcher's.
        assert_eq!(look.theme(&Value::Null), json!({"mode": "auto", "light": "#cccccc", "dark": "#2a1838", "accent-light": "#2563eb", "accent-dark": "#b48cff", "palette-dark": {"background": "#2a1838", "block": "#332244", "text": "#eeddff", "link": "#b48cff", "border": "#554466"}}));
        // The account's light, its other palette and its mode kept.
        let kept = json!({"mode": "light", "light": "#EEDDCC", "dark": "#000000", "accent-light": "#ff0000", "accent-dark": "#00ff00", "palette-dark": {"background": "#000000"}});
        let t = Look::of_colors([240, 240, 240], [0, 0x78, 0xd4], None, None, None).theme(&kept);
        assert_eq!((&t["mode"], &t["light"], &t["dark"], &t["accent-light"], &t["accent-dark"]), (&json!("light"), &json!("#f0f0f0"), &json!("#000000"), &json!("#0078d4"), &json!("#00ff00")));
        assert_eq!(t["palette-dark"], json!({"background": "#000000"}));
        assert_eq!(t["palette-light"]["text"], json!("#1e1e1e"));
    }

    #[test]
    fn a_themes_colours_both_ways() {
        let files: HashMap<&str, &str> = HashMap::from([
            ("libadwaita.css", ":root { --accent-bg-color: rgb(124 92 255 / 80%); --window-bg-color: #fafafb; --view-bg-color: var(--window-bg-color); }\n@media (prefers-color-scheme: dark) { :root { --window-radius: 12px; --window-bg-color: #1a1625; } }"),
            ("tweaks.css", "/* @define-color window_bg_color #ffffff; */ @define-color window_fg_color rgba(238, 221, 255, 0.9); @define-color borders mix(@window_bg_color, @window_fg_color, 0.5);"),
        ]);
        let read = |p: &str| files.get(p).map(|s| s.to_string());
        let css = "@import url(\"libadwaita.css\");\n@import 'tweaks.css';\n@define-color card_bg_color alpha(#ffffff, 0.05);";
        assert_eq!(css_colors(css, false, &read)["window_bg_color"], [0xfa, 0xfa, 0xfb]);
        let c = css_colors(css, true, &read);
        assert_eq!(c["window_bg_color"], [0x1a, 0x16, 0x25]);
        assert_eq!(c["accent_bg_color"], [124, 92, 255]);
        assert_eq!(c["view_bg_color"], [0x1a, 0x16, 0x25]);
        assert_eq!(c["window_fg_color"], [238, 221, 255]);
        assert_eq!(c["borders"], mix([0x1a, 0x16, 0x25], [238, 221, 255], 0.5));
        assert_eq!(c["card_bg_color"], [255; 3]);
        assert!(!c.contains_key("window_radius"));
    }
}
