//! What every system's window shows, worked out once from the lobby's
//! view: the menu's pages, the tables' columns and cells, the chosen
//! map's games and words, what the buttons can do, a slot's choices, the
//! chat's rooms and lines, the sets of tags hidden. The systems' files
//! (macos.rs, windows.rs, gtk.rs) only draw it and send what's clicked.

use crate::lobby::{Hosted, Room, SiteMap, View};
use crate::text::{COLORS, Key, RACES, color_name, computer_name, layout_name, race_name, t};

/// The menu's pages.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Page {
    Games,
    Lobby,
    Game,
    Settings,
    Reports,
}
pub const PAGES: [Page; 5] = [Page::Games, Page::Lobby, Page::Game, Page::Settings, Page::Reports];

impl Page {
    pub fn title(self) -> &'static str {
        t(match self {
            Page::Games => Key::MenuGames,
            Page::Lobby => Key::MenuLobby,
            Page::Game => Key::MenuGame,
            Page::Settings => Key::MenuSettings,
            Page::Reports => Key::MenuReports,
        })
    }

    pub fn index(self) -> usize {
        PAGES.iter().position(|p| *p == self).unwrap()
    }
}

/// The filters' choices: the players a map takes, its kind (the site's
/// words; the first: any).
pub const PLAYERS: [&str; 5] = ["", "1-2", "3-4", "5-8", "9-24"];
pub const LAYOUTS: [&str; 3] = ["", "melee", "custom"];

/// The filters' choices as shown.
pub fn players_items() -> Vec<String> {
    PLAYERS.iter().map(|p| if p.is_empty() { t(Key::Any).to_string() } else if *p == "9-24" { "9+".into() } else { p.replace('-', "–") }).collect()
}

pub fn layout_items() -> Vec<String> {
    vec![t(Key::Any).to_string(), t(Key::Melee).to_string(), t(Key::Forces).to_string()]
}

/// The Filters button: marked while a filter's on.
pub fn filters_title(on: bool) -> String {
    format!("{}{}", t(Key::Filters), if on { " •" } else { "" })
}

/// The games table's columns: their id, title, width (points at 96 DPI).
pub const GAME_COLUMNS: [(&str, Key, i32); 4] = [("game", Key::ColGame, 190), ("host", Key::ColHost, 110), ("players", Key::ColPlayers, 70), ("state", Key::ColState, 80)];

/// A map's name as listed: its w3i's, else its post's title.
pub fn map_name(m: &SiteMap) -> &str {
    if m.map_name.is_empty() { &m.title } else { &m.map_name }
}

pub fn game_cell(g: &Hosted, col: &str) -> String {
    match col {
        "game" => g.name.clone(),
        "map" => g.map.clone(),
        "host" => g.owner_name.clone(),
        "players" => format!("{}/{}", g.taken, g.slots),
        _ => t(if g.state == "lobby" { Key::Lobby } else { Key::Playing }).to_string(),
    }
}

/// The chosen map's games (`post`: the map chosen), and which of them is
/// chosen: the joined one, else the one chosen before, else the only one.
pub fn map_games(v: &View, post: Option<&str>, chosen: Option<&str>) -> (Vec<Hosted>, Option<usize>) {
    let list: Vec<Hosted> = v.games.iter().filter(|g| post == Some(g.post.as_str())).cloned().collect();
    let pick = v.joined.clone().or(chosen.map(String::from)).or_else(|| (list.len() == 1).then(|| list[0].id.clone()));
    let at = pick.and_then(|c| list.iter().position(|g| g.id == c));
    (list, at)
}

/// A map's card in Games (as the site's Games page): its picture, the
/// players it takes, its name, who made it and its type; the games hosted
/// from it now.
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub post: String,
    pub picture: String,
    pub players: String,
    pub title: String,
    pub sub: String,
    pub hosted: usize,
}

pub fn cards(maps: &[SiteMap], games: &[Hosted]) -> Vec<Card> {
    maps.iter()
        .map(|m| Card {
            post: m.post.clone(),
            picture: m.preview.clone(),
            players: m.players.to_string(),
            // The post's title, as the site's cards.
            title: if m.title.is_empty() { map_name(m).to_string() } else { m.title.clone() },
            sub: format!("{} · {}", if m.author.is_empty() { &m.poster } else { &m.author }, layout_name(&m.layout)),
            hosted: games.iter().filter(|g| g.post == m.post).count(),
        })
        .collect()
}

