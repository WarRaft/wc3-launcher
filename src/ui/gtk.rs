//! GTK 4 (4.6, Ubuntu 22.04's): the window in three columns as macOS's
//! (ui/common.rs says what they show): on the left the user (Sign in,
//! Sign out) and the menu — Games, Lobby, Warcraft III; in the middle the
//! menu's page; on the right the chat. The tables are column views, the
//! pop-ups drop-downs, the folder chosen by the desktop's own dialog
//! (through its portal, where there is one). Drawn again from the lobby
//! on a timer; what the window sets itself while drawing isn't sent back
//! (`drawing`).
//!
//! **The game in the window** (game.rs): the window becomes the game (4:3,
//! three quarters of the screen's height) with the chat column beside it.
//! The game draws in a surface of its own over a widget of the window's
//! (a Wayland subsurface, an X11 child window: wc3-run's
//! `host/embed_linux.rs`); the widget's events given to the game (keys by
//! their evdev codes as Windows' virtual keys); GTK's events taken at the
//! game's pumps (the main context's iterations, on the main thread).

use super::common::{self, PAGES, Page, ROWS, Who};
use crate::lobby::{Hosted, Lobby, MapQuery, Room, SiteMap};
use crate::text::{Key, t};
use crate::{Settings, check, lobby_game, play, status};
use gtk::prelude::*;
use gtk4 as gtk;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The window's size, its columns' widths.
const W: i32 = 1200;
const H: i32 = 760;
const SIDE: i32 = 230;
const CHAT: i32 = 380;

/// A table: its view, the rows it shows (their indices as strings: the
/// cells are read from `cells` as they're bound).
struct Table {
    view: gtk::ColumnView,
    rows: gtk::StringList,
    selection: gtk::SingleSelection,
    cells: Rc<RefCell<Vec<Vec<String>>>>,
}

impl Table {
    fn new(columns: &[(&str, Key, i32)]) -> Table {
        let rows = gtk::StringList::new(&[]);
        let selection = gtk::SingleSelection::new(Some(rows.clone()));
        selection.set_autoselect(false);
        selection.set_can_unselect(true);
        let view = gtk::ColumnView::new(Some(selection.clone()));
        view.set_show_row_separators(true);
        view.set_reorderable(false);
        let cells: Rc<RefCell<Vec<Vec<String>>>> = Rc::default();
        for (i, (_, key, width)) in columns.iter().enumerate() {
            let factory = gtk::SignalListItemFactory::new();
            factory.connect_setup(|_, item| {
                let label = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
                item.downcast_ref::<gtk::ListItem>().unwrap().set_child(Some(&label));
            });
            let c = cells.clone();
            factory.connect_bind(move |_, item| {
                let item = item.downcast_ref::<gtk::ListItem>().unwrap();
                let row: usize = item.item().and_then(|o| o.downcast::<gtk::StringObject>().ok()).and_then(|s| s.string().parse().ok()).unwrap_or(usize::MAX);
                let text = c.borrow().get(row).and_then(|r| r.get(i).cloned()).unwrap_or_default();
                item.child().and_downcast::<gtk::Label>().unwrap().set_text(&text);
            });
            let column = gtk::ColumnViewColumn::new(Some(t(*key)), Some(factory));
            if i + 1 == columns.len() {
                column.set_expand(true);
            } else {
                column.set_fixed_width(*width + 16);
            }
            view.append_column(&column);
        }
        Table { view, rows, selection, cells }
    }

    /// Its rows made again (`cells`: a row's cells), `at` chosen.
    fn set(&self, cells: Vec<Vec<String>>, at: Option<usize>) {
        let n = cells.len();
        *self.cells.borrow_mut() = cells;
        let ids: Vec<String> = (0..n).map(|i| i.to_string()).collect();
        let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.rows.splice(0, self.rows.n_items(), &refs);
        self.choose(at);
    }

    fn choose(&self, at: Option<usize>) {
        self.selection.set_selected(at.filter(|&a| a < self.rows.n_items() as usize).map_or(gtk::INVALID_LIST_POSITION, |a| a as u32));
    }

    fn chosen(&self) -> Option<usize> {
        let i = self.selection.selected();
        (i != gtk::INVALID_LIST_POSITION).then_some(i as usize)
    }

    /// In a scrolled window with a frame.
    fn scrolled(&self) -> gtk::ScrolledWindow {
        let s = gtk::ScrolledWindow::builder().child(&self.view).vexpand(true).has_frame(true).build();
        s.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        s
    }
}

/// A drop-down's items made again only when they changed, `at` chosen.
fn items(d: &gtk::DropDown, items: &[String], at: Option<usize>) {
    let now: Vec<String> = d.model().map(|m| (0..m.n_items()).filter_map(|i| m.item(i).and_downcast::<gtk::StringObject>().map(|s| s.string().to_string())).collect()).unwrap_or_default();
    if now != items {
        let refs: Vec<&str> = items.iter().map(String::as_str).collect();
        d.set_model(Some(&gtk::StringList::new(&refs)));
    }
    d.set_selected(at.filter(|&a| a < items.len()).map_or(gtk::INVALID_LIST_POSITION, |a| a as u32));
}

fn chosen(d: &gtk::DropDown) -> Option<usize> {
    let i = d.selected();
    (i != gtk::INVALID_LIST_POSITION).then_some(i as usize)
}

fn drop_down(list: &[String]) -> gtk::DropDown {
    let refs: Vec<&str> = list.iter().map(String::as_str).collect();
    gtk::DropDown::new(Some(gtk::StringList::new(&refs)), gtk::Expression::NONE)
}

/// A slot's row: its colour, and drop-downs.
struct Row {
    swatch: gtk::DrawingArea,
    rgba: Rc<Cell<(f64, f64, f64, f64)>>,
    who: gtk::DropDown,
    team: gtk::DropDown,
    color: gtk::DropDown,
    race: gtk::DropDown,
    handicap: gtk::DropDown,
    whos: RefCell<Vec<Who>>,
}

/// A map's card: its picture (the path, whether it's shown).
struct CardView {
    picture: gtk::Picture,
    path: String,
    shown: bool,
}

/// The cards' pictures' side, the map's page's.
const CARD_PICTURE: i32 = 150;
const MAP_PICTURE: i32 = 176;

/// A picture of the lobby's as a texture: its middle square (as the site's
/// cards crop theirs).
fn texture(p: &crate::lobby::Image) -> gtk::gdk::Texture {
    let side = p.width.min(p.height);
    let (x0, y0) = ((p.width - side) / 2, (p.height - side) / 2);
    let mut px = Vec::with_capacity((side * side * 4) as usize);
    for y in y0..y0 + side {
        let at = ((y * p.width + x0) * 4) as usize;
        px.extend_from_slice(&p.rgba[at..at + side as usize * 4]);
    }
    let bytes = gtk::glib::Bytes::from_owned(px);
    gtk::gdk::MemoryTexture::new(side as i32, side as i32, gtk::gdk::MemoryFormat::R8g8b8a8, &bytes, side as usize * 4).upcast()
}

/// A picture's place, `side` square: it lies over a box of that size, as
/// alone it asks for its image's own size (and a card grows with it).
fn picture(side: i32) -> (gtk::Overlay, gtk::Picture) {
    let place = gtk::Box::builder().width_request(side).height_request(side).build();
    let over = gtk::Overlay::builder().child(&place).overflow(gtk::Overflow::Hidden).build();
    over.add_css_class("picture");
    let picture = gtk::Picture::builder().can_shrink(true).build();
    over.add_overlay(&picture);
    (over, picture)
}

/// The cards', the badge's, the pictures' and what's going on's looks.
const CSS: &str = "
.card { border-radius: 10px; padding: 6px; background: alpha(currentColor, 0.06); }
.card:hover { background: alpha(currentColor, 0.12); }
.picture { border-radius: 8px; background: alpha(currentColor, 0.10); }
.badge { background: rgba(0, 0, 0, 0.55); color: white; border-radius: 5px; padding: 1px 6px; font-weight: bold; font-size: smaller; }
.going-on { font-weight: bold; color: @theme_selected_bg_color; }
";

struct Ui {
    window: gtk::ApplicationWindow,
    columns: gtk::Box,
    chat_column: gtk::Box,
    /// The game's place, while it runs.
    game_area: RefCell<Option<gtk::DrawingArea>>,
    settings: RefCell<Settings>,
    lobby: Lobby,
    /// Set while the window draws: its own changes aren't sent.
    drawing: Cell<bool>,
    // The side.
    user: gtk::Label,
    sign_in: gtk::Button,
    menu: gtk::ListBox,
    said: gtk::Label,
    /// The strip over the side and the pages: the version, its update.
    version: gtk::Label,
    update: gtk::Button,
    pages: gtk::Stack,
    // Games.
    search: gtk::SearchEntry,
    filters: gtk::Button,
    filter_row: gtk::Box,
    players: gtk::DropDown,
    layout: gtk::DropDown,
    hosted: gtk::Switch,
    hide: gtk::DropDown,
    hidden_said: gtk::Label,
    tag_names: RefCell<Vec<String>>,
    map_list: RefCell<Vec<SiteMap>>,
    all_games: RefCell<Vec<Hosted>>,
    maps_answered: Cell<u64>,
    /// The maps' list (search, filters, cards) and a map's page: one shown.
    browse: gtk::Box,
    grid: gtk::FlowBox,
    no_maps: gtk::Label,
    cards: RefCell<Vec<CardView>>,
    cards_drawn: RefCell<Vec<common::Card>>,
    /// The map chosen (its post): its page shown.
    chosen: RefCell<Option<String>>,
    map_view: gtk::Box,
    map_title: gtk::Label,
    map_facts: gtk::Label,
    map_text: gtk::Label,
    map_image: gtk::Picture,
    /// The picture the map's page shows (its path), none yet.
    map_image_of: RefCell<Option<String>>,
    quick_about: gtk::Label,
    host_about: gtk::Label,
    map_said: gtk::Label,
    map_games: gtk::Label,
    games: Table,
    game_list: RefCell<Vec<Hosted>>,
    join: gtk::Button,
    quick: gtk::Button,
    host: gtk::Button,
    // Lobby.
    room: gtk::Label,
    room_map: gtk::Label,
    not_in: gtk::Label,
    rows: Vec<Row>,
    start: gtk::Button,
    leave: gtk::Button,
    room_drawn: RefCell<Option<Room>>,
    joined_drawn: RefCell<Option<String>>,
    // Warcraft III.
    path: gtk::Label,
    status: gtk::Label,
    play: gtk::Button,
    // The chat.
    chat_rooms: gtk::DropDown,
    room_ids: RefCell<Vec<String>>,
    chat_log: gtk::TextView,
    chat_scroll: gtk::ScrolledWindow,
    chat: gtk::Entry,
    chat_drawn: RefCell<(String, usize, String)>,
    drawn: Cell<u64>,
    // Reports.
    report_list: gtk::ListBox,
    report_text: gtk::TextView,
    reports: RefCell<Vec<crate::report::Report>>,
}

