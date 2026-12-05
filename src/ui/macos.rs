//! AppKit: a window of fixed size laid out by hand, the folder chosen by
//! an `NSOpenPanel`. On the left the site's games and the maps to host
//! (tables); on the right the joined game's lobby as the game's own has
//! it: a row a slot (its colour; its player, or open, closed, a
//! computer; team, colour, race, handicap: pop-ups, enabled for what
//! this player may change), the chat, Start. Drawn again from the lobby
//! on a timer.

use crate::lobby::{Hosted, Lobby, Room, SiteMap};
use crate::text::{Key, t};
use crate::{Settings, check, lobby_game, play, status};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSControlSize, NSFont, NSLineBreakMode, NSMenu, NSMenuItem,
    NSModalResponseOK, NSOpenPanel, NSPopUpButton, NSScrollView, NSTableColumn, NSTableView, NSTableViewDataSource, NSTextField, NSWindow, NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::cell::{Cell, OnceCell, RefCell};

#[derive(Default)]
struct Ivars {
    window: OnceCell<Retained<NSWindow>>,
    path: OnceCell<Retained<NSTextField>>,
    status: OnceCell<Retained<NSTextField>>,
    play: OnceCell<Retained<NSButton>>,
    settings: RefCell<Settings>,
    lobby: OnceCell<Lobby>,
    games_label: OnceCell<Retained<NSTextField>>,
    games: OnceCell<Retained<NSTableView>>,
    maps: OnceCell<Retained<NSTableView>>,
    /// The chosen map's name, players and description.
    map_about: OnceCell<Retained<NSTextField>>,
    join: OnceCell<Retained<NSButton>>,
    host: OnceCell<Retained<NSButton>>,
    start: OnceCell<Retained<NSButton>>,
    user: OnceCell<Retained<NSTextField>>,
    sign_in: OnceCell<Retained<NSButton>>,
    said: OnceCell<Retained<NSTextField>>,
    /// The joined game's name and map; its slots; its chat.
    room: OnceCell<Retained<NSTextField>>,
    rows: RefCell<Vec<Row>>,
    chat_log: OnceCell<Retained<NSTextField>>,
    chat: OnceCell<Retained<NSTextField>>,
    say: OnceCell<Retained<NSButton>>,
    /// The lobby's view last drawn, what its tables and slots show.
    drawn: Cell<u64>,
    game_list: RefCell<Vec<Hosted>>,
    map_list: RefCell<Vec<SiteMap>>,
    room_drawn: RefCell<Option<Room>>,
    /// The game asked for, started by a timer of its own (the lobby's
    /// keeps going while the game runs).
    asked: RefCell<Option<crate::game::Asked>>,
}

/// A slot's row: its colour, and pop-ups.
struct Row {
    swatch: Retained<NSBox>,
    who: Retained<NSPopUpButton>,
    team: Retained<NSPopUpButton>,
    color: Retained<NSPopUpButton>,
    race: Retained<NSPopUpButton>,
    handicap: Retained<NSPopUpButton>,
    /// What the `who` pop-up's items do.
    whos: Vec<Who>,
}

/// An item of a slot's first pop-up.
#[derive(Clone, Copy, PartialEq)]
enum Who {
    /// What it is now.
    Same,
    Open,
    Closed,
    Computer(u8),
    /// This player into it (an open slot).
    Take,
}

