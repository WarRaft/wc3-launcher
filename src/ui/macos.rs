//! AppKit: one window in three columns, as the system's Settings. On the
//! left (a sidebar) the user (Sign in, Sign out) and the menu: Games (the
//! site's maps, searched and filtered, as cards: the site's Games page; a
//! map's own page: Play, Host, its games to join), Lobby (the joined
//! game's, as the game's own lobby: a row a slot), Warcraft III (the
//! folder, Play). In
//! the middle the menu's page. On the right the chat: its room chosen
//! (everyone's, the map's, the game's), its lines, a line to say. When the
//! game starts the window is the game and the chat beside it: one goes on
//! chatting in the game.
//!
//! Laid out by hand (a window of fixed size); drawn again from the lobby
//! on a timer.

use super::common::{self, PAGES, Page, ROWS, Who};
use crate::lobby::{Hosted, Lobby, MapQuery, Room, SiteMap};
use crate::text::{Key, t};
use crate::{Settings, check, lobby_game, play, status};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSAutoresizingMaskOptions, NSBackingStoreType, NSBox, NSBoxType, NSButton, NSColor, NSControlSize, NSFont, NSLineBreakMode,
    NSAlert, NSAlertFirstButtonReturn, NSMenu, NSMenuItem, NSModalResponseOK, NSTextFieldDelegate, NSTokenField, NSTokenFieldDelegate, NSOpenPanel, NSPopUpButton, NSScrollView, NSSearchField, NSSwitch, NSTableColumn, NSTableView, NSTableViewDataSource, NSTableViewDelegate, NSControlTextEditingDelegate, NSTableViewStyle, NSImage, NSImageView, NSTextField, NSTextView, NSView,
    NSVisualEffectBlendingMode, NSVisualEffectMaterial, NSVisualEffectState, NSVisualEffectView, NSWindow, NSWindowDelegate, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{MainThreadMarker, NSArray, NSIndexSet, NSInteger, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, NSTimer};
use std::cell::{Cell, OnceCell, RefCell};

/// The window's size, its columns' widths.
const W: f64 = 1200.0;
const H: f64 = 720.0;
/// The window's height with the strip over the side and the pages (the
/// version, its update), where the pages are empty at their top.
const BAR: f64 = 38.0;
const FULL: f64 = H + 14.0;
const SIDE: f64 = 230.0;
const CHAT: f64 = 380.0;
const MID: f64 = W - SIDE - CHAT;
/// The maps' cards' top (under the search; the filters' rows lower it,
/// by `FILTERS`) and bottom.
const MAPS_TOP: f64 = H - 122.0;
const FILTERS: f64 = 70.0;
const MAPS_BOTTOM: f64 = 12.0;
/// A card: its width (three in a row), its picture's side, its height.
const CARD_W: f64 = 172.0;
const CARD_GAP: f64 = 13.0;
const CARD_H: f64 = 226.0;

/// A page's icon (an SF Symbol) and colour, as the Settings' are.
fn icon(page: Page) -> (&'static str, (f64, f64, f64)) {
    match page {
        Page::Games => ("gamecontroller.fill", (0.30, 0.55, 1.0)),
        Page::Lobby => ("person.3.fill", (1.0, 0.62, 0.15)),
        Page::Game => ("play.fill", (0.85, 0.30, 0.30)),
        Page::Settings => ("gearshape.fill", (0.60, 0.60, 0.64)),
        Page::Reports => ("doc.text.fill", (0.35, 0.75, 0.45)),
    }
}

#[derive(Default)]
struct Ivars {
    window: OnceCell<Retained<NSWindow>>,
    settings: RefCell<Settings>,
    /// The game asked for, its window on its way to the whole screen.
    starting: RefCell<Option<crate::game::Asked>>,
    lobby: OnceCell<Lobby>,
    // The side: the user, the menu, what was done last.
    user: OnceCell<Retained<NSTextField>>,
    sign_in: OnceCell<Retained<NSButton>>,
    menu: OnceCell<Retained<NSTableView>>,
    said: OnceCell<Retained<NSTextField>>,
    update: OnceCell<(Retained<NSTextField>, Retained<NSButton>)>,
    pages: RefCell<Vec<Retained<NSView>>>,
    page: Cell<usize>,
    // Games: the search, the filters, the hosted switch; the maps, the
    // chosen one's description and games; Host, Join.
    search: OnceCell<Retained<NSSearchField>>,
    filters: OnceCell<Retained<NSButton>>,
    filter_row: OnceCell<Retained<NSView>>,
    players: OnceCell<Retained<NSPopUpButton>>,
    layout: OnceCell<Retained<NSPopUpButton>>,
    hosted: OnceCell<Retained<NSSwitch>>,
    /// The sets of tags hidden (the settings'): the pull-down (a new one,
    /// each shown again), the line saying them; the site's tags' names
    /// (offered as a set's typed).
    hide: OnceCell<Retained<NSPopUpButton>>,
    hidden_said: OnceCell<Retained<NSTextField>>,
    tag_names: RefCell<Vec<String>>,
    /// The maps' answers drawn (`View::maps_answered`).
    maps_answered: Cell<u64>,
    /// The maps' list (search, filters, cards) and a map's page: one shown.
    browse: OnceCell<Retained<NSView>>,
    grid: OnceCell<Retained<NSScrollView>>,
    no_maps: OnceCell<Retained<NSTextField>>,
    cards: RefCell<Vec<CardView>>,
    cards_drawn: RefCell<Vec<common::Card>>,
    /// The map chosen (its post): its page shown.
    chosen: RefCell<Option<String>>,
    map_view: OnceCell<Retained<NSView>>,
    map_title: OnceCell<Retained<NSTextField>>,
    map_facts: OnceCell<Retained<NSTextField>>,
    map_text: OnceCell<Retained<NSTextField>>,
    map_image: OnceCell<Retained<NSImageView>>,
    /// The picture the map's page shows (its path), none yet.
    map_image_of: RefCell<Option<String>>,
    quick_about: OnceCell<Retained<NSTextField>>,
    host_about: OnceCell<Retained<NSTextField>>,
    map_said: OnceCell<Retained<NSTextField>>,
    map_games: OnceCell<Retained<NSTextField>>,
    games: OnceCell<Retained<NSTableView>>,
    join: OnceCell<Retained<NSButton>>,
    quick: OnceCell<Retained<NSButton>>,
    host: OnceCell<Retained<NSButton>>,
    /// Every game hosted now (the maps' Games column).
    all_games: RefCell<Vec<Hosted>>,
    // Lobby: the joined game's name, its map (the countdown), its slots.
    room: OnceCell<Retained<NSTextField>>,
    room_map: OnceCell<Retained<NSTextField>>,
    not_in: OnceCell<Retained<NSTextField>>,
    /// What's going on (the lobby's steps said), over the buttons.
    room_said: OnceCell<Retained<NSTextField>>,
    start: OnceCell<Retained<NSButton>>,
    leave: OnceCell<Retained<NSButton>>,
    rows: RefCell<Vec<Row>>,
    // Warcraft III: the folder, what's there, Play.
    path: OnceCell<Retained<NSTextField>>,
    status: OnceCell<Retained<NSTextField>>,
    play: OnceCell<Retained<NSButton>>,
    // The chat: its column (moved beside the game), room, lines, line.
    chat_column: OnceCell<Retained<NSView>>,
    chat_rooms: OnceCell<Retained<NSPopUpButton>>,
    chat_log: OnceCell<Retained<NSTextView>>,
    chat: OnceCell<Retained<NSTextField>>,
    say: OnceCell<Retained<NSButton>>,
    room_ids: RefCell<Vec<String>>,
    chat_drawn: RefCell<(String, usize, String)>,
    /// The lobby's view last drawn, what its tables and slots show; the
    /// game joined last drawn.
    drawn: Cell<u64>,
    game_list: RefCell<Vec<Hosted>>,
    map_list: RefCell<Vec<SiteMap>>,
    room_drawn: RefCell<Option<Room>>,
    joined_drawn: RefCell<Option<String>>,
    /// The game's view (the keys given back to it after a line is said).
    game_view: OnceCell<Retained<NSView>>,
    /// The game asked for, started by a timer of its own (the lobby's
    /// keeps going while the game runs).
    asked: RefCell<Option<crate::game::Asked>>,
    // Reports: their list, the chosen one's text.
    report_table: OnceCell<Retained<NSTableView>>,
    report_text: OnceCell<Retained<NSTextView>>,
    reports: RefCell<Vec<crate::report::Report>>,
}

/// A map's card: a button of its picture and name (pressed: its page),
/// the line under, its badge; the picture's path, whether it's shown.
struct CardView {
    button: Retained<NSButton>,
    picture: String,
    shown: bool,
}

