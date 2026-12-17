//! The lobby: the games hosted on the WarRaft site (its host bot) listed,
//! hosted and joined. The lobby of a game is the site's and the
//! launcher's, not the game's: its players, its chat, its countdown (the
//! owner's Start) are here, and the map is downloaded beforehand. When the
//! countdown ends the launcher starts the game, which joins with no menu
//! (wc3-run's `WC3RUN_JOIN`: from the main menu straight to the loading).
//! The launcher is the game's way to the site: it tells the game on this
//! machine there's a game on the local network (the site's announcement to
//! UDP 6112, from 127.0.0.1), and when the game connects to it (TCP, on
//! this machine) carries its bytes to the site's bot over a WebSocket.

use serde_json::Value;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// The site: `WARRAFT_URL` (http://127.0.0.1:3000 for one run here),
/// else warraft.org.
pub fn site() -> String {
    std::env::var("WARRAFT_URL").ok().filter(|s| !s.is_empty()).unwrap_or_else(|| "https://warraft.org".into()).trim_end_matches('/').to_string()
}

/// This window's seat: a lobby's player is a user and a window of theirs
/// (made at random as the launcher starts), so one user may play in
/// several windows, or on two machines.
pub fn seat() -> &'static str {
    static SEAT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    SEAT.get_or_init(|| {
        let mut b = [0u8; 8];
        getrandom::fill(&mut b).expect("the system's random numbers");
        b.iter().map(|x| format!("{x:02x}")).collect()
    })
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
    /// The map's file on the site, its post (the map's).
    pub file: String,
    pub post: String,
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
            file: s("file"),
            post: s("post"),
        }
    }
}

/// A map of the site: a post tagged #map, its newest file, and what the
/// map's w3i says (the site's `/api/maps`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SiteMap {
    /// The post's id, title, its author (on the site).
    pub post: String,
    pub title: String,
    pub poster: String,
    pub file: String,
    /// The file's name and size.
    pub name: String,
    pub size: u64,
    /// The map's own name, author, description (its w3i's).
    pub map_name: String,
    pub author: String,
    pub description: String,
    /// The players it takes; melee, forces or fixed.
    pub players: u64,
    pub layout: String,
    /// Its picture on the site (a path there: `/files/<id>/preview.webp`),
    /// none if it has none.
    pub preview: String,
}

/// A picture, its pixels RGBA (straight alpha, the top row first).
#[derive(Debug, PartialEq)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Image {
    /// As a PNG file's bytes (what macOS's image is made of; GTK's and Windows' are
    /// made of the pixels).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub fn png(&self) -> Vec<u8> {
        use image::ImageEncoder;
        let mut out = Vec::new();
        let _ = image::codecs::png::PngEncoder::new(&mut out).write_image(&self.rgba, self.width, self.height, image::ExtendedColorType::Rgba8);
        out
    }
}

/// The pictures' side at most (a card's, on a screen of 2 pixels a point).
const PICTURE: u32 = 360;

/// A site's picture (`path` on it): kept in `<settings>/cache/pictures`
/// once fetched, made `PICTURE` at most.
fn picture(path: &str) -> Result<Image, String> {
    let name: String = path.chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '_' }).collect();
    let kept = crate::settings_folder().map(|f| f.join("cache").join("pictures").join(name));
    let bytes = match kept.as_ref().and_then(|k| std::fs::read(k).ok()) {
        Some(b) => b,
        None => {
            let mut r = agent().get(format!("{}{path}", site())).call().map_err(|e| e.to_string())?;
            if r.status().as_u16() != 200 {
                return Err(format!("HTTP {}", r.status().as_u16()));
            }
            let b = r.body_mut().with_config().limit(16 << 20).read_to_vec().map_err(|e| e.to_string())?;
            if let Some(k) = &kept {
                let _ = std::fs::create_dir_all(k.parent().unwrap());
                let _ = std::fs::write(k, &b);
            }
            b
        }
    };
    let img = image::load_from_memory(&bytes).map_err(|e| e.to_string())?;
    let img = if img.width() > PICTURE || img.height() > PICTURE { img.thumbnail(PICTURE, PICTURE) } else { img };
    let rgba = img.to_rgba8();
    Ok(Image { width: rgba.width(), height: rgba.height(), rgba: rgba.into_raw() })
}

/// A picture asked for: being fetched, there, or none to be had.
enum Picture {
    Fetching,
    Got(Arc<Image>),
    Failed,
}

fn agent() -> ureq::Agent {
    ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(15))).http_status_as_error(false).build().into()
}

