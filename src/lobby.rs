//! The lobby: the games hosted on the WarRaft site (its host bot) listed,
//! hosted and joined. Joining, the launcher is the game's way to the site:
//! it tells the game on this machine there's a game on the local network
//! (the site's game announcement to UDP 6112, from 127.0.0.1), and when
//! the game connects to it (TCP, on this machine) carries its bytes to
//! the site's bot over a WebSocket and back. The game's own Local Area
//! Network screen shows it; nothing of the game is changed.

use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The site: `WARRAFT_URL` (http://127.0.0.1:3000 for one run here),
/// else warraft.org.
pub fn site() -> String {
    std::env::var("WARRAFT_URL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "https://warraft.org".into()).trim_end_matches('/').to_string()
}

/// A game on the site.
#[derive(Clone, Debug, PartialEq)]
pub struct Hosted {
    pub id: String,
    pub name: String,
    pub map: String,
    pub owner: String,
    pub owner_name: String,
    /// lobby, countdown, loading, playing.
    pub state: String,
    pub taken: u64,
    pub slots: u64,
}

impl Hosted {
    fn of(v: &Value) -> Hosted {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        Hosted {
            id: s("id"),
            name: s("name"),
            map: s("map"),
            owner: s("owner"),
            owner_name: s("owner_name"),
            state: s("state"),
            taken: v["taken"].as_u64().unwrap_or(0),
            slots: v["slots"].as_u64().unwrap_or(0),
        }
    }
}

/// A map of the site: a post tagged #map, its newest file.
#[derive(Clone, Debug)]
pub struct SiteMap {
    pub title: String,
    pub file: String,
    pub name: String,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).build().into()
}

fn answer(r: Result<ureq::http::Response<ureq::Body>, ureq::Error>) -> Result<Value, String> {
    let mut r = r.map_err(|e| e.to_string())?;
    let status = r.status().as_u16();
    let v: Value = r.body_mut().read_json().unwrap_or(Value::Null);
    if status >= 400 {
        return Err(v["error"].as_str().map(String::from).unwrap_or_else(|| format!("HTTP {status}")));
    }
    Ok(v)
}

/// The site's games, newest first.
pub fn games() -> Result<Vec<Hosted>, String> {
    let v = answer(agent().get(format!("{}/api/games", site())).call())?;
    Ok(v.as_array().map(|a| a.iter().map(Hosted::of).collect()).unwrap_or_default())
}

/// The site's maps (posts tagged #map with a file), as its list has them.
pub fn maps() -> Result<Vec<SiteMap>, String> {
    let v = answer(agent().get(format!("{}/api/posts?tags=map", site())).call())?;
    let mut out = Vec::new();
    for p in v.as_array().into_iter().flatten() {
        let file = if p["latest"].is_object() { &p["latest"] } else { p["files"].as_array().and_then(|f| f.iter().find(|f| f["name"].as_str().is_some_and(is_map))).unwrap_or(&Value::Null) };
        if let (Some(id), Some(name)) = (file["id"].as_str(), file["name"].as_str()) {
            if is_map(name) {
                out.push(SiteMap { title: p["title"].as_str().unwrap_or(name).to_string(), file: id.into(), name: name.into() });
            }
        }
    }
    Ok(out)
}

fn is_map(n: &str) -> bool {
    let n = n.to_ascii_lowercase();
    n.ends_with(".w3x") || n.ends_with(".w3m")
}

/// A map of the site hosted by its bot for the signed-in user.
pub fn host(token: &str, file: &str, name: &str) -> Result<Hosted, String> {
    let body = serde_json::json!({ "file": file, "name": name });
    let r = agent().post(format!("{}/api/games", site())).header("Authorization", &format!("Bearer {token}")).header("Content-Type", "application/json").send(body.to_string());
    Ok(Hosted::of(&answer(r)?))
}

/// The owner's start.
pub fn start(token: &str, id: &str) -> Result<(), String> {
    answer(agent().post(format!("{}/api/games/{id}/start", site())).header("Authorization", &format!("Bearer {token}")).send_empty()).map(|_| ())
}

/// A game's announcement as the site gives it (its port 0), or none: the
/// game is gone.
fn gameinfo(id: &str) -> Result<Option<Vec<u8>>, String> {
    use base64::Engine;
    let r = agent().get(format!("{}/api/games/{id}", site())).call().map_err(|e| e.to_string())?;
    if r.status().as_u16() == 404 {
        return Ok(None);
    }
    let v = answer(Ok(r))?;
    let b = v["gameinfo"].as_str().ok_or("no gameinfo")?;
    base64::engine::general_purpose::STANDARD.decode(b).map(Some).map_err(|e| e.to_string())
}

/// A game being joined: announced to the game here and carried to the
/// site, till [`Bridge::stop`] or the game's end.
pub struct Bridge {
    pub id: String,
    stop: Arc<AtomicBool>,
}

impl Bridge {
    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
    pub fn running(&self) -> bool {
        !self.stop.load(Ordering::Relaxed)
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop();
    }
}

/// The game's LAN port: `WC3RUN_UDP_PORT`'s, else 6112.
fn game_port() -> u16 {
    std::env::var("WC3RUN_UDP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(6112)
}

/// Joins the site's game `id` (signed in: `token`, the owner's say).
pub fn join(id: &str, token: Option<String>) -> Result<Bridge, String> {
    let first = gameinfo(id)?.ok_or("the game is gone")?;
    let stop = Arc::new(AtomicBool::new(false));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (id2, stop2) = (id.to_string(), stop.clone());
    std::thread::Builder::new()
        .name("lobby".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("a runtime");
            rt.block_on(carry(id2, token, listener, port, first, stop2));
        })
        .map_err(|e| e.to_string())?;
    Ok(Bridge { id: id.to_string(), stop })
}

/// The announcement with this machine's port in it (its last two bytes).
fn with_port(mut info: Vec<u8>, port: u16) -> Vec<u8> {
    let n = info.len();
    if n >= 2 {
        info[n - 2..].copy_from_slice(&port.to_le_bytes());
    }
    info
}

async fn carry(id: String, token: Option<String>, listener: std::net::TcpListener, port: u16, first: Vec<u8>, stop: Arc<AtomicBool>) {
    let _ = listener.set_nonblocking(true);
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
    let Ok(udp) = tokio::net::UdpSocket::bind("127.0.0.1:0").await else { return };
    let to = ("127.0.0.1", game_port());
    let mut info = with_port(first, port);
    let mut tick = tokio::time::interval(Duration::from_secs(2));
    let mut n = 0u32;
    while !stop.load(Ordering::Relaxed) {
        tokio::select! {
            _ = tick.tick() => {
                // The list's entry kept fresh (its players, its age); the
                // game gone, the bridge too.
                n += 1;
                if n % 3 == 0 {
                    let i = id.clone();
                    match tokio::task::spawn_blocking(move || gameinfo(&i)).await {
                        Ok(Ok(Some(g))) => info = with_port(g, port),
                        Ok(Ok(None)) => break,
                        _ => {}
                    }
                }
                let _ = udp.send_to(&info, to).await;
            }
            a = listener.accept() => if let Ok((tcp, _)) = a {
                let _ = tcp.set_nodelay(true);
                let (id, token, stop) = (id.clone(), token.clone(), stop.clone());
                tokio::spawn(async move {
                    if let Err(e) = pipe(tcp, &id, token.as_deref(), stop).await {
                        eprintln!("[lobby] {e}");
                    }
                });
            },
        }
    }
    stop.store(true, Ordering::Relaxed);
    // Out of the game's list at once (DECREATEGAME: its host counter).
    if info.len() >= 16 {
        let mut p = vec![0xF7, 0x33, 8, 0];
        p.extend_from_slice(&info[12..16]);
        let _ = udp.send_to(&p, to).await;
    }
}

trait Io: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send {}
impl<T: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send> Io for T {}

/// The site's WebSocket for the game: TLS by rustls (the system's
/// certificates aside: webpki's roots) for https, plain for a site here.
async fn connect(id: &str, token: Option<&str>) -> Result<tokio_tungstenite::WebSocketStream<Box<dyn Io>>, String> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let site = site();
    let (tls, rest) = match site.split_once("://") {
        Some(("https", r)) => (true, r),
        Some((_, r)) => (false, r),
        None => (false, site.as_str()),
    };
    let host = rest.split('/').next().unwrap_or(rest).to_string();
    let url = format!("{}://{host}/api/play?game={id}", if tls { "wss" } else { "ws" });
    let mut req = url.into_client_request().map_err(|e| e.to_string())?;
    if let Some(t) = token {
        req.headers_mut().insert("Authorization", format!("Bearer {t}").parse().map_err(|_| "token")?);
    }
    let addr = if host.contains(':') { host.clone() } else { format!("{host}:{}", if tls { 443 } else { 80 }) };
    let tcp = tokio::net::TcpStream::connect(&addr).await.map_err(|e| format!("{addr}: {e}"))?;
    let _ = tcp.set_nodelay(true);
    let io: Box<dyn Io> = if tls {
        let mut roots = rustls::RootCertStore::empty();
        roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());
        // ring: built for every system here (MinGW too), unlike aws-lc.
        #[allow(deprecated)]
        let provider = rustls::crypto::ring::default_provider();
        let config = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        let name = rustls::pki_types::ServerName::try_from(host.split(':').next().unwrap_or("").to_string()).map_err(|e| e.to_string())?;
        Box::new(tokio_rustls::TlsConnector::from(Arc::new(config)).connect(name, tcp).await.map_err(|e| e.to_string())?)
    } else {
        Box::new(tcp)
    };
    let (ws, _) = tokio_tungstenite::client_async(req, io).await.map_err(|e| e.to_string())?;
    Ok(ws)
}