impl Ui {
    /// Graphics setting `at` chosen as `i`: kept.
    fn graphics_chosen(&self, at: usize, i: usize) {
        let mut s = self.settings.borrow_mut();
        crate::graphics::choose(&mut s.graphics, at, i);
        if let Err(e) = s.save() {
            self.said.set_text(&e.to_string());
        }
    }

    fn show_page(&self, page: Page) {
        self.pages.set_visible_child_name(&format!("{page:?}"));
        if page == Page::Reports {
            self.draw_reports();
        }
        if let Some(row) = self.menu.row_at_index(page.index() as i32) {
            let was = self.drawing.replace(true);
            self.menu.select_row(Some(&row));
            self.drawing.set(was);
        }
    }

    /// The reports listed again (the newest chosen), its text shown.
    fn draw_reports(&self) {
        while let Some(row) = self.report_list.row_at_index(0) {
            self.report_list.remove(&row);
        }
        let all = crate::report::list();
        for r in &all {
            self.report_list.append(&gtk::Label::builder().label(&r.title).xalign(0.0).margin_top(4).margin_bottom(4).margin_start(6).build());
        }
        let empty = all.is_empty();
        *self.reports.borrow_mut() = all;
        if empty {
            self.report_text.buffer().set_text(t(Key::NoReports));
        } else if let Some(row) = self.report_list.row_at_index(0) {
            self.report_list.select_row(Some(&row));
        }
    }

    /// The folder, what's there, whether Play can.
    fn show(&self) {
        let game = self.settings.borrow().game.clone();
        self.path.set_text(&game.as_deref().map(|g| g.display().to_string()).unwrap_or_default());
        let (said, ready) = status(game.as_deref());
        self.status.set_text(&said);
        self.play.set_sensitive(ready);
    }

    /// The search, a filter or the hosted switch changed: the maps asked again.
    fn search(&self) {
        let at = |d: &gtk::DropDown, list: &[&str]| chosen(d).and_then(|i| list.get(i)).copied().unwrap_or("").to_string();
        let q = MapQuery { q: self.search.text().to_string(), players: at(&self.players, &common::PLAYERS), layout: at(&self.layout, &common::LAYOUTS), hosted: self.hosted.is_active(), hide: self.settings.borrow().hide.clone() };
        let on = !q.players.is_empty() || !q.layout.is_empty() || !q.hide.is_empty();
        self.filters.set_label(&common::filters_title(on));
        self.lobby.ask_maps(q);
    }

    /// The map chosen (its page shown), as listed.
    fn chosen_map(&self) -> Option<SiteMap> {
        let post = self.chosen.borrow().clone()?;
        self.map_list.borrow().iter().find(|m| m.post == post).cloned()
    }

    /// A map's page shown (none: the maps).
    fn choose_map(&self, post: Option<String>) {
        *self.chosen.borrow_mut() = post.clone();
        *self.map_image_of.borrow_mut() = None;
        self.map_view.set_visible(post.is_some());
        self.browse.set_visible(post.is_none());
        self.draw_map(&self.lobby.view());
    }

    /// Play (`quick`) or Host: the chosen map's lobby.
    fn host_chosen(&self, quick: bool) {
        if let Some(m) = self.chosen_map() {
            let (dir, play) = lobby_game();
            self.lobby.host(&m.file, quick, dir, play);
        }
    }

    /// The maps' cards made again (the list or its games changed);
    /// with none, why.
    fn draw_cards(self: &Rc<Self>) {
        let cards = common::cards(&self.map_list.borrow(), &self.all_games.borrow());
        let asked = common::Asked {
            words: !self.search.text().trim().is_empty(),
            filtered: chosen(&self.players).unwrap_or(0) > 0 || chosen(&self.layout).unwrap_or(0) > 0 || !self.settings.borrow().hide.is_empty(),
            hosted: self.hosted.is_active(),
        };
        let none = common::no_maps(cards.len(), self.maps_answered.get() > 0, &asked);
        self.no_maps.set_text(&none);
        self.no_maps.set_visible(!none.is_empty());
        if *self.cards_drawn.borrow() == cards {
            return;
        }
        *self.cards_drawn.borrow_mut() = cards.clone();
        while let Some(c) = self.grid.first_child() {
            self.grid.remove(&c);
        }
        let mut views = Vec::new();
        for c in &cards {
            let (over, picture) = picture(CARD_PICTURE);
            over.set_halign(gtk::Align::Center);
            let badge = gtk::Label::builder().label(common::badge(c)).halign(gtk::Align::Start).valign(gtk::Align::Start).margin_start(6).margin_top(6).build();
            badge.add_css_class("badge");
            over.add_overlay(&badge);
            // The words as wide as the picture at most (cut).
            let title = gtk::Label::builder().label(&c.title).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).build();
            title.add_css_class("heading");
            let sub = gtk::Label::builder().label(&c.sub).ellipsize(gtk::pango::EllipsizeMode::End).max_width_chars(1).build();
            sub.add_css_class("dim-label");
            sub.add_css_class("caption");
            let inside = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
            inside.append(&over);
            inside.append(&title);
            inside.append(&sub);
            // Its name the title (the tooltip: drive.rs presses it by it).
            let b = gtk::Button::builder().child(&inside).has_frame(false).tooltip_text(&c.title).halign(gtk::Align::Center).build();
            b.add_css_class("card");
            let (u, post) = (Rc::downgrade(self), c.post.clone());
            b.connect_clicked(move |_| {
                if let Some(u) = u.upgrade() {
                    u.choose_map(Some(post.clone()));
                }
            });
            self.grid.insert(&b, -1);
            views.push(CardView { picture, path: c.picture.clone(), shown: false });
        }
        *self.cards.borrow_mut() = views;
        self.draw_pictures();
    }

    /// The pictures come: each card's put on it, the map's page's.
    fn draw_pictures(&self) {
        for c in self.cards.borrow_mut().iter_mut().filter(|c| !c.shown) {
            if let Some(p) = self.lobby.picture(&c.path) {
                c.picture.set_paintable(Some(&texture(&p)));
                c.shown = true;
            }
        }
        if let Some(m) = self.chosen_map()
            && self.map_image_of.borrow().as_deref() != Some(m.preview.as_str())
        {
            let p = self.lobby.picture(&m.preview);
            if p.is_some() || m.preview.is_empty() {
                *self.map_image_of.borrow_mut() = Some(m.preview.clone());
            }
            self.map_image.set_paintable(p.map(|p| texture(&p)).as_ref());
        }
    }

    /// The lobby as it is now, if it changed.
    fn draw(self: &Rc<Self>) {
        let v = self.lobby.view();
        if v.version == self.drawn.get() && v.version != 0 {
            return;
        }
        self.drawn.set(v.version);
        if *self.joined_drawn.borrow() != v.joined {
            *self.joined_drawn.borrow_mut() = v.joined.clone();
            if v.joined.is_some() {
                self.show_page(Page::Lobby);
            }
        }
        let was = self.drawing.replace(true);
        let maps_changed = *self.map_list.borrow() != v.maps || *self.all_games.borrow() != v.games;
        let answered = v.maps_answered != self.maps_answered.replace(v.maps_answered);
        if maps_changed || answered {
            *self.map_list.borrow_mut() = v.maps.clone();
            *self.all_games.borrow_mut() = v.games.clone();
            self.draw_cards();
        }
        self.draw_pictures();
        self.draw_map(&v);
        self.draw_room(v.room.as_ref());
        self.draw_chat(&v);
        self.said.set_text(&v.said);
        let text = v.update.text();
        self.version.set_text(&text);
        self.version.set_tooltip_text(Some(&text));
        let (title, can) = v.update.button();
        self.update.set_label(title);
        self.update.set_sensitive(can);
        self.drawing.set(was);
    }

    /// The chosen map's page: its words, what's going on, its games; the
    /// buttons, the chat's rooms.
    fn draw_map(&self, v: &crate::lobby::View) {
        let was = self.drawing.replace(true);
        let map = self.chosen_map();
        match &map {
            Some(m) => {
                let games = v.games.iter().filter(|g| g.post == m.post).count();
                let p = common::map_page(m, games);
                let set = |l: &gtk::Label, s: &str| {
                    if l.text() != s {
                        l.set_text(s);
                    }
                };
                set(&self.map_title, &p.title);
                set(&self.map_facts, &p.facts);
                set(&self.map_text, &p.description);
                set(&self.quick_about, &p.quick_about);
                set(&self.host_about, &p.host_about);
                set(&self.map_games, &p.games_said);
                set(&self.map_said, &v.said);
                self.map_said.set_visible(!v.said.is_empty());
                self.draw_pictures();
            }
            // Gone from the list (searched away): the maps again.
            None if self.chosen.borrow().is_some() && !v.maps.is_empty() => {
                *self.chosen.borrow_mut() = None;
                self.map_view.set_visible(false);
                self.browse.set_visible(true);
            }
            None => {}
        }
        let chosen_game = self.games.chosen().and_then(|i| self.game_list.borrow().get(i).map(|g| g.id.clone()));
        let (list, at) = common::map_games(v, map.as_ref().map(|m| m.post.as_str()), chosen_game.as_deref());
        if *self.game_list.borrow() != list {
            self.games.set(list.iter().map(|g| common::GAME_COLUMNS.iter().map(|(c, ..)| common::game_cell(g, c)).collect()).collect(), at);
            *self.game_list.borrow_mut() = list;
        } else {
            self.games.choose(at);
        }
        self.buttons(v);
        self.draw_rooms(v);
        self.drawing.set(was);
    }

    fn buttons(&self, v: &crate::lobby::View) {
        let b = common::buttons(v, self.games.chosen().is_some(), !self.game_list.borrow().is_empty(), self.chosen_map().is_some());
        self.join.set_label(b.join);
        self.join.set_sensitive(b.join_enabled);
        self.join.set_visible(b.join_shown);
        self.host.set_sensitive(b.host_enabled);
        self.quick.set_sensitive(b.quick_enabled);
        self.start.set_sensitive(b.start_enabled);
        self.leave.set_visible(b.leave_shown);
        self.games.view.set_sensitive(b.games_enabled);
        self.user.set_text(&b.user);
        self.sign_in.set_label(b.sign_in);
    }

    fn draw_rooms(&self, v: &crate::lobby::View) {
        let r = common::rooms(v, self.chosen_map().as_ref(), &self.room_ids.borrow());
        let was = self.drawing.replace(true);
        items(&self.chat_rooms, &r.titles, Some(r.shown));
        self.drawing.set(was);
        *self.room_ids.borrow_mut() = r.ids.clone();
        self.lobby.chat_rooms(&r.ids, &r.ids[r.shown]);
    }

    fn draw_chat(&self, v: &crate::lobby::View) {
        let now = common::chat_key(v);
        if *self.chat_drawn.borrow() == now {
            return;
        }
        *self.chat_drawn.borrow_mut() = now;
        self.chat_log.buffer().set_text(&common::chat_lines(v).join("\n"));
        // The last line in view, once the text's laid out.
        let scroll = self.chat_scroll.clone();
        gtk::glib::idle_add_local_once(move || {
            let a = scroll.vadjustment();
            a.set_value(a.upper() - a.page_size());
        });
    }

    fn draw_room(&self, room: Option<&Room>) {
        if self.room_drawn.borrow().as_ref() == room {
            return;
        }
        *self.room_drawn.borrow_mut() = room.cloned();
        let (title, sub) = common::room_title(room);
        self.room.set_text(&title);
        self.room_map.set_text(&sub);
        self.not_in.set_visible(room.is_none());
        let slots = room.map(common::slot_rows).unwrap_or_default();
        for (i, row) in self.rows.iter().enumerate() {
            let slot = slots.get(i);
            let taken = slot.is_some_and(|s| s.taken);
            row.swatch.set_visible(slot.is_some());
            row.who.set_visible(slot.is_some());
            for d in [&row.team, &row.color, &row.race, &row.handicap] {
                d.set_visible(taken);
            }
            let Some(s) = slot else { continue };
            let choose = |d: &gtk::DropDown, c: &common::Choice| {
                items(d, &c.items, c.at);
                d.set_sensitive(c.enabled);
            };
            choose(&row.who, &s.who);
            *row.whos.borrow_mut() = s.whos.clone();
            let (r, g, b) = s.rgb;
            row.rgba.set((r as f64 / 255.0, g as f64 / 255.0, b as f64 / 255.0, if taken { 1.0 } else { 0.35 }));
            row.swatch.queue_draw();
            if taken {
                choose(&row.team, &s.team);
                choose(&row.color, &s.color);
                choose(&row.race, &s.race);
                choose(&row.handicap, &s.handicap);
            }
        }
    }

    /// The hidden sets: the drop-down's items (its title chosen), the line.
    fn draw_hidden(&self) {
        let sets = self.settings.borrow().hide.clone();
        let was = self.drawing.replace(true);
        items(&self.hide, &common::hide_items(&sets), Some(0));
        self.drawing.set(was);
        let said = common::hidden_said(&sets);
        self.hidden_said.set_text(&said);
        self.hidden_said.set_tooltip_text(Some(&said));
    }
}