/// For files: as long as they come (30 s with nothing: gone).
fn downloads() -> ureq::Agent {
    let s = |n| Some(Duration::from_secs(n));
    ureq::Agent::config_builder().timeout_connect(s(15)).timeout_recv_response(s(30)).timeout_per_read(s(30)).http_status_as_error(false).build().into()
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

/// What's asked of the site's maps: words, the players the map takes
/// (`from-to`), melee or custom, only those hosted now, the sets of tags
/// not wanted (the settings').
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MapQuery {
    pub q: String,
    pub players: String,
    pub layout: String,
    pub hosted: bool,
    pub hide: Vec<Vec<String>>,
}

/// The site's tags' names, the most used first (what a set to hide is
/// picked from: offered as it's typed).
pub fn tags() -> Result<Vec<String>, String> {
    let v = answer(agent().get(format!("{}/api/tags", site())).call())?;
    Ok(v.as_array().into_iter().flatten().filter_map(|t| t["name"].as_str()).map(String::from).collect())
}

/// The tag a spelling means on the site, by its name (none: no such tag;
/// an error: the site not reached).
pub fn tag(spelling: &str) -> Result<Option<String>, String> {
    let v = answer(agent().get(format!("{}/api/tags/{}", site(), percent(spelling))).call())?;
    Ok(v["name"].as_str().map(String::from))
}

/// A path's part with what's not plain percent-encoded (UTF-8's bytes).
fn percent(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

/// The site's maps as asked (`/api/maps`, the site's Games page's too):
/// the hosted first, then the newest; 200 at most.
pub fn maps(ask: &MapQuery) -> Result<Vec<SiteMap>, String> {
    let mut r = agent().get(format!("{}/api/maps", site())).query("limit", "200");
    let hide = ask.hide.iter().map(|s| s.join(",")).collect::<Vec<_>>().join(";");
    for (k, v) in [("q", ask.q.trim()), ("players", ask.players.as_str()), ("layout", ask.layout.as_str()), ("hosted", if ask.hosted { "1" } else { "" }), ("hide", hide.as_str())] {
        if !v.is_empty() {
            r = r.query(k, v);
        }
    }
    let v = answer(r.call())?;
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    Ok(v["maps"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|m| SiteMap {
            post: s(&m["post"]),
            title: s(&m["title"]),
            poster: s(&m["author"]),
            file: s(&m["file"]),
            name: s(&m["file_name"]),
            size: m["size"].as_u64().unwrap_or(0),
            map_name: s(&m["map"]["name"]),
            author: s(&m["map"]["author"]),
            description: s(&m["map"]["description"]),
            players: m["map"]["players"].as_u64().unwrap_or(0),
            layout: s(&m["map"]["layout"]),
            preview: s(&m["preview"]),
        })
        .filter(|m| !m.file.is_empty())
        .collect())
}

/// A map of the site hosted by its bot for the signed-in user; `quick`:
/// the map's quick lobby with room (made if there's none), to join.
pub fn host(token: &str, file: &str, name: &str, quick: bool) -> Result<Hosted, String> {
    let body = serde_json::json!({ "file": file, "name": name, "quick": quick });
    let r = agent().post(format!("{}/api/games?seat={}", site(), seat())).header("Authorization", &format!("Bearer {token}")).header("Content-Type", "application/json").send(body.to_string());
    Ok(Hosted::of(&answer(r)?))
}

/// A player's act in a game's lobby: `join` (their name in the game), `leave`,
/// `start` (the owner's: the countdown), `say` (`body`: `{text}`).
pub fn act(token: &str, id: &str, what: &str, body: Option<Value>) -> Result<Value, String> {
    let r = agent().post(format!("{}/api/games/{id}/{what}?seat={}", site(), seat())).header("Authorization", &format!("Bearer {token}"));
    answer(match body {
        Some(b) => r.header("Content-Type", "application/json").send(b.to_string()),
        None => r.send_empty(),
    })
}

/// A chat's line: `name` none for the site's own words.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Line {
    pub id: String,
    pub name: String,
    pub text: String,
}

/// What the window asks of the chat's connection.
enum ChatAsk {
    Join(String),
    Leave(String),
    Say(String, String),
    /// What's watched changed (the list always; the game joined: `Inner::watching`).
    Watch,
    /// Signed in or out: connected again as who it is now.
    Again,
}

/// A slot of a game's lobby (the site's, as the game's own lobby has it).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot {
    /// player, open, closed, computer.
    pub kind: String,
    /// The player's name in the game, whether they own the game.
    pub name: String,
    pub owner: bool,
    /// A computer's level: 0 easy, 1 normal, 2 insane.
    pub ai: u8,
    pub team: u8,
    /// 0 red .. 11 brown.
    pub color: u8,
    /// human, orc, undead, nightelf, random; whether the map lets it be chosen.
    pub race: String,
    pub race_chosen: bool,
    pub handicap: u8,
}

/// A game's lobby as the launcher shows it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Room {
    pub id: String,
    pub name: String,
    /// The map's file name in the game.
    pub map: String,
    pub slots: Vec<Slot>,
    /// melee, forces (custom forces), fixed (custom forces, the players' settings fixed).
    pub layout: String,
    /// The forces' names (none for melee: "Team 1" ...).
    pub teams: Vec<String>,
    /// The players (their names in the game), the owner's flag.
    pub members: Vec<(String, bool)>,
    /// The chat's lines, `who: text` (the site's own words without `who`).
    pub chat: Vec<String>,
    /// open, countdown, go.
    pub lobby: String,
    /// The countdown's seconds left.
    pub left: u64,
    /// This player's name in the game.
    pub you: String,
    pub owner: bool,
    /// The map is in the game's folder.
    pub map_ready: bool,
    /// A quick game's: it starts by itself once full.
    pub quick: bool,
    /// The players' slots taken, and all (open, taken).
    pub taken: usize,
    pub places: usize,
}