/// An image of a picture of the lobby's.
fn ns_image(p: &crate::lobby::Image) -> Option<Retained<NSImage>> {
    let data = objc2_foundation::NSData::with_bytes(&p.png());
    NSImage::initWithData(NSImage::alloc(), &data)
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

/// The launcher's look (colors.rs): the appearance it's in (the
/// system's), the window's background, the lists', the text, the
/// separators and the accent (System Settings > Appearance) as sRGB in it.
fn look(mtm: MainThreadMarker) -> crate::colors::Look {
    use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua, NSColorSpace};
    let app = NSApplication::sharedApplication(mtm);
    let appearance = app.effectiveAppearance();
    // SAFETY: AppKit's constants.
    let (aqua, dark_aqua) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
    let names = objc2_foundation::NSArray::from_slice(&[aqua, dark_aqua]);
    let dark = appearance.bestMatchFromAppearancesWithNames(&names).is_some_and(|n| &*n == dark_aqua);
    // The dynamic colours resolved in it.
    #[allow(deprecated)]
    let was = NSAppearance::currentAppearance();
    // SAFETY: the main thread's drawing appearance, put back below.
    #[allow(deprecated)]
    unsafe {
        NSAppearance::setCurrentAppearance(Some(&appearance))
    };
    let rgb = |c: Retained<NSColor>| {
        c.colorUsingColorSpace(&NSColorSpace::sRGBColorSpace()).map_or([0, 0, 0], |c| [c.redComponent(), c.greenComponent(), c.blueComponent()].map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8))
    };
    let (back, accent) = (rgb(NSColor::windowBackgroundColor()), rgb(NSColor::controlAccentColor()));
    let (block, text, border) = (rgb(NSColor::controlBackgroundColor()), rgb(NSColor::labelColor()), rgb(NSColor::separatorColor()));
    // SAFETY: as above.
    #[allow(deprecated)]
    unsafe {
        NSAppearance::setCurrentAppearance(was.as_deref())
    };
    crate::colors::Look { dark, back, block, text, accent, border }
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

    unsafe impl NSTableViewDataSource for Launcher {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn rows_in(&self, table: &NSTableView) -> NSInteger {
            let iv = self.ivars();
            let is = |c: &OnceCell<Retained<NSTableView>>| c.get().is_some_and(|g| std::ptr::eq(&**g, table));
            if is(&iv.menu) {
                PAGES.len() as NSInteger
            } else if is(&iv.report_table) {
                iv.reports.borrow().len() as NSInteger
            } else {
                iv.game_list.borrow().len() as NSInteger
            }
        }

        #[unsafe(method_id(tableView:objectValueForTableColumn:row:))]
        fn value_at(&self, table: &NSTableView, column: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<AnyObject>> {
            let text = column.and_then(|c| self.cell_text(table, c, row));
            text.map(|t| Retained::into_super(Retained::into_super(NSString::from_str(&t))))
        }
    }

    unsafe impl NSControlTextEditingDelegate for Launcher {}

    unsafe impl NSTextFieldDelegate for Launcher {}

    /// A set's tags typed: the site's that start so offered.
    unsafe impl NSTokenFieldDelegate for Launcher {
        #[unsafe(method_id(tokenField:completionsForSubstring:indexOfToken:indexOfSelectedItem:))]
        fn completions(&self, _: &NSTokenField, part: &NSString, _: NSInteger, _: *mut NSInteger) -> Option<Retained<NSArray>> {
            let part = part.to_string();
            let names = self.ivars().tag_names.borrow();
            let found: Vec<Retained<AnyObject>> = common::completions(&names, &part).iter().map(|n| Retained::into_super(Retained::into_super(NSString::from_str(n)))).collect();
            Some(NSArray::from_retained_slice(&found))
        }
    }

    /// The menu's rows: an icon and the page's name.
    unsafe impl NSTableViewDelegate for Launcher {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn view_for(&self, _: &NSTableView, _: Option<&NSTableColumn>, row: NSInteger) -> Option<Retained<NSView>> {
            usize::try_from(row).ok().and_then(|r| PAGES.get(r)).map(|p| menu_row(*p, self.mtm()))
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

        /// The game's window on the whole screen: the game asked for begins
        /// at its size.
        #[unsafe(method(windowDidEnterFullScreen:))]
        fn window_did_enter_full_screen(&self, _: &NSNotification) {
            crate::graphics::set_full_screen(&mut self.ivars().settings.borrow_mut(), true);
            self.begin_soon();
        }

        #[unsafe(method(windowDidFailToEnterFullScreen:))]
        fn window_did_fail_to_enter_full_screen(&self, _: &NSWindow) {
            self.begin_soon();
        }

        #[unsafe(method(windowDidExitFullScreen:))]
        fn window_did_exit_full_screen(&self, _: &NSNotification) {
            crate::graphics::set_full_screen(&mut self.ivars().settings.borrow_mut(), false);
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
            let Some(crate::Game::Ready(_, folder)) = game.as_deref().map(check) else { return };
            let said = match play(&folder) {
                Ok(()) => t(Key::Started).to_string(),
                Err(e) => e,
            };
            self.ivars().status.get().unwrap().setStringValue(&NSString::from_str(&said));
        }

        #[unsafe(method(tick:))]
        fn tick(&self, _: Option<&AnyObject>) {
            // A game that stopped (by wc3-run, or one that crashed the
            // launcher last time): said, its report shown.
            if let Some(said) = crate::report::stopped() {
                let iv = self.ivars();
                iv.status.get().unwrap().setStringValue(&NSString::from_str(&said));
                iv.said.get().unwrap().setStringValue(&NSString::from_str(&said));
                self.show_page(Page::Reports.index());
            }
            if super::common::play_at_start() {
                // SAFETY: the window's own button, on the main thread.
                unsafe { self.ivars().play.get().unwrap().performClick(None) };
            }
            if !crate::game::running() {
                if let Some(a) = crate::game::asked() {
                    *self.ivars().asked.borrow_mut() = Some(a);
                    // SAFETY: the target outlives the timer (the application's delegate).
                    unsafe {
                        let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.0, self, sel!(startGame:), None, false);
                    }
                }
            }
            // The chat beside the game drawn while it runs too.
            self.draw_lobby();
            if self.ivars().settings.borrow().colors_to_site {
                self.ivars().lobby.get().unwrap().send_look(look(self.mtm()));
            }
            crate::drive::step(self);
            crate::update::step(self.ivars().lobby.get().unwrap());
        }

        /// The game in the window, the chat beside it: the game's view
        /// its size (4:3, three quarters of the screen's height), the
        /// chat's column on its right; the menu's pages gone. A lobby's
        /// game is black and silent till its loading screen (wc3-run's own).
        #[unsafe(method(startGame:))]
        fn start_game(&self, _: Option<&AnyObject>) {
            let Some(a) = self.ivars().asked.borrow_mut().take() else { return };
            if self.ivars().game_view.get().is_some() {
                return;
            }
            let mtm = self.mtm();
            let window = self.ivars().window.get().unwrap();
            let screen = objc2_app_kit::NSScreen::mainScreen(mtm).map(|s| s.visibleFrame().size.height).unwrap_or(900.0);
            let h = (screen * 0.75 / 8.0).round() * 8.0;
            let w = (h * 4.0 / 3.0).round();
            // The title bar the window's own again (the game under none of it).
            window.setStyleMask(NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::Resizable);
            window.setCollectionBehavior(objc2_app_kit::NSWindowCollectionBehavior::FullScreenPrimary);
            window.setTitlebarAppearsTransparent(false);
            window.setTitleVisibility(NSWindowTitleVisibility::Visible);
            // The chat beside it, or the game the whole window (the switch).
            let chat_w = if self.ivars().settings.borrow().chat_in_game { CHAT } else { 0.0 };
            window.setContentSize(NSSize::new(w + chat_w, h));
            window.center();
            let content = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, w + chat_w, h));
            content.setWantsLayer(true);
            let view = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, w, h));
            // (The window made larger: the game with it, the chat its width.)
            view.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable);
            content.addSubview(&view);
            let chat = self.ivars().chat_column.get().unwrap();
            chat.removeFromSuperview();
            if chat_w > 0.0 {
                chat.setFrame(rect(w, 0.0, CHAT, h));
                chat.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin | NSAutoresizingMaskOptions::ViewHeightSizable);
                content.addSubview(chat);
            }
            window.setContentView(Some(&content));
            window.makeKeyAndOrderFront(None);
            let _ = self.ivars().game_view.set(view.clone());
            // Alt+Enter, Ctrl+Cmd+F in the game: from its events' turn,
            // done at AppKit's own.
            wc3_run::win::host::on_fullscreen_key(|| {
                let Some(mtm) = MainThreadMarker::new() else { return };
                if let Some(w) = NSApplication::sharedApplication(mtm).mainWindow() {
                    // SAFETY: a window's own action, with no sender.
                    let _: () = unsafe { msg_send![&*w, performSelector: sel!(toggleFullScreen:), withObject: None::<&AnyObject>, afterDelay: 0.0f64] };
                }
            });
            *self.ivars().starting.borrow_mut() = Some(a);
            if crate::graphics::full_screen(&self.ivars().settings.borrow().graphics) {
                window.toggleFullScreen(None);
            } else {
                self.begin_soon();
            }
        }

        /// The game asked for run in its view, the size it is now.
        #[unsafe(method(beginGame:))]
        fn begin_game(&self, _: Option<&AnyObject>) {
            let Some(a) = self.ivars().starting.borrow_mut().take() else { return };
            let ptr = Retained::into_raw(self.ivars().game_view.get().unwrap().clone()) as *mut std::ffi::c_void;
            wc3_run::win::host::embed(ptr);
            crate::game::run(a);
        }

        /// The chat's switch: beside the game, or the game the whole window.
        #[unsafe(method(chatInGame:))]
        fn chat_in_game(&self, sender: Option<&NSButton>) {
            let Some(b) = sender else { return };
            let mut s = self.ivars().settings.borrow_mut();
            s.chat_in_game = b.state() != 0;
            if let Err(e) = s.save() {
                eprintln!("wc3-launcher: settings not saved: {e}");
            }
        }

        /// The colours-to-the-site switch.
        #[unsafe(method(colorsToSite:))]
        fn colors_to_site(&self, sender: Option<&NSButton>) {
            let Some(b) = sender else { return };
            let mut s = self.ivars().settings.borrow_mut();
            s.colors_to_site = b.state() != 0;
            if let Err(e) = s.save() {
                eprintln!("wc3-launcher: settings not saved: {e}");
            }
        }

        /// The strip's button.
        #[unsafe(method(update:))]
        fn update(&self, _: Option<&AnyObject>) {
            crate::update::pressed(self.ivars().lobby.get().unwrap());
        }

        /// A page of the menu chosen.
        #[unsafe(method(pickPage:))]
        fn pick_page(&self, _: Option<&AnyObject>) {
            if let Ok(i) = usize::try_from(self.ivars().menu.get().unwrap().selectedRow()) {
                self.show_page(i);
            }
        }

        /// A graphics switch (its tag the setting's) turned on or off.
        #[unsafe(method(graphicsSwitch:))]
        fn graphics_switch(&self, sender: Option<&NSButton>) {
            let Some(b) = sender else { return };
            self.graphics_chosen(b.tag() as usize, usize::from(b.state() != 0));
        }

        /// A graphics choice (its tag the setting's) made.
        #[unsafe(method(graphicsChoice:))]
        fn graphics_choice(&self, sender: Option<&NSPopUpButton>) {
            let Some(p) = sender else { return };
            if let Ok(i) = usize::try_from(p.indexOfSelectedItem()) {
                self.graphics_chosen(p.tag() as usize, i);
            }
        }

        /// A report chosen: its text shown.
        #[unsafe(method(pickReport:))]
        fn pick_report(&self, _: Option<&AnyObject>) {
            self.draw_report();
        }

        #[unsafe(method(openReports:))]
        fn open_reports(&self, _: Option<&AnyObject>) {
            if let Err(e) = crate::report::show(self.chosen_report().as_deref()) {
                self.ivars().said.get().unwrap().setStringValue(&NSString::from_str(&e));
            }
        }

        #[unsafe(method(copyReport:))]
        fn copy_report(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let text = iv.report_text.get().unwrap().string();
            let board = objc2_app_kit::NSPasteboard::generalPasteboard();
            board.clearContents();
            // SAFETY: NSPasteboardTypeString is a constant of AppKit's.
            board.setString_forType(&text, unsafe { objc2_app_kit::NSPasteboardTypeString });
            iv.said.get().unwrap().setStringValue(&NSString::from_str(t(Key::Copied)));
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

        #[unsafe(method(leave:))]
        fn leave(&self, _: Option<&AnyObject>) {
            self.ivars().lobby.get().unwrap().leave();
        }

        /// Host: the chosen map hosted, its lobby joined.
        #[unsafe(method(host:))]
        fn host(&self, _: Option<&AnyObject>) {
            self.host_chosen(false);
        }

        /// Play: the chosen map's quick lobby joined (made if none has room).
        #[unsafe(method(quick:))]
        fn quick(&self, _: Option<&AnyObject>) {
            self.host_chosen(true);
        }

        /// A map's card pressed (its tag the map's place): its page shown.
        #[unsafe(method(pickCard:))]
        fn pick_card(&self, sender: Option<&NSButton>) {
            let Some(b) = sender else { return };
            let post = self.ivars().map_list.borrow().get(b.tag() as usize).map(|m| m.post.clone());
            self.choose_map(post);
        }

        /// Back to the maps.
        #[unsafe(method(back:))]
        fn back(&self, _: Option<&AnyObject>) {
            self.choose_map(None);
        }

        /// The search, a filter or the hosted switch changed: the maps asked again.
        #[unsafe(method(search:))]
        fn search(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let at = |p: &OnceCell<Retained<NSPopUpButton>>, list: &[&str]| usize::try_from(p.get().unwrap().indexOfSelectedItem()).ok().and_then(|i| list.get(i)).copied().unwrap_or("").to_string();
            let q = MapQuery {
                q: iv.search.get().unwrap().stringValue().to_string(),
                players: at(&iv.players, &common::PLAYERS),
                layout: at(&iv.layout, &common::LAYOUTS),
                hosted: iv.hosted.get().unwrap().state() != 0,
                hide: iv.settings.borrow().hide.clone(),
            };
            // The filters' button marked while one's on.
            let on = !q.players.is_empty() || !q.layout.is_empty() || !q.hide.is_empty();
            iv.filters.get().unwrap().setTitle(&NSString::from_str(&common::filters_title(on)));
            iv.lobby.get().unwrap().ask_maps(q);
        }

        /// The filters' row shown or hidden (the maps' table under it).
        #[unsafe(method(filters:))]
        fn filters(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let row = iv.filter_row.get().unwrap();
            let show = row.isHidden();
            row.setHidden(!show);
            let top = if show { MAPS_TOP - FILTERS } else { MAPS_TOP };
            iv.grid.get().unwrap().setFrame(rect(24.0, MAPS_BOTTOM, MID - 48.0, top - MAPS_BOTTOM));
            *iv.cards_drawn.borrow_mut() = Vec::new();
            self.draw_cards();
        }

        /// The hidden tags' pull-down: a new set, or one shown again.
        #[unsafe(method(hideTags:))]
        fn hide_tags(&self, _: Option<&AnyObject>) {
            let at = self.ivars().hide.get().unwrap().indexOfSelectedItem();
            match at {
                1 => self.new_set(),
                n if n >= 3 => {
                    common::remove_set(&mut self.ivars().settings.borrow_mut(), (n - 3) as usize);
                    self.draw_hidden();
                    unsafe { msg_send![self, search: Option::<&AnyObject>::None] }
                }
                _ => {}
            }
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
            common::slot_who(self.ivars().lobby.get().unwrap(), slot, who);
        }

        #[unsafe(method(slotTeam:))]
        fn slot_team(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "team");
        }

        #[unsafe(method(slotColor:))]
        fn slot_color(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "color");
        }

        #[unsafe(method(slotRace:))]
        fn slot_race(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "race");
        }

        #[unsafe(method(slotHandicap:))]
        fn slot_handicap(&self, sender: Option<&NSPopUpButton>) {
            self.slot_set(sender, "handicap");
        }

        #[unsafe(method(start:))]
        fn start(&self, _: Option<&AnyObject>) {
            self.ivars().lobby.get().unwrap().start_mine();
        }

        /// A chat room chosen.
        #[unsafe(method(pickRoom:))]
        fn pick_room(&self, _: Option<&AnyObject>) {
            let iv = self.ivars();
            let i = usize::try_from(iv.chat_rooms.get().unwrap().indexOfSelectedItem()).ok();
            let ids = iv.room_ids.borrow().clone();
            if let Some(room) = i.and_then(|i| ids.get(i)) {
                iv.lobby.get().unwrap().chat_rooms(&ids, room);
                self.draw_lobby();
            }
        }

        #[unsafe(method(say:))]
        fn say(&self, _: Option<&AnyObject>) {
            let chat = self.ivars().chat.get().unwrap();
            self.ivars().lobby.get().unwrap().chat_say(&chat.stringValue().to_string());
            chat.setStringValue(&NSString::from_str(""));
            // In the game: Enter said the line, the keys the game's again.
            if let (true, Some(v)) = (crate::game::running(), self.ivars().game_view.get()) {
                self.ivars().window.get().unwrap().makeFirstResponder(Some(v));
            }
        }

        #[unsafe(method(signIn:))]
        fn sign_in(&self, _: Option<&AnyObject>) {
            let lobby = self.ivars().lobby.get().unwrap();
            if lobby.view().user.is_some() { lobby.sign_out() } else { lobby.sign_in() }
        }
    }
);