/// A new set of tags to hide: typed (the site's tags offered), each checked
/// on the site (one it hasn't: said, typed again), kept in the settings.
fn new_set(ui: &Rc<Ui>) {
    if ui.tag_names.borrow().is_empty()
        && let Ok(names) = crate::lobby::tags()
    {
        *ui.tag_names.borrow_mut() = names;
    }
    let dialog = gtk::Dialog::with_buttons(Some(t(Key::HideTags)), Some(&ui.window), gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT, &[(t(Key::Cancel), gtk::ResponseType::Cancel), (t(Key::Ok), gtk::ResponseType::Accept)]);
    dialog.set_default_response(gtk::ResponseType::Accept);
    let area = dialog.content_area();
    area.set_spacing(10);
    area.set_margin_top(14);
    area.set_margin_bottom(10);
    area.set_margin_start(14);
    area.set_margin_end(14);
    let about = gtk::Label::builder().label(t(Key::HideTagsAbout)).wrap(true).xalign(0.0).max_width_chars(48).build();
    let note = gtk::Label::builder().wrap(true).xalign(0.0).build();
    note.add_css_class("error");
    let entry = gtk::Entry::builder().activates_default(true).width_chars(40).build();
    // The site's tags offered as the last one's typed: a list under the
    // field, a click puts it in.
    let offered = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::None).build();
    offered.add_css_class("boxed-list");
    let all = ui.tag_names.borrow().clone();
    let o2 = offered.clone();
    let e2 = entry.clone();
    entry.connect_changed(move |e| {
        while let Some(c) = o2.first_child() {
            o2.remove(&c);
        }
        let text = e.text().to_string();
        let part = text.rsplit(',').next().unwrap_or("").trim().to_string();
        if part.trim_start_matches('#').is_empty() {
            return;
        }
        for name in common::completions(&all, &part).into_iter().take(6) {
            let b = gtk::Button::builder().label(format!("#{name}")).has_frame(false).halign(gtk::Align::Start).build();
            let e3 = e2.clone();
            b.connect_clicked(move |_| {
                let text = e3.text().to_string();
                let head = text.rfind(',').map_or(String::new(), |i| format!("{}, ", text[..i].trim_end()));
                e3.set_text(&format!("{head}{name}, "));
                e3.set_position(-1);
                e3.grab_focus();
            });
            o2.append(&b);
        }
    });
    area.append(&about);
    area.append(&entry);
    area.append(&offered);
    area.append(&note);
    let u = ui.clone();
    dialog.connect_response(move |d, response| {
        if response != gtk::ResponseType::Accept {
            return d.destroy();
        }
        match common::typed_set(&entry.text()) {
            Ok(None) => d.destroy(),
            Err(e) => note.set_text(&e),
            Ok(Some(set)) => {
                common::add_set(&mut u.settings.borrow_mut(), set);
                u.draw_hidden();
                u.search();
                d.destroy();
            }
        }
    });
    dialog.present();
}

/// A row of the menu: the page's icon and name.
fn menu_row(page: Page) -> gtk::ListBoxRow {
    let icon = match page {
        Page::Games => "input-gaming-symbolic",
        Page::Lobby => "system-users-symbolic",
        Page::Game => "media-playback-start-symbolic",
        Page::Settings => "emblem-system-symbolic",
        Page::Reports => "text-x-generic-symbolic",
    };
    let b = gtk::Box::builder().spacing(10).margin_top(7).margin_bottom(7).margin_start(8).build();
    b.append(&gtk::Image::from_icon_name(icon));
    b.append(&gtk::Label::new(Some(page.title())));
    gtk::ListBoxRow::builder().child(&b).build()
}

fn heading(text: &str) -> gtk::Label {
    let l = gtk::Label::builder().label(text).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    l.add_css_class("title-1");
    l
}

/// A screen's size in the window's pixels (a Full HD one scaled by 2 is 960
/// by 540).
fn screen_size(m: &gtk::gdk::Monitor) -> (i32, i32) {
    let g = m.geometry();
    let by = if whole_screens(&m.display()) { m.scale_factor().max(1) } else { 1 };
    (g.width() / by, g.height() / by)
}

/// Whether the desktop gives its screens in their own pixels, scaled or not:
/// GNOME on Wayland without fractional scaling does (its `layout-mode` 2).
fn whole_screens(display: &gtk::gdk::Display) -> bool {
    static WHOLE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    let wayland = display.type_().name().contains("Wayland");
    *WHOLE.get_or_init(|| {
        use gtk::gio;
        let ask = || {
            let bus = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE).ok()?;
            let name = "org.gnome.Mutter.DisplayConfig";
            let state = bus.call_sync(Some(name), "/org/gnome/Mutter/DisplayConfig", name, "GetCurrentState", None, None, gio::DBusCallFlags::NO_AUTO_START, 1000, gio::Cancellable::NONE).ok()?;
            gtk::glib::VariantDict::new(Some(&state.try_child_value(3)?)).lookup::<u32>("layout-mode").ok()?
        };
        wayland && ask() == Some(2)
    })
}

