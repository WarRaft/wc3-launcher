//! GTK 4 (4.6, Ubuntu 22.04's): the window in three columns as macOS's
//! (ui/common.rs says what they show): on the left the user (Sign in,
//! Sign out) and the menu — Games, Lobby, Warcraft III; in the middle the
//! menu's page; on the right the chat. The tables are column views, the
//! pop-ups drop-downs, the folder chosen by the desktop's own dialog
//! (through its portal, where there is one). Drawn again from the lobby
//! on a timer; what the window sets itself while drawing isn't sent back
//! (`drawing`).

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
const H: i32 = 720;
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
        s.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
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

struct Ui {
    window: gtk::ApplicationWindow,
    settings: RefCell<Settings>,
    lobby: Lobby,
    /// Set while the window draws: its own changes aren't sent.
    drawing: Cell<bool>,
    // The side.
    user: gtk::Label,
    sign_in: gtk::Button,
    menu: gtk::ListBox,
    said: gtk::Label,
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
    maps: Table,
    map_list: RefCell<Vec<SiteMap>>,
    all_games: RefCell<Vec<Hosted>>,
    maps_answered: Cell<u64>,
    map_about: gtk::Label,
    games: Table,
    game_list: RefCell<Vec<Hosted>>,
    join: gtk::Button,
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

    fn chosen_map(&self) -> Option<SiteMap> {
        self.maps.chosen().and_then(|i| self.map_list.borrow().get(i).cloned())
    }

