//! AppKit: a window of fixed size laid out by hand, the folder chosen by
//! an `NSOpenPanel`.

use crate::text::{Key, t};
use crate::{Settings, check, play, status};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{DefinedClass, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSApplication, NSApplicationActivationPolicy, NSApplicationDelegate, NSBackingStoreType, NSButton, NSLineBreakMode, NSMenu, NSMenuItem, NSModalResponseOK, NSOpenPanel, NSTextField, NSWindow,
    NSWindowDelegate, NSWindowStyleMask,
};
use objc2_foundation::{MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString};
use std::cell::{OnceCell, RefCell};

#[derive(Default)]
struct Ivars {
    window: OnceCell<Retained<NSWindow>>,
    path: OnceCell<Retained<NSTextField>>,
    status: OnceCell<Retained<NSTextField>>,
    play: OnceCell<Retained<NSButton>>,
    settings: RefCell<Settings>,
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
    }

    unsafe impl NSWindowDelegate for Launcher {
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
    }
);

impl Launcher {
    fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(Ivars { settings: RefCell::new(Settings::load()), ..Default::default() });
        unsafe { msg_send![super(this), init] }
    }

    /// The window: the folder's row, the status, Play.
    fn build(&self) {
        let mtm = self.mtm();
        let (w, h) = (560.0, 150.0);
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
        let views: [&objc2_app_kit::NSView; 5] = [&label, &path, &choose, &status, &play];
        for v in views {
            view.addSubview(v);
        }

        window.center();
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.makeKeyAndOrderFront(None);
        let iv = self.ivars();
        let _ = (iv.window.set(window), iv.path.set(path), iv.status.set(status), iv.play.set(play));
        self.show();

        let app = NSApplication::sharedApplication(mtm);
        app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
        // The Dock's icon: the site's raft (no .app to carry it yet).
        let png = objc2_foundation::NSData::with_bytes(include_bytes!("../../icon/launcher.png"));
        if let Some(icon) = objc2_app_kit::NSImage::initWithData(<objc2_app_kit::NSImage as objc2::AnyThread>::alloc(), &png) {
            unsafe { app.setApplicationIconImage(Some(&icon)) };
        }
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