/// The slots a lobby shows at most (1.26's players).
const ROWS: usize = 12;
const HANDICAPS: [u8; 6] = [100, 90, 80, 70, 60, 50];

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements; no Drop.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Ivars]
    struct Launcher;

    unsafe impl NSObjectProtocol for Launcher {}

    unsafe impl NSApplicationDelegate for Launcher {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _: &NSNotification) {
            self.build();
        }

        /// Quit while the game runs: the game asked to close first.
        #[unsafe(method(applicationShouldTerminate:))]
        fn should_terminate(&self, _: &NSApplication) -> objc2_app_kit::NSApplicationTerminateReply {
            if crate::game::running() {
                crate::game::close();
                return objc2_app_kit::NSApplicationTerminateReply::TerminateCancel;
            }
            objc2_app_kit::NSApplicationTerminateReply::TerminateNow
        }
    }

    unsafe impl NSTableViewDataSource for Launcher {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn rows_in(&self, table: &NSTableView) -> NSInteger {
            let iv = self.ivars();
            if iv.games.get().is_some_and(|g| std::ptr::eq(&**g, table)) { iv.game_list.borrow().len() as NSInteger } else { iv.map_list.borrow().len() as NSInteger }
        }

        #[unsafe(method_id(tableView:objectValueForTableColumn:row:))]
        fn value_at(&self, table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<AnyObject>> {
            let text = column.and_then(|c| self.cell_text(table, c, row));
            text.map(|t| Retained::into_super(Retained::into_super(NSString::from_str(&t))))
        }
    }


    unsafe impl NSWindowDelegate for Launcher {
        /// Closed while the game runs: the game asked (in a game it asks
        /// first), the window kept till it ends.
        #[unsafe(method(windowShouldClose:))]
        fn window_should_close(&self, _: &NSWindow) -> objc2::runtime::Bool {
            if crate::game::running() {
                crate::game::close();
                return objc2::runtime::Bool::NO;
            }
            objc2::runtime::Bool::YES
        }

        #[unsafe(method(windowWillClose:))]
        fn window_will_close(&self, _: &NSNotification) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }

    impl Launcher {
        #[unsafe(method(choose:))]
        fn choose(&self, _: Option<&AnyObject>) {
            let panel = NSOpenPanel::openPanel(self.mtm());
            panel.setCanChooseDirectories(true);
            panel.setCanChooseFiles(false);
            panel.setAllowsMultipleSelection(false);
            if panel.runModal() != NSModalResponseOK {
                return;
            }
            let Some(path) = panel.URL().and_then(|u| u.path()) else { return };
            let mut s = self.ivars().settings.borrow_mut();
            s.game = Some(path.to_string().into());
            if let Err(e) = s.save() {
                eprintln!("wc3-launcher: settings not saved: {e}");
            }
            drop(s);
            self.show();
        }

        #[unsafe(method(play:))]
        fn play(&self, _: Option<&AnyObject>) {
            let game = self.ivars().settings.borrow().game.clone();
            let Some(crate::Game::Ready(_, exe)) = game.as_deref().map(check) else { return };
            let said = match play(&exe) {
                Ok(()) => t(Key::Started).to_string(),
                Err(e) => e,
            };
            self.ivars().status.get().unwrap().setStringValue(&NSString::from_str(&said));
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: Option<&AnyObject>) {
            if crate::game::running() {
                return;
            }
            if let Some(a) = crate::game::asked() {
                *self.ivars().asked.borrow_mut() = Some(a);
                // SAFETY: the target outlives the timer (the application's delegate).
                unsafe {
                    let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.0, self, sel!(startGame:), None, false);
                }
            }
            self.draw_lobby();
        }

        /// The game in the window: the window the game's size (4:3, three
        /// quarters of the screen's height), the lobby's views gone, a view
        /// for the game (a layer for views over it later). A lobby's game
        /// is black and silent till its loading screen (wc3-run's own).
        #[unsafe(method(startGame:))]
        fn start_game(&self, _: Option<&AnyObject>) {
            let Some(a) = self.ivars().asked.borrow_mut().take() else { return };
            let mtm = self.mtm();
            let window = self.ivars().window.get().unwrap();
            let screen = objc2_app_kit::NSScreen::mainScreen(mtm).map(|s| s.visibleFrame().size.height).unwrap_or(900.0);
            let h = (screen * 0.75 / 8.0).round() * 8.0;
            let w = (h * 4.0 / 3.0).round();
            window.setContentSize(NSSize::new(w, h));
            window.center();
            let content = objc2_app_kit::NSView::initWithFrame(objc2_app_kit::NSView::alloc(mtm), rect(0.0, 0.0, w, h));
            content.setWantsLayer(true);
            let view = objc2_app_kit::NSView::initWithFrame(objc2_app_kit::NSView::alloc(mtm), rect(0.0, 0.0, w, h));
            content.addSubview(&view);
            window.setContentView(Some(&content));
            window.makeKeyAndOrderFront(None);
            let ptr = Retained::into_raw(view) as *mut std::ffi::c_void;
            crate::game::run(a, ptr);
        }

        #[unsafe(method(join:))]
        fn join(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let lobby = iv.lobby.get().unwrap();
            if lobby.view().joined.is_some() {
                return lobby.leave();
            }
            let i = iv.games.get().unwrap().selectedRow();
            let id = usize::try_from(i).ok().and_then(|i| iv.game_list.borrow().get(i).map(|g| g.id.clone()));
            if let Some(id) = id {
                let (dir, play) = lobby_game();
                lobby.join(&id, dir, play);
            }
        }

        #[unsafe(method(host:))]
        fn host(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let i = iv.maps.get().unwrap().selectedRow();
            let file = usize::try_from(i).ok().and_then(|i| iv.map_list.borrow().get(i).map(|m| m.file.clone()));
            if let Some(file) = file {
                let (dir, play) = lobby_game();
                iv.lobby.get().unwrap().host(&file, dir, play);
            }
        }

        /// A map chosen: what it is, whether Host can.
        #[unsafe(method(pickMap:))]
        fn pick_map(&self, _: Option<&AnyObject>) {
            self.about_map();
            self.buttons(&self.ivars().lobby.get().unwrap().view());
        }

        #[unsafe(method(pickGame:))]
        fn pick_game(&self, _: Option<&AnyObject>) {
            self.buttons(&self.ivars().lobby.get().unwrap().view());
        }

        #[unsafe(method(slotWho:))]
        fn slot_who(&self, sender: Option<&NSPopUpButton>) {
            let Some(p) = sender else { return };
            let slot = p.tag() as usize;
            let who = usize::try_from(p.indexOfSelectedItem()).ok().and_then(|i| self.ivars().rows.borrow().get(slot).and_then(|r| r.whos.get(i).copied()));
            *self.ivars().room_drawn.borrow_mut() = None;
            let lobby = self.ivars().lobby.get().unwrap();
            match who {
                Some(Who::Open) => lobby.slot_kind(slot, "open", 0),
                Some(Who::Closed) => lobby.slot_kind(slot, "closed", 0),
                Some(Who::Computer(ai)) => lobby.slot_kind(slot, "computer", ai),
                Some(Who::Take) => lobby.take_slot(slot),
                Some(Who::Same) | None => {}
            }
        }

        #[unsafe(method(slotTeam:))]
        fn slot_team(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "team", |i| serde_json::json!(i));
        }

        #[unsafe(method(slotColor:))]
        fn slot_color(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "color", |i| serde_json::json!(i));
        }

        #[unsafe(method(slotRace:))]
        fn slot_race(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "race", |i| serde_json::json!(crate::text::RACES.get(i).copied().unwrap_or("random")));
        }

        #[unsafe(method(slotHandicap:))]
        fn slot_handicap(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "handicap", |i| serde_json::json!(HANDICAPS.get(i).copied().unwrap_or(100)));
        }

        #[unsafe(method(start:))]
        fn start(&self, _: Option<&AnyObject>) {
            self.ivars().lobby.get().unwrap().start_mine();
        }

        #[unsafe(method(say:))]
        fn say(&self, _: Option<&AnyObject>) {
            let chat = self.ivars().chat.get().unwrap();
            self.ivars().lobby.get().unwrap().say_in_lobby(&chat.stringValue().to_string());
            chat.setStringValue(&NSString::from_str(""));
        }

        #[unsafe(method(signIn:))]
        fn sign_in(&self, _: Option<&AnyObject>) {
            self.ivars().lobby.get().unwrap().sign_in();
        }
    }
);