/// The side's and the chat's widths in a window `w` wide: theirs at W, less
/// in a narrower one (the pages take the rest).
fn column_widths(w: i32) -> (i32, i32) {
    let k = (w as f64 / W as f64).min(1.0);
    (((SIDE as f64 * k) as i32).max(170), ((CHAT as f64 * k) as i32).max(230))
}

/// A column that scrolls where the window is too small for it, so the
/// window can be as small as the screen wants.
fn scrolling(c: &impl IsA<gtk::Widget>) -> gtk::ScrolledWindow {
    gtk::ScrolledWindow::builder().child(c).hscrollbar_policy(gtk::PolicyType::Automatic).vscrollbar_policy(gtk::PolicyType::Automatic).build()
}

fn page_box() -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(20).margin_bottom(16).margin_start(24).margin_end(24).build()
}

fn build(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder().application(app).title(t(Key::Title)).build();
    // W by H, less where the screen is smaller: of several, what fits
    // them all (which one it opens on isn't known).
    let (mut w, mut h) = (W, H);
    let monitors = gtk::prelude::WidgetExt::display(&window).monitors();
    for m in (0..monitors.n_items()).filter_map(|i| monitors.item(i).and_downcast::<gtk::gdk::Monitor>()) {
        let (mw, mh) = screen_size(&m);
        if mw > 0 && mh > 0 {
            (w, h) = (w.min(mw * 94 / 100), h.min(mh * 84 / 100));
        }
    }
    window.set_default_size(w, h);
    let (side_width, chat_width) = column_widths(w);
    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 0);

    // The side: the user, Sign in (out), the menu, what was done last.
    let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).width_request(side_width).margin_top(20).margin_bottom(12).margin_start(12).margin_end(12).build();
    let user = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).margin_start(6).build();
    user.add_css_class("heading");
    let sign_in = gtk::Button::with_label(t(Key::SignIn));
    let menu = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    menu.add_css_class("navigation-sidebar");
    for p in PAGES {
        menu.append(&menu_row(p));
    }
    let said = gtk::Label::builder().xalign(0.0).yalign(1.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).vexpand(true).valign(gtk::Align::End).build();
    said.add_css_class("dim-label");
    said.add_css_class("caption");
    side.append(&user);
    side.append(&sign_in);
    side.append(&menu);
    side.append(&said);
    let side_scroll = scrolling(&side);
    side_scroll.set_hscrollbar_policy(gtk::PolicyType::Never);
    // Over the side and the pages the header; those side by side; under
    // them the strip: the version, its update.
    let header = gtk::Label::builder().label(t(Key::Header)).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).margin_top(10).margin_bottom(10).margin_start(18).margin_end(24).build();
    header.add_css_class("heading");
    let bar = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).margin_top(6).margin_bottom(6).margin_start(18).margin_end(24).build();
    let version = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    version.add_css_class("dim-label");
    let update = gtk::Button::with_label(t(Key::UpdateCheck));
    bar.append(&version);
    bar.append(&update);
    let both = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).vexpand(true).build();
    both.append(&side_scroll);
    both.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    let left = gtk::Box::new(gtk::Orientation::Vertical, 0);
    left.append(&header);
    left.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    left.append(&both);
    left.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    left.append(&bar);

    // The pages.
    let pages = gtk::Stack::builder().hexpand(true).build();
    pages.set_transition_type(gtk::StackTransitionType::None);

    // Games: the site's maps (searched, filtered, the hosted only) as
    // cards; a map's page: Play, Host, its games to join.
    let css = gtk::CssProvider::new();
    css.load_from_data(CSS);
    gtk::style_context_add_provider_for_display(&gtk::prelude::WidgetExt::display(&window), &css, gtk::STYLE_PROVIDER_PRIORITY_APPLICATION);
    super::gtk_theme::install(&window);
    let games_page = page_box();
    let browse = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).vexpand(true).build();
    games_page.append(&browse);
    browse.append(&heading(Page::Games.title()));
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let search = gtk::SearchEntry::builder().placeholder_text(t(Key::SearchMaps)).width_chars(6).max_width_chars(26).hexpand(true).build();
    let filters = gtk::Button::with_label(t(Key::Filters));
    let hosted = gtk::Switch::builder().valign(gtk::Align::Center).build();
    bar.append(&search);
    bar.append(&filters);
    bar.append(&hosted);
    // Cut, not the page wider, in a narrow window.
    bar.append(&gtk::Label::builder().label(t(Key::HostedOnly)).ellipsize(gtk::pango::EllipsizeMode::End).build());
    browse.append(&bar);
    let filter_row = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).visible(false).build();
    let choices = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let players = drop_down(&common::players_items());
    let layout = drop_down(&common::layout_items());
    choices.append(&gtk::Label::new(Some(t(Key::ColPlayers))));
    choices.append(&players);
    choices.append(&gtk::Label::builder().label(t(Key::ColType)).margin_start(16).build());
    choices.append(&layout);
    let hiding = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let hide = drop_down(&common::hide_items(&[]));
    let hidden_said = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).hexpand(true).build();
    hidden_said.add_css_class("dim-label");
    hiding.append(&hide);
    hiding.append(&hidden_said);
    filter_row.append(&choices);
    filter_row.append(&hiding);
    browse.append(&filter_row);
    let no_maps = gtk::Label::builder().xalign(0.0).wrap(true).visible(false).build();
    no_maps.add_css_class("dim-label");
    browse.append(&no_maps);
    // The cards: tiles from the left, as many in a row as the window has
    // room for (made as the maps come).
    let cards_grid = gtk::FlowBox::builder().homogeneous(true).min_children_per_line(1).max_children_per_line(24).selection_mode(gtk::SelectionMode::None).row_spacing(12).column_spacing(12).halign(gtk::Align::Start).valign(gtk::Align::Start).build();
    browse.append(&gtk::ScrolledWindow::builder().child(&cards_grid).vexpand(true).hscrollbar_policy(gtk::PolicyType::Never).build());

    // A map's page: back, its name, what it is, its picture and
    // description; Play, Host and what they do; what's going on; its
    // games, Join.
    let map_view = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).vexpand(true).visible(false).build();
    games_page.append(&map_view);
    let back = gtk::Button::builder().label(t(Key::Back)).halign(gtk::Align::Start).has_frame(false).build();
    map_view.append(&back);
    let map_title = heading("");
    map_view.append(&map_title);
    let map_facts = gtk::Label::builder().xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build();
    map_facts.add_css_class("dim-label");
    map_view.append(&map_facts);
    let about = gtk::Box::new(gtk::Orientation::Horizontal, 14);
    let (framed, map_image) = picture(MAP_PICTURE);
    framed.set_valign(gtk::Align::Start);
    let map_text = gtk::Label::builder().xalign(0.0).yalign(0.0).valign(gtk::Align::Start).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).lines(10).ellipsize(gtk::pango::EllipsizeMode::End).hexpand(true).width_chars(10).max_width_chars(60).selectable(true).build();
    about.append(&framed);
    about.append(&map_text);
    map_view.append(&about);
    let action = |key: Key, height: i32| {
        let row = gtk::Box::builder().spacing(14).margin_top(4).build();
        let b = gtk::Button::builder().label(t(key)).width_request(170).height_request(height).valign(gtk::Align::Center).build();
        let l = gtk::Label::builder().xalign(0.0).wrap(true).hexpand(true).width_chars(10).max_width_chars(60).valign(gtk::Align::Center).build();
        l.add_css_class("caption");
        row.append(&b);
        row.append(&l);
        map_view.append(&row);
        (b, l)
    };
    let (quick, quick_about) = action(Key::Play, 40);
    quick.add_css_class("suggested-action");
    let (host, host_about) = action(Key::Host, 34);
    let map_said = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).width_chars(10).max_width_chars(60).selectable(true).margin_top(6).build();
    map_said.add_css_class("going-on");
    map_view.append(&map_said);
    let map_games = gtk::Label::builder().xalign(0.0).wrap(true).width_chars(10).build();
    map_games.add_css_class("heading");
    map_view.append(&map_games);
    let games = Table::new(&common::GAME_COLUMNS);
    let games_scroll = games.scrolled();
    games_scroll.set_height_request(130);
    map_view.append(&games_scroll);
    let join = gtk::Button::builder().label(t(Key::Join)).width_request(120).halign(gtk::Align::End).build();
    map_view.append(&join);
    pages.add_named(&scrolling(&games_page), Some(&format!("{:?}", Page::Games)));

    // Lobby: the joined game's name, its map (the countdown), a row a slot.
    let lobby_page = page_box();
    let room = heading("");
    let room_map = gtk::Label::builder().xalign(0.0).build();
    room_map.add_css_class("dim-label");
    let not_in = gtk::Label::builder().label(t(Key::NotInGame)).xalign(0.0).wrap(true).build();
    lobby_page.append(&room);
    lobby_page.append(&room_map);
    lobby_page.append(&not_in);
    let grid = gtk::Grid::builder().row_spacing(4).column_spacing(6).vexpand(true).valign(gtk::Align::Start).build();
    let mut rows = Vec::new();
    for i in 0..ROWS {
        let rgba: Rc<Cell<(f64, f64, f64, f64)>> = Rc::new(Cell::new((0.0, 0.0, 0.0, 0.0)));
        let swatch = gtk::DrawingArea::builder().content_width(14).content_height(16).valign(gtk::Align::Center).visible(false).build();
        let c = rgba.clone();
        swatch.set_draw_func(move |_, cr, w, h| {
            let (r, g, b, a) = c.get();
            cr.set_source_rgba(r, g, b, a);
            cr.rectangle(0.0, 0.0, w as f64, h as f64);
            let _ = cr.fill();
        });
        let dd = |width: i32| gtk::DropDown::builder().width_request(width).visible(false).build();
        let row = Row { swatch, rgba, who: dd(180), team: dd(110), color: dd(120), race: dd(120), handicap: dd(80), whos: RefCell::new(Vec::new()) };
        let r = i as i32;
        grid.attach(&row.swatch, 0, r, 1, 1);
        grid.attach(&row.who, 1, r, 1, 1);
        grid.attach(&row.team, 2, r, 1, 1);
        grid.attach(&row.color, 3, r, 1, 1);
        grid.attach(&row.race, 4, r, 1, 1);
        grid.attach(&row.handicap, 5, r, 1, 1);
        rows.push(row);
    }
    lobby_page.append(&grid);
    let lobby_buttons = gtk::Box::builder().spacing(10).halign(gtk::Align::End).build();
    let leave = gtk::Button::builder().label(t(Key::Leave)).width_request(120).build();
    let start = gtk::Button::builder().label(t(Key::Start)).width_request(120).build();
    start.add_css_class("suggested-action");
    lobby_buttons.append(&leave);
    lobby_buttons.append(&start);
    lobby_page.append(&lobby_buttons);
    pages.add_named(&scrolling(&lobby_page), Some(&format!("{:?}", Page::Lobby)));

    // Warcraft III: the folder, what's there, Play.
    let game_page = page_box();
    game_page.append(&heading(t(Key::MenuGame)));
    game_page.append(&gtk::Label::builder().label(t(Key::Folder)).xalign(0.0).build());
    let path = gtk::Label::builder().xalign(0.0).selectable(true).ellipsize(gtk::pango::EllipsizeMode::Middle).build();
    game_page.append(&path);
    let choose = gtk::Button::builder().label(t(Key::Choose)).halign(gtk::Align::Start).width_request(130).build();
    game_page.append(&choose);
    let status_label = gtk::Label::builder().xalign(0.0).wrap(true).build();
    game_page.append(&status_label);
    let play_button = gtk::Button::builder().label(t(Key::Play)).halign(gtk::Align::Start).width_request(130).build();
    play_button.add_css_class("suggested-action");
    game_page.append(&play_button);
    pages.add_named(&scrolling(&game_page), Some(&format!("{:?}", Page::Game)));

    // Settings: the game's graphics (graphics.rs), a row each.
    let settings_page = page_box();
    settings_page.append(&heading(t(Key::MenuSettings)));
    let note = gtk::Label::builder().label(t(Key::SettingsNote)).xalign(0.0).wrap(true).build();
    note.add_css_class("dim-label");
    settings_page.append(&note);
    let graphics_grid = gtk::Grid::builder().row_spacing(10).column_spacing(16).margin_top(8).build();
    let kept = Settings::load().graphics;
    let mut switches = Vec::new();
    let mut choices = Vec::new();
    for (at, g) in crate::graphics::SETTINGS.iter().enumerate() {
        let shown = crate::graphics::shown(&kept, at);
        match g.kind {
            crate::graphics::Kind::Switch => {
                let c = gtk::CheckButton::builder().label(crate::graphics::words(g.title)).active(shown == 1).build();
                graphics_grid.attach(&c, 0, at as i32, 2, 1);
                switches.push((at, c));
            }
            crate::graphics::Kind::Choice(_) => {
                graphics_grid.attach(&gtk::Label::builder().label(crate::graphics::words(g.title)).xalign(0.0).build(), 0, at as i32, 1, 1);
                let d = drop_down(&g.choices().iter().map(|c| c.to_string()).collect::<Vec<_>>());
                d.set_selected(shown as u32);
                d.set_width_request(220);
                graphics_grid.attach(&d, 1, at as i32, 1, 1);
                choices.push((at, d));
            }
        }
    }
    settings_page.append(&graphics_grid);
    // The launcher's colours to the site (colors.rs).
    let colors_to_site = gtk::CheckButton::builder().label(t(Key::ColorsToSite)).active(Settings::load().colors_to_site).margin_top(16).build();
    settings_page.append(&colors_to_site);
    let about = gtk::Label::builder().label(t(Key::ColorsToSiteAbout)).xalign(0.0).wrap(true).margin_start(28).build();
    about.add_css_class("dim-label");
    settings_page.append(&about);
    pages.add_named(&scrolling(&settings_page), Some(&format!("{:?}", Page::Settings)));

    // Reports: each run of the game's (report.rs), its text, the folder.
    let reports_page = page_box();
    reports_page.append(&heading(t(Key::MenuReports)));
    let report_list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Single).build();
    reports_page.append(&gtk::ScrolledWindow::builder().child(&report_list).height_request(150).has_frame(true).build());
    let report_text = gtk::TextView::builder().editable(false).monospace(true).wrap_mode(gtk::WrapMode::WordChar).left_margin(6).right_margin(6).top_margin(6).bottom_margin(6).build();
    reports_page.append(&gtk::ScrolledWindow::builder().child(&report_text).vexpand(true).has_frame(true).build());
    let report_buttons = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let open_folder = gtk::Button::with_label(t(Key::OpenFolder));
    let copy_report = gtk::Button::with_label(t(Key::Copy));
    report_buttons.append(&open_folder);
    report_buttons.append(&copy_report);
    reports_page.append(&report_buttons);
    pages.add_named(&scrolling(&reports_page), Some(&format!("{:?}", Page::Reports)));
    both.append(&pages);
    columns.append(&left);
    columns.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    // The chat: its room, its lines, a line to say.
    let chat_column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).width_request(chat_width).margin_top(20).margin_bottom(16).margin_start(14).margin_end(14).build();
    let chat_rooms = drop_down(&[t(Key::ChatGlobal).to_string()]);
    let chat_log = gtk::TextView::builder().editable(false).cursor_visible(false).wrap_mode(gtk::WrapMode::WordChar).left_margin(6).right_margin(6).top_margin(6).bottom_margin(6).build();
    let chat_scroll = gtk::ScrolledWindow::builder().child(&chat_log).vexpand(true).has_frame(true).build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let chat = gtk::Entry::builder().hexpand(true).build();
    let say = gtk::Button::with_label(t(Key::Say));
    line.append(&chat);
    line.append(&say);
    // Over the rooms: whether the chat's beside the game (off: the game the whole window).
    let in_game = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let chat_in_game = gtk::Switch::builder().valign(gtk::Align::Center).active(Settings::load().chat_in_game).build();
    in_game.append(&chat_in_game);
    in_game.append(&gtk::Label::builder().label(t(Key::ChatInGame)).xalign(0.0).ellipsize(gtk::pango::EllipsizeMode::End).build());
    chat_column.append(&in_game);
    chat_column.append(&chat_rooms);
    chat_column.append(&chat_scroll);
    chat_column.append(&line);
    // (Its line's hexpand would be the column's too.)
    chat_column.set_hexpand(false);
    columns.append(&chat_column);
    window.set_child(Some(&columns));
    // The columns follow the window's width.
    let (s, c) = (side.clone(), chat_column.clone());
    let follow = move |w: i32| {
        let (side, chat) = column_widths(w);
        if s.width_request() != side || c.width_request() != chat {
            s.set_width_request(side);
            c.set_width_request(chat);
        }
    };
    let follow = Rc::new(follow);
    window.connect_realize(move |window| {
        let Some(surface) = window.surface() else { return };
        let (w, f) = (window.downgrade(), follow.clone());
        surface.connect_layout(move |_, _, _| {
            // After this layout: a width asked for in it would be lost.
            let (w, f) = (w.clone(), f.clone());
            gtk::glib::idle_add_local_once(move || {
                if let Some(w) = w.upgrade().filter(|w| w.width() > 0) {
                    f(w.width());
                }
            });
        });
    });

    let settings = Settings::load();
    let lobby = Lobby::start(settings.token.clone());
    crate::update::start(lobby.clone());
    let ui = Rc::new(Ui {
        window: window.clone(),
        columns: columns.clone(),
        chat_column: chat_column.clone(),
        game_area: RefCell::default(),
        settings: RefCell::new(settings),
        lobby,
        drawing: Cell::new(false),
        user,
        sign_in: sign_in.clone(),
        menu: menu.clone(),
        said,
        version,
        update: update.clone(),
        pages,
        search: search.clone(),
        filters: filters.clone(),
        filter_row: filter_row.clone(),
        players: players.clone(),
        layout: layout.clone(),
        hosted: hosted.clone(),
        hide: hide.clone(),
        hidden_said,
        tag_names: RefCell::default(),
        map_list: RefCell::default(),
        all_games: RefCell::default(),
        maps_answered: Cell::new(0),
        browse,
        grid: cards_grid,
        no_maps,
        cards: RefCell::default(),
        cards_drawn: RefCell::default(),
        chosen: RefCell::default(),
        map_view,
        map_title,
        map_facts,
        map_text,
        map_image,
        map_image_of: RefCell::default(),
        quick_about,
        host_about,
        map_said,
        map_games,
        games,
        game_list: RefCell::default(),
        join: join.clone(),
        quick: quick.clone(),
        host: host.clone(),
        room,
        room_map,
        not_in,
        rows,
        start: start.clone(),
        leave: leave.clone(),
        room_drawn: RefCell::new(Some(Room::default())),
        joined_drawn: RefCell::default(),
        path,
        status: status_label.clone(),
        report_list: report_list.clone(),
        report_text: report_text.clone(),
        reports: RefCell::new(Vec::new()),
        play: play_button.clone(),
        chat_rooms: chat_rooms.clone(),
        room_ids: RefCell::default(),
        chat_log,
        chat_scroll,
        chat: chat.clone(),
        chat_drawn: RefCell::default(),
        drawn: Cell::new(0),
    });

    // What's clicked.
    let u = ui.clone();
    menu.connect_row_selected(move |_, row| {
        if let Some(p) = row.and_then(|r| PAGES.get(r.index() as usize)) {
            u.pages.set_visible_child_name(&format!("{p:?}"));
            if *p == Page::Reports {
                u.draw_reports();
            }
        }
    });
    let u = ui.clone();
    report_list.connect_row_selected(move |_, row| {
        if let Some(r) = row.and_then(|r| u.reports.borrow().get(r.index() as usize).map(|r| r.path.clone())) {
            u.report_text.buffer().set_text(&crate::report::text(&r));
        }
    });
    let u = ui.clone();
    open_folder.connect_clicked(move |_| {
        let chosen = u.report_list.selected_row().and_then(|r| u.reports.borrow().get(r.index() as usize).map(|r| r.path.clone()));
        if let Err(e) = crate::report::show(chosen.as_deref()) {
            u.status.set_text(&e);
        }
    });
    let u = ui.clone();
    copy_report.connect_clicked(move |_| {
        let b = u.report_text.buffer();
        u.window.clipboard().set_text(&b.text(&b.start_iter(), &b.end_iter(), false));
        u.said.set_text(t(Key::Copied));
    });
    let u = ui.clone();
    sign_in.connect_clicked(move |_| if u.lobby.view().user.is_some() { u.lobby.sign_out() } else { u.lobby.sign_in() });
    let u = ui.clone();
    update.connect_clicked(move |_| crate::update::pressed(&u.lobby));
    let u = ui.clone();
    search.connect_search_changed(move |_| u.search());
    let u = ui.clone();
    filters.connect_clicked(move |_| u.filter_row.set_visible(!u.filter_row.is_visible()));
    for d in [&players, &layout] {
        let u = ui.clone();
        d.connect_selected_notify(move |_| {
            if !u.drawing.get() {
                u.search();
            }
        });
    }
    let u = ui.clone();
    hosted.connect_active_notify(move |_| u.search());
    for (at, c) in switches {
        let u = ui.clone();
        c.connect_toggled(move |c| u.graphics_chosen(at, usize::from(c.is_active())));
    }
    for (at, d) in choices {
        let u = ui.clone();
        d.connect_selected_notify(move |d| {
            if let Some(i) = chosen(d) {
                u.graphics_chosen(at, i);
            }
        });
    }
    let u = ui.clone();
    hide.connect_selected_notify(move |d| {
        if u.drawing.get() {
            return;
        }
        match chosen(d) {
            Some(1) => {
                u.draw_hidden();
                new_set(&u);
            }
            Some(n) if n >= 2 => {
                common::remove_set(&mut u.settings.borrow_mut(), n - 2);
                u.draw_hidden();
                u.search();
            }
            _ => {}
        }
    });
    let u = ui.clone();
    colors_to_site.connect_active_notify(move |s| {
        let mut kept = u.settings.borrow_mut();
        kept.colors_to_site = s.is_active();
        if let Err(e) = kept.save() {
            u.said.set_text(&e.to_string());
        }
    });
    let u = ui.clone();
    chat_in_game.connect_active_notify(move |s| {
        let mut kept = u.settings.borrow_mut();
        kept.chat_in_game = s.is_active();
        if let Err(e) = kept.save() {
            u.said.set_text(&e.to_string());
        }
    });
    let u = ui.clone();
    back.connect_clicked(move |_| u.choose_map(None));
    let u = ui.clone();
    ui.games.selection.connect_selected_notify(move |_| {
        if !u.drawing.get() {
            u.buttons(&u.lobby.view());
        }
    });
    let join_clicked = {
        let u = ui.clone();
        move || {
            if u.lobby.view().joined.is_some() {
                return u.lobby.leave();
            }
            if let Some(id) = u.games.chosen().and_then(|i| u.game_list.borrow().get(i).map(|g| g.id.clone())) {
                let (dir, play) = lobby_game();
                u.lobby.join(&id, dir, play);
            }
        }
    };
    let j2 = join_clicked.clone();
    ui.games.view.connect_activate(move |_, _| j2());
    join.connect_clicked(move |_| join_clicked());
    let u = ui.clone();
    host.connect_clicked(move |_| u.host_chosen(false));
    let u = ui.clone();
    quick.connect_clicked(move |_| u.host_chosen(true));
    let u = ui.clone();
    start.connect_clicked(move |_| u.lobby.start_mine());
    let u = ui.clone();
    leave.connect_clicked(move |_| u.lobby.leave());
    for (i, row) in ui.rows.iter().enumerate() {
        let u = ui.clone();
        row.who.connect_selected_notify(move |d| {
            if u.drawing.get() {
                return;
            }
            let who = chosen(d).and_then(|k| u.rows[i].whos.borrow().get(k).copied());
            *u.room_drawn.borrow_mut() = Some(Room::default());
            common::slot_who(&u.lobby, i, who);
        });
        for (d, what) in [(&row.team, "team"), (&row.color, "color"), (&row.race, "race"), (&row.handicap, "handicap")] {
            let u = ui.clone();
            d.connect_selected_notify(move |d| {
                if u.drawing.get() {
                    return;
                }
                if let Some(k) = chosen(d) {
                    // Drawn again from the site's answer (a choice refused put back).
                    *u.room_drawn.borrow_mut() = Some(Room::default());
                    u.lobby.set_slot(i, what, common::slot_value(what, k));
                }
            });
        }
    }
    let u = ui.clone();
    chat_rooms.connect_selected_notify(move |d| {
        if u.drawing.get() {
            return;
        }
        let ids = u.room_ids.borrow().clone();
        if let Some(room) = chosen(d).and_then(|i| ids.get(i)) {
            u.lobby.chat_rooms(&ids, room);
            u.drawn.set(0);
            u.draw();
        }
    });
    let u = ui.clone();
    let send = move || {
        u.lobby.chat_say(&u.chat.text());
        u.chat.set_text("");
        // In the game: the line said, the keys the game's again.
        if let Some(a) = u.game_area.borrow().as_ref() {
            a.grab_focus();
        }
    };
    let s2 = send.clone();
    say.connect_clicked(move |_| s2());
    chat.connect_activate(move |_| send());
    let (u, w) = (ui.clone(), window.clone());
    choose.connect_clicked(move |_| {
        // The desktop's own folder dialog (through its portal, where there is one).
        let dialog = gtk::FileChooserNative::new(Some(t(Key::Choose)), Some(&w), gtk::FileChooserAction::SelectFolder, None, None);
        dialog.set_modal(true);
        let u = u.clone();
        // Kept till it's answered: GTK takes no reference of its own to one
        // shown, and one let go is closed at once (GTK 4.6 without the
        // portal: the AppImage's; issue 1).
        let kept = RefCell::new(Some(dialog.clone()));
        dialog.connect_response(move |d, response| {
            let _last = kept.take();
            if response == gtk::ResponseType::Accept
                && let Some(folder) = d.file().and_then(|f| f.path())
            {
                u.settings.borrow_mut().game = Some(folder);
                if let Err(e) = u.settings.borrow().save() {
                    eprintln!("wc3-launcher: settings not saved: {e}");
                }
                u.show();
            }
            d.destroy();
        });
        dialog.show();
    });
    let u = ui.clone();
    play_button.connect_clicked(move |_| {
        let game = u.settings.borrow().game.clone();
        if let Some(crate::Game::Ready(_, folder)) = game.as_deref().map(check) {
            u.status.set_text(&play(&folder).map_or_else(|e| e, |()| t(Key::Started).to_string()));
        }
    });

    ui.show_page(Page::Games);
    ui.show();
    ui.draw_hidden();
    if !ui.settings.borrow().hide.is_empty() {
        ui.filters.set_label(&common::filters_title(true));
    }
    ui.draw();
    let u = ui.clone();
    crate::report::check_last();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(250), move || {
        // A game that stopped: said, its report shown.
        if let Some(said) = crate::report::stopped() {
            u.status.set_text(&said);
            u.said.set_text(&said);
            u.show_page(Page::Reports);
        }
        if common::play_at_start() {
            u.play.emit_clicked();
        }
        if !crate::game::running()
            && u.game_area.borrow().is_none()
            && let Some(a) = crate::game::asked()
        {
            start_game(&u, a);
        }
        u.draw();
        if u.settings.borrow().colors_to_site {
            u.lobby.send_look(super::gtk_theme::look(&u.window));
        }
        crate::drive::step(&*u);
        crate::update::step(&u.lobby);
        gtk::glib::ControlFlow::Continue
    });
    // Closing while the game runs asks the game (in a game it asks first).
    window.connect_close_request(|_| {
        if crate::game::running() {
            crate::game::close();
            gtk::glib::Propagation::Stop
        } else {
            gtk::glib::Propagation::Proceed
        }
    });
    window.present();
}