/// One connection of the game carried to the site and back.
async fn pipe(tcp: tokio::net::TcpStream, id: &str, token: Option<&str>, stop: Arc<AtomicBool>) -> Result<(), String> {
    use futures_util::{SinkExt, StreamExt};
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio_tungstenite::tungstenite::Message;
    let ws = connect(id, token).await?;
    let (mut ws_tx, mut ws_rx) = ws.split();
    let (mut rd, mut wr) = tcp.into_split();
    let mut buf = vec![0u8; 16 * 1024];
    let mut check = tokio::time::interval(Duration::from_millis(500));
    loop {
        tokio::select! {
            n = rd.read(&mut buf) => match n {
                Ok(0) | Err(_) => break,
                Ok(n) => ws_tx.send(Message::binary(buf[..n].to_vec())).await.map_err(|e| e.to_string())?,
            },
            m = ws_rx.next() => match m {
                Some(Ok(Message::Binary(b))) => wr.write_all(&b).await.map_err(|e| e.to_string())?,
                Some(Ok(Message::Close(_))) | None => break,
                Some(Err(e)) => return Err(e.to_string()),
                _ => {}
            },
            _ = check.tick() => if stop.load(Ordering::Relaxed) { break },
        }
    }
    let _ = ws_tx.close().await;
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn port_put_in() {
        assert_eq!(super::with_port(vec![1, 2, 0, 0], 0x1234), vec![1, 2, 0x34, 0x12]);
    }
}

