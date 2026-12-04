//! GTK 4 (4.6, Ubuntu 22.04's): a grid, the folder chosen by a native
//! folder chooser (the desktop's own through its portal); the lobby's
//! games and the site's maps in drop-downs, drawn again from the lobby on
//! a timer.

use crate::text::{Key, t};
use crate::lobby::Lobby;
use crate::{Settings, check, game_line, lobby_game, play, room_text, status};
use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Ui {
    path: gtk::Label,
    status: gtk::Label,
    play: gtk::Button,
    settings: RefCell<Settings>,
    lobby: Lobby,
    games: gtk::DropDown,
    maps: gtk::DropDown,
    join: gtk::Button,
    host: gtk::Button,
    start: gtk::Button,
    user: gtk::Label,
    sign_in: gtk::Button,
    said: gtk::Label,
    room: gtk::Label,
    chat: gtk::Entry,
    say: gtk::Button,
    drawn: std::cell::Cell<u64>,
    game_ids: RefCell<Vec<String>>,
    map_files: RefCell<Vec<String>>,
}

/// A drop-down's items made again, the one at `keep` chosen.
fn fill(d: &gtk::DropDown, items: &[String], keep: Option<usize>) {
    let refs: Vec<&str> = items.iter().map(String::as_str).collect();
    d.set_model(Some(&gtk::StringList::new(&refs)));
    d.set_selected(keep.filter(|&k| k < items.len()).unwrap_or(0) as u32);
}

fn chosen(d: &gtk::DropDown) -> Option<usize> {
    let i = d.selected();
    (i != gtk::INVALID_LIST_POSITION).then_some(i as usize)
}

impl Ui {
    /// The lobby as it is now, if it changed.
    fn draw_lobby(&self) {
        let v = self.lobby.view();
        if v.version == self.drawn.get() && v.version != 0 {
            return;
        }
        self.drawn.set(v.version);
        let was = chosen(&self.games).and_then(|i| self.game_ids.borrow().get(i).cloned());
        let keep = v.joined.clone().or(was);
        let ids: Vec<String> = v.games.iter().map(|g| g.id.clone()).collect();
        let mut lines: Vec<String> = v.games.iter().map(game_line).collect();
        if lines.is_empty() {
            lines.push(t(Key::NoGames).into());
        }
        fill(&self.games, &lines, keep.and_then(|c| ids.iter().position(|i| *i == c)));
        self.games.set_sensitive(!ids.is_empty() && v.joined.is_none());
        *self.game_ids.borrow_mut() = ids;
        let files: Vec<String> = v.maps.iter().map(|m| m.file.clone()).collect();
        if *self.map_files.borrow() != files {
            fill(&self.maps, &v.maps.iter().map(|m| format!("{} ({})", m.title, m.name)).collect::<Vec<_>>(), chosen(&self.maps));
            *self.map_files.borrow_mut() = files;
        }
        let mine_waits = v.room.as_ref().is_some_and(|r| r.owner && r.lobby == "open");
        let open = v.room.as_ref().is_some_and(|r| r.lobby == "open");
        self.room.set_text(&v.room.as_ref().map(room_text).unwrap_or_default());
        self.chat.set_sensitive(open);
        self.say.set_sensitive(open);
        self.join.set_label(t(if v.joined.is_some() { Key::Leave } else { Key::Join }));
        self.join.set_sensitive(v.joined.is_some() || !v.games.is_empty());
        self.host.set_sensitive(v.user.is_some() && v.mine.is_none() && !v.maps.is_empty());
        self.start.set_sensitive(mine_waits);
        self.user.set_text(&v.user.as_deref().map(|n| t(Key::SignedInAs).replace("{name}", n)).unwrap_or_default());
        self.sign_in.set_visible(v.user.is_none());
        self.said.set_text(&v.said);
    }

    /// The folder, what's there, whether Play can.
    fn show(&self) {
        let game = self.settings.borrow().game.clone();
        self.path.set_text(&game.as_deref().map(|g| g.display().to_string()).unwrap_or_default());
        let (said, ready) = status(game.as_deref());
        self.status.set_text(&said);
        self.play.set_sensitive(ready);
        // Enter plays (not the path's caret).
        if ready {
            self.play.grab_focus();
        }
    }
}