pub fn run() {
    // GTK drawn by cairo, not OpenGL: the game's GPU (wgpu's GL among
    // them) on the same thread, its contexts made current there; X11's EGL
    // refuses one while GTK's is (BadAccess). The window's drawing is
    // little.
    if std::env::var_os("GSK_RENDERER").is_none() {
        // SAFETY: before GTK and the launcher's threads.
        unsafe { std::env::set_var("GSK_RENDERER", "cairo") };
    }
    super::gtk_theme::count_theme_errors();
    let app = gtk::Application::builder().application_id("org.warraft.Launcher").build();
    app.connect_activate(build);
    // GTK reads no arguments of ours.
    app.run_with_args::<&str>(&[]);
}

/// The game in the window, the chat beside it: the other columns hidden, a
/// widget of the game's size in their place; once it's laid out (its place
/// in the window's surface known) the game runs, from an idle callback (the
/// timer's own source free to fire in the game's pumps).
fn start_game(ui: &Rc<Ui>, a: crate::game::Asked) {
    let window = &ui.window;
    let Some(surface) = window.surface() else { return };
    let display = gtk::prelude::RootExt::display(window);
    let scale = surface.scale_factor().max(1) as f64;
    let monitor = display.monitor_at_surface(&surface).map(|m| screen_size(&m));
    let (mw, mh) = monitor.unwrap_or((1920, 1080));
    // Three quarters of the screen's height, the chat beside it within its
    // width; without the chat (not wanted in the game) the game alone.
    let with_chat = ui.settings.borrow().chat_in_game;
    let chat = if with_chat { column_widths(mw).1 } else { 0 };
    let beside = if with_chat { chat + 28 } else { 0 };
    let full = crate::graphics::full_screen(&ui.settings.borrow().graphics);
    let h = (((mh as f64 * 0.75).min((mw as f64 * 0.95 - beside as f64) * 0.75) / 8.0).floor() * 8.0) as i32;
    let w = (h as f64 * 4.0 / 3.0).round() as i32;
    let mut child = ui.columns.first_child();
    while let Some(c) = child {
        if !with_chat || c != *ui.chat_column.upcast_ref::<gtk::Widget>() {
            c.set_visible(false);
        }
        child = c.next_sibling();
    }
    let area = gtk::DrawingArea::builder().content_width(w).content_height(h).width_request(w).height_request(h).focusable(true).can_focus(true).hexpand(false).vexpand(false).halign(gtk::Align::Start).valign(gtk::Align::Start).build();
    area.set_cursor_from_name(Some("none"));
    ui.columns.prepend(&area);
    window.set_default_size(w + beside, h);
    ui.chat_column.set_width_request(chat);
    // The whole screen: the widget all of it but the chat.
    let whole = move |window: &gtk::ApplicationWindow, area: &gtk::DrawingArea, chat: &gtk::Box, on: bool| {
        area.set_hexpand(on);
        area.set_vexpand(on);
        let align = if on { gtk::Align::Fill } else { gtk::Align::Start };
        area.set_halign(align);
        area.set_valign(align);
        chat.set_hexpand(!on);
        // A window that can't be resized keeps its size on the whole screen
        // (Mutter holds it to its largest one), till a frame has told the
        // compositor it can: asked for after that.
        if on && !window.is_resizable() {
            window.set_resizable(true);
            window.queue_draw();
            let window = window.clone();
            gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(150), move || {
                // (Not if it was turned back meanwhile.)
                if window.is_resizable() {
                    window.fullscreen();
                }
            });
        } else if on {
            window.fullscreen();
        } else {
            window.unfullscreen();
            window.set_default_size(w + beside, h);
            window.set_resizable(false);
        }
    };
    whole(window, &area, &ui.chat_column, full);
    // Alt+Enter: from the game's events' turn, done at GTK's own.
    let u = ui.clone();
    let on_area = area.clone();
    TOGGLE.with_borrow_mut(|t| {
        *t = Some(Box::new(move || {
            let on = !crate::graphics::full_screen(&u.settings.borrow().graphics);
            crate::graphics::set_full_screen(&mut u.settings.borrow_mut(), on);
            whole(&u.window, &on_area, &u.chat_column, on);
        }))
    });
    wc3_run::win::host::on_fullscreen_key(|| {
        gtk::glib::idle_add_local_once(|| {
            TOGGLE.with_borrow(|t| {
                if let Some(t) = t {
                    t()
                }
            })
        });
    });
    input(&area);
    window.connect_is_active_notify(|w| wc3_run::win::host::embed_focused(w.is_active()));
    *ui.game_area.borrow_mut() = Some(area.clone());
    let kind = match handles(&display, &surface) {
        Some(k) => k,
        None => {
            eprintln!("wc3-launcher: neither Wayland's nor X11's window: the game in a process of its own");
            return;
        }
    };
    let asked = RefCell::new(Some(a));
    let screen = ((mw as f64 * scale) as u32, (mh as f64 * scale) as u32);
    let u = ui.clone();
    let began = std::time::Instant::now();
    area.add_tick_callback(move |area, _| {
        // Laid out at its size (the window resized first); the whole
        // screen's (not given in 3 s: whatever the window is).
        let there = if full { u.window.is_fullscreen() && area.width() > w && u.window.height() >= mh || began.elapsed().as_secs() >= 3 } else { area.width() == w && area.height() == h };
        let Some(at) = place(area).filter(|_| there) else { return gtk::glib::ControlFlow::Continue };
        let Some(a) = asked.borrow_mut().take() else { return gtk::glib::ControlFlow::Break };
        area.grab_focus();
        let size = (area.width() as f64, area.height() as f64);
        // The surface kept over the widget (the window's frame can change).
        let was = Cell::new((at, size));
        area.add_tick_callback(move |area, _| {
            if let Some(p) = place(area).map(|p| (p, (area.width() as f64, area.height() as f64))).filter(|p| *p != was.get()) {
                let resized = was.replace(p).1 != p.1;
                if resized {
                    wc3_run::win::host::embed_resize(p.0, p.1);
                } else {
                    wc3_run::win::host::embed_move(p.0.0, p.0.1);
                }
            }
            // How often the screen it's on is renewed (the window can be moved
            // to another).
            if let Some(m) = area.native().and_then(|n| n.surface()).and_then(|s| s.display().monitor_at_surface(&s)) {
                wc3_run::win::host::embed_rate(m.refresh_rate().max(0) as u32);
            }
            gtk::glib::ControlFlow::Continue
        });
        gtk::glib::idle_add_local_once(move || {
            wc3_run::win::host::embed(wc3_run::win::host::EmbedParent { kind, at, size, scale, screen, pump });
            crate::game::run(a);
        });
        gtk::glib::ControlFlow::Break
    });
}