/// A row of the menu: a rounded square of the page's colour with its
/// icon in white, its name.
fn menu_row(page: Page, mtm: MainThreadMarker) -> Retained<NSView> {
    let row = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, SIDE - 40.0, 30.0));
    let (symbol, (r, g, b)) = icon(page);
    let square = NSBox::new(mtm);
    square.setBoxType(NSBoxType::Custom);
    square.setBorderWidth(0.0);
    square.setCornerRadius(5.0);
    square.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0));
    square.setFrame(rect(4.0, 4.0, 22.0, 22.0));
    row.addSubview(&square);
    if let Some(image) = NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(symbol), None) {
        let icon = NSImageView::imageViewWithImage(&image, mtm);
        icon.setContentTintColor(Some(&NSColor::whiteColor()));
        icon.setFrame(rect(7.0, 7.0, 16.0, 16.0));
        row.addSubview(&icon);
    }
    let name = NSTextField::labelWithString(&NSString::from_str(page.title()), mtm);
    name.setFont(Some(&NSFont::systemFontOfSize(13.0)));
    name.setFrame(rect(34.0, 6.0, SIDE - 80.0, 18.0));
    row.addSubview(&name);
    row
}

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

    /// The window: the side (the user, the menu), the menu's pages, the chat.
    fn build(&self) {
        let mtm = self.mtm();
        // SAFETY: not released when closed (set below).
        let window = unsafe {
            NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                rect(0.0, 0.0, W, FULL),
                NSWindowStyleMask::Titled | NSWindowStyleMask::Closable | NSWindowStyleMask::Miniaturizable | NSWindowStyleMask::FullSizeContentView,
                NSBackingStoreType::Buffered,
                false,
            )
        };
        unsafe { window.setReleasedWhenClosed(false) };
        window.setTitle(&NSString::from_str(t(Key::Title)));
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        let view = window.contentView().unwrap();

        let label = |parent: &NSView, s: &str, frame: NSRect| {
            let l = NSTextField::labelWithString(&NSString::from_str(s), mtm);
            l.setFrame(frame);
            parent.addSubview(&l);
            l
        };
        let wrapping = |parent: &NSView, frame: NSRect| {
            let l = NSTextField::wrappingLabelWithString(&NSString::from_str(""), mtm);
            l.setFrame(frame);
            l.setSelectable(true);
            parent.addSubview(&l);
            l
        };
        let button = |parent: &NSView, k: Key, action, frame: NSRect| {
            let b = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(t(k)), Some(self), Some(action), mtm) };
            b.setFrame(frame);
            parent.addSubview(&b);
            b
        };
        let title = |parent: &NSView, s: &str| {
            let l = label(parent, s, rect(24.0, H - 70.0, MID - 48.0, 30.0));
            l.setFont(Some(&NSFont::boldSystemFontOfSize(22.0)));
            l.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            l
        };
        let table = |parent: &NSView, frame: NSRect, cols: &[(&str, Key, i32)], action| {
            let scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), frame);
            scroll.setHasVerticalScroller(true);
            scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
            let tv = NSTableView::initWithFrame(NSTableView::alloc(mtm), rect(0.0, 0.0, frame.size.width, frame.size.height));
            for (id, k, width) in cols {
                let c = NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str(id));
                c.setTitle(&NSString::from_str(t(*k)));
                c.setWidth(*width as f64);
                tv.addTableColumn(&c);
            }
            tv.setUsesAlternatingRowBackgroundColors(true);
            // The last column takes what's left of the table's width.
            tv.sizeLastColumnToFit();
            // SAFETY: the data source and target outlive the table (the application's delegate).
            unsafe {
                tv.setDataSource(Some(ProtocolObject::from_ref(self)));
                tv.setTarget(Some(self));
                tv.setAction(Some(action));
            }
            scroll.setDocumentView(Some(&tv));
            parent.addSubview(&scroll);
            tv
        };
        let page = || {
            let p = NSView::initWithFrame(NSView::alloc(mtm), rect(SIDE, 0.0, MID, H));
            p.setHidden(true);
            view.addSubview(&p);
            p
        };

        // The side: the user, Sign in (out), the menu, what was done last.
        let side = NSVisualEffectView::initWithFrame(NSVisualEffectView::alloc(mtm), rect(0.0, 0.0, SIDE, FULL - BAR));
        side.setMaterial(NSVisualEffectMaterial::Sidebar);
        side.setBlendingMode(NSVisualEffectBlendingMode::BehindWindow);
        side.setState(NSVisualEffectState::FollowsWindowActiveState);
        view.addSubview(&side);
        let user = label(&side, "", rect(20.0, H - 84.0, SIDE - 40.0, 22.0));
        user.setFont(Some(&NSFont::boldSystemFontOfSize(15.0)));
        user.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let sign_in = button(&side, Key::SignIn, sel!(signIn:), rect(14.0, H - 120.0, SIDE - 28.0, 30.0));
        let menu_scroll = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(8.0, 130.0, SIDE - 16.0, H - 270.0));
        menu_scroll.setDrawsBackground(false);
        menu_scroll.setBorderType(objc2_app_kit::NSBorderType::NoBorder);
        let menu = NSTableView::initWithFrame(NSTableView::alloc(mtm), rect(0.0, 0.0, SIDE - 16.0, H - 270.0));
        menu.setStyle(NSTableViewStyle::SourceList);
        menu.setHeaderView(None);
        menu.setRowHeight(34.0);
        menu.setBackgroundColor(&NSColor::clearColor());
        menu.setFocusRingType(objc2_app_kit::NSFocusRingType::None);
        menu.addTableColumn(&NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), &NSString::from_str("page")));
        menu.sizeLastColumnToFit();
        // SAFETY: the data source and target outlive the table.
        unsafe {
            menu.setDataSource(Some(ProtocolObject::from_ref(self)));
            menu.setDelegate(Some(ProtocolObject::from_ref(self)));
            menu.setTarget(Some(self));
            menu.setAction(Some(sel!(pickPage:)));
        }
        menu_scroll.setDocumentView(Some(&menu));
        side.addSubview(&menu_scroll);
        let said = wrapping(&side, rect(16.0, 76.0, SIDE - 32.0, 50.0));
        said.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
        said.setTextColor(Some(&NSColor::secondaryLabelColor()));

        // The strip: past the window's own buttons.
        let bar = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, FULL - BAR, SIDE + MID, BAR));
        view.addSubview(&bar);
        let under = NSBox::new(mtm);
        under.setBoxType(NSBoxType::Separator);
        under.setFrame(rect(0.0, 0.0, SIDE + MID, 1.0));
        bar.addSubview(&under);
        let header = label(&bar, t(Key::Header), rect(88.0, 10.0, SIDE + MID - 100.0, 18.0));
        header.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        // The version and its update: the side's bottom.
        let version = label(&side, "", rect(16.0, 44.0, SIDE - 32.0, 16.0));
        version.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
        version.setTextColor(Some(&NSColor::secondaryLabelColor()));
        version.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let update = button(&side, Key::UpdateCheck, sel!(update:), rect(10.0, 8.0, SIDE - 20.0, 30.0));

        // Games: the site's maps (searched, filtered, the hosted only),
        // the chosen one's games.
        let games_page = page();
        let browse = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, MID, H));
        games_page.addSubview(&browse);
        title(&browse, Page::Games.title());
        let search = NSSearchField::initWithFrame(NSSearchField::alloc(mtm), rect(24.0, H - 112.0, 220.0, 28.0));
        search.setPlaceholderString(Some(&NSString::from_str(t(Key::SearchMaps))));
        // SAFETY: the target outlives the field.
        unsafe {
            search.setTarget(Some(self));
            search.setAction(Some(sel!(search:)));
        }
        browse.addSubview(&search);
        let filters = button(&browse, Key::Filters, sel!(filters:), rect(250.0, H - 114.0, 110.0, 32.0));
        let hosted = NSSwitch::initWithFrame(NSSwitch::alloc(mtm), rect(370.0, H - 110.0, 40.0, 24.0));
        // SAFETY: the target outlives the switch.
        unsafe {
            hosted.setTarget(Some(self));
            hosted.setAction(Some(sel!(search:)));
        }
        browse.addSubview(&hosted);
        label(&browse, t(Key::HostedOnly), rect(416.0, H - 108.0, MID - 440.0, 20.0));
        // Two rows: the players and the type; the hidden tags.
        let filter_row = NSView::initWithFrame(NSView::alloc(mtm), rect(24.0, H - 186.0, MID - 48.0, 64.0));
        filter_row.setHidden(true);
        browse.addSubview(&filter_row);
        let choice = |x: f64, name: Key, items: Vec<String>| {
            label(&filter_row, t(name), rect(x, 40.0, 70.0, 20.0));
            let p = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(x + 72.0, 36.0, 140.0, 26.0), false);
            fill(&p, &items, Some(0), mtm);
            // SAFETY: the target outlives the pop-up.
            unsafe {
                p.setTarget(Some(self));
                p.setAction(Some(sel!(search:)));
            }
            filter_row.addSubview(&p);
            p
        };
        let players = choice(0.0, Key::ColPlayers, common::players_items());
        let layout = choice(240.0, Key::ColType, common::layout_items());
        let hide = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(0.0, 2.0, 150.0, 26.0), true);
        // SAFETY: the target outlives the pull-down.
        unsafe {
            hide.setTarget(Some(self));
            hide.setAction(Some(sel!(hideTags:)));
        }
        filter_row.addSubview(&hide);
        let hidden_said = label(&filter_row, "", rect(160.0, 6.0, MID - 48.0 - 160.0, 20.0));
        hidden_said.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        hidden_said.setTextColor(Some(&NSColor::secondaryLabelColor()));
        // The cards: a scroll of buttons (made as the maps come).
        let grid = NSScrollView::initWithFrame(NSScrollView::alloc(mtm), rect(24.0, MAPS_BOTTOM, MID - 48.0, MAPS_TOP - MAPS_BOTTOM));
        grid.setHasVerticalScroller(true);
        grid.setDrawsBackground(false);
        grid.setBorderType(objc2_app_kit::NSBorderType::NoBorder);
        grid.setDocumentView(Some(&NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, MID - 48.0, 10.0))));
        browse.addSubview(&grid);
        let no_maps = wrapping(&browse, rect(24.0, MAPS_TOP - 60.0, MID - 48.0, 50.0));
        no_maps.setTextColor(Some(&NSColor::secondaryLabelColor()));

        // A map's page: back, its name, what it is, its picture and
        // description; Play, Host and what they do; what's going on; its
        // games, Join.
        let map_view = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, MID, H));
        map_view.setHidden(true);
        games_page.addSubview(&map_view);
        button(&map_view, Key::Back, sel!(back:), rect(14.0, H - 74.0, 150.0, 30.0));
        let map_title = label(&map_view, "", rect(24.0, H - 112.0, MID - 48.0, 30.0));
        map_title.setFont(Some(&NSFont::boldSystemFontOfSize(22.0)));
        map_title.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let map_image = NSImageView::initWithFrame(NSImageView::alloc(mtm), rect(24.0, H - 300.0, 176.0, 176.0));
        map_image.setImageScaling(objc2_app_kit::NSImageScaling::ScaleProportionallyUpOrDown);
        map_image.setWantsLayer(true);
        if let Some(l) = map_image.layer() {
            l.setCornerRadius(8.0);
            l.setMasksToBounds(true);
        }
        map_view.addSubview(&map_image);
        let map_facts = label(&map_view, "", rect(214.0, H - 144.0, MID - 238.0, 20.0));
        map_facts.setTextColor(Some(&NSColor::secondaryLabelColor()));
        map_facts.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
        let map_text = wrapping(&map_view, rect(214.0, H - 300.0, MID - 238.0, 150.0));
        map_text.cell().unwrap().setTruncatesLastVisibleLine(true);
        let quick = button(&map_view, Key::Play, sel!(quick:), rect(18.0, H - 352.0, 170.0, 40.0));
        quick.setKeyEquivalent(&NSString::from_str("\r"));
        quick.setControlSize(NSControlSize::Large);
        let quick_about = wrapping(&map_view, rect(200.0, H - 352.0, MID - 224.0, 38.0));
        quick_about.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
        let host = button(&map_view, Key::Host, sel!(host:), rect(18.0, H - 398.0, 170.0, 34.0));
        let host_about = wrapping(&map_view, rect(200.0, H - 398.0, MID - 224.0, 34.0));
        host_about.setFont(Some(&NSFont::systemFontOfSize(NSFont::smallSystemFontSize())));
        let map_said = wrapping(&map_view, rect(24.0, H - 452.0, MID - 48.0, 42.0));
        map_said.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        map_said.setTextColor(Some(&NSColor::systemBlueColor()));
        let map_games = wrapping(&map_view, rect(24.0, H - 486.0, MID - 48.0, 34.0));
        map_games.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        let games = table(
            &map_view,
            rect(24.0, 56.0, MID - 48.0, H - 492.0 - 56.0),
            &common::GAME_COLUMNS,
            sel!(pickGame:),
        );
        // SAFETY: the target outlives the table.
        unsafe { games.setDoubleAction(Some(sel!(join:))) };
        let join = button(&map_view, Key::Join, sel!(join:), rect(MID - 144.0, 16.0, 120.0, 32.0));

        // Lobby.
        let lobby_page = page();
        let room = title(&lobby_page, "");
        let room_map = label(&lobby_page, "", rect(24.0, H - 94.0, MID - 48.0, 20.0));
        room_map.setTextColor(Some(&NSColor::secondaryLabelColor()));
        let not_in = wrapping(&lobby_page, rect(24.0, H - 140.0, MID - 48.0, 60.0));
        not_in.setStringValue(&NSString::from_str(t(Key::NotInGame)));
        let room_said = wrapping(&lobby_page, rect(24.0, 58.0, MID - 48.0, 44.0));
        room_said.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
        room_said.setTextColor(Some(&NSColor::systemBlueColor()));
        let start = button(&lobby_page, Key::Start, sel!(start:), rect(MID - 144.0, 16.0, 120.0, 32.0));
        let leave = button(&lobby_page, Key::Leave, sel!(leave:), rect(MID - 272.0, 16.0, 120.0, 32.0));
        let small = NSFont::systemFontOfSize(NSFont::smallSystemFontSize());
        let mut rows = Vec::new();
        for i in 0..ROWS {
            let y = H - 140.0 - i as f64 * 30.0;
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
                lobby_page.addSubview(&p);
                p
            };
            let swatch = NSBox::new(mtm);
            swatch.setBoxType(NSBoxType::Custom);
            swatch.setBorderWidth(0.0);
            swatch.setCornerRadius(3.0);
            swatch.setFrame(rect(24.0, y + 5.0, 12.0, 14.0));
            swatch.setHidden(true);
            lobby_page.addSubview(&swatch);
            rows.push(Row {
                swatch,
                who: popup(42.0, 150.0, sel!(slotWho:)),
                team: popup(196.0, 100.0, sel!(slotTeam:)),
                color: popup(300.0, 104.0, sel!(slotColor:)),
                race: popup(408.0, 100.0, sel!(slotRace:)),
                handicap: popup(512.0, 66.0, sel!(slotHandicap:)),
                whos: Vec::new(),
            });
        }

        // Warcraft III: the folder, what's there, Play.
        let game_page = page();
        title(&game_page, t(Key::MenuGame));
        label(&game_page, t(Key::Folder), rect(24.0, H - 110.0, MID - 48.0, 20.0));
        let path = label(&game_page, "", rect(24.0, H - 134.0, MID - 48.0, 20.0));
        path.setSelectable(true);
        path.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        button(&game_page, Key::Choose, sel!(choose:), rect(18.0, H - 174.0, 130.0, 32.0));
        let status = wrapping(&game_page, rect(24.0, H - 240.0, MID - 48.0, 50.0));
        let play = button(&game_page, Key::Play, sel!(play:), rect(18.0, H - 284.0, 130.0, 32.0));

        // Settings: the game's graphics (graphics.rs), a row each.
        let settings_page = page();
        title(&settings_page, t(Key::MenuSettings));
        let note = label(&settings_page, t(Key::SettingsNote), rect(24.0, H - 100.0, MID - 48.0, 20.0));
        note.setTextColor(Some(&NSColor::secondaryLabelColor()));
        {
            let kept = self.ivars().settings.borrow().graphics.clone();
            for (at, g) in crate::graphics::SETTINGS.iter().enumerate() {
                let y = H - 146.0 - at as f64 * 34.0;
                let shown = crate::graphics::shown(&kept, at);
                match g.kind {
                    crate::graphics::Kind::Switch => {
                        // SAFETY: the target outlives the box.
                        let b = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::from_str(crate::graphics::words(g.title)), Some(self), Some(sel!(graphicsSwitch:)), mtm) };
                        b.setFrame(rect(24.0, y, MID - 48.0, 24.0));
                        b.setTag(at as NSInteger);
                        b.setState(shown as NSInteger);
                        settings_page.addSubview(&b);
                    }
                    crate::graphics::Kind::Choice(_) => {
                        label(&settings_page, crate::graphics::words(g.title), rect(24.0, y + 3.0, 220.0, 20.0));
                        let p = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(250.0, y, 220.0, 26.0), false);
                        fill(&p, &g.choices().iter().map(|c| c.to_string()).collect::<Vec<_>>(), Some(shown), mtm);
                        p.setTag(at as NSInteger);
                        // SAFETY: the target outlives the pop-up.
                        unsafe {
                            p.setTarget(Some(self));
                            p.setAction(Some(sel!(graphicsChoice:)));
                        }
                        settings_page.addSubview(&p);
                    }
                }
            }
        }

        // The launcher's colours to the site (colors.rs).
        {
            let y = H - 146.0 - crate::graphics::SETTINGS.len() as f64 * 34.0 - 16.0;
            // SAFETY: the target outlives the box.
            let b = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::from_str(t(Key::ColorsToSite)), Some(self), Some(sel!(colorsToSite:)), mtm) };
            b.setFrame(rect(24.0, y, MID - 48.0, 24.0));
            b.setState(self.ivars().settings.borrow().colors_to_site as NSInteger);
            settings_page.addSubview(&b);
            let about = wrapping(&settings_page, rect(44.0, y - 56.0, MID - 68.0, 52.0));
            about.setStringValue(&NSString::from_str(t(Key::ColorsToSiteAbout)));
            about.setTextColor(Some(&NSColor::secondaryLabelColor()));
        }

        // Reports: each run of the game's (report.rs), its text, the folder.
        let reports_page = page();
        title(&reports_page, t(Key::MenuReports));
        let report_table = table(&reports_page, rect(24.0, H - 260.0, MID - 48.0, 170.0), &[("report", Key::MenuReports, 400)], sel!(pickReport:));
        report_table.setHeaderView(None);
        let text_scroll = NSTextView::scrollableTextView(mtm);
        text_scroll.setFrame(rect(24.0, 64.0, MID - 48.0, H - 336.0));
        text_scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
        let report_text = text_scroll.documentView().unwrap().downcast::<NSTextView>().expect("a text view");
        report_text.setEditable(false);
        report_text.setFont(NSFont::userFixedPitchFontOfSize(11.0).as_deref());
        report_text.setTextContainerInset(NSSize::new(4.0, 6.0));
        reports_page.addSubview(&text_scroll);
        button(&reports_page, Key::OpenFolder, sel!(openReports:), rect(18.0, 16.0, 190.0, 32.0));
        button(&reports_page, Key::Copy, sel!(copyReport:), rect(214.0, 16.0, 130.0, 32.0));

        // The chat: its own column (beside the game later).
        let column = NSView::initWithFrame(NSView::alloc(mtm), rect(W - CHAT, 0.0, CHAT, FULL));
        view.addSubview(&column);
        let line = NSBox::new(mtm);
        line.setBoxType(NSBoxType::Separator);
        line.setFrame(rect(0.0, 0.0, 1.0, FULL));
        line.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        column.addSubview(&line);
        // SAFETY: the target outlives the box.
        let in_game = unsafe { NSButton::checkboxWithTitle_target_action(&NSString::from_str(t(Key::ChatInGame)), Some(self), Some(sel!(chatInGame:)), mtm) };
        in_game.setFrame(rect(16.0, FULL - 66.0, CHAT - 32.0, 22.0));
        in_game.setState(self.ivars().settings.borrow().chat_in_game as NSInteger);
        in_game.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        column.addSubview(&in_game);
        let rooms = NSPopUpButton::initWithFrame_pullsDown(NSPopUpButton::alloc(mtm), rect(14.0, FULL - 100.0, CHAT - 30.0, 28.0), false);
        rooms.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinYMargin);
        // SAFETY: the target outlives the pop-up.
        unsafe {
            rooms.setTarget(Some(self));
            rooms.setAction(Some(sel!(pickRoom:)));
        }
        column.addSubview(&rooms);
        let log_scroll = NSTextView::scrollableTextView(mtm);
        log_scroll.setFrame(rect(16.0, 52.0, CHAT - 32.0, FULL - 160.0));
        log_scroll.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        log_scroll.setBorderType(objc2_app_kit::NSBorderType::BezelBorder);
        let log = log_scroll.documentView().unwrap().downcast::<NSTextView>().expect("a text view");
        log.setEditable(false);
        log.setFont(Some(&NSFont::systemFontOfSize(13.0)));
        log.setTextContainerInset(NSSize::new(4.0, 6.0));
        column.addSubview(&log_scroll);
        let chat = NSTextField::new(mtm);
        chat.setFrame(rect(16.0, 16.0, CHAT - 130.0, 24.0));
        unsafe { chat.setTarget(Some(self)) };
        unsafe { chat.setAction(Some(sel!(say:))) };
        column.addSubview(&chat);
        let say = button(&column, Key::Say, sel!(say:), rect(CHAT - 108.0, 12.0, 92.0, 32.0));

        window.center();
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.makeKeyAndOrderFront(None);
        let iv = self.ivars();
        let _ = (iv.window.set(window), iv.user.set(user), iv.sign_in.set(sign_in), iv.menu.set(menu), iv.said.set(said), iv.update.set((version, update)));
        *iv.pages.borrow_mut() = vec![games_page, lobby_page, game_page, settings_page, reports_page];
        let _ = (iv.report_table.set(report_table), iv.report_text.set(report_text));
        let _ = (iv.search.set(search), iv.filters.set(filters), iv.filter_row.set(filter_row), iv.players.set(players), iv.layout.set(layout), iv.hosted.set(hosted));
        let _ = (iv.hide.set(hide), iv.hidden_said.set(hidden_said));
        self.draw_hidden();
        // The filters' button marked if sets are kept.
        if !iv.settings.borrow().hide.is_empty() {
            iv.filters.get().unwrap().setTitle(&NSString::from_str(&common::filters_title(true)));
        }
        let _ = (iv.games.set(games), iv.join.set(join), iv.host.set(host), iv.quick.set(quick), iv.browse.set(browse), iv.grid.set(grid), iv.no_maps.set(no_maps));
        let _ = (iv.map_view.set(map_view), iv.map_title.set(map_title), iv.map_facts.set(map_facts), iv.map_text.set(map_text), iv.map_image.set(map_image));
        let _ = (iv.quick_about.set(quick_about), iv.host_about.set(host_about), iv.map_said.set(map_said), iv.map_games.set(map_games));
        let _ = (iv.room.set(room), iv.room_map.set(room_map), iv.not_in.set(not_in), iv.room_said.set(room_said), iv.start.set(start), iv.leave.set(leave));
        *iv.rows.borrow_mut() = rows;
        let _ = (iv.path.set(path), iv.status.set(status), iv.play.set(play));
        let _ = (iv.chat_column.set(column), iv.chat_rooms.set(rooms), iv.chat_log.set(log), iv.chat.set(chat), iv.say.set(say));
        let lobby = Lobby::start(iv.settings.borrow().token.clone());
        crate::update::start(lobby.clone());
        let _ = iv.lobby.set(lobby);
        iv.menu.get().unwrap().reloadData();
        crate::report::check_last();
        self.show_page(0);
        self.show();
        self.draw_lobby();
        // SAFETY: the target outlives the timer (the application's delegate).
        unsafe {
            let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.25, self, sel!(tick:), None, true);
        }

        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        app.setMainMenu(Some(&menu_bar(mtm)));
        if !crate::drive::driven() {
            #[allow(deprecated)]
            app.activateIgnoringOtherApps(true);
        }
    }

    /// The game begun at the loop's next turn, not inside the window's
    /// notice (it never returns).
    fn begin_soon(&self) {
        if self.ivars().starting.borrow().is_some() {
            // SAFETY: the target outlives the timer (the application's delegate).
            unsafe {
                let _ = NSTimer::scheduledTimerWithTimeInterval_target_selector_userInfo_repeats(0.0, self, sel!(beginGame:), None, false);
            }
        }
    }

    /// Graphics setting `at` chosen as `i`: kept.
    fn graphics_chosen(&self, at: usize, i: usize) {
        let mut s = self.ivars().settings.borrow_mut();
        crate::graphics::choose(&mut s.graphics, at, i);
        if let Err(e) = s.save() {
            self.ivars().said.get().unwrap().setStringValue(&NSString::from_str(&e.to_string()));
        }
    }

    /// The menu's page `i` shown, chosen in the menu.
    fn show_page(&self, i: usize) {
        let iv = self.ivars();
        iv.page.set(i);
        for (j, p) in iv.pages.borrow().iter().enumerate() {
            p.setHidden(j != i);
        }
        select(iv.menu.get().unwrap(), Some(i));
        if PAGES.get(i) == Some(&Page::Reports) {
            self.draw_reports();
        }
    }

    /// The report chosen, if one is.
    fn chosen_report(&self) -> Option<std::path::PathBuf> {
        let iv = self.ivars();
        let row = usize::try_from(iv.report_table.get()?.selectedRow()).ok()?;
        iv.reports.borrow().get(row).map(|r| r.path.clone())
    }

    /// The chosen report's text shown.
    fn draw_report(&self) {
        let text = self.chosen_report().map(|p| crate::report::text(&p)).unwrap_or_default();
        self.ivars().report_text.get().unwrap().setString(&NSString::from_str(&text));
    }

    /// The reports listed again, the newest chosen and shown.
    fn draw_reports(&self) {
        let iv = self.ivars();
        *iv.reports.borrow_mut() = crate::report::list();
        let table = iv.report_table.get().unwrap();
        table.reloadData();
        if iv.reports.borrow().is_empty() {
            iv.report_text.get().unwrap().setString(&NSString::from_str(t(Key::NoReports)));
        } else {
            select(table, Some(0));
            self.draw_report();
        }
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

    /// A table's cell: the menu's, a game's, a map's.
    fn cell_text(&self, table: &NSTableView, column: &NSTableColumn, row: NSInteger) -> Option<String> {
        let iv = self.ivars();
        let col = column.identifier().to_string();
        let row = usize::try_from(row).ok()?;
        let is = |c: &OnceCell<Retained<NSTableView>>| c.get().is_some_and(|g| std::ptr::eq(&**g, table));
        if is(&iv.menu) {
            return PAGES.get(row).map(|p| p.title().to_string());
        }
        if is(&iv.report_table) {
            return iv.reports.borrow().get(row).map(|r| r.title.clone());
        }
        Some(common::game_cell(iv.game_list.borrow().get(row)?, &col))
    }

    /// A slot's choice sent: `what` (team, color, race, handicap), the
    /// pop-up's item made its value.
    fn slot_set(&self, sender: Option<&NSPopUpButton>, what: &str) {
        let Some(p) = sender else { return };
        let Ok(i) = usize::try_from(p.indexOfSelectedItem()) else { return };
        // Drawn again from the site's answer (a choice refused put back).
        *self.ivars().room_drawn.borrow_mut() = None;
        self.ivars().lobby.get().unwrap().set_slot(p.tag() as usize, what, common::slot_value(what, i));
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

        // Joined (hosted, or joined): its lobby shown, its chat.
        if *iv.joined_drawn.borrow() != v.joined {
            *iv.joined_drawn.borrow_mut() = v.joined.clone();
            if v.joined.is_some() {
                self.show_page(Page::Lobby.index());
            }
        }

        let maps_changed = *iv.map_list.borrow() != v.maps;
        let games_changed = *iv.all_games.borrow() != v.games;
        // An answer with no maps changes no list: its line said still.
        let answered = v.maps_answered != iv.maps_answered.replace(v.maps_answered);
        if maps_changed || games_changed || answered {
            *iv.map_list.borrow_mut() = v.maps.clone();
            *iv.all_games.borrow_mut() = v.games.clone();
            self.draw_cards();
        }
        self.draw_pictures();
        self.draw_map(&v);
        self.draw_map_games(&v);

        self.buttons(&v);
        self.draw_room(v.room.as_ref());
        self.draw_rooms(&v);
        self.draw_chat(&v);
        set(iv.said.get().unwrap(), &v.said);
        set(iv.room_said.get().unwrap(), if v.joined.is_some() { &v.said } else { "" });
        let (line, button) = iv.update.get().unwrap();
        let text = v.update.text();
        set(line, &text);
        line.setToolTip(Some(&NSString::from_str(&text)));
        let (title, can) = v.update.button();
        button.setTitle(&NSString::from_str(title));
        button.setEnabled(can);
    }

    /// Join (Leave), Host, Start: whether they can.
    fn buttons(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let b = common::buttons(v, iv.games.get().unwrap().selectedRow() >= 0, !iv.game_list.borrow().is_empty(), self.chosen_map().is_some());
        let join = iv.join.get().unwrap();
        join.setTitle(&NSString::from_str(b.join));
        join.setEnabled(b.join_enabled);
        join.setHidden(!b.join_shown);
        iv.host.get().unwrap().setEnabled(b.host_enabled);
        iv.quick.get().unwrap().setEnabled(b.quick_enabled);
        iv.start.get().unwrap().setEnabled(b.start_enabled);
        iv.leave.get().unwrap().setHidden(!b.leave_shown);
        iv.games.get().unwrap().setEnabled(b.games_enabled);
        iv.user.get().unwrap().setStringValue(&NSString::from_str(&b.user));
        iv.sign_in.get().unwrap().setTitle(&NSString::from_str(b.sign_in));
    }

    /// The hidden sets of tags: the pull-down's items (its title, a new
    /// set, each to show again), the line saying them, the filters' mark.
    fn draw_hidden(&self) {
        let iv = self.ivars();
        let sets = iv.settings.borrow().hide.clone();
        let items = common::hide_items(&sets);
        let hide = iv.hide.get().unwrap();
        fill(hide, &items[..2], None, self.mtm());
        let menu = hide.menu().unwrap();
        if !sets.is_empty() {
            menu.addItem(&NSMenuItem::separatorItem(self.mtm()));
            for title in &items[2..] {
                let item = unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(self.mtm()), &NSString::from_str(title), None, &NSString::from_str("")) };
                menu.addItem(&item);
            }
        }
        let said = common::hidden_said(&sets);
        iv.hidden_said.get().unwrap().setStringValue(&NSString::from_str(&said));
        iv.hidden_said.get().unwrap().setToolTip(Some(&NSString::from_str(&said)));
    }

    /// A new set of tags to hide: typed (the site's offered), each checked
    /// on the site (one it hasn't: said, typed again), kept in the settings.
    fn new_set(&self) {
        let mtm = self.mtm();
        let iv = self.ivars();
        if iv.tag_names.borrow().is_empty()
            && let Ok(names) = crate::lobby::tags()
        {
            *iv.tag_names.borrow_mut() = names;
        }
        let field = NSTokenField::initWithFrame(NSTokenField::alloc(mtm), rect(0.0, 0.0, 340.0, 24.0));
        // SAFETY: the delegate (the application's) outlives the field.
        unsafe { field.setDelegate(Some(ProtocolObject::from_ref(self))) };
        let mut note = String::new();
        loop {
            let alert = NSAlert::new(mtm);
            alert.setMessageText(&NSString::from_str(t(Key::HideTags)));
            alert.setInformativeText(&NSString::from_str(&format!("{}{note}", t(Key::HideTagsAbout))));
            alert.addButtonWithTitle(&NSString::from_str(t(Key::Ok)));
            alert.addButtonWithTitle(&NSString::from_str(t(Key::Cancel)));
            alert.setAccessoryView(Some(&field));
            alert.window().setInitialFirstResponder(Some(&field));
            if alert.runModal() != NSAlertFirstButtonReturn {
                return;
            }
            match common::typed_set(&field.stringValue().to_string()) {
                Ok(None) => return,
                Err(b) => {
                    note = format!("\n\n{b}");
                    continue;
                }
                Ok(Some(set)) => common::add_set(&mut iv.settings.borrow_mut(), set),
            }
            self.draw_hidden();
            unsafe { msg_send![self, search: Option::<&AnyObject>::None] }
            return;
        }
    }

    /// The map chosen (its page shown), as listed.
    fn chosen_map(&self) -> Option<SiteMap> {
        let iv = self.ivars();
        let post = iv.chosen.borrow().clone()?;
        iv.map_list.borrow().iter().find(|m| m.post == post).cloned()
    }

    /// A map's page shown (none: the maps).
    fn choose_map(&self, post: Option<String>) {
        let iv = self.ivars();
        *iv.chosen.borrow_mut() = post.clone();
        *iv.map_image_of.borrow_mut() = None;
        iv.map_view.get().unwrap().setHidden(post.is_none());
        iv.browse.get().unwrap().setHidden(post.is_some());
        let v = iv.lobby.get().unwrap().view();
        self.draw_map(&v);
        self.draw_map_games(&v);
        self.buttons(&v);
        self.draw_rooms(&v);
    }

    /// Play (`quick`) or Host: the chosen map's lobby.
    fn host_chosen(&self, quick: bool) {
        if let Some(m) = self.chosen_map() {
            let (dir, play) = lobby_game();
            self.ivars().lobby.get().unwrap().host(&m.file, quick, dir, play);
        }
    }

    /// The maps' cards made again (the list or its games changed), three
    /// in a row, the first at the top; with none, why.
    fn draw_cards(&self) {
        let iv = self.ivars();
        let mtm = self.mtm();
        let cards = common::cards(&iv.map_list.borrow(), &iv.all_games.borrow());
        let asked = common::Asked {
            words: !iv.search.get().unwrap().stringValue().to_string().trim().is_empty(),
            filtered: iv.players.get().unwrap().indexOfSelectedItem() > 0 || iv.layout.get().unwrap().indexOfSelectedItem() > 0 || !iv.settings.borrow().hide.is_empty(),
            hosted: iv.hosted.get().unwrap().state() != 0,
        };
        iv.no_maps.get().unwrap().setStringValue(&NSString::from_str(&common::no_maps(cards.len(), iv.maps_answered.get() > 0, &asked)));
        if *iv.cards_drawn.borrow() == cards {
            return;
        }
        *iv.cards_drawn.borrow_mut() = cards.clone();
        let grid = iv.grid.get().unwrap();
        let width = grid.contentSize().width;
        let rows = cards.len().div_ceil(3);
        let height = (rows as f64 * (CARD_H + CARD_GAP)).max(grid.contentSize().height);
        let doc = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, width, height));
        let small = NSFont::systemFontOfSize(NSFont::smallSystemFontSize());
        let mut views = Vec::new();
        for (i, c) in cards.iter().enumerate() {
            let x = (i % 3) as f64 * (CARD_W + CARD_GAP);
            let y = height - (i / 3 + 1) as f64 * (CARD_H + CARD_GAP) + CARD_GAP;
            let back = NSBox::new(mtm);
            back.setBoxType(NSBoxType::Custom);
            back.setBorderWidth(0.0);
            back.setCornerRadius(10.0);
            back.setFillColor(&NSColor::quaternaryLabelColor());
            back.setFrame(rect(x, y, CARD_W, CARD_H));
            doc.addSubview(&back);
            // SAFETY: the target outlives the button (the application's delegate).
            let b = unsafe { NSButton::buttonWithTitle_target_action(&NSString::from_str(&c.title), Some(self), Some(sel!(pickCard:)), mtm) };
            b.setBordered(false);
            b.setTag(i as NSInteger);
            b.setImagePosition(objc2_app_kit::NSCellImagePosition::ImageAbove);
            b.setImageScaling(objc2_app_kit::NSImageScaling::ScaleProportionallyUpOrDown);
            b.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
            b.setFrame(rect(x + 6.0, y + 26.0, CARD_W - 12.0, CARD_H - 32.0));
            b.setToolTip(Some(&NSString::from_str(&c.title)));
            doc.addSubview(&b);
            let sub = NSTextField::labelWithString(&NSString::from_str(&c.sub), mtm);
            sub.setFrame(rect(x + 8.0, y + 8.0, CARD_W - 16.0, 16.0));
            sub.setFont(Some(&small));
            sub.setTextColor(Some(&NSColor::secondaryLabelColor()));
            sub.setAlignment(objc2_app_kit::NSTextAlignment::Center);
            sub.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
            doc.addSubview(&sub);
            let badge = NSTextField::labelWithString(&NSString::from_str(&common::badge(c)), mtm);
            badge.setFrame(rect(x + 10.0, y + CARD_H - 26.0, CARD_W - 20.0, 18.0));
            badge.setFont(Some(&NSFont::boldSystemFontOfSize(12.0)));
            badge.setDrawsBackground(true);
            badge.setBackgroundColor(Some(&NSColor::colorWithWhite_alpha(0.0, 0.55)));
            badge.setTextColor(Some(&NSColor::whiteColor()));
            badge.sizeToFit();
            doc.addSubview(&badge);
            views.push(CardView { button: b, picture: c.picture.clone(), shown: false });
        }
        grid.setDocumentView(Some(&doc));
        // The first row in view.
        doc.scrollPoint(NSPoint::new(0.0, height));
        *iv.cards.borrow_mut() = views;
        self.draw_pictures();
    }

    /// The pictures come: each card's put on it, the map's page's.
    fn draw_pictures(&self) {
        let iv = self.ivars();
        let lobby = iv.lobby.get().unwrap();
        for c in iv.cards.borrow_mut().iter_mut().filter(|c| !c.shown) {
            if let Some(img) = lobby.picture(&c.picture).and_then(|p| ns_image(&p)) {
                img.setSize(NSSize::new(CARD_W - 12.0, CARD_W - 12.0));
                c.button.setImage(Some(&img));
                c.shown = true;
            }
        }
        if let Some(m) = self.chosen_map()
            && iv.map_image_of.borrow().as_deref() != Some(m.preview.as_str())
        {
            let img = lobby.picture(&m.preview).and_then(|p| ns_image(&p));
            if img.is_some() || m.preview.is_empty() {
                *iv.map_image_of.borrow_mut() = Some(m.preview.clone());
            }
            iv.map_image.get().unwrap().setImage(img.as_deref());
        }
    }

    /// The chosen map's page: its words; what's going on.
    fn draw_map(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let Some(m) = self.chosen_map() else {
            // Gone from the list (searched away): the maps again.
            if iv.chosen.borrow().is_some() && !v.maps.is_empty() && !v.maps.iter().any(|m| Some(&m.post) == iv.chosen.borrow().as_ref()) {
                *iv.chosen.borrow_mut() = None;
                iv.map_view.get().unwrap().setHidden(true);
                iv.browse.get().unwrap().setHidden(false);
            }
            return;
        };
        let games = v.games.iter().filter(|g| g.post == m.post).count();
        let p = common::map_page(&m, games);
        let set = |f: &OnceCell<Retained<NSTextField>>, s: &str| {
            let f = f.get().unwrap();
            if f.stringValue().to_string() != s {
                f.setStringValue(&NSString::from_str(s));
            }
        };
        set(&iv.map_title, &p.title);
        set(&iv.map_facts, &p.facts);
        set(&iv.map_text, &p.description);
        set(&iv.quick_about, &p.quick_about);
        set(&iv.host_about, &p.host_about);
        set(&iv.map_games, &p.games_said);
        set(&iv.map_said, &v.said);
        self.draw_pictures();
    }

    /// The chosen map's games (the joined one's chosen).
    fn draw_map_games(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let post = iv.chosen.borrow().clone();
        let games = iv.games.get().unwrap();
        let chosen = usize::try_from(games.selectedRow()).ok().and_then(|i| iv.game_list.borrow().get(i).map(|g| g.id.clone()));
        let (list, at) = common::map_games(v, post.as_deref(), chosen.as_deref());
        if *iv.game_list.borrow() != list {
            *iv.game_list.borrow_mut() = list.clone();
            games.reloadData();
        }
        select(games, at);
    }

    /// The chat's rooms offered: everyone's; the map's (the joined game's,
    /// else the one chosen in Maps); the joined game's. The game's shown
    /// when it's joined; one gone: everyone's.
    fn draw_rooms(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let chosen = self.chosen_map();
        let r = common::rooms(v, chosen.as_ref(), &iv.room_ids.borrow());
        items(iv.chat_rooms.get().unwrap(), &r.titles, Some(r.shown), self.mtm());
        *iv.room_ids.borrow_mut() = r.ids.clone();
        iv.lobby.get().unwrap().chat_rooms(&r.ids, &r.ids[r.shown]);
    }

    /// The chat room's lines, if they changed (the last one in view).
    fn draw_chat(&self, v: &crate::lobby::View) {
        let iv = self.ivars();
        let now = common::chat_key(v);
        if *iv.chat_drawn.borrow() == now {
            return;
        }
        *iv.chat_drawn.borrow_mut() = now;
        let text = common::chat_lines(v);
        let log = iv.chat_log.get().unwrap();
        log.setString(&NSString::from_str(&text.join("\n")));
        // SAFETY: a responder's action, no sender.
        unsafe {
            let _: () = msg_send![&**log, scrollToEndOfDocument: None::<&AnyObject>];
        }
    }

    /// The joined game's lobby: a row a slot, as the game's own lobby.
    fn draw_room(&self, room: Option<&Room>) {
        let iv = self.ivars();
        if iv.room_drawn.borrow().as_ref() == room {
            return;
        }
        *iv.room_drawn.borrow_mut() = room.cloned();
        let mtm = self.mtm();
        let (title, sub) = common::room_title(room);
        iv.room.get().unwrap().setStringValue(&NSString::from_str(&title));
        iv.room_map.get().unwrap().setStringValue(&NSString::from_str(&sub));
        iv.not_in.get().unwrap().setHidden(room.is_some());
        let slots = room.map(common::slot_rows).unwrap_or_default();
        for (i, row) in iv.rows.borrow_mut().iter_mut().enumerate() {
            let slot = slots.get(i);
            let taken = slot.is_some_and(|s| s.taken);
            row.swatch.setHidden(slot.is_none());
            row.who.setHidden(slot.is_none());
            for p in [&row.team, &row.color, &row.race, &row.handicap] {
                p.setHidden(!taken);
            }
            let Some(s) = slot else { continue };
            let choose = |p: &NSPopUpButton, c: &common::Choice| {
                items(p, &c.items, c.at, mtm);
                p.setEnabled(c.enabled);
            };
            choose(&row.who, &s.who);
            row.whos = s.whos.clone();
            let (cr, cg, cb) = s.rgb;
            row.swatch.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(cr as f64 / 255.0, cg as f64 / 255.0, cb as f64 / 255.0, if taken { 1.0 } else { 0.35 }));
            if !taken {
                continue;
            }
            choose(&row.team, &s.team);
            choose(&row.color, &s.color);
            choose(&row.race, &s.race);
            choose(&row.handicap, &s.handicap);
        }
    }
}

