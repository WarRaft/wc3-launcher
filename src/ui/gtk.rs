//! GTK 4 (4.6, Ubuntu 22.04's): a grid, the folder chosen by a native
//! folder chooser (the desktop's own through its portal).

use crate::text::{Key, t};
use crate::{Settings, check, play, status};
use gtk4 as gtk;
use gtk::prelude::*;
use std::cell::RefCell;
use std::rc::Rc;

struct Ui {
    path: gtk::Label,
    status: gtk::Label,
    play: gtk::Button,
    settings: RefCell<Settings>,
}

impl Ui {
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
    window.set_child(Some(&grid));
    window.set_default_widget(Some(&play_button));

    let ui = Rc::new(Ui { path, status: status_label, play: play_button.clone(), settings: RefCell::new(Settings::load()) });
    ui.show();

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