fn room_of(v: &Value, map_ready: bool) -> Room {
    let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
    let you = s("you");
    let members: Vec<(String, bool)> = v["members"].as_array().into_iter().flatten().map(|m| (m["name"].as_str().unwrap_or("").to_string(), m["owner"].as_bool().unwrap_or(false))).collect();
    let n = |v: &Value| v.as_u64().unwrap_or(0).min(255) as u8;
    Room {
        id: s("id"),
        name: s("name"),
        map: s("map"),
        slots: v["lobby_slots"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|x| Slot {
                kind: x["kind"].as_str().unwrap_or("").into(),
                name: x["name"].as_str().unwrap_or("").into(),
                owner: x["owner"].as_bool().unwrap_or(false),
                ai: n(&x["ai"]),
                team: n(&x["team"]),
                color: n(&x["color"]),
                race: x["race"].as_str().unwrap_or("random").into(),
                race_chosen: x["race_chosen"].as_bool().unwrap_or(false),
                handicap: n(&x["handicap"]),
            })
            .collect(),
        layout: s("layout"),
        teams: v["teams"].as_array().into_iter().flatten().filter_map(|t| t.as_str().map(String::from)).collect(),
        owner: members.iter().any(|(n, o)| *o && *n == you),
        chat: v["chat"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|c| match c["name"].as_str().unwrap_or("") {
                "" => c["text"].as_str().unwrap_or("").to_string(),
                who => format!("{who}: {}", c["text"].as_str().unwrap_or("")),
            })
            .collect(),
        members,
        lobby: s("lobby"),
        left: v["left"].as_u64().unwrap_or(0),
        you,
        map_ready,
        quick: v["quick"].as_bool().unwrap_or(false),
        taken: v["lobby_slots"].as_array().into_iter().flatten().filter(|x| x["kind"] == "player").count(),
        places: v["lobby_slots"].as_array().into_iter().flatten().filter(|x| x["kind"] == "player" || x["kind"] == "open").count(),
    }
}

/// Where a lobby's map is downloaded.
fn download_path(game_dir: &std::path::Path, name: &str) -> std::path::PathBuf {
    game_dir.join("Maps").join("Download").join(name.replace(['\\', '/'], "_"))
}

/// The site's file `file` (a map) put in the game's `Maps\Download` as
/// `name` (what the bot says the game has it as), `size` bytes (0: not
/// known): one there of that size already is taken as it (false: nothing
/// fetched). `progress` is told the bytes got and all, as they come.
fn download_map(game_dir: &std::path::Path, file: &str, name: &str, size: u64, mut progress: impl FnMut(u64, u64)) -> Result<bool, String> {
    use std::io::{Read, Write};
    let to = download_path(game_dir, name);
    std::fs::create_dir_all(to.parent().unwrap_or(game_dir)).map_err(|e| e.to_string())?;
    if size > 0 && std::fs::metadata(&to).is_ok_and(|m| m.len() == size) {
        return Ok(false);
    }
    let mut r = downloads().get(format!("{}/files/{file}", site())).call().map_err(|e| e.to_string())?;
    if r.status().as_u16() != 200 {
        return Err(format!("HTTP {}", r.status().as_u16()));
    }
    let all = r.headers().get("content-length").and_then(|v| v.to_str().ok()?.parse().ok()).unwrap_or(size);
    let tmp = to.with_extension("part");
    let mut out = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut body = r.body_mut().with_config().limit(512 << 20).reader();
    let (mut got, mut buf, mut told) = (0u64, vec![0u8; 64 << 10], std::time::Instant::now());
    progress(0, all);
    loop {
        let n = body.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        out.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if told.elapsed() > Duration::from_millis(200) {
            told = std::time::Instant::now();
            progress(got, all);
        }
    }
    drop(out);
    progress(got, all);
    std::fs::rename(&tmp, &to).map_err(|e| e.to_string())?;
    Ok(true)
}