/// A card's badge: the players, and the games hosted now if any.
pub fn badge(c: &Card) -> String {
    if c.hosted > 0 { format!("👤 {}   ● {}", c.players, c.hosted) } else { format!("👤 {}", c.players) }
}

/// A map's page: its name, what it is (who made it, type, players, size),
/// its description; what Play and Host do; its games now said.
pub struct MapPage {
    pub title: String,
    pub facts: String,
    pub description: String,
    pub quick_about: String,
    pub host_about: String,
    pub games_said: String,
}

pub fn map_page(m: &SiteMap, games: usize) -> MapPage {
    let size = t(Key::Size).replace("{n}", &format!("{:.1}", m.size as f64 / (1 << 20) as f64));
    let author = if m.author.is_empty() { &m.poster } else { &m.author };
    MapPage {
        title: if m.title.is_empty() { map_name(m).to_string() } else { m.title.clone() },
        facts: format!("{author} · {} · {} · {size}", layout_name(&m.layout), t(Key::PlayersN).replace("{n}", &m.players.to_string())),
        description: plain(&m.description),
        quick_about: t(Key::QuickPlayAbout).replace("{n}", &m.players.to_string()),
        host_about: t(Key::HostAbout).to_string(),
        games_said: if games == 0 { t(Key::NoGamesOfMap).to_string() } else { t(Key::GamesOfMap).replace("{n}", &games.to_string()) },
    }
}

/// A game's text as plain text: its colours (`|cAARRGGBB`, `|r`) taken
/// out, its line breaks (`|n`) lines.
pub fn plain(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(i) = rest.find('|') {
        out += &rest[..i];
        let after = &rest[i + 1..];
        let mut c = after.chars();
        match c.next().map(|c| c.to_ascii_lowercase()) {
            Some('c') if after.len() >= 9 && after.is_char_boundary(9) && after[1..9].chars().all(|h| h.is_ascii_hexdigit()) => rest = &after[9..],
            Some('r') => rest = &after[1..],
            Some('n') => {
                out.push('\n');
                rest = &after[1..];
            }
            _ => {
                out.push('|');
                rest = after;
            }
        }
    }
    out += rest;
    out.trim().to_string()
}

/// What's asked of the maps, for the words when none came.
#[derive(Default)]
pub struct Asked {
    pub words: bool,
    pub filtered: bool,
    pub hosted: bool,
}

/// With no maps listed, why (left out by what's asked, none hosted, none
/// at all); nothing while some are, or none answered yet.
pub fn no_maps(listed: usize, answered: bool, asked: &Asked) -> String {
    if listed > 0 || !answered {
        return String::new();
    }
    t(if asked.hosted {
        Key::NothingHosted
    } else if asked.words || asked.filtered {
        Key::NoMapsFound
    } else {
        Key::NoMaps
    })
    .to_string()
}

/// What the buttons can do now.
pub struct Buttons {
    /// Join, or Leave when a game's joined.
    pub join: &'static str,
    pub join_enabled: bool,
    pub join_shown: bool,
    pub host_enabled: bool,
    /// Play (a quick game): while no game's joined.
    pub quick_enabled: bool,
    pub start_enabled: bool,
    pub leave_shown: bool,
    /// The chosen map's games' table: chosen in only while none's joined.
    pub games_enabled: bool,
    /// Sign in, or Sign out.
    pub sign_in: &'static str,
    pub user: String,
}

pub fn buttons(v: &View, game_chosen: bool, games_listed: bool, map_chosen: bool) -> Buttons {
    Buttons {
        join: t(if v.joined.is_some() { Key::Leave } else { Key::Join }),
        join_enabled: v.joined.is_some() || game_chosen,
        join_shown: v.joined.is_some() || games_listed,
        // Not signed in: pressed, they say so.
        host_enabled: v.mine.is_none() && v.joined.is_none() && map_chosen,
        quick_enabled: v.joined.is_none() && map_chosen,
        start_enabled: v.room.as_ref().is_some_and(|r| r.owner && r.lobby == "open"),
        leave_shown: v.joined.is_some(),
        games_enabled: v.joined.is_none(),
        sign_in: t(if v.user.is_some() { Key::SignOut } else { Key::SignIn }),
        user: v.user.clone().unwrap_or_else(|| t(Key::NotSignedIn).to_string()),
    }
}

/// The chat's rooms offered: their ids, titles (a room's new lines
/// counted while another's shown), the one shown.
pub struct Rooms {
    pub ids: Vec<String>,
    pub titles: Vec<String>,
    pub shown: usize,
}

