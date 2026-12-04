//! AppKit: a window of fixed size laid out by hand, the folder chosen by
//! an `NSOpenPanel`; the lobby's games and the site's maps in pop-up
//! buttons, drawn again from the lobby on a timer.

use crate::text::{Key, t};
use crate::lobby::Lobby;
use crate::{Settings, check, game_line, lobby_game, play, room_text, status};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSButton, NSLineBreakMode, NSMenu, NSMenuItem, NSModalResponseOK, NSOpenPanel, NSPopUpButton, NSTextField, NSWindow,
    NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::cell::{Cell, OnceCell, RefCell};

#[derive(Default)]
struct Ivars {
    window: OnceCell<Retained<NSWindow>>,
    path: OnceCell<Retained<NSTextField>>,
    status: OnceCell<Retained<NSTextField>>,
    play: OnceCell<Retained<NSButton>>,
    settings: RefCell<Settings>,
    lobby: OnceCell<Lobby>,
    games: OnceCell<Retained<NSPopUpButton>>,
    maps: OnceCell<Retained<NSPopUpButton>>,
    join: OnceCell<Retained<NSButton>>,
    host: OnceCell<Retained<NSButton>>,
    start: OnceCell<Retained<NSButton>>,
    user: OnceCell<Retained<NSTextField>>,
    sign_in: OnceCell<Retained<NSButton>>,
    said: OnceCell<Retained<NSTextField>>,
    room: OnceCell<Retained<NSTextField>>,
    chat: OnceCell<Retained<NSTextField>>,
    say: OnceCell<Retained<NSButton>>,
    /// The lobby's view last drawn, and the ids its lists show.
    drawn: Cell<u64>,
    game_ids: RefCell<Vec<String>>,
    map_files: RefCell<Vec<String>>,
    /// The game asked for, started by a timer of its own (the lobby's
    /// keeps going while the game runs).
    asked: RefCell<Option<crate::game::Asked>>,
    /// Over the game till its map loads (a game of the lobby's): its
    /// menu and joining unseen, unheard.
    cover: RefCell<Option<Retained<objc2_app_kit::NSView>>>,
    covered_at: Cell<Option<std::time::Instant>>,
    /// Maps opened by the game when the bot ended the countdown.
    opens_at_end: Cell<Option<u32>>,
}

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
        /// for the game (a layer for views over it later).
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
            if a.env.iter().any(|(k, _)| *k == "WC3RUN_JOIN") {
                // A lobby's game: covered (and muted) till the bot says
                // the map loads; at most a minute.
                let cover = objc2_app_kit::NSView::initWithFrame(objc2_app_kit::NSView::alloc(mtm), rect(0.0, 0.0, w, h));
                cover.setWantsLayer(true);
                if let Some(layer) = cover.layer() {
                    let black = objc2_app_kit::NSColor::blackColor();
                    layer.setBackgroundColor(Some(&black.CGColor()));
                }
                let label = NSTextField::labelWithString(&NSString::from_str(t(Key::GameStarting)), mtm);
                label.setTextColor(Some(&objc2_app_kit::NSColor::whiteColor()));
                label.setAlignment(objc2_app_kit::NSTextAlignment::Center);
                label.setFrame(rect(0.0, h / 2.0 - 12.0, w, 24.0));
                cover.addSubview(&label);
                content.addSubview(&cover);
                *self.ivars().cover.borrow_mut() = Some(cover);
                wc3_run::win::host::set_muted(true);
                // SAFETY: the target outlives the timer (the application's delegate).
                unsafe {
                    let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.1, self, sel!(uncover:), None, true);
                }
                self.ivars().covered_at.set(Some(std::time::Instant::now()));
            }
            let ptr = Retained::into_raw(view) as *mut std::ffi::c_void;
            crate::game::run(a, ptr);
        }

        /// The cover taken off the game once its map loads.
        #[unsafe(method(uncover:))]
        fn uncover(&self, timer: Option<&AnyObject>) {
            // The countdown's end, then the map opened to load (its loading
            // screen next); two minutes at most (the bot waits a minute for
            // the players' games).
            let iv = self.ivars();
            let long = iv.covered_at.get().is_some_and(|t| t.elapsed() > std::time::Duration::from_secs(120));
            if !long {
                if !crate::lobby::map_loads() {
                    return;
                }
                let opens = wc3_run::win::host::map_opens();
                match iv.opens_at_end.get() {
                    None => {
                        iv.opens_at_end.set(Some(opens));
                        return;
                    }
                    Some(o) if opens <= o => return,
                    _ => {}
                }
            }
            log::info!("the game shown: its map loads");
            if let Some(c) = self.ivars().cover.borrow_mut().take() {
                c.removeFromSuperview();
            }
            wc3_run::win::host::set_muted(false);
            if let Some(t) = timer {
                let _: () = unsafe { msg_send![t, invalidate] };
            }
        }

        #[unsafe(method(join:))]
        fn join(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let lobby = iv.lobby.get().unwrap();
            if lobby.view().joined.is_some() {
                return lobby.leave();
            }
            let i = iv.games.get().unwrap().indexOfSelectedItem();
            if let Some(id) = usize::try_from(i).ok().and_then(|i| iv.game_ids.borrow().get(i).cloned()) {
                let (dir, play) = lobby_game();
                lobby.join(&id, dir, play);
            }
        }

        #[unsafe(method(host:))]
        fn host(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let i = iv.maps.get().unwrap().indexOfSelectedItem();
            if let Some(file) = usize::try_from(i).ok().and_then(|i| iv.map_files.borrow().get(i).cloned()) {
                let (dir, play) = lobby_game();
                iv.lobby.get().unwrap().host(&file, dir, play);
            }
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

    /// The window: the folder's row, the status, Play.
    fn build(&self) {
        let mtm = self.mtm();
        let (w, h) = (560.0, 520.0);
        // The lobby's rows over the joined game's (its players, chat).
        let d = 190.0;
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

        let label = NSTextField::labelWithString(&NSString::from_str(t(Key::Folder)), mtm);
        label.setFrame(rect(20.0, h - 44.0, 100.0, 20.0));
        let path = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        path.setFrame(rect(120.0, h - 44.0, w - 250.0, 20.0));
        path.setSelectable(true);
        path.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        let choose = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t(Key::Choose)), Some(self), Some(sel!(choose:)), mtm) };
        choose.setFrame(rect(w - 125.0, h - 50.0, 110.0, 30.0));
        let status = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
        status.setFrame(rect(20.0, 54.0, w - 40.0, 36.0));
        let play = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t(Key::Play)), Some(self), Some(sel!(play:)), mtm) };
        play.setFrame(rect(w - 125.0, 14.0, 110.0, 30.0));
        play.setKeyEquivalent(&NSString::from_str("\r"));
        // The lobby, under the game's rows.
        let button = |k: Key, action| unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t(k)), Some(self), Some(action), mtm) };
        let games_label = NSTextField::labelWithString(&NSString::from_str(t(Key::Games)), mtm);
        games_label.setFrame(rect(20.0, d + 150.0, w - 40.0, 20.0));
        let games = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(18.0, d + 118.0, w - 160.0, 28.0), false);
        let join = button(Key::Join, sel!(join:));
        join.setFrame(rect(w - 125.0, d + 116.0, 110.0, 30.0));
        let maps = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(18.0, d + 84.0, w - 270.0, 28.0), false);
        let host = button(Key::Host, sel!(host:));
        host.setFrame(rect(w - 245.0, d + 82.0, 110.0, 30.0));
        let start = button(Key::Start, sel!(start:));
        start.setFrame(rect(w - 125.0, d + 82.0, 110.0, 30.0));
        let user = NSTextField::labelWithString(&NSString::from_str(""), mtm);
        user.setFrame(rect(20.0, d + 186.0, w - 160.0, 20.0));
        let sign_in = button(Key::SignIn, sel!(signIn:));
        sign_in.setFrame(rect(w - 125.0, d + 180.0, 110.0, 30.0));
        let said = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
        // Selectable: the sign-in page's address copied from it.
        said.setSelectable(true);
        said.setFrame(rect(20.0, d - 46.0, w - 40.0, 120.0));
        status.setFrame(rect(20.0, h - 96.0, w - 160.0, 40.0));
        play.setFrame(rect(w - 125.0, h - 90.0, 110.0, 30.0));
        let sep = objc2_app_kit::NSBox::new(mtm);
        sep.setBoxType(objc2_app_kit::NSBoxType::Separator);
        sep.setFrame(rect(20.0, d + 222.0, w - 40.0, 1.0));
        let room = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
        room.setFrame(rect(20.0, 50.0, w - 40.0, 90.0));
        room.setSelectable(true);
        let chat = NSTextField::new(mtm);
        chat.setFrame(rect(20.0, 16.0, w - 160.0, 24.0));
        unsafe { chat.setTarget(Some(self)) };
        unsafe { chat.setAction(Some(sel!(say:))) };
        let say = button(Key::Say, sel!(say:));
        say.setFrame(rect(w - 125.0, 12.0, 110.0, 30.0));
        let views: [&objc2_app_kit::NSView; 18] = [&label, &path, &choose, &status, &play, &sep, &user, &sign_in, &games_label, &games, &join, &maps, &host, &start, &said, &room, &chat, &say];
        for v in views {
            view.addSubview(v);
        }

        window.center();
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.makeKeyAndOrderFront(None);
        let iv = self.ivars();
        let _ = (iv.window.set(window), iv.path.set(path), iv.status.set(status), iv.play.set(play));
        let _ = (iv.games.set(games), iv.maps.set(maps), iv.join.set(join), iv.host.set(host), iv.start.set(start), iv.user.set(user), iv.sign_in.set(sign_in), iv.said.set(said));
        let _ = (iv.room.set(room), iv.chat.set(chat), iv.say.set(say));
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
}