/// A pop-up's items made again (titles alike kept: items of its menu,
/// not titles it would merge), the one at `keep` selected.
fn fill(popup: &NSPopUpButton, items: &[String], keep: Option<usize>, mtm: MainThreadMarker) {
    popup.removeAllItems();
    let menu = popup.menu().unwrap();
    for it in items {
        let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(it), None, &NSString::from_str("")) };
        menu.addItem(&item);
    }
    if let Some(k) = keep.filter(|&k| k < items.len()) {
        popup.selectItemAtIndex(k as isize);
    }
}

impl Launcher {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { settings: RefCell::new(Settings::load()), ..Default::default() });
        unsafe { msg_send![super(this), init] }
    }

    /// The window: the folder's row, the status, Play; under them the
    /// site's games and maps (left), the joined game's lobby (right).
    fn build(&self) {
        let mtm = self.mtm();
        let (w, h) = (1000.0, 680.0);
        // SAFETY: not released when closed (set below).
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, w, h),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(t(Key::Title)));
        let view = window.contentView().unwrap();
        let label = |s: &str, frame: NSRect| {
            let l = NSTextField::labelWithString(&NSString::from_str(s), mtm);
            l.setFrame(frame);
            view.addSubview(&l);
            l
        };
        let wrapping = |frame: NSRect| {
            let l = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
            l.setFrame(frame);
            l.setSelectable(true);
            view.addSubview(&l);
            l
        };
        let button = |k: Key, action, x: f64, y: f64| {
            let b = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t(k)), Some(self), Some(action), mtm) };
            b.setFrame(rect(x, y, 110.0, 30.0));
            view.addSubview(&b);
            b
        };
        let right = w - 130.0;

        // The game's folder, what's there, Play.
        label(t(Key::Folder), rect(20.0, h - 44.0, 100.0, 20.0));
        let path = label("", rect(120.0, h - 44.0, w - 260.0, 20.0));
        path.setSelectable(true);
        path.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        button(Key::Choose, sel!(choose:), right, h - 50.0);
        let status = wrapping(rect(20.0, h - 96.0, w - 160.0, 40.0));
        let play = button(Key::Play, sel!(play:), right, h - 90.0);
        play.setKeyEquivalent(&NSString::from_str("\r"));
        let sep = NSBox::new(mtm);
        sep.setBoxType(NSBoxType::Separator);
        sep.setFrame(rect(20.0, h - 110.0, w - 40.0, 1.0));
        view.addSubview(&sep);

        // Who's signed in; what was done last (the sign-in page's address
        // copied from it).
        let user = label("", rect(20.0, h - 140.0, 320.0, 20.0));
        let sign_in = button(Key::SignIn, sel!(signIn:), 350.0, h - 146.0);
        let said = wrapping(rect(480.0, h - 176.0, w - 500.0, 56.0));

        // The site's games, and its maps to host.
        let table = |frame: NSRect, cols: &[(&str, Key, f64)], action| {
            let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
            scroll.setHasVerticalScroller(true);
            scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
            let tv = NSTableView::initWithFrame(NSTableView::alloc(mtm), rect(0.0, 0.0, frame.size.width, frame.size.height));
            for (id, k, width) in cols {
                let c = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str(id));
                c.setTitle(&NSString::from_str(t(*k)));
                c.setWidth(*width);
                tv.addTableColumn(&c);
            }
            tv.setUsesAlternatingRowBackgroundColors(true);
            // The columns shrunk alike into the table's width.
            tv.setColumnAutoresizingStyle(objc2_app_kit::NSTableViewColumnAutoresizingStyle::UniformColumnAutoresizingStyle);
            tv.sizeToFit();
            // SAFETY: the data source and target outlive the table (the application's delegate).
            unsafe {
                tv.setDataSource(Some(ProtocolObject::from_ref(self)));
                tv.setTarget(Some(self));
                tv.setAction(Some(action));
            }
            scroll.setDocumentView(Some(&tv));
            view.addSubview(&scroll);
            tv
        };
        let games_label = label(t(Key::Games), rect(20.0, 474.0, 320.0, 20.0));
        let join = button(Key::Join, sel!(join:), 350.0, 468.0);
        let games = table(
            rect(20.0, 312.0, 440.0, 152.0),
            &[("game", Key::ColGame, 116.0), ("map", Key::ColMap, 108.0), ("host", Key::ColHost, 76.0), ("players", Key::ColPlayers, 52.0), ("state", Key::ColState, 52.0)],
            sel!(pickGame:),
        );
        // SAFETY: the target outlives the table.
        unsafe { games.setDoubleAction(Some(sel!(join:))) };
        label(t(Key::Maps), rect(20.0, 282.0, 320.0, 20.0));
        let host = button(Key::Host, sel!(host:), 350.0, 276.0);
        let maps =
            table(rect(20.0, 100.0, 440.0, 170.0), &[("map", Key::ColMap, 164.0), ("type", Key::ColType, 100.0), ("players", Key::ColPlayers, 52.0), ("author", Key::ColAuthor, 88.0)], sel!(pickMap:));
        let map_about = wrapping(rect(20.0, 10.0, 440.0, 84.0));

        // The joined game's lobby: its name and map, Start, its slots, the chat.
        let room = label("", rect(480.0, 474.0, w - 620.0, 20.0));
        room.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let start = button(Key::Start, sel!(start:), right, 468.0);
        let small = NSFont::systemFontOfSize(NSFont::smallSystemFontSize());
        let mut rows = Vec::new();
        for i in 0..ROWS {
            let y = 440.0 - i as f64 * 26.0;
            let popup = |x: f64, width: f64, action| {
                let p = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(x, y, width, 24.0), false);
                p.setControlSize(NSControlSize::Small);
                p.setFont(Some(&small));
                p.setTag(i as NSInteger);
                // SAFETY: the target outlives the pop-up.
                unsafe {
                    p.setTarget(Some(self));
                    p.setAction(Some(action));
                }
                p.setHidden(true);
                view.addSubview(&p);
                p
            };
            let swatch = NSBox::new(mtm);
            swatch.setBoxType(NSBoxType::Custom);
            swatch.setBorderWidth(0.0);
            swatch.setCornerRadius(3.0);
            swatch.setFrame(rect(480.0, y + 5.0, 12.0, 14.0));
            swatch.setHidden(true);
            view.addSubview(&swatch);
            rows.push(Row {
                swatch,
                who: popup(496.0, 136.0, sel!(slotWho:)),
                team: popup(634.0, 92.0, sel!(slotTeam:)),
                color: popup(728.0, 96.0, sel!(slotColor:)),
                race: popup(826.0, 92.0, sel!(slotRace:)),
                handicap: popup(920.0, 64.0, sel!(slotHandicap:)),
                whos: Vec::new(),
            });
        }
        let chat_log = wrapping(rect(480.0, 52.0, w - 500.0, 96.0));
        let chat = NSTextField::new(mtm);
        chat.setFrame(rect(480.0, 16.0, w - 620.0, 24.0));
        unsafe { chat.setTarget(Some(self)) };
        unsafe { chat.setAction(Some(sel!(say:))) };
        view.addSubview(&chat);
        let say = button(Key::Say, sel!(say:), right, 12.0);

        window.center();
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.makeKeyAndOrderFront(None);
        let iv = self.ivars();
        let _ = (iv.window.set(window), iv.path.set(path), iv.status.set(status), iv.play.set(play));
        let _ = iv.games_label.set(games_label);
        let _ = (iv.games.set(games), iv.maps.set(maps), iv.map_about.set(map_about), iv.join.set(join), iv.host.set(host), iv.start.set(start));
        let _ = (iv.user.set(user), iv.sign_in.set(sign_in), iv.said.set(said));
        let _ = (iv.room.set(room), iv.chat_log.set(chat_log), iv.chat.set(chat), iv.say.set(say));
        *iv.rows.borrow_mut() = rows;
        let _ = iv.lobby.set(Lobby::start(iv.settings.borrow().token.clone()));
        self.show();
        self.draw_lobby();
        // SAFETY: the target outlives the timer (the application's delegate).
        unsafe {
            let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.5, self, sel!(tick:), None, true);
        }

        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.setMainMenu(Some(&menu(mtm)));
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }

    /// The folder, what's there, whether Play can.
    fn show(&self) {
        let iv = self.ivars();
        let game = iv.settings.borrow().game.clone();
        iv.path.get().unwrap().setStringValue(&NSString::from_str(&game.as_deref().map(|g| g.display().to_string()).unwrap_or_default()));
        let (said, ready) = status(game.as_deref());
        iv.status.get().unwrap().setStringValue(&NSString::from_str(&said));
        iv.play.get().unwrap().setEnabled(ready);
    }

    /// A table's cell: a game's, a map's.
    fn cell_text(&self, table: &NSTableView, column: &NSTableColumn, row: NSInteger) -> Option<String> {
        let iv = self.ivars();
        let col = column.identifier().to_string();
        let row = usize::try_from(row).ok()?;
        let text = if iv.games.get().is_some_and(|g| std::ptr::eq(&**g, table)) {
            let list = iv.game_list.borrow();
            let g = list.get(row)?;
            match col.as_str() {
                "game" => g.name.clone(),
                "map" => g.map.clone(),
                "host" => g.owner_name.clone(),
                "players" => format!("{}/{}", g.taken, g.slots),
                _ => t(if g.state == "lobby" { Key::Lobby } else { Key::Playing }).to_string(),
            }
        } else {
            let list = iv.map_list.borrow();
            let m = list.get(row)?;
            match col.as_str() {
                "map" if m.map_name.is_empty() => m.title.clone(),
                "map" => m.map_name.clone(),
                "type" => crate::text::layout_name(&m.layout).to_string(),
                "players" => m.players.to_string(),
                _ if m.author.is_empty() => m.poster.clone(),
                _ => m.author.clone(),
            }
        };
        Some(text)
    }

    /// A slot's choice sent: `what` (team, color, race, handicap), the
    /// pop-up's item made its value.
    fn slot_set(&self, sender: Option<&NSPopUpButton>, what: &str, value: impl Fn(usize) -> serde_json::Value) {
        let Some(p) = sender else { return };
        let Ok(i) = usize::try_from(p.indexOfSelectedItem()) else {
            return;
        };
        // Drawn again from the site's answer (a choice refused put back).
        *self.ivars().room_drawn.borrow_mut() = None;
        self.ivars().lobby.get().unwrap().set_slot(p.tag() as usize, what, value(i));
    }
}