/// Everyone's; the map's (the joined game's, else `chosen`, the map chosen
/// in Games); the joined game's. The game's shown when it's newly joined
/// (`before`: the rooms offered last); one gone: everyone's.
pub fn rooms(v: &View, chosen: Option<&SiteMap>, before: &[String]) -> Rooms {
    let joined = v.joined.as_ref().and_then(|id| v.games.iter().find(|g| g.id == *id));
    let map = match joined {
        Some(g) => v.maps.iter().find(|m| m.file == g.file),
        None => chosen,
    };
    let mut rooms = vec![("global".to_string(), t(Key::ChatGlobal).to_string())];
    if let Some(m) = map {
        rooms.push((format!("map:{}", m.post), t(Key::ChatMap).replace("{name}", map_name(m))));
    }
    if let Some(id) = &v.joined {
        let name = joined.map(|g| g.name.clone()).or_else(|| v.room.as_ref().map(|r| r.name.clone())).unwrap_or_default();
        rooms.push((format!("game:{id}"), t(Key::ChatGame).replace("{name}", &name)));
    }
    let ids: Vec<String> = rooms.iter().map(|(id, _)| id.clone()).collect();
    let newly_joined = v.joined.as_ref().is_some_and(|id| !before.iter().any(|r| *r == format!("game:{id}")));
    let shown = if newly_joined {
        format!("game:{}", v.joined.as_ref().unwrap())
    } else if ids.contains(&v.chat_room) {
        v.chat_room.clone()
    } else {
        "global".to_string()
    };
    let titles = rooms
        .iter()
        .map(|(id, name)| match v.unread.get(id) {
            Some(n) if *n > 0 && *id != shown => format!("{name} ({n})"),
            _ => name.clone(),
        })
        .collect();
    let at = ids.iter().position(|r| *r == shown).unwrap_or(0);
    Rooms { ids, titles, shown: at }
}

/// The room's lines as text, a line each (`who: text`).
pub fn chat_lines(v: &View) -> Vec<String> {
    v.chat.iter().map(|l| if l.name.is_empty() { l.text.clone() } else { format!("{}: {}", l.name, l.text) }).collect()
}

/// What tells the chat drawn from the chat changed: its room, lines, last line.
pub fn chat_key(v: &View) -> (String, usize, String) {
    (v.chat_room.clone(), v.chat.len(), v.chat.last().map(|l| l.id.clone()).unwrap_or_default())
}

/// The lobby's title and the line under it (the map, the countdown).
pub fn room_title(room: Option<&Room>) -> (String, String) {
    let title = room.map(|r| r.name.clone()).unwrap_or_else(|| t(Key::MenuLobby).to_string());
    let sub = room
        .map(|r| match r.lobby.as_str() {
            "countdown" => format!("{} · {}", r.map, t(Key::StartsIn).replace("{n}", &r.left.to_string())),
            "go" => format!("{} · {}", r.map, t(Key::GameStarting)),
            _ => r.map.clone(),
        })
        .unwrap_or_default();
    (title, sub)
}

/// The slots a lobby shows at most (1.26's players); the handicaps.
pub const ROWS: usize = 12;
pub const HANDICAPS: [u8; 6] = [100, 90, 80, 70, 60, 50];

/// An item of a slot's first pop-up.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Who {
    /// What it is now.
    Same,
    Open,
    Closed,
    Computer(u8),
    /// This player into it (an open slot).
    Take,
}

/// A pop-up of a slot: its items, the one chosen, whether it can change.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Choice {
    pub items: Vec<String>,
    pub at: Option<usize>,
    pub enabled: bool,
}

/// A slot's row: its colour (dim when nobody's in it), the who pop-up (its
/// items' meanings in `whos`), and for a slot taken (a player, a computer)
/// its team, colour, race, handicap.
#[derive(Clone, Debug, PartialEq)]
pub struct SlotRow {
    pub rgb: (u8, u8, u8),
    pub taken: bool,
    pub who: Choice,
    pub whos: Vec<Who>,
    pub team: Choice,
    pub color: Choice,
    pub race: Choice,
    pub handicap: Choice,
}