impl Launcher {
    /// The lobby as it is now, if it changed.
    fn draw_lobby(&self) {
        use crate::text::Key;
        let iv = self.ivars();
        let v = iv.lobby.get().unwrap().view();
        if v.version == iv.drawn.get() && v.version != 0 {
            return;
        }
        iv.drawn.set(v.version);
        let mtm = self.mtm();
        let set = |f: &NSTextField, s: &str| f.setStringValue(&NSString::from_str(s));

        let games = iv.games.get().unwrap();
        let chosen = usize::try_from(games.indexOfSelectedItem()).ok().and_then(|i| iv.game_ids.borrow().get(i).cloned());
        let chosen = v.joined.clone().or(chosen);
        let ids: Vec<String> = v.games.iter().map(|g| g.id.clone()).collect();
        let mut lines: Vec<String> = v.games.iter().map(game_line).collect();
        if lines.is_empty() {
            lines.push(t(Key::NoGames).into());
        }
        fill(games, &lines, chosen.and_then(|c| ids.iter().position(|i| *i == c)), mtm);
        games.setEnabled(!ids.is_empty() && v.joined.is_none());
        *iv.game_ids.borrow_mut() = ids;

        let maps = iv.maps.get().unwrap();
        let files: Vec<String> = v.maps.iter().map(|m| m.file.clone()).collect();
        if *iv.map_files.borrow() != files {
            let chosen = usize::try_from(maps.indexOfSelectedItem()).ok();
            fill(maps, &v.maps.iter().map(|m| format!("{} ({})", m.title, m.name)).collect::<Vec<_>>(), chosen, mtm);
            *iv.map_files.borrow_mut() = files;
        }

        let join = iv.join.get().unwrap();
        join.setTitle(&NSString::from_str(t(if v.joined.is_some() { Key::Leave } else { Key::Join })));
        join.setEnabled(v.joined.is_some() || !v.games.is_empty());
        iv.host.get().unwrap().setEnabled(v.user.is_some() && v.mine.is_none() && !v.maps.is_empty());
        let mine_waits = v.room.as_ref().is_some_and(|r| r.owner && r.lobby == "open");
        iv.start.get().unwrap().setEnabled(mine_waits);
        set(iv.room.get().unwrap(), &v.room.as_ref().map(room_text).unwrap_or_default());
        let open = v.room.as_ref().is_some_and(|r| r.lobby == "open");
        iv.chat.get().unwrap().setEnabled(open);
        iv.say.get().unwrap().setEnabled(open);
        set(iv.user.get().unwrap(), &v.user.as_deref().map(|n| t(Key::SignedInAs).replace("{name}", n)).unwrap_or_default());
        iv.sign_in.get().unwrap().setHidden(v.user.is_some());
        set(iv.said.get().unwrap(), &v.said);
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
