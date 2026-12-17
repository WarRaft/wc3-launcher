//! Signing in to the site, as a program does it (OAuth with PKCE, the
//! site's assistants' way, `website-rs`'s oauth.rs): the launcher
//! registers itself with an address on this machine to come back to,
//! opens the site's page in the browser, the user allows it there, the
//! browser comes back with a code, the code becomes a token. The token is
//! kept in the settings (`launcher.bni`, `[site] token`) till it's revoked
//! on the site.

use base64::Engine;
use serde_json::Value;
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::time::{Duration, Instant};

fn b64(b: &[u8]) -> String {
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(b)
}

fn random(n: usize) -> String {
    let mut b = vec![0u8; n];
    getrandom::fill(&mut b).expect("the system's random numbers");
    b64(&b)
}

/// The system's browser opened at `url`: whether it was.
pub fn open(url: &str) -> Result<(), String> {
    let mut c = if cfg!(target_os = "macos") {
        let mut c = std::process::Command::new("/usr/bin/open");
        c.arg(url);
        c
    } else if cfg!(windows) {
        let mut c = std::process::Command::new("rundll32");
        c.args(["url.dll,FileProtocolHandler", url]);
        c
    } else {
        let mut c = std::process::Command::new("xdg-open");
        c.arg(url);
        c
    };
    match c.status() {
        Ok(s) if s.success() => Ok(()),
        Ok(s) => Err(format!("the browser: {s}")),
        Err(e) => Err(format!("the browser: {e}")),
    }
}

/// Signs in (waits for the user in the browser, 5 minutes at most): the
/// token. `shown`: the page's address, and whether the browser was opened
/// at it (else it's for the user to open: the window shows it).
pub fn sign_in(shown: impl Fn(&str, Result<(), String>)) -> Result<String, String> {
    let site = crate::lobby::site();
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let redirect = format!("http://127.0.0.1:{}/signed-in", listener.local_addr().map_err(|e| e.to_string())?.port());
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).build().into();

    let reg = serde_json::json!({ "client_name": "Warcraft III Launcher", "redirect_uris": [redirect] });
    let mut r = agent.post(format!("{site}/api/oauth/register")).header("Content-Type", "application/json").send(reg.to_string()).map_err(|e| e.to_string())?;
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let client = v["client_id"].as_str().ok_or("the site didn't register the launcher")?.to_string();

    let verifier = random(48);
    let challenge = b64(&Sha256::digest(verifier.as_bytes()));
    let state = random(16);
    let enc = |s: &str| -> String { url_encode(s) };
    let page = format!(
        "{site}/oauth/authorize?response_type=code&client_id={}&redirect_uri={}&code_challenge={challenge}&code_challenge_method=S256&state={state}",
        enc(&client),
        enc(&redirect)
    );
    shown(&page, open(&page));

    // The browser's way back: one request with ?code=&state=.
    listener.set_nonblocking(true).map_err(|e| e.to_string())?;
    let until = Instant::now() + Duration::from_secs(300);
    let code = loop {
        if Instant::now() > until {
            return Err("no answer from the browser".into());
        }
        let Ok((mut s, _)) = listener.accept() else {
            std::thread::sleep(Duration::from_millis(200));
            continue;
        };
        let _ = s.set_nonblocking(false);
        let _ = s.set_read_timeout(Some(Duration::from_secs(5)));
        let mut buf = [0u8; 4096];
        let n = s.read(&mut buf).unwrap_or(0);
        let head = String::from_utf8_lossy(&buf[..n]);
        let target = head.split_whitespace().nth(1).unwrap_or("");
        let query = target.split_once('?').map(|(_, q)| q).unwrap_or("");
        let get = |k: &str| query.split('&').find_map(|p| p.split_once('=').filter(|(a, _)| *a == k).map(|(_, v)| url_decode(v)));
        let (ok, text) = match (get("code"), get("state")) {
            (Some(c), Some(st)) if st == state => (Some(c), crate::text::t(crate::text::Key::SignedInPage)),
            _ => (None, crate::text::t(crate::text::Key::SignInFailedPage)),
        };
        let page = format!("<!DOCTYPE html><meta charset=utf-8><title>WarRaft</title><body style=\"font:16px system-ui;margin:3em\">{text}</body>");
        let _ = write!(s, "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}", page.len());
        match ok {
            Some(c) => break c,
            None if get("error").is_some() => return Err(get("error").unwrap_or_default()),
            None => continue,
        }
    };

    let form = format!("grant_type=authorization_code&code={}&client_id={}&redirect_uri={}&code_verifier={verifier}", enc(&code), enc(&client), enc(&redirect));
    let mut r = agent.post(format!("{site}/api/oauth/token")).header("Content-Type", "application/x-www-form-urlencoded").send(form).map_err(|e| e.to_string())?;
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    v["access_token"].as_str().map(String::from).ok_or_else(|| v["error_description"].as_str().unwrap_or("no token").to_string())
}

/// Who's signed in, as the site says.
pub struct Me {
    pub id: String,
    pub name: String,
    /// The site's theme kept with the account, if one is.
    pub theme: Option<crate::colors::SiteTheme>,
}

/// Who the token is (`/api/me`): the user's id, name, theme; `Ok(None)` if
/// the site says the token is no good (401, 403: revoked), an error if the
/// site couldn't be asked (no network, a timeout, the site down): the
/// token kept then, not a sign-out.
pub fn me(token: &str) -> Result<Option<Me>, String> {
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(10))).http_status_as_error(false).build().into();
    let mut r = agent.get(format!("{}/api/me", crate::lobby::site())).header("Authorization", &format!("Bearer {token}")).call().map_err(|e| e.to_string())?;
    match r.status().as_u16() {
        200 => {}
        401 | 403 => return Ok(None),
        s => return Err(format!("the site answered {s}")),
    }
    let v: Value = r.body_mut().read_json().map_err(|e| e.to_string())?;
    let id = v["id"].as_str().ok_or("no id")?.to_string();
    let name = v["name"].as_str().filter(|n| !n.is_empty()).or(v["username"].as_str()).unwrap_or(&id).to_string();
    Ok(Some(Me { id, name, theme: crate::colors::SiteTheme::of(&v["theme"]) }))
}

fn url_encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => (b as char).to_string(),
            _ => format!("%{b:02X}"),
        })
        .collect()
}

fn url_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'%' if i + 2 < b.len() => {
                out.push(u8::from_str_radix(&s[i + 1..i + 3], 16).unwrap_or(b'?'));
                i += 3;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    #[test]
    fn urls() {
        assert_eq!(super::url_encode("http://127.0.0.1:5/x"), "http%3A%2F%2F127.0.0.1%3A5%2Fx");
        assert_eq!(super::url_decode("a%2Fb+c"), "a/b c");
    }
}