/// The application's menu: Quit (⌘Q); Edit's keys for the chat's line
/// (copy, paste, select all).
fn menu_bar(mtm: MainThreadMarker) -> Retained<NSMenu> {
    let bar = NSMenu::new(mtm);
    let item = |title: &str, action, key: &str| unsafe { NSMenuItem::initWithTitle_action_keyEquivalent(NSMenuItem::alloc(mtm), &NSString::from_str(title), Some(action), &NSString::from_str(key)) };
    let app_item = NSMenuItem::new(mtm);
    let app_menu = NSMenu::new(mtm);
    app_menu.addItem(&item("Quit", sel!(terminate:), "q"));
    app_item.setSubmenu(Some(&app_menu));
    bar.addItem(&app_item);
    let edit_item = NSMenuItem::new(mtm);
    let edit = NSMenu::initWithTitle(NSMenu::alloc(mtm), &NSString::from_str("Edit"));
    for (title, action, key) in [("Cut", sel!(cut:), "x"), ("Copy", sel!(copy:), "c"), ("Paste", sel!(paste:), "v"), ("Select All", sel!(selectAll:), "a")] {
        edit.addItem(&item(title, action, key));
    }
    edit_item.setSubmenu(Some(&edit));
    bar.addItem(&edit_item);
    bar
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let launcher = Launcher::new(mtm);
    app.setDelegate(Some(ProtocolObject::from_ref(&*launcher)));
    app.run();
}