/// What a window shows of the lobby, and what it asks of it. The site is
/// asked on threads of the lobby's own (the window never waits for it):
/// the list every 3 seconds; a window draws [`Lobby::view`] on a timer
/// of its own, again when `version` changed.
#[derive(Clone, Default)]
pub struct View {
    pub games: Vec<Hosted>,
    pub maps: Vec<SiteMap>,
    /// The signed-in user's name.
    pub user: Option<String>,
    /// What was done last (an error too).
    pub said: String,
    /// The game joined, and the one hosted (its id).
    pub joined: Option<String>,
    pub mine: Option<String>,
    pub version: u64,
}

#[derive(Default)]
struct Inner {
    view: View,
    user_id: Option<String>,
    token: Option<String>,
    bridge: Option<Bridge>,
    busy: bool,
}

#[derive(Clone)]
pub struct Lobby(Arc<std::sync::Mutex<Inner>>);

impl Lobby {
    /// The lobby, its token the settings' (who it is asked of the site).
    pub fn start(token: Option<String>) -> Lobby {
        let l = Lobby(Arc::new(std::sync::Mutex::new(Inner { token: token.clone(), ..Default::default() })));
        let me = l.clone();
        std::thread::spawn(move || {
            if let Some(t) = token {
                let who = crate::signin::me(&t);
                me.change(|i| match who {
                    Some((id, name)) => {
                        i.user_id = Some(id);
                        i.view.user = Some(name);
                    }
                    None => i.token = None,
                });
            }
            if let Ok(maps) = maps() {
                me.change(|i| i.view.maps = maps);
            }
            loop {
                if let Ok(games) = games() {
                    me.change(|i| {
                        if i.view.games != games {
                            // Ours: the game this user hosts.
                            i.view.mine = games.iter().find(|g| i.user_id.as_deref() == Some(g.owner.as_str())).map(|g| g.id.clone());
                            i.view.games = games;
                        }
                        if i.bridge.as_ref().is_some_and(|b| !b.running()) {
                            i.bridge = None;
                            i.view.joined = None;
                        }
                    });
                }
                std::thread::sleep(Duration::from_secs(3));
            }
        });
        l
    }