thread_local! {
    /// The whole screen taken or left (Alt+Enter in the game).
    static TOGGLE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
}

/// GTK's events taken (none waited for): at the game's pumps.
fn pump() {
    let c = gtk::glib::MainContext::default();
    for _ in 0..64 {
        if !c.iteration(false) {
            break;
        }
    }
}

/// The widget's place in its window's surface (logical pixels), once laid out.
fn place(area: &gtk::DrawingArea) -> Option<(i32, i32)> {
    if area.width() <= 0 || !area.is_mapped() {
        return None;
    }
    let native = area.native()?;
    let (x, y) = area.translate_coordinates(&native, 0.0, 0.0)?;
    let (sx, sy) = native.surface_transform();
    Some(((x + sx).round() as i32, (y + sy).round() as i32))
}

/// The window's surface for wc3-run: Wayland's or X11's.
fn handles(display: &gtk::gdk::Display, surface: &gtk::gdk::Surface) -> Option<wc3_run::win::host::EmbedKind> {
    use gtk::glib::translate::ToGlibPtr;
    use std::ffi::c_void;
    unsafe extern "C" {
        fn gdk_wayland_display_get_wl_display(d: *mut c_void) -> *mut c_void;
        fn gdk_wayland_surface_get_wl_surface(s: *mut c_void) -> *mut c_void;
        fn gdk_x11_display_get_xdisplay(d: *mut c_void) -> *mut c_void;
        fn gdk_x11_surface_get_xid(s: *mut c_void) -> std::ffi::c_ulong;
    }
    let d: *mut gtk::gdk::ffi::GdkDisplay = display.to_glib_none().0;
    let s: *mut gtk::gdk::ffi::GdkSurface = surface.to_glib_none().0;
    let name = display.type_().name();
    // SAFETY: each backend's own functions on its own objects.
    unsafe {
        match name {
            "GdkWaylandDisplay" => Some(wc3_run::win::host::EmbedKind::Wayland { display: gdk_wayland_display_get_wl_display(d as _) as usize, surface: gdk_wayland_surface_get_wl_surface(s as _) as usize }),
            "GdkX11Display" => Some(wc3_run::win::host::EmbedKind::X11 { display: gdk_x11_display_get_xdisplay(d as _) as usize, window: gdk_x11_surface_get_xid(s as _) as u64 }),
            _ => None,
        }
    }
}