/// A table's row chosen (none: nothing chosen).
fn select(table: &NSTableView, row: Option<usize>) {
    match row {
        Some(r) => table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(r), false),
        // SAFETY: no sender.
        None => unsafe { table.deselectAll(None) },
    }
}

/// A pop-up's items, made again only when they changed, `at` selected.
fn items(popup: &NSPopUpButton, items: &[String], at: Option<usize>, mtm: MainThreadMarker) {
    let now: Vec<String> = popup.itemTitles().iter().map(|s| s.to_string()).collect();
    if now != items {
        fill(popup, items, None, mtm);
    }
    match at.filter(|&a| a < items.len()) {
        Some(a) => popup.selectItemAtIndex(a as isize),
        None => popup.selectItemAtIndex(-1),
    }
}

/// The lobby's countdown and the chat's last lines.
fn chat_text(r: &Room) -> String {
    let mut out = Vec::new();
    match r.lobby.as_str() {
        "countdown" => out.push(t(Key::StartsIn).replace("{n}", &r.left.to_string())),
        "go" => out.push(t(Key::GameStarting).to_string()),
        _ => {}
    }
    out.extend(r.chat.iter().rev().take(6).rev().cloned());
    out.join("\n")
}

impl Launcher {
    /// The lobby as it is now, if it changed.
    fn draw_lobby(&self) {
        let iv = self.ivars();
        let v = iv.lobby.get().unwrap().view();
        if v.version == iv.drawn.get() && v.version != 0 {
            return;
        }
        iv.drawn.set(v.version);
        let set = |f: &NSTextField, s: &str| f.setStringValue(&NSString::from_str(s));

        let games = iv.games.get().unwrap();
        let chosen = usize::try_from(games.selectedRow()).ok().and_then(|i| iv.game_list.borrow().get(i).map(|g| g.id.clone()));
        let chosen = v.joined.clone().or(chosen);
        if *iv.game_list.borrow() != v.games {
            *iv.game_list.borrow_mut() = v.games.clone();
            games.reloadData();
        }
        select(games, chosen.and_then(|c| v.games.iter().position(|g| g.id == c)));
        games.setEnabled(v.joined.is_none());
        let none = if v.games.is_empty() { format!(" {}", t(Key::NoGames)) } else { String::new() };
        set(iv.games_label.get().unwrap(), &format!("{}{none}", t(Key::Games)));

        if *iv.map_list.borrow() != v.maps {
            let maps = iv.maps.get().unwrap();
            let chosen = usize::try_from(maps.selectedRow()).ok().and_then(|i| iv.map_list.borrow().get(i).map(|m| m.file.clone()));
            *iv.map_list.borrow_mut() = v.maps.clone();
            maps.reloadData();
            select(maps, chosen.and_then(|c| v.maps.iter().position(|m| m.file == c)));
            self.about_map();
        }

        self.buttons(&v);
        self.draw_room(v.room.as_ref());
        let open = v.room.as_ref().is_some_and(|r| r.lobby == "open");
        iv.chat.get().unwrap().setEnabled(open);
        iv.say.get().unwrap().setEnabled(open);
        set(iv.user.get().unwrap(), &v.user.as_deref().map(|n| t(Key::SignedInAs).replace("{name}", n)).unwrap_or_default());
        iv.sign_in.get().unwrap().setHidden(v.user.is_some());
        set(iv.said.get().unwrap(), &v.said);
    }