impl Launcher {
    /// The window's controls seen (`drive.rs`), from its top.
    fn walk(&self) -> Vec<Retained<NSView>> {
        fn into(v: &NSView, out: &mut Vec<Retained<NSView>>) {
            for c in v.subviews().iter().filter(|c| !c.isHidden()) {
                // A control's own parts aren't controls (a list's rows are its).
                if c.downcast_ref::<objc2_app_kit::NSControl>().is_some() || c.downcast_ref::<NSTextView>().is_some() {
                    out.push(c.clone());
                } else {
                    into(&c, out);
                }
            }
        }
        let mut out = Vec::new();
        if let Some(v) = self.ivars().window.get().and_then(|w| w.contentView()) {
            into(&v, &mut out);
        }
        out
    }

    /// A control's action told its target, as a click on it does.
    fn told(v: &NSView) {
        if let Some(c) = v.downcast_ref::<objc2_app_kit::NSControl>() {
            // SAFETY: the control's own action and target, on the main thread.
            unsafe { c.sendAction_to(c.action(), c.target().as_deref()) };
        }
    }
}

impl crate::drive::Window for Launcher {
    fn controls(&self) -> Vec<crate::drive::Control> {
        use crate::drive::{Control, Kind};
        let height = self.ivars().window.get().and_then(|w| w.contentView()).map_or(0.0, |v| v.frame().size.height);
        self.walk()
            .iter()
            .map(|v| {
                let r = v.convertRect_toView(v.bounds(), None);
                let at = (r.origin.x as i32, (height - r.origin.y - r.size.height) as i32, r.size.width as i32, r.size.height as i32);
                let on = v.downcast_ref::<objc2_app_kit::NSControl>().is_none_or(|c| c.isEnabled());
                let mut c = Control { kind: Kind::Text, name: String::new(), value: String::new(), enabled: on, at, rows: Vec::new(), chosen: None };
                if let Some(p) = v.downcast_ref::<NSPopUpButton>() {
                    c.kind = Kind::Popup;
                    c.rows = p.itemTitles().iter().map(|s| s.to_string()).collect();
                    c.chosen = usize::try_from(p.indexOfSelectedItem()).ok();
                    c.value = p.titleOfSelectedItem().map(|s| s.to_string()).unwrap_or_default();
                } else if let Some(s) = v.downcast_ref::<NSSwitch>() {
                    c.kind = Kind::Switch;
                    c.value = if s.state() == 1 { "on" } else { "off" }.into();
                } else if let Some(b) = v.downcast_ref::<NSButton>() {
                    c.kind = Kind::Button;
                    c.name = b.title().to_string();
                } else if let Some(tv) = v.downcast_ref::<NSTableView>() {
                    c.kind = Kind::List;
                    c.chosen = usize::try_from(tv.selectedRow()).ok();
                    let menu = self.ivars().menu.get().is_some_and(|m| std::ptr::eq(&**m, tv));
                    c.rows = (0..tv.numberOfRows())
                        .map(|r| {
                            if menu {
                                return PAGES.get(r as usize).map(|p| p.title().to_string()).unwrap_or_default();
                            }
                            tv.tableColumns().iter().filter_map(|col| self.cell_text(tv, &col, r)).collect::<Vec<_>>().join(" | ")
                        })
                        .collect();
                } else if let Some(f) = v.downcast_ref::<NSTextField>() {
                    let text = f.stringValue().to_string();
                    if f.isEditable() {
                        c.kind = Kind::Field;
                        c.name = f.placeholderString().map(|s| s.to_string()).unwrap_or_default();
                        c.value = text;
                    } else {
                        c.name = text;
                    }
                } else if let Some(t) = v.downcast_ref::<NSTextView>() {
                    c.name = t.string().to_string();
                }
                c
            })
            .collect()
    }