    fn change(&self, f: impl FnOnce(&mut Inner)) {
        let mut i = self.0.lock().expect("the lobby");
        f(&mut i);
        i.view.version += 1;
    }

    pub fn view(&self) -> View {
        self.0.lock().expect("the lobby").view.clone()
    }

    fn say(&self, s: impl Into<String>) {
        let s = s.into();
        self.change(|i| i.view.said = s);
    }

    /// Something asked of the site on a thread of its own (one at a time).
    fn task(&self, f: impl FnOnce(&Lobby) + Send + 'static) {
        {
            let mut i = self.0.lock().expect("the lobby");
            if i.busy {
                return;
            }
            i.busy = true;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            f(&me);
            me.0.lock().expect("the lobby").busy = false;
        });
    }

    /// Signs in through the browser; the token kept in the settings.
    pub fn sign_in(&self) {
        use crate::text::{Key, t};
        self.say(t(Key::SigningIn));
        self.task(|me| match crate::signin::sign_in() {
            Ok(token) => {
                let mut s = crate::Settings::load();
                s.token = Some(token.clone());
                let _ = s.save();
                let who = crate::signin::me(&token);
                me.change(|i| {
                    i.token = Some(token);
                    if let Some((id, name)) = who {
                        i.user_id = Some(id);
                        i.view.user = Some(name);
                    }
                    i.view.said = t(Key::SignedIn).into();
                });
            }
            Err(e) => me.say(format!("{} {e}", t(Key::SignInFailed))),
        });
    }

    /// Joins `id`: the game started too (`start_game`, if it isn't), told
    /// of the game in Local Area Network.
    pub fn join(&self, id: &str, start_game: impl FnOnce() -> Result<(), String> + Send + 'static) {
        use crate::text::{Key, t};
        let id = id.to_string();
        self.task(move |me| {
            let token = me.0.lock().expect("the lobby").token.clone();
            me.change(|i| {
                i.bridge = None;
                i.view.joined = None;
            });
            match join(&id, token) {
                Ok(b) => {
                    let said = match start_game() {
                        Ok(()) => t(Key::Joined).to_string(),
                        Err(e) => e,
                    };
                    me.change(|i| {
                        i.bridge = Some(b);
                        i.view.joined = Some(id);
                        i.view.said = said;
                    });
                }
                Err(e) => me.say(e),
            }
        });
    }

    /// Hosts the site's map `file` and joins it.
    pub fn host(&self, file: &str, start_game: impl FnOnce() -> Result<(), String> + Send + 'static) {
        use crate::text::Key;
        let Some(token) = self.0.lock().expect("the lobby").token.clone() else {
            return self.say(crate::text::t(Key::SignInFirst));
        };
        let file = file.to_string();
        let me = self.clone();
        self.task(move |_| match host(&token, &file, "") {
            Ok(g) => {
                me.change(|i| {
                    i.view.mine = Some(g.id.clone());
                    i.view.games.insert(0, g.clone());
                });
                // The task is done: joining is one of its own.
                let me2 = me.clone();
                std::thread::spawn(move || {
                    while me2.0.lock().expect("the lobby").busy {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    me2.join(&g.id, start_game);
                });
            }
            Err(e) => me.say(e),
        });
    }

    /// The owner's start of the game they host.
    pub fn start_mine(&self) {
        let (token, mine) = {
            let i = self.0.lock().expect("the lobby");
            (i.token.clone(), i.view.mine.clone())
        };
        let (Some(token), Some(id)) = (token, mine) else { return };
        self.task(move |me| {
            if let Err(e) = start(&token, &id) {
                me.say(e);
            }
        });
    }

    /// Leaves the game joined (its bridge stopped).
    pub fn leave(&self) {
        self.change(|i| {
            i.bridge = None;
            i.view.joined = None;
        });
    }
}