    /// Join (Leave), Host, Start: whether they can.
    fn buttons(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let join = iv.join.get().unwrap();
        join.setTitle(&NSString::from_str(t(if v.joined.is_some() { Key::Leave } else { Key::Join })));
        join.setEnabled(v.joined.is_some() || iv.games.get().unwrap().selectedRow() >= 0);
        iv.host.get().unwrap().setEnabled(v.user.is_some() && v.mine.is_none() && iv.maps.get().unwrap().selectedRow() >= 0);
        iv.start.get().unwrap().setEnabled(v.room.as_ref().is_some_and(|r| r.owner && r.lobby == "open"));
    }

    /// The chosen map: its name, type, players, description.
    fn about_map(&self) {
        let iv = self.ivars();
        let row = usize::try_from(iv.maps.get().unwrap().selectedRow()).ok();
        let text = match row.and_then(|r| iv.map_list.borrow().get(r).cloned()) {
            Some(m) => {
                let name = if m.map_name.is_empty() { &m.title } else { &m.map_name };
                let size = format!("{:.1} MB", m.size as f64 / (1 << 20) as f64);
                format!("{name} ({})\n{} · {}: {} · {size}\n{}", m.name, crate::text::layout_name(&m.layout), t(Key::ColPlayers), m.players, m.description)
            }
            None if iv.map_list.borrow().is_empty() => t(Key::NoMaps).to_string(),
            None => String::new(),
        };
        iv.map_about.get().unwrap().setStringValue(&NSString::from_str(&text));
    }