    fn press(&self, i: usize) {
        if let Some(b) = self.walk().get(i).and_then(|v| v.downcast_ref::<objc2_app_kit::NSControl>()) {
            // SAFETY: the window's own control, on the main thread.
            unsafe { b.performClick(None) };
        }
    }

    fn choose(&self, i: usize, row: usize) {
        let all = self.walk();
        let Some(v) = all.get(i) else { return };
        if let Some(p) = v.downcast_ref::<NSPopUpButton>() {
            p.selectItemAtIndex(row as isize);
        } else if let Some(t) = v.downcast_ref::<NSTableView>() {
            select(t, Some(row));
            t.scrollRowToVisible(row as isize);
        }
        Self::told(v);
    }

    fn enter(&self, i: usize, text: &str) {
        let all = self.walk();
        let Some(v) = all.get(i) else { return };
        if let Some(f) = v.downcast_ref::<NSTextField>() {
            f.setStringValue(&NSString::from_str(text));
            Self::told(v);
        }
    }

    fn shot(&self, file: &std::path::Path) -> Result<(), String> {
        // The window as it's on the screen (the window server's: the
        // labels' text too, which caching the views leaves out), else the
        // views drawn.
        if let Some(w) = self.ivars().window.get()
            && std::process::Command::new("screencapture").args(["-x", "-o", &format!("-l{}", w.windowNumber())]).arg(file).status().is_ok_and(|s| s.success())
            && file.exists()
        {
            return Ok(());
        }
        let v = self.ivars().window.get().and_then(|w| w.contentView()).ok_or("no window")?;
        let rep = v.bitmapImageRepForCachingDisplayInRect(v.bounds()).ok_or("no picture")?;
        v.cacheDisplayInRect_toBitmapImageRep(v.bounds(), &rep);
        // SAFETY: no properties.
        let png = unsafe { rep.representationUsingType_properties(objc2_app_kit::NSBitmapImageFileType::PNG, &objc2_foundation::NSDictionary::new()) }.ok_or("no PNG")?;
        std::fs::write(file, png.to_vec()).map_err(|e| e.to_string())
    }

    fn close(&self) {
        if let Some(w) = self.ivars().window.get() {
            w.performClose(None);
        }
    }

    fn others(&self) -> Vec<String> {
        let mine = self.ivars().window.get();
        let all = NSApplication::sharedApplication(self.mtm()).windows();
        all.iter().filter(|w| w.isVisible() && mine.is_none_or(|m| !std::ptr::eq(&**w, &**m))).map(|w| w.title().to_string()).collect()
    }
}