fn build(app: &gtk::Application) {
    let window = gtk::ApplicationWindow::builder().application(app).title(t(Key::Title)).resizable(false).default_width(560).build();
    let grid = gtk::Grid::builder().margin_top(20).margin_bottom(14).margin_start(20).margin_end(15).row_spacing(14).column_spacing(12).build();
    let label = gtk::Label::new(Some(t(Key::Folder)));
    let path = gtk::Label::builder().hexpand(true).xalign(0.0).selectable(true).ellipsize(gtk::pango::EllipsizeMode::Middle).build();
    let choose = gtk::Button::with_label(t(Key::Choose));
    let status_label = gtk::Label::builder().xalign(0.0).wrap(true).build();
    let play_button = gtk::Button::builder().label(t(Key::Play)).halign(gtk::Align::End).build();
    play_button.add_css_class("suggested-action");
    grid.attach(&label, 0, 0, 1, 1);
    grid.attach(&path, 1, 0, 1, 1);
    grid.attach(&choose, 2, 0, 1, 1);
    grid.attach(&status_label, 0, 1, 3, 1);
    grid.attach(&play_button, 2, 2, 1, 1);
    // The lobby.
    let user = gtk::Label::builder().xalign(0.0).hexpand(true).build();
    let sign_in = gtk::Button::with_label(t(Key::SignIn));
    let games = gtk::DropDown::builder().hexpand(true).build();
    let join = gtk::Button::with_label(t(Key::Join));
    let maps = gtk::DropDown::builder().hexpand(true).build();
    let host = gtk::Button::with_label(t(Key::Host));
    let start = gtk::Button::with_label(t(Key::Start));
    let said = gtk::Label::builder().xalign(0.0).wrap(true).wrap_mode(gtk::pango::WrapMode::WordChar).selectable(true).build();
    grid.attach(&gtk::Separator::new(gtk::Orientation::Horizontal), 0, 3, 3, 1);
    grid.attach(&user, 0, 4, 2, 1);
    grid.attach(&sign_in, 2, 4, 1, 1);
    grid.attach(&gtk::Label::builder().label(t(Key::Games)).xalign(0.0).build(), 0, 5, 3, 1);
    grid.attach(&games, 0, 6, 2, 1);
    grid.attach(&join, 2, 6, 1, 1);
    let host_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
    host_row.append(&maps);
    host_row.append(&host);
    grid.attach(&host_row, 0, 7, 2, 1);
    grid.attach(&start, 2, 7, 1, 1);
    grid.attach(&said, 0, 8, 3, 1);
    // The joined game's lobby: its players and chat.
    let room = gtk::Label::builder().xalign(0.0).yalign(0.0).wrap(true).selectable(true).height_request(130).build();
    let chat = gtk::Entry::builder().hexpand(true).build();
    let say = gtk::Button::with_label(t(Key::Say));
    grid.attach(&room, 0, 9, 3, 1);
    grid.attach(&chat, 0, 10, 2, 1);
    grid.attach(&say, 2, 10, 1, 1);
    window.set_child(Some(&grid));
    window.set_default_widget(Some(&play_button));

    let settings = Settings::load();
    let lobby = Lobby::start(settings.token.clone());
    let ui = Rc::new(Ui {
        path,
        status: status_label,
        play: play_button.clone(),
        settings: RefCell::new(settings),
        lobby,
        games,
        maps,
        join: join.clone(),
        host: host.clone(),
        start: start.clone(),
        user,
        sign_in: sign_in.clone(),
        said,
        room,
        chat: chat.clone(),
        say: say.clone(),
        drawn: Default::default(),
        game_ids: Default::default(),
        map_files: Default::default(),
    });
    ui.show();
    ui.draw_lobby();
    let u = ui.clone();
    gtk::glib::timeout_add_local(std::time::Duration::from_millis(500), move || {
        u.draw_lobby();
        gtk::glib::ControlFlow::Continue
    });
    let u = ui.clone();
    join.connect_clicked(move |_| {
        if u.lobby.view().joined.is_some() {
            return u.lobby.leave();
        }
        if let Some(id) = chosen(&u.games).and_then(|i| u.game_ids.borrow().get(i).cloned()) {
            let (dir, play) = lobby_game();
            u.lobby.join(&id, dir, play);
        }
    });
    let u = ui.clone();
    host.connect_clicked(move |_| {
        if let Some(file) = chosen(&u.maps).and_then(|i| u.map_files.borrow().get(i).cloned()) {
            let (dir, play) = lobby_game();
            u.lobby.host(&file, dir, play);
        }
    });
    let u = ui.clone();
    start.connect_clicked(move |_| u.lobby.start_mine());
    let u = ui.clone();
    sign_in.connect_clicked(move |_| u.lobby.sign_in());
    let u = ui.clone();
    let send = move || {
        u.lobby.say_in_lobby(&u.chat.text());
        u.chat.set_text("");
    };
    let s2 = send.clone();
    say.connect_clicked(move |_| s2());
    chat.connect_activate(move |_| send());

    let (u, w) = (ui.clone(), window.clone());
    choose.connect_clicked(move |_| {
        // The desktop's own folder dialog (through its portal, where there
        // is one).
        let dialog = gtk::FileChooserNative::new(Some(t(Key::Choose)), Some(&w), gtk::FileChooserAction::SelectFolder, None, None);
        dialog.set_modal(true);
        let u = u.clone();
        dialog.connect_response(move |d, response| {
            if response == gtk::ResponseType::Accept {
                if let Some(folder) = d.file().and_then(|f| f.path()) {
                    u.settings.borrow_mut().game = Some(folder);
                    if let Err(e) = u.settings.borrow().save() {
                        eprintln!("wc3-launcher: settings not saved: {e}");
                    }
                    u.show();
                }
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
    window.present();
}

pub fn run() {
    let app = gtk::Application::builder().application_id("org.warraft.Launcher").build();
    app.connect_activate(build);
    // GTK reads no arguments of ours.
    app.run_with_args::<&str>(&[]);
}