    /// The joined game's lobby: a row a slot, as the game's own lobby.
    fn draw_room(&self, room: Option<&Room>) {
        use crate::text::{COLORS, RACES, color_name, computer_name, race_name};
        let iv = self.ivars();
        if iv.room_drawn.borrow().as_ref() == room {
            return;
        }
        *iv.room_drawn.borrow_mut() = room.cloned();
        let mtm = self.mtm();
        iv.room.get().unwrap().setStringValue(&NSString::from_str(&room.map(|r| format!("{} — {}", r.name, r.map)).unwrap_or_default()));
        iv.chat_log.get().unwrap().setStringValue(&NSString::from_str(&room.map(chat_text).unwrap_or_default()));
        for (i, row) in iv.rows.borrow_mut().iter_mut().enumerate() {
            let slot = room.and_then(|r| r.slots.get(i).map(|s| (r, s)));
            let taken = slot.is_some_and(|(_, s)| s.kind == "player" || s.kind == "computer");
            row.swatch.setHidden(slot.is_none());
            row.who.setHidden(slot.is_none());
            for p in [&row.team, &row.color, &row.race, &row.handicap] {
                p.setHidden(!taken);
            }
            let Some((r, s)) = slot else { continue };
            let open = r.lobby == "open";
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
                    let kinds =
                        [(Who::Open, t(Key::Open)), (Who::Closed, t(Key::Closed)), (Who::Computer(0), computer_name(0)), (Who::Computer(1), computer_name(1)), (Who::Computer(2), computer_name(2))];
                    whos.extend(kinds.into_iter().filter(|(_, l)| *l != now).map(|(w, l)| (w, l.to_string())));
                }
                if s.kind == "open" {
                    whos.push((Who::Take, t(Key::Take).to_string()));
                }
            }
            items(&row.who, &whos.iter().map(|(_, l)| l.clone()).collect::<Vec<_>>(), Some(0), mtm);
            row.who.setEnabled(whos.len() > 1);
            row.whos = whos.into_iter().map(|(w, _)| w).collect();