/// The game's widget's events given to the game.
fn input(area: &gtk::DrawingArea) {
    use wc3_run::win::host as h;
    let motion = gtk::EventControllerMotion::new();
    motion.connect_motion(|_, x, y| h::embed_mouse(x, y));
    motion.connect_leave(|_| h::embed_left());
    area.add_controller(motion);
    let click = gtk::GestureClick::builder().button(0).build();
    let button = |g: &gtk::GestureClick| match g.current_button() {
        1 => Some(0),
        3 => Some(1),
        2 => Some(2),
        _ => None,
    };
    let a = area.clone();
    click.connect_pressed(move |g, _, x, y| {
        // The keys the game's again.
        a.grab_focus();
        h::embed_mouse(x, y);
        if let Some(b) = button(g) {
            h::embed_button(b, true);
        }
    });
    click.connect_released(move |g, _, x, y| {
        h::embed_mouse(x, y);
        if let Some(b) = button(g) {
            h::embed_button(b, false);
        }
    });
    area.add_controller(click);
    // Notches (touchpads' smooth scrolling added up to them).
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE);
    scroll.connect_scroll(|_, _, dy| {
        // GTK's down positive; Windows' up, 120 a notch.
        h::embed_wheel((-dy * 120.0) as i32);
        gtk::glib::Propagation::Stop
    });
    area.add_controller(scroll);
    let keys = gtk::EventControllerKey::new();
    keys.connect_key_pressed(|_, keyval, code, state| {
        let Some(k) = vk(code) else { return gtk::glib::Propagation::Stop };
        // The text typed (Windows' characters: Enter 13, Backspace 8); none
        // with Ctrl (the game's shortcuts), none for Delete (127).
        let text = keyval.to_unicode().filter(|c| *c != '\u{7F}' && !state.contains(gtk::gdk::ModifierType::CONTROL_MASK)).map(|c| c.to_string());
        h::embed_key(k, true, text.as_deref());
        gtk::glib::Propagation::Stop
    });
    keys.connect_key_released(|_, _, code, _| {
        if let Some(k) = vk(code) {
            h::embed_key(k, false, None);
        }
    });
    area.add_controller(keys);
}