    /// The lobby as it is now, if it changed.
    fn draw(&self) {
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
            let chosen = self.chosen_map().map(|m| m.post);
            *self.map_list.borrow_mut() = v.maps.clone();
            *self.all_games.borrow_mut() = v.games.clone();
            let cells = v.maps.iter().map(|m| common::MAP_COLUMNS.iter().map(|(c, ..)| common::map_cell(m, c, &v.games)).collect()).collect();
            self.maps.set(cells, chosen.and_then(|c| v.maps.iter().position(|m| m.post == c)));
        }
        self.draw_map(&v);
        self.draw_room(v.room.as_ref());
        self.draw_chat(&v);
        self.said.set_text(&common::said(&v));
        self.drawing.set(was);
    }

    /// The chosen map: its words, its games, the buttons, the chat's rooms.
    fn draw_map(&self, v: &crate::lobby::View) {
        let was = self.drawing.replace(true);
        let map = self.chosen_map();
        let asked = common::Asked {
            words: !self.search.text().trim().is_empty(),
            filtered: chosen(&self.players).unwrap_or(0) > 0 || chosen(&self.layout).unwrap_or(0) > 0 || !self.settings.borrow().hide.is_empty(),
            hosted: self.hosted.is_active(),
        };
        self.map_about.set_text(&common::about_map(map.as_ref(), self.map_list.borrow().len(), self.maps_answered.get() > 0, &asked));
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
        let b = common::buttons(v, self.games.chosen().is_some(), !self.game_list.borrow().is_empty(), self.maps.chosen().is_some());
        self.join.set_label(b.join);
        self.join.set_sensitive(b.join_enabled);
        self.join.set_visible(b.join_shown);
        self.host.set_sensitive(b.host_enabled);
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
        Page::Game => "emblem-system-symbolic",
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

fn page_box() -> gtk::Box {
    gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_top(20).margin_bottom(16).margin_start(24).margin_end(24).build()
}

fn build(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder().application(app).title(t(Key::Title)).default_width(W).default_height(H).build();
    let columns = gtk::Box::new(gtk::Orientation::Horizontal, 0);

    // The side: the user, Sign in (out), the menu, what was done last.
    let side = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).width_request(SIDE).margin_top(20).margin_bottom(12).margin_start(12).margin_end(12).build();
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
    columns.append(&side);
    columns.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    // The pages.
    let pages = gtk::Stack::builder().hexpand(true).build();
    pages.set_transition_type(gtk::StackTransitionType::None);

    // Games: the site's maps (searched, filtered, the hosted only), the chosen one's games.
    let games_page = page_box();
    games_page.append(&heading(Page::Games.title()));
    let bar = gtk::Box::new(gtk::Orientation::Horizontal, 10);
    let search = gtk::SearchEntry::builder().placeholder_text(t(Key::SearchMaps)).width_chars(26).build();
    let filters = gtk::Button::with_label(t(Key::Filters));
    let hosted = gtk::Switch::builder().valign(gtk::Align::Center).build();
    bar.append(&search);
    bar.append(&filters);
    bar.append(&hosted);
    bar.append(&gtk::Label::new(Some(t(Key::HostedOnly))));
    games_page.append(&bar);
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
    games_page.append(&filter_row);
    let maps = Table::new(&common::MAP_COLUMNS);
    games_page.append(&maps.scrolled());
    let map_about = gtk::Label::builder().xalign(0.0).wrap(true).lines(3).ellipsize(gtk::pango::EllipsizeMode::End).selectable(true).build();
    map_about.add_css_class("dim-label");
    games_page.append(&map_about);
    let games = Table::new(&common::GAME_COLUMNS);
    let games_scroll = games.scrolled();
    games_scroll.set_vexpand(false);
    games_scroll.set_height_request(130);
    games_page.append(&games_scroll);
    let buttons = gtk::Box::builder().spacing(10).halign(gtk::Align::End).build();
    let join = gtk::Button::builder().label(t(Key::Join)).width_request(120).build();
    let host = gtk::Button::builder().label(t(Key::Host)).width_request(120).build();
    host.add_css_class("suggested-action");
    buttons.append(&join);
    buttons.append(&host);
    games_page.append(&buttons);
    pages.add_named(&games_page, Some(&format!("{:?}", Page::Games)));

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
    pages.add_named(&lobby_page, Some(&format!("{:?}", Page::Lobby)));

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
    pages.add_named(&game_page, Some(&format!("{:?}", Page::Game)));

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
    pages.add_named(&reports_page, Some(&format!("{:?}", Page::Reports)));
    columns.append(&pages);
    columns.append(&gtk::Separator::new(gtk::Orientation::Vertical));

    // The chat: its room, its lines, a line to say.
    let chat_column = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).width_request(CHAT).margin_top(20).margin_bottom(16).margin_start(14).margin_end(14).build();
    let chat_rooms = drop_down(&[t(Key::ChatGlobal).to_string()]);
    let chat_log = gtk::TextView::builder().editable(false).cursor_visible(false).wrap_mode(gtk::WrapMode::WordChar).left_margin(6).right_margin(6).top_margin(6).bottom_margin(6).build();
    let chat_scroll = gtk::ScrolledWindow::builder().child(&chat_log).vexpand(true).has_frame(true).build();
    let line = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let chat = gtk::Entry::builder().hexpand(true).build();
    let say = gtk::Button::with_label(t(Key::Say));
    line.append(&chat);
    line.append(&say);
    chat_column.append(&chat_rooms);
    chat_column.append(&chat_scroll);
    chat_column.append(&line);
    columns.append(&chat_column);
    window.set_child(Some(&columns));

    let settings = Settings::load();
    let lobby = Lobby::start(settings.token.clone());
    crate::update::start(lobby.clone());
    let ui = Rc::new(Ui {
        window: window.clone(),
        settings: RefCell::new(settings),
        lobby,
        drawing: Cell::new(false),
        user,
        sign_in: sign_in.clone(),
        menu: menu.clone(),
        said,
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
        maps,
        map_list: RefCell::default(),
        all_games: RefCell::default(),
        maps_answered: Cell::new(0),
        map_about,
        games,
        game_list: RefCell::default(),
        join: join.clone(),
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
    ui.maps.selection.connect_selected_notify(move |_| {
        if !u.drawing.get() {
            u.draw_map(&u.lobby.view());
        }
    });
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
    host.connect_clicked(move |_| {
        if let Some(file) = u.chosen_map().map(|m| m.file) {
            let (dir, play) = lobby_game();
            u.lobby.host(&file, dir, play);
        }
    });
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
        dialog.connect_response(move |d, response| {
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
        if let Some(crate::Game::Ready(_, exe)) = game.as_deref().map(check) {
            u.status.set_text(&play(&exe).map_or_else(|e| e, |()| t(Key::Started).to_string()));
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
        u.draw();
        gtk::glib::ControlFlow::Continue
    });
    window.present();
}

pub fn run() {
    let app = gtk::Application::builder().application_id("org.warraft.Launcher").build();
    app.connect_activate(build);
    // GTK reads no arguments of ours.
    app.run_with_args::<&str>(&[]);
}