            let (cr, cg, cb) = COLORS[(s.color as usize).min(11)];
            row.swatch.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(cr as f64 / 255.0, cg as f64 / 255.0, cb as f64 / 255.0, if taken { 1.0 } else { 0.35 }));
            if !taken {
                continue;
            }
            let teams: Vec<String> = if r.layout == "melee" { (1..=r.slots.len()).map(|n| t(Key::Team).replace("{n}", &n.to_string())).collect() } else { r.teams.clone() };
            items(&row.team, &teams, Some(s.team as usize), mtm);
            row.team.setEnabled(editable && r.layout != "fixed");
            items(&row.color, &(0..12).map(|c| color_name(c).to_string()).collect::<Vec<_>>(), Some(s.color as usize), mtm);
            row.color.setEnabled(editable && r.layout == "melee");
            items(&row.race, &RACES.iter().map(|r| race_name(r).to_string()).collect::<Vec<_>>(), RACES.iter().position(|r| *r == s.race), mtm);
            row.race.setEnabled(editable && s.race_chosen);
            items(&row.handicap, &HANDICAPS.iter().map(|h| format!("{h}%")).collect::<Vec<_>>(), HANDICAPS.iter().position(|h| *h == s.handicap), mtm);
            row.handicap.setEnabled(editable);
        }
    }
}

/// The application's menu: Quit (⌘Q).
fn menu(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let app_item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    let quit = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str("Quit"), Some(sel!(terminate:)), &NSString::from_str("q")) };
    app_menu.addItem(&quit);
    app_item.setSubmenu(Some(&app_menu));
    bar.addItem(&app_item);
    bar
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let launcher = Launcher::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*launcher)));
    app.run();
}