/// A key's hardware code (evdev's plus 8, X11's and Wayland's) as Windows'
/// virtual key.
fn vk(code: u32) -> Option<u32> {
    const LETTERS: [(u32, u8); 26] = [
        (16, b'Q'), (17, b'W'), (18, b'E'), (19, b'R'), (20, b'T'), (21, b'Y'), (22, b'U'), (23, b'I'), (24, b'O'), (25, b'P'),
        (30, b'A'), (31, b'S'), (32, b'D'), (33, b'F'), (34, b'G'), (35, b'H'), (36, b'J'), (37, b'K'), (38, b'L'),
        (44, b'Z'), (45, b'X'), (46, b'C'), (47, b'V'), (48, b'B'), (49, b'N'), (50, b'M'),
    ];
    let e = code.checked_sub(8)?;
    if let Some((_, l)) = LETTERS.iter().find(|(c, _)| *c == e) {
        return Some(*l as u32);
    }
    Some(match e {
        2..=10 => 0x31 + (e - 2),
        11 => 0x30,
        59..=68 => 0x70 + (e - 59),
        87 => 0x7A,
        88 => 0x7B,
        1 => 0x1B,
        12 => 0xBD,
        13 => 0xBB,
        14 => 0x08,
        15 => 0x09,
        26 => 0xDB,
        27 => 0xDD,
        28 | 96 => 0x0D,
        29 | 97 | 125 | 126 => 0x11,
        39 => 0xBA,
        40 => 0xDE,
        41 => 0xC0,
        42 | 54 => 0x10,
        43 => 0xDC,
        51 => 0xBC,
        52 => 0xBE,
        53 => 0xBF,
        55 => 0x6A,
        56 | 100 => 0x12,
        57 => 0x20,
        71 => 0x67,
        72 => 0x68,
        73 => 0x69,
        74 => 0x6D,
        75 => 0x64,
        76 => 0x65,
        77 => 0x66,
        78 => 0x6B,
        79 => 0x61,
        80 => 0x62,
        81 => 0x63,
        82 => 0x60,
        83 => 0x6E,
        98 => 0x6F,
        102 => 0x24,
        103 => 0x26,
        104 => 0x21,
        105 => 0x25,
        106 => 0x27,
        107 => 0x23,
        108 => 0x28,
        109 => 0x22,
        110 => 0x2D,
        111 => 0x2E,
        _ => return None,
    })
}

impl Ui {
    /// The window's controls seen (`drive.rs`), from its top.
    fn walk(&self) -> Vec<gtk::Widget> {
        fn into(w: &gtk::Widget, out: &mut Vec<gtk::Widget>) {
            let mut child = w.first_child();
            while let Some(c) = child {
                if c.is_mapped() {
                    let one = c.is::<gtk::Button>() || c.is::<gtk::Switch>() || c.is::<gtk::CheckButton>() || c.is::<gtk::Entry>() || c.is::<gtk::SearchEntry>() || c.is::<gtk::DropDown>() || c.is::<gtk::ListBox>() || c.is::<gtk::ColumnView>() || c.is::<gtk::Label>() || c.is::<gtk::TextView>();
                    if one { out.push(c.clone()) } else { into(&c, out) }
                }
                child = c.next_sibling();
            }
        }
        let mut out = Vec::new();
        into(self.window.upcast_ref(), &mut out);
        out
    }

    fn table(&self, v: &gtk::Widget) -> Option<&Table> {
        (self.games.view.upcast_ref::<gtk::Widget>() == v).then_some(&self.games)
    }
}

impl crate::drive::Window for Ui {
    fn controls(&self) -> Vec<crate::drive::Control> {
        use crate::drive::{Control, Kind};
        fn label(w: &gtk::Widget) -> String {
            if let Some(l) = w.downcast_ref::<gtk::Label>() {
                return l.text().to_string();
            }
            let mut child = w.first_child();
            while let Some(c) = child {
                let s = label(&c);
                if !s.is_empty() {
                    return s;
                }
                child = c.next_sibling();
            }
            String::new()
        }
        self.walk()
            .iter()
            .map(|v| {
                let (x, y) = v.translate_coordinates(&self.window, 0.0, 0.0).unwrap_or_default();
                let mut c = Control { kind: Kind::Text, name: String::new(), value: String::new(), enabled: v.is_sensitive(), at: (x as i32, y as i32, v.width(), v.height()), rows: Vec::new(), chosen: None };
                if let Some(s) = v.downcast_ref::<gtk::Switch>() {
                    c.kind = Kind::Switch;
                    c.value = if s.is_active() { "on" } else { "off" }.into();
                } else if let Some(b) = v.downcast_ref::<gtk::CheckButton>() {
                    c.kind = Kind::Switch;
                    c.name = b.label().map(|s| s.to_string()).unwrap_or_default();
                    c.value = if b.is_active() { "on" } else { "off" }.into();
                } else if let Some(b) = v.downcast_ref::<gtk::Button>() {
                    c.kind = Kind::Button;
                    // A map's card: by its tooltip (its title).
                    c.name = b.label().or_else(|| b.tooltip_text()).map(|s| s.to_string()).unwrap_or_else(|| label(v));
                } else if let Some(e) = v.downcast_ref::<gtk::SearchEntry>() {
                    c.kind = Kind::Field;
                    c.name = e.property::<Option<String>>("placeholder-text").unwrap_or_default();
                    c.value = e.text().to_string();
                } else if let Some(e) = v.downcast_ref::<gtk::Entry>() {
                    c.kind = Kind::Field;
                    c.name = e.placeholder_text().map(|s| s.to_string()).unwrap_or_default();
                    c.value = e.text().to_string();
                } else if let Some(d) = v.downcast_ref::<gtk::DropDown>() {
                    c.kind = Kind::Popup;
                    c.rows = d.model().map(|m| (0..m.n_items()).filter_map(|i| m.item(i).and_downcast::<gtk::StringObject>().map(|s| s.string().to_string())).collect()).unwrap_or_default();
                    c.chosen = chosen(d);
                    c.value = c.chosen.and_then(|i| c.rows.get(i).cloned()).unwrap_or_default();
                } else if let Some(t) = self.table(v) {
                    c.kind = Kind::List;
                    c.rows = t.cells.borrow().iter().map(|r| r.join(" | ")).collect();
                    c.chosen = t.chosen();
                } else if let Some(l) = v.downcast_ref::<gtk::ListBox>() {
                    c.kind = Kind::List;
                    c.rows = (0..).map_while(|i| l.row_at_index(i)).map(|r| label(r.upcast_ref())).collect();
                    c.chosen = l.selected_row().and_then(|r| usize::try_from(r.index()).ok());
                } else if let Some(t) = v.downcast_ref::<gtk::TextView>() {
                    let b = t.buffer();
                    c.name = b.text(&b.start_iter(), &b.end_iter(), false).to_string();
                } else {
                    c.name = label(v);
                }
                c
            })
            .collect()
    }

    fn press(&self, i: usize) {
        let all = self.walk();
        let Some(v) = all.get(i) else { return };
        if let Some(s) = v.downcast_ref::<gtk::Switch>() {
            s.set_active(!s.is_active());
        } else if let Some(b) = v.downcast_ref::<gtk::CheckButton>() {
            b.set_active(!b.is_active());
        } else if let Some(b) = v.downcast_ref::<gtk::Button>() {
            b.emit_clicked();
        }
    }

    fn choose(&self, i: usize, row: usize) {
        let all = self.walk();
        let Some(v) = all.get(i) else { return };
        if let Some(d) = v.downcast_ref::<gtk::DropDown>() {
            d.set_selected(row as u32);
        } else if let Some(t) = self.table(v) {
            t.choose(Some(row));
        } else if let Some(l) = v.downcast_ref::<gtk::ListBox>() {
            l.select_row(l.row_at_index(row as i32).as_ref());
        }
    }

    fn enter(&self, i: usize, text: &str) {
        let all = self.walk();
        let Some(v) = all.get(i) else { return };
        if let Some(e) = v.downcast_ref::<gtk::SearchEntry>() {
            e.set_text(text);
        } else if let Some(e) = v.downcast_ref::<gtk::Entry>() {
            e.set_text(text);
            e.emit_activate();
        }
    }

    fn shot(&self, file: &std::path::Path) -> Result<(), String> {
        let (w, h) = (self.window.width() as f64, self.window.height() as f64);
        let s = gtk::Snapshot::new();
        gtk::WidgetPaintable::new(Some(&self.window)).snapshot(&s, w, h);
        let node = s.to_node().ok_or("nothing drawn")?;
        let renderer = self.window.renderer().ok_or("no renderer")?;
        renderer.render_texture(&node, None).save_to_png(file).map_err(|e| e.to_string())
    }

    fn close(&self) {
        self.window.close();
    }

    fn others(&self) -> Vec<String> {
        let mine = self.window.upcast_ref::<gtk::Widget>();
        gtk::Window::list_toplevels().iter().filter(|w| *w != mine && w.is_visible()).filter_map(|w| w.downcast_ref::<gtk::Window>()).map(|w| w.title().unwrap_or_default().to_string()).collect()
    }
}