/// The asset store's files of these keys (a map's models and textures)
/// downloaded into the user's folder of them, a few at once, each tried
/// again twice, checked as it's kept. `progress` is told how many are
/// here, and the bytes got. An error: how many aren't, the first's why.
fn download_assets(keys: &[String], progress: impl Fn(usize, u64) + Sync) -> Result<(), String> {
    use std::sync::atomic::{AtomicU64, AtomicUsize};
    let kept = wc3_run::game::assets::Kept::user();
    let agent = downloads();
    let (next, done, got) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicU64::new(0));
    let failed: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let one = |key: &str| -> Result<(), String> {
        let mut r = agent.get(format!("{}/api/assets/{key}", site())).call().map_err(|e| e.to_string())?;
        if r.status().as_u16() != 200 {
            return Err(format!("HTTP {}", r.status().as_u16()));
        }
        let bytes = r.body_mut().with_config().limit(256 << 20).read_to_vec().map_err(|e| e.to_string())?;
        got.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        kept.put(key, &bytes)
    };
    progress(0, 0);
    std::thread::scope(|s| {
        for _ in 0..4.min(keys.len()) {
            s.spawn(|| {
                while let Some(key) = keys.get(next.fetch_add(1, Ordering::Relaxed)) {
                    match one(key).or_else(|_| one(key)).or_else(|_| one(key)) {
                        Ok(()) => progress(done.fetch_add(1, Ordering::Relaxed) + 1, got.load(Ordering::Relaxed)),
                        Err(e) => failed.lock().unwrap().push(e),
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap();
    match failed.first() {
        None => Ok(()),
        Some(why) => Err(format!("{}/{}: {why}", failed.len(), keys.len())),
    }
}

/// What a map played not from a lobby (the game's menus, a replay, Test
/// Map) lacks, for the game to wait for (wc3-run `game::assets::fetch_by`).
pub fn fetch_assets(keys: Vec<String>) {
    match download_assets(&keys, |_, _| ()) {
        Ok(()) => log::info!("the map's assets: {} downloaded", keys.len()),
        Err(e) => log::error!("the map's assets not downloaded: {e}"),
    }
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
/// A UDP port free now, for a game started by the launcher (wc3-run's
/// `WC3RUN_UDP_PORT`: its 6112 there): two games on one machine would
/// share 6112, and an announcement to it reaches one of them.
pub fn free_udp_port() -> u16 {
    std::net::UdpSocket::bind("0.0.0.0:0").and_then(|s| s.local_addr()).map(|a| a.port()).unwrap_or(6112)
}

/// Joins the site's game `id` (signed in: `token`), announced to the game
/// at UDP `udp` on this machine.
pub fn join(id: &str, token: Option<String>, udp: u16) -> Result<Bridge, String> {
    let first = gameinfo(id)?.ok_or("the game is gone")?;
    let stop = Arc::new(AtomicBool::new(false));
    let listener = std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| e.to_string())?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let (id2, stop2) = (id.to_string(), stop.clone());
    std::thread::Builder::new()
        .name("lobby".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().expect("a runtime");
            rt.block_on(carry(id2, token, listener, port, first, stop2, udp));
        })
        .map_err(|e| e.to_string())?;
    Ok(Bridge { stop })
}

/// The announcement with this machine's port in it (its last two bytes).
fn with_port(mut info: Vec<u8>, port: u16) -> Vec<u8> {
    let n = info.len();
    if n >= 2 {
        info[n - 2..].copy_from_slice(&port.to_le_bytes());
    }
    info
}

async fn carry(id: String, token: Option<String>, listener: std::net::TcpListener, port: u16, first: Vec<u8>, stop: Arc<AtomicBool>, game_udp: u16) {
    let _ = listener.set_nonblocking(true);
    let Ok(listener) = tokio::net::TcpListener::from_std(listener) else { return };
    let Ok(udp) = tokio::net::UdpSocket::bind("127.0.0.1:0").await else { return };
    let to = ("127.0.0.1", game_udp);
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

/// A WebSocket of the site (`path`: its path and query): TLS by rustls
/// (the system's certificates aside: webpki's roots) for https, plain for
/// a site here.
async fn connect(path: &str, token: Option<&str>) -> Result<tokio_tungstenite::WebSocketStream<Box<dyn Io>>, String> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;
    let site = site();
    let (tls, rest) = match site.split_once("://") {
        Some(("https", r)) => (true, r),
        Some((_, r)) => (false, r),
        None => (false, site.as_str()),
    };
    let host = rest.split('/').next().unwrap_or(rest).to_string();
    let url = format!("{}://{host}{path}", if tls { "wss" } else { "ws" });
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
    let ws = connect(&format!("/api/play?game={id}&seat={}", seat()), token).await?;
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
    /// The maps' answers so far (none yet: not "no maps").
    pub maps_answered: u64,
    /// The signed-in user's name.
    pub user: Option<String>,
    /// What was done last (an error too).
    pub said: String,
    /// Where the launcher's update is (update.rs).
    pub update: crate::update::Update,
    /// The game joined, and the one hosted (its id).
    pub joined: Option<String>,
    pub mine: Option<String>,
    /// The joined game's lobby.
    pub room: Option<Room>,
    /// The chat room shown (`global`, `map:<post>`, `game:<id>`), its
    /// lines; the lines come since each other room was last shown.
    pub chat_room: String,
    pub chat: Vec<Line>,
    pub unread: std::collections::HashMap<String, usize>,
    pub version: u64,
}

#[derive(Default)]
struct Inner {
    view: View,
    /// The launcher's look last put in the account's theme (`send_look`).
    look_sent: Option<crate::colors::Look>,
    user_id: Option<String>,
    token: Option<String>,
    bridge: Option<Bridge>,
    busy: bool,
    /// The sign-in page the launcher waits on (Sign in again opens it again).
    signing_in: Option<String>,
    /// Each chat room's lines read so far; the rooms joined; the chat's
    /// connection's way in.
    chats: std::collections::HashMap<String, Vec<Line>>,
    rooms: Vec<String>,
    chat: Option<tokio::sync::mpsc::UnboundedSender<ChatAsk>>,
    /// The game joined, watched on the live connection; where what it
    /// sends of it goes (`room`'s: none, it's gone).
    watching: Option<String>,
    feed: Option<std::sync::mpsc::Sender<Option<Value>>>,
    /// The maps asked as; asked again how many times (the last's answer kept).
    map_query: MapQuery,
    map_asked: u64,
    /// The maps' pictures asked for (by their path on the site); those
    /// still to fetch, in turn (one thread at a time).
    pictures: std::collections::HashMap<String, Picture>,
    to_fetch: std::collections::VecDeque<String>,
    fetching: bool,
}

#[derive(Clone)]
pub struct Lobby(Arc<std::sync::Mutex<Inner>>);

impl Lobby {
    /// The lobby, its token the settings' (who it is asked of the site).
    pub fn start(token: Option<String>) -> Lobby {
        let mut inner = Inner { token: token.clone(), ..Default::default() };
        inner.view.chat_room = "global".into();
        let l = Lobby(Arc::new(std::sync::Mutex::new(inner)));
        // The chat: the site's live connection, its rooms joined.
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        l.0.lock().expect("the lobby").chat = Some(tx);
        let me = l.clone();
        std::thread::spawn(move || {
            let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("a runtime");
            rt.block_on(me.chat_live(rx));
        });
        let me = l.clone();
        std::thread::spawn(move || {
            // Who it is; the site out of reach: asked again (still signed
            // in: the token is good till the site says it isn't).
            let Some(t) = token else { return };
            for wait in [0, 5, 15, 30, 60].into_iter().chain(std::iter::repeat(120)) {
                std::thread::sleep(std::time::Duration::from_secs(wait));
                match crate::signin::me(&t) {
                    Ok(Some(who)) => {
                        return me.change(|i| {
                            i.user_id = Some(who.id);
                            i.view.user = Some(who.name);
                        });
                    }
                    Ok(None) => {
                        log::info!("the site's token revoked: signed out");
                        let _ = crate::Settings::set_token(None);
                        return me.change(|i| i.token = None);
                    }
                    Err(e) => log::warn!("who's signed in not known yet (asked again): {e}"),
                }
                if me.0.lock().expect("the lobby").token.as_deref() != Some(t.as_str()) {
                    return;
                }
            }
        });
        l.ask_maps(MapQuery { hide: crate::Settings::load().hide, ..Default::default() });
        l
    }

    /// The site's maps asked as `q` (on a thread; the last asked's answer kept).
    pub fn ask_maps(&self, q: MapQuery) {
        let n = {
            let mut i = self.0.lock().expect("the lobby");
            i.map_query = q.clone();
            i.map_asked += 1;
            i.map_asked
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let got = maps(&q);
            me.change(|i| {
                if i.map_asked != n {
                    return;
                }
                match got {
                    Ok(m) => {
                        i.view.maps = m;
                        i.view.maps_answered += 1;
                    }
                    Err(e) => i.view.said = e,
                }
            });
        });
    }

    fn change(&self, f: impl FnOnce(&mut Inner)) {
        let mut i = self.0.lock().expect("the lobby");
        f(&mut i);
        i.view.version += 1;
    }

    pub fn updated(&self, u: crate::update::Update) {
        self.change(|i| i.view.update = u);
    }

    /// Nothing going on that the launcher's end would interrupt.
    pub fn idle(&self) -> bool {
        let i = self.0.lock().expect("the lobby");
        !i.busy && i.signing_in.is_none() && i.view.joined.is_none()
    }

    pub fn view(&self) -> View {
        self.0.lock().expect("the lobby").view.clone()
    }

    /// A map's picture (its path on the site): none till it's fetched (a
    /// thread of the lobby's; `version` changes when it's here), or if it
    /// can't be.
    pub fn picture(&self, path: &str) -> Option<Arc<Image>> {
        if path.is_empty() {
            return None;
        }
        let mut i = self.0.lock().expect("the lobby");
        match i.pictures.get(path) {
            Some(Picture::Got(p)) => return Some(p.clone()),
            Some(_) => return None,
            None => {}
        }
        i.pictures.insert(path.to_string(), Picture::Fetching);
        i.to_fetch.push_back(path.to_string());
        if !i.fetching {
            i.fetching = true;
            let me = self.clone();
            std::thread::spawn(move || {
                loop {
                    // Taken, or the thread's end said, under one lock.
                    let p = {
                        let mut i = me.0.lock().expect("the lobby");
                        match i.to_fetch.pop_front() {
                            Some(p) => p,
                            None => {
                                i.fetching = false;
                                break;
                            }
                        }
                    };
                    let got = match picture(&p) {
                        Ok(img) => Picture::Got(Arc::new(img)),
                        Err(e) => {
                            log::warn!("the picture {p}: {e}");
                            Picture::Failed
                        }
                    };
                    me.change(|i| {
                        i.pictures.insert(p, got);
                    });
                }
            });
        }
        None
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

    /// Signs in through the browser; the token kept in the settings. While
    /// it waits for the browser, Sign in opens its page again.
    pub fn sign_in(&self) {
        use crate::text::{Key, t};
        let said = |page: &str, opened: Result<(), String>| match opened {
            Ok(()) => format!("{} {page}", t(Key::SigningIn)),
            Err(e) => format!("{} ({e}) {page}", t(Key::SigningIn)),
        };
        if let Some(page) = self.0.lock().expect("the lobby").signing_in.clone() {
            let opened = crate::signin::open(&page);
            return self.say(said(&page, opened));
        }
        self.say(t(Key::SigningIn));
        self.task(move |me| {
            let r = crate::signin::sign_in(|page, opened| {
                let text = said(page, opened);
                me.change(|i| {
                    i.signing_in = Some(page.to_string());
                    i.view.said = text;
                });
            });
            me.change(|i| i.signing_in = None);
            match r {
                Ok(token) => {
                    let _ = crate::Settings::set_token(Some(&token));
                    let who = crate::signin::me(&token).ok().flatten();
                    me.change(|i| {
                        if let Some(tx) = &i.chat {
                            let _ = tx.send(ChatAsk::Again);
                        }
                        i.token = Some(token);
                        i.look_sent = None;
                        if let Some(who) = who {
                            i.user_id = Some(who.id);
                            i.view.user = Some(who.name);
                        }
                        i.view.said = t(Key::SignedIn).into();
                    });
                }
                Err(e) => me.say(format!("{} {e}", t(Key::SignInFailed))),
            }
        });
    }

    /// The launcher's look put in the signed-in account's theme on the
    /// site (colors.rs), on a thread; again only when it changes (or the
    /// user signs in again). Said when it's done or failed.
    pub fn send_look(&self, look: crate::colors::Look) {
        use crate::text::{Key, t};
        let token = {
            let mut i = self.0.lock().expect("the lobby");
            let Some(token) = i.token.clone().filter(|_| i.user_id.is_some()) else { return };
            if i.look_sent == Some(look) {
                return;
            }
            i.look_sent = Some(look);
            token
        };
        let me = self.clone();
        std::thread::spawn(move || {
            let r = (|| -> Result<bool, String> {
                let v = answer(agent().get(format!("{}/api/me", site())).header("Authorization", &format!("Bearer {token}")).call())?;
                let theme = look.theme(&v["theme"]);
                if theme == v["theme"] {
                    return Ok(false);
                }
                answer(agent().put(format!("{}/api/me/theme", site())).header("Authorization", &format!("Bearer {token}")).header("Content-Type", "application/json").send(theme.to_string())).map(|_| true)
            })();
            match r {
                Ok(true) => me.say(t(Key::ColorsSent)),
                Ok(false) => {}
                Err(e) => {
                    // Tried again with the next change, or at the next start.
                    me.0.lock().expect("the lobby").look_sent = None;
                    me.say(t(Key::ColorsNotSent).replace("{why}", &e));
                }
            }
        });
    }

    /// Signs out: the token forgotten (here and in the settings).
    pub fn sign_out(&self) {
        let _ = crate::Settings::set_token(None);
        self.change(|i| {
            if let Some(tx) = &i.chat {
                let _ = tx.send(ChatAsk::Again);
            }
            i.token = None;
            i.user_id = None;
            i.view.user = None;
            i.view.mine = None;
        });
    }

    /// Joins `id`'s lobby: the map downloaded to the game's folder
    /// (`game_dir`), the lobby kept up to date (twice a second); when its
    /// countdown ends, the game is started with `play` (this player's name
    /// in the game given: the game joins with no menu) and carried to the
    /// site.
    pub fn join(&self, id: &str, game_dir: Option<std::path::PathBuf>, play: impl FnOnce(&str, u16) -> Result<(), String> + Send + 'static) {
        use crate::text::{Key, t};
        let Some(token) = self.0.lock().expect("the lobby").token.clone() else {
            return self.say(t(Key::SignInFirst));
        };
        let id = id.to_string();
        self.task(move |me| {
            me.change(|i| {
                i.bridge = None;
                i.view.joined = None;
                i.view.room = None;
            });
            me.say(t(Key::Joining));
            let you = match act(&token, &id, "join", None) {
                Ok(v) => v["you"].as_str().unwrap_or("").to_string(),
                Err(e) => return me.say(t(Key::JoinFailed).replace("{why}", &e)),
            };
            me.change(|i| {
                i.view.joined = Some(id.clone());
                i.view.said = t(Key::InLobby).into();
            });
            let me = me.clone();
            std::thread::spawn(move || me.room(id, token, you, game_dir, play));
        });
    }

    /// The lobby joined, till it's left or the game's over.
    fn room(&self, id: String, token: String, you: String, game_dir: Option<std::path::PathBuf>, play: impl FnOnce(&str, u16) -> Result<(), String>) {
        use crate::text::{Key, t};
        let here = |me: &Lobby| me.0.lock().expect("the lobby").view.joined.as_deref() == Some(id.as_str());
        let mut map_ready = false;
        let mut tried_map = false;
        let mut play = Some(play);
        // The game as the live connection sends it, as it changes.
        let (tx, feed) = std::sync::mpsc::channel();
        let ask = {
            let mut i = self.0.lock().expect("the lobby");
            i.watching = Some(id.clone());
            i.feed = Some(tx);
            i.chat.clone()
        };
        ask.as_ref().map(|a| a.send(ChatAsk::Watch));
        let bridge_ended = |me: &Lobby| me.0.lock().expect("the lobby").bridge.as_ref().is_some_and(|b| !b.running());
        while here(self) {
            let v = match feed.recv_timeout(Duration::from_secs(2)) {
                Ok(Some(v)) => v,
                Ok(None) => break,
                // Playing: the bridge's end is the game's.
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) if play.is_none() && bridge_ended(self) => break,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(_) => break,
            };
            if !tried_map {
                tried_map = true;
                match (&game_dir, v["file"].as_str(), v["map"].as_str()) {
                    (Some(dir), Some(file), Some(name)) => {
                        let size = self.0.lock().expect("the lobby").view.maps.iter().find(|m| m.file == file).map(|m| m.size).unwrap_or(0);
                        let mb = |b: u64| format!("{:.1}", b as f64 / (1 << 20) as f64);
                        let said = |got: u64, all: u64| {
                            let p = if all > 0 { got * 100 / all } else { 0 };
                            t(Key::MapDownloadingOf).replace("{name}", name).replace("{got}", &mb(got)).replace("{all}", &mb(all)).replace("{p}", &p.to_string())
                        };
                        match download_map(dir, file, name, size, |got, all| self.say(said(got, all))) {
                            Ok(fetched) => {
                                self.say(t(if fetched { Key::MapReady } else { Key::MapThere }).replace("{name}", name));
                                // Its models and textures of the store's.
                                let lacks = wc3_run::game::assets::lacks(&download_path(dir, name));
                                let said = |n: usize, got: u64| self.say(t(Key::AssetsDownloading).replace("{n}", &n.to_string()).replace("{all}", &lacks.len().to_string()).replace("{got}", &mb(got)));
                                match if lacks.is_empty() { Ok(()) } else { download_assets(&lacks, said) } {
                                    Ok(()) => map_ready = true,
                                    Err(e) => self.say(t(Key::AssetsFailed).replace("{why}", &e)),
                                }
                            }
                            Err(e) => self.say(t(Key::MapFailed).replace("{why}", &e)),
                        }
                    }
                    (None, ..) => self.say(t(Key::NeedFolder)),
                    _ => {}
                }
            }
            let room = room_of(&v, map_ready);
            // Where the lobby is, said (the map's own words left while it's fetched).
            if map_ready && room.lobby == "open" {
                let k = if room.quick { Key::QuickJoined } else if room.owner { Key::JoinedOwner } else { Key::Joined };
                let line = t(k).replace("{name}", &room.name).replace("{taken}", &room.taken.to_string()).replace("{all}", &room.places.to_string());
                if self.0.lock().expect("the lobby").view.said != line {
                    self.say(line);
                }
            }
            // Out of the lobby (dropped by the site) before it started.
            if room.lobby == "open" && !room.members.iter().any(|(n, _)| *n == you) {
                break;
            }
            let go = room.lobby == "go";
            self.change(|i| {
                if i.view.room.as_ref() != Some(&room) {
                    i.view.room = Some(room);
                }
            });
            if go {
                if let Some(play) = play.take() {
                    let udp = free_udp_port();
                    match join(&id, Some(token.clone()), udp) {
                        Ok(b) => {
                            let said = match play(&you, udp) {
                                Ok(()) => t(Key::GameStartingLong).to_string(),
                                Err(e) => e,
                            };
                            self.change(|i| {
                                i.bridge = Some(b);
                                i.view.said = said;
                            });
                        }
                        Err(e) => self.say(e),
                    }
                }
                // Playing: the bridge's end is the game's.
                if bridge_ended(self) {
                    break;
                }
                continue;
            }
        }
        let ask = {
            let mut i = self.0.lock().expect("the lobby");
            if i.watching.as_deref() == Some(id.as_str()) {
                i.watching = None;
                i.feed = None;
            }
            i.chat.clone()
        };
        ask.as_ref().map(|a| a.send(ChatAsk::Watch));
        self.change(|i| {
            if i.view.joined.as_deref() == Some(id.as_str()) {
                i.view.joined = None;
                i.view.room = None;
                i.bridge = None;
            }
        });
    }

    /// Hosts the site's map `file` and joins its lobby; `quick`: joins the
    /// map's quick lobby with room (one made if there's none), which starts
    /// by itself once full.
    pub fn host(&self, file: &str, quick: bool, game_dir: Option<std::path::PathBuf>, play: impl FnOnce(&str, u16) -> Result<(), String> + Send + 'static) {
        use crate::text::{Key, t};
        let Some(token) = self.0.lock().expect("the lobby").token.clone() else {
            return self.say(t(if quick { Key::SignInToPlay } else { Key::SignInFirst }));
        };
        if game_dir.is_none() {
            return self.say(t(Key::NeedFolder));
        }
        let file = file.to_string();
        let me = self.clone();
        self.say(t(if quick { Key::QuickSearching } else { Key::Hosting }));
        self.task(move |_| match host(&token, &file, "", quick) {
            Ok(g) => {
                me.change(|i| {
                    if g.owner == i.user_id.clone().unwrap_or_default() {
                        i.view.mine = Some(g.id.clone());
                    }
                    if !i.view.games.iter().any(|x| x.id == g.id) {
                        i.view.games.insert(0, g.clone());
                    }
                });
                // The task is done: joining is one of its own.
                let me2 = me.clone();
                std::thread::spawn(move || {
                    while me2.0.lock().expect("the lobby").busy {
                        std::thread::sleep(Duration::from_millis(50));
                    }
                    me2.join(&g.id, game_dir, play);
                });
            }
            Err(e) => me.say(t(Key::HostFailed).replace("{why}", &e)),
        });
    }

    /// The owner's start of the game they host: the lobby's countdown.
    pub fn start_mine(&self) {
        self.lobby_act("start", None);
    }

    /// The chat rooms the window offers (joined; the others left), and
    /// the one shown: `global`, `map:<post id>`, `game:<game id>`.
    pub fn chat_rooms(&self, rooms: &[String], shown: &str) {
        let mut i = self.0.lock().expect("the lobby");
        if i.rooms == rooms && i.view.chat_room == shown {
            return;
        }
        let tx = i.chat.clone();
        for r in rooms.iter().filter(|r| !i.rooms.contains(r)) {
            tx.as_ref().map(|t| t.send(ChatAsk::Join(r.clone())));
        }
        for r in i.rooms.iter().filter(|r| !rooms.contains(r)) {
            tx.as_ref().map(|t| t.send(ChatAsk::Leave(r.clone())));
        }
        let gone: Vec<String> = i.chats.keys().filter(|r| !rooms.contains(r)).cloned().collect();
        for r in gone {
            i.chats.remove(&r);
            i.view.unread.remove(&r);
        }
        i.rooms = rooms.to_vec();
        i.view.chat_room = shown.to_string();
        i.view.chat = i.chats.get(shown).cloned().unwrap_or_default();
        i.view.unread.remove(shown);
        i.view.version += 1;
    }

    /// The chat's connection, kept: connected again 2 s after it's lost,
    /// its rooms joined again.
    async fn chat_live(&self, mut asks: tokio::sync::mpsc::UnboundedReceiver<ChatAsk>) {
        use futures_util::{SinkExt, StreamExt};
        use tokio_tungstenite::tungstenite::Message;
        let send = |what: Value| Message::text(what.to_string());
        loop {
            let (token, rooms) = {
                let i = self.0.lock().expect("the lobby");
                (i.token.clone(), i.rooms.clone())
            };
            let mut ws = match connect(&format!("/api/ws?seat={}", seat()), token.as_deref()).await {
                Ok(ws) => ws,
                Err(_) => {
                    tokio::time::sleep(Duration::from_secs(2)).await;
                    // What was asked meanwhile is in `rooms` (joins) or lost (lines said).
                    while asks.try_recv().is_ok() {}
                    continue;
                }
            };
            let mut ok = true;
            for r in rooms {
                ok &= ws.send(send(serde_json::json!({ "type": "join", "room": r }))).await.is_ok();
            }
            let watch = |i: &Inner| serde_json::json!({ "type": "watch", "games": true, "game": i.watching });
            let w = watch(&self.0.lock().expect("the lobby"));
            ok &= ws.send(send(w)).await.is_ok();
            while ok {
                tokio::select! {
                    ask = asks.recv() => {
                        let msg = match ask {
                            Some(ChatAsk::Join(r)) => serde_json::json!({ "type": "join", "room": r }),
                            Some(ChatAsk::Leave(r)) => serde_json::json!({ "type": "leave", "room": r }),
                            Some(ChatAsk::Say(r, text)) => serde_json::json!({ "type": "say", "room": r, "text": text }),
                            Some(ChatAsk::Watch) => watch(&self.0.lock().expect("the lobby")),
                            Some(ChatAsk::Again) => break,
                            None => return,
                        };
                        ok = ws.send(send(msg)).await.is_ok();
                    }
                    got = ws.next() => match got {
                        Some(Ok(Message::Text(t))) => {
                            if let Ok(v) = serde_json::from_str::<Value>(&t) {
                                self.chat_got(&v);
                            }
                        }
                        Some(Ok(_)) => {}
                        _ => ok = false,
                    },
                }
            }
            let _ = ws.close(None).await;
            tokio::time::sleep(Duration::from_millis(if ok { 0 } else { 2000 })).await;
        }
    }

    /// The site's chat message: a room's lines (its history: all of them
    /// anew), or what a line said was refused for.
    fn chat_got(&self, v: &Value) {
        let room = v["room"].as_str().unwrap_or("").to_string();
        match v["type"].as_str() {
            Some("games") => {
                let games: Vec<Hosted> = v["games"].as_array().map(|a| a.iter().map(Hosted::of).collect()).unwrap_or_default();
                // The maps hosted from changed: the maps asked again (the hosted first; the switch's are those).
                let posts = |g: &[Hosted]| {
                    let mut p: Vec<String> = g.iter().map(|g| g.post.clone()).collect();
                    p.sort();
                    p.dedup();
                    p
                };
                let again = {
                    let i = self.0.lock().expect("the lobby");
                    (posts(&i.view.games) != posts(&games)).then(|| i.map_query.clone())
                };
                if let Some(q) = again {
                    self.ask_maps(q);
                }
                self.change(|i| {
                    // Ours: the game this user hosts.
                    i.view.mine = games.iter().find(|g| i.user_id.as_deref() == Some(g.owner.as_str())).map(|g| g.id.clone());
                    i.view.games = games;
                });
            }
            Some("game") => {
                let i = self.0.lock().expect("the lobby");
                if i.watching.as_deref() == v["id"].as_str() {
                    if let Some(f) = &i.feed {
                        let _ = f.send(Some(v["game"].clone()).filter(|g| !g.is_null()));
                    }
                }
            }
            Some("chat") => {
                let s = |v: &Value| match v {
                    Value::String(s) => s.clone(),
                    Value::Null => String::new(),
                    v => v.to_string(),
                };
                let new: Vec<Line> = v["lines"].as_array().into_iter().flatten().map(|l| Line { id: s(&l["id"]), name: s(&l["name"]), text: s(&l["text"]) }).collect();
                let history = v["history"].as_bool().unwrap_or(false);
                self.change(|i| {
                    if !i.rooms.contains(&room) {
                        return;
                    }
                    let lines = i.chats.entry(room.clone()).or_default();
                    if history {
                        *lines = new;
                    } else {
                        let n = new.len();
                        lines.extend(new);
                        if i.view.chat_room != room {
                            *i.view.unread.entry(room.clone()).or_default() += n;
                        }
                    }
                    let over = lines.len().saturating_sub(500);
                    lines.drain(..over);
                    if i.view.chat_room == room {
                        i.view.chat = lines.clone();
                    }
                });
            }
            Some("chat_error") => self.say(v["error"].as_str().unwrap_or("").to_string()),
            _ => {}
        }
    }

    /// Says `text` in the chat room shown.
    pub fn chat_say(&self, text: &str) {
        use crate::text::{Key, t};
        let text = text.trim().to_string();
        if text.is_empty() {
            return;
        }
        let i = self.0.lock().expect("the lobby");
        if i.token.is_none() {
            drop(i);
            return self.say(t(Key::SignInToChat));
        }
        if let Some(tx) = &i.chat {
            let _ = tx.send(ChatAsk::Say(i.view.chat_room.clone(), text));
        }
    }

    /// The free slot `slot` taken.
    pub fn take_slot(&self, slot: usize) {
        self.lobby_act("slot", Some(serde_json::json!({ "slot": slot })));
    }

    /// A slot's choice (one's own; a computer's, the owner's): `what` team,
    /// color, race (its name), handicap.
    pub fn set_slot(&self, slot: usize, what: &str, value: Value) {
        let mut b = serde_json::json!({ "slot": slot });
        b[what] = value;
        self.lobby_act("set", Some(b));
    }

    /// The owner's: a slot without a player made open, closed or a
    /// computer of level `ai`.
    pub fn slot_kind(&self, slot: usize, kind: &str, ai: u8) {
        self.lobby_act("kind", Some(serde_json::json!({ "slot": slot, "kind": kind, "ai": ai })));
    }

    fn lobby_act(&self, what: &'static str, body: Option<Value>) {
        let (token, joined) = {
            let i = self.0.lock().expect("the lobby");
            (i.token.clone(), i.view.joined.clone())
        };
        let (Some(token), Some(id)) = (token, joined) else { return };
        std::thread::spawn({
            let me = self.clone();
            move || {
                if let Err(e) = act(&token, &id, what, body) {
                    me.say(e);
                }
            }
        });
    }

    /// Leaves the game joined (its lobby, its bridge stopped).
    pub fn leave(&self) {
        self.lobby_act("leave", None);
        self.change(|i| {
            i.bridge = None;
            i.view.joined = None;
            i.view.room = None;
        });
    }
}