/// The joined game's slots as the game's own lobby has them: a row each.
pub fn slot_rows(r: &Room) -> Vec<SlotRow> {
    let open = r.lobby == "open";
    r.slots
        .iter()
        .take(ROWS)
        .map(|s| {
            let taken = s.kind == "player" || s.kind == "computer";
            let mine = s.kind == "player" && s.name == r.you;
            let editable = open && (mine || (r.owner && s.kind == "computer"));
            // Who: the player, or what the slot is (the owner's to change; an open one to take).
            let now = match s.kind.as_str() {
                "player" if s.owner => format!("{} ★", s.name),
                "player" => s.name.clone(),
                "open" => t(Key::Open).to_string(),
                "closed" => t(Key::Closed).to_string(),
                _ => computer_name(s.ai).to_string(),
            };
            let mut whos = vec![(Who::Same, now.clone())];
            if open && s.kind != "player" {
                if r.owner {
                    let kinds = [(Who::Open, t(Key::Open)), (Who::Closed, t(Key::Closed)), (Who::Computer(0), computer_name(0)), (Who::Computer(1), computer_name(1)), (Who::Computer(2), computer_name(2))];
                    whos.extend(kinds.into_iter().filter(|(_, l)| *l != now).map(|(w, l)| (w, l.to_string())));
                }
                if s.kind == "open" {
                    whos.push((Who::Take, t(Key::Take).to_string()));
                }
            }
            let who = Choice { items: whos.iter().map(|(_, l)| l.clone()).collect(), at: Some(0), enabled: whos.len() > 1 };
            let teams: Vec<String> = if r.layout == "melee" { (1..=r.slots.len()).map(|n| t(Key::Team).replace("{n}", &n.to_string())).collect() } else { r.teams.clone() };
            let (cr, cg, cb) = COLORS[(s.color as usize).min(11)];
            SlotRow {
                rgb: (cr, cg, cb),
                taken,
                who,
                whos: whos.into_iter().map(|(w, _)| w).collect(),
                team: Choice { items: teams, at: Some(s.team as usize), enabled: editable && r.layout != "fixed" },
                color: Choice { items: (0..12).map(|c| color_name(c).to_string()).collect(), at: Some(s.color as usize), enabled: editable && r.layout == "melee" },
                race: Choice { items: RACES.iter().map(|r| race_name(r).to_string()).collect(), at: RACES.iter().position(|r| *r == s.race), enabled: editable && s.race_chosen },
                handicap: Choice { items: HANDICAPS.iter().map(|h| format!("{h}%")).collect(), at: HANDICAPS.iter().position(|h| *h == s.handicap), enabled: editable },
            }
        })
        .collect()
}

/// A slot's pop-up chosen: what's sent of it (`what`: team, color, race,
/// handicap; `i`: the item).
pub fn slot_value(what: &str, i: usize) -> serde_json::Value {
    match what {
        "race" => serde_json::json!(RACES.get(i).copied().unwrap_or("random")),
        "handicap" => serde_json::json!(HANDICAPS.get(i).copied().unwrap_or(100)),
        _ => serde_json::json!(i),
    }
}

/// A slot's who pop-up chosen: sent to the lobby.
pub fn slot_who(lobby: &crate::lobby::Lobby, slot: usize, who: Option<Who>) {
    match who {
        Some(Who::Open) => lobby.slot_kind(slot, "open", 0),
        Some(Who::Closed) => lobby.slot_kind(slot, "closed", 0),
        Some(Who::Computer(ai)) => lobby.slot_kind(slot, "computer", ai),
        Some(Who::Take) => lobby.take_slot(slot),
        Some(Who::Same) | None => {}
    }
}

/// A set of tags as said: `#a #b`.
pub fn set_words(s: &[String]) -> String {
    format!("#{}", s.join(" #"))
}

/// The hidden sets' pull-down: its title, New set…, each set's Show again.
pub fn hide_items(sets: &[Vec<String>]) -> Vec<String> {
    let mut out = vec![t(Key::HideTags).to_string(), t(Key::NewSet).to_string()];
    out.extend(sets.iter().map(|s| t(Key::ShowAgain).replace("{set}", &set_words(s))));
    out
}

/// The line saying the sets hidden (none: nothing).
pub fn hidden_said(sets: &[Vec<String>]) -> String {
    if sets.is_empty() { String::new() } else { t(Key::NotShown).replace("{sets}", &sets.iter().map(|s| set_words(s)).collect::<Vec<_>>().join(" · ")) }
}

/// A set typed (tags by commas, `#` or not): each as the site names it.
/// None: nothing typed; an error: a tag the site hasn't (said, to type
/// again), or the site's.
pub fn typed_set(typed: &str) -> Result<Option<Vec<String>>, String> {
    let tags: Vec<String> = typed.split(',').map(|t| t.trim().trim_start_matches('#').trim().to_string()).filter(|t| !t.is_empty()).collect();
    if tags.is_empty() {
        return Ok(None);
    }
    let mut set = Vec::new();
    for tag in &tags {
        match crate::lobby::tag(tag)? {
            Some(name) => set.push(name),
            None => return Err(t(Key::NoSuchTag).replace("{tag}", tag)),
        }
    }
    set.dedup();
    Ok(Some(set))
}

/// A set added to the settings (saved); one there already isn't again.
pub fn add_set(settings: &mut crate::Settings, set: Vec<String>) {
    if !settings.hide.contains(&set) {
        settings.hide.push(set);
    }
    if let Err(e) = settings.save() {
        eprintln!("wc3-launcher: settings not saved: {e}");
    }
}

/// The set `i` shown again (taken out of the settings, saved).
pub fn remove_set(settings: &mut crate::Settings, i: usize) {
    if i < settings.hide.len() {
        settings.hide.remove(i);
    }
    if let Err(e) = settings.save() {
        eprintln!("wc3-launcher: settings not saved: {e}");
    }
}

/// The site's tags' names that start as `part` does (a set's typed): 20 at most.
pub fn completions(names: &[String], part: &str) -> Vec<String> {
    let part = part.trim_start_matches('#').to_lowercase();
    names.iter().filter(|n| n.to_lowercase().starts_with(&part)).take(20).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lobby::Slot;

    fn room(owner: bool, lobby: &str) -> Room {
        let slot = |kind: &str, name: &str| Slot { kind: kind.into(), name: name.into(), race: "human".into(), race_chosen: true, handicap: 100, ..Default::default() };
        Room { name: "G".into(), map: "m.w3x".into(), slots: vec![slot("player", "me"), slot("open", ""), slot("computer", "")], layout: "melee".into(), you: "me".into(), owner, lobby: lobby.into(), ..Default::default() }
    }

    #[test]
    fn an_owners_slots() {
        let rows = slot_rows(&room(true, "open"));
        assert_eq!(rows.len(), 3);
        // Their own: taken, its choices theirs.
        assert!(rows[0].taken && rows[0].race.enabled && !rows[0].who.enabled);
        // An open one: closed, a computer or taken from it.
        assert_eq!(rows[1].whos, [Who::Same, Who::Closed, Who::Computer(0), Who::Computer(1), Who::Computer(2), Who::Take]);
        // A computer: the owner's to change.
        assert!(rows[2].taken && rows[2].handicap.enabled && rows[2].whos.contains(&Who::Open));
    }

    #[test]
    fn a_players_slots_and_the_countdown() {
        let rows = slot_rows(&room(false, "open"));
        assert_eq!(rows[1].whos, [Who::Same, Who::Take]);
        assert!(!rows[2].handicap.enabled && !rows[2].who.enabled);
        let rows = slot_rows(&room(true, "countdown"));
        assert!(rows.iter().all(|r| !r.who.enabled && !r.race.enabled));
    }

    #[test]
    fn the_rooms_offered() {
        let mut v = View { chat_room: "global".into(), ..Default::default() };
        let r = rooms(&v, None, &[]);
        assert_eq!((r.ids.len(), r.shown), (1, 0));
        v.joined = Some("g1".into());
        v.unread.insert("global".into(), 3);
        let r = rooms(&v, None, &["global".into()]);
        assert_eq!(r.ids, ["global", "game:g1"]);
        // Newly joined: the game's room shown, the others' new lines counted.
        assert_eq!(r.shown, 1);
        assert!(r.titles[0].ends_with("(3)"));
    }

    #[test]
    fn game_text_made_plain() {
        assert_eq!(plain("|cffff0000Red|r and|nnext |x"), "Red and\nnext |x");
    }

    #[test]
    fn hidden_sets_said() {
        let sets = vec![vec!["UjAPI".to_string(), "changelog".to_string()]];
        assert!(hidden_said(&sets).contains("#UjAPI #changelog"));
        assert_eq!(hide_items(&sets).len(), 3);
        assert_eq!(hidden_said(&[]), "");
        assert_eq!(completions(&["UjAPI".into(), "Map".into(), "ujapi2".into()], "#uj"), ["UjAPI", "ujapi2"]);
    }
}

/// `WC3_LAUNCHER_PLAY=1`: Play pressed once at the start (tests: the game
/// in the window with no clicks). True the one time.
pub fn play_at_start() -> bool {
    static DONE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    std::env::var_os("WC3_LAUNCHER_PLAY").is_some_and(|v| v == "1") && !DONE.swap(true, std::sync::atomic::Ordering::Relaxed)
}
