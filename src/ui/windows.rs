//! Win32: a window of fixed size laid out by hand (scaled to the screen's
//! DPI), the system's message font, the folder chosen by the shell's
//! folder dialog; the lobby's games and the site's maps in drop-down
//! lists, drawn again from the lobby on a timer.

use crate::text::{Key, t};
use crate::lobby::Lobby;
use crate::{Settings, check, game_line, lobby_game, play, room_text, status};
use std::cell::RefCell;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{CreateFontIndirectW, GetSysColorBrush, COLOR_WINDOW, HFONT};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Controls::{InitCommonControlsEx, ICC_STANDARD_CLASSES, INITCOMMONCONTROLSEX};
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::{FileOpenDialog, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, IFileOpenDialog, SIGDN_FILESYSPATH};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCWSTR, w};

const CHOOSE: usize = 1;
const PLAY: usize = 2;
const JOIN: usize = 3;
const HOST: usize = 4;
const START: usize = 5;
const SIGN_IN: usize = 6;
const SAY: usize = 7;
/// `SS_ETCHEDHORZ`: a line.
const ETCHED_LINE: u32 = 0x10;
/// `SS_PATHELLIPSIS`: a path shortened in its middle.
const PATH_ELLIPSIS: u32 = 0x8000;

struct Ui {
    path: HWND,
    status: HWND,
    play: HWND,
    settings: Settings,
    lobby: Lobby,
    games: HWND,
    maps: HWND,
    join: HWND,
    host: HWND,
    start: HWND,
    user: HWND,
    sign_in: HWND,
    said: HWND,
    room: HWND,
    chat: HWND,
    say: HWND,
    drawn: u64,
    game_ids: Vec<String>,
    map_files: Vec<String>,
}

/// A drop-down list made again, the one at `keep` chosen.
fn fill(h: HWND, items: &[String], keep: Option<usize>) {
    unsafe {
        SendMessageW(h, CB_RESETCONTENT, None, None);
        for it in items {
            let w = HSTRING::from(it.as_str());
            SendMessageW(h, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
        }
        let k = keep.filter(|&k| k < items.len()).unwrap_or(0);
        SendMessageW(h, CB_SETCURSEL, Some(WPARAM(k)), None);
    }
}

fn chosen(h: HWND) -> Option<usize> {
    let i = unsafe { SendMessageW(h, CB_GETCURSEL, None, None) }.0;
    usize::try_from(i).ok()
}

/// The lobby as it is now, if it changed.
fn draw_lobby(ui: &mut Ui) {
    let v = ui.lobby.view();
    if v.version == ui.drawn && v.version != 0 {
        return;
    }
    ui.drawn = v.version;
    let was = chosen(ui.games).and_then(|i| ui.game_ids.get(i).cloned());
    let keep = v.joined.clone().or(was);
    let ids: Vec<String> = v.games.iter().map(|g| g.id.clone()).collect();
    let mut lines: Vec<String> = v.games.iter().map(game_line).collect();
    if lines.is_empty() {
        lines.push(t(Key::NoGames).into());
    }
    fill(ui.games, &lines, keep.and_then(|c| ids.iter().position(|i| *i == c)));
    ui.game_ids = ids;
    let files: Vec<String> = v.maps.iter().map(|m| m.file.clone()).collect();
    if ui.map_files != files {
        fill(ui.maps, &v.maps.iter().map(|m| format!("{} ({})", m.title, m.name)).collect::<Vec<_>>(), chosen(ui.maps));
        ui.map_files = files;
    }
    let mine_waits = v.room.as_ref().is_some_and(|r| r.owner && r.lobby == "open");
    let open = v.room.as_ref().is_some_and(|r| r.lobby == "open");
    // Win32's static text wants CR LF.
    set_text(ui.room, &v.room.as_ref().map(room_text).unwrap_or_default().replace('\n', "\r\n"));
    set_text(ui.join, t(if v.joined.is_some() { Key::Leave } else { Key::Join }));
    set_text(ui.user, &v.user.as_deref().map(|n| t(Key::SignedInAs).replace("{name}", n)).unwrap_or_default());
    set_text(ui.said, &v.said);
    unsafe {
        let _ = EnableWindow(ui.games, !ui.game_ids.is_empty() && v.joined.is_none());
        let _ = EnableWindow(ui.join, v.joined.is_some() || !ui.game_ids.is_empty());
        let _ = EnableWindow(ui.host, v.user.is_some() && v.mine.is_none() && !ui.map_files.is_empty());
        let _ = EnableWindow(ui.start, mine_waits);
        let _ = EnableWindow(ui.chat, open);
        let _ = EnableWindow(ui.say, open);
        let _ = ShowWindow(ui.sign_in, if v.user.is_some() { SW_HIDE } else { SW_SHOW });
    }
}

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
}

fn set_text(h: HWND, s: &str) {
    unsafe {
        let _ = SetWindowTextW(h, &HSTRING::from(s));
    }
}

/// The folder, what's there, whether Play can.
fn show(ui: &Ui) {
    set_text(ui.path, &ui.settings.game.as_deref().map(|g| g.display().to_string()).unwrap_or_default());
    let (said, ready) = status(ui.settings.game.as_deref());
    set_text(ui.status, &said);
    unsafe {
        let _ = EnableWindow(ui.play, ready);
        // Enter plays (a dialog's Enter presses the focused button).
        if ready {
            let _ = windows::Win32::UI::Input::KeyboardAndMouse::SetFocus(Some(ui.play));
        }
    }
}

/// The shell's folder dialog: the folder chosen.
fn choose_folder(owner: HWND) -> Option<String> {
    unsafe {
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        d.SetOptions(d.GetOptions().ok()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
        d.Show(Some(owner)).ok()?;
        let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as *const _));
        s
    }
}

extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            match wparam.0 & 0xFFFF {
                CHOOSE => {
                    if let Some(folder) = choose_folder(hwnd) {
                        UI.with_borrow_mut(|ui| {
                            let ui = ui.as_mut().unwrap();
                            ui.settings.game = Some(folder.into());
                            if let Err(e) = ui.settings.save() {
                                eprintln!("wc3-launcher: settings not saved: {e}");
                            }
                            show(ui);
                        });
                    }
                }
                JOIN => UI.with_borrow(|ui| {
                    let ui = ui.as_ref().unwrap();
                    if ui.lobby.view().joined.is_some() {
                        return ui.lobby.leave();
                    }
                    if let Some(id) = chosen(ui.games).and_then(|i| ui.game_ids.get(i)) {
                        let (dir, play) = lobby_game();
                        ui.lobby.join(id, dir, play);
                    }
                }),
                HOST => UI.with_borrow(|ui| {
                    let ui = ui.as_ref().unwrap();
                    if let Some(file) = chosen(ui.maps).and_then(|i| ui.map_files.get(i)) {
                        let (dir, play) = lobby_game();
                        ui.lobby.host(file, dir, play);
                    }
                }),
                START => UI.with_borrow(|ui| ui.as_ref().unwrap().lobby.start_mine()),
                SIGN_IN => UI.with_borrow(|ui| ui.as_ref().unwrap().lobby.sign_in()),
                SAY => UI.with_borrow(|ui| {
                    let ui = ui.as_ref().unwrap();
                    let mut buf = [0u16; 512];
                    let n = unsafe { GetWindowTextW(ui.chat, &mut buf) } as usize;
                    ui.lobby.say_in_lobby(&String::from_utf16_lossy(&buf[..n]));
                    set_text(ui.chat, "");
                }),
                PLAY => UI.with_borrow(|ui| {
                    let ui = ui.as_ref().unwrap();
                    if let Some(crate::Game::Ready(_, exe)) = ui.settings.game.as_deref().map(check) {
                        set_text(ui.status, &play(&exe).map_or_else(|e| e, |()| t(Key::Started).to_string()));
                    }
                }),
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            UI.with_borrow_mut(|ui| {
                if let Some(ui) = ui.as_mut() {
                    draw_lobby(ui);
                }
            });
            LRESULT(0)
        }
        // The labels on the window's own background (not the dialogs' grey).
        WM_CTLCOLORSTATIC => unsafe {
            let dc = windows::Win32::Graphics::Gdi::HDC(wparam.0 as *mut _);
            windows::Win32::Graphics::Gdi::SetBkMode(dc, windows::Win32::Graphics::Gdi::TRANSPARENT);
            LRESULT(GetSysColorBrush(COLOR_WINDOW).0 as isize)
        },
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// A child control of `class` at (x, y, w, h) in 96-DPI units.
fn child(parent: HWND, class: PCWSTR, text: &str, style: u32, id: usize, r: (i32, i32, i32, i32), scale: f64, font: HFONT) -> HWND {
    let s = |v: i32| (v as f64 * scale).round() as i32;
    unsafe {
        let h = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            class,
            &HSTRING::from(text),
            WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE,
            s(r.0),
            s(r.1),
            s(r.2),
            s(r.3),
            Some(parent),
            Some(HMENU(id as *mut _)),
            None,
            None,
        )
        .unwrap();
        SendMessageW(h, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        h
    }
}

pub fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES });
        let instance = GetModuleHandleW(None).unwrap();
        let class = w!("WC3Launcher");
        // The icon (resource 1, launcher.rc) at the sizes the system asks.
        let icon = |w: SYSTEM_METRICS_INDEX, h: SYSTEM_METRICS_INDEX| {
            LoadImageW(Some(instance.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_DEFAULTCOLOR).map(|i| HICON(i.0)).unwrap_or_default()
        };
        RegisterClassExW(&WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: Some(proc),
            hInstance: instance.into(),
            lpszClassName: class,
            hCursor: LoadCursorW(None, IDC_ARROW).unwrap(),
            hIcon: icon(SM_CXICON, SM_CYICON),
            hIconSm: icon(SM_CXSMICON, SM_CYSMICON),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
            ..Default::default()
        });
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(t(Key::Title)), style, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, None, None, Some(instance.into()), None).unwrap();
        // Sized for the screen's DPI, centred on it.
        let scale = GetDpiForWindow(hwnd) as f64 / 96.0;
        let (w, h) = (560, 500);
        let mut r = RECT { left: 0, top: 0, right: (w as f64 * scale) as i32, bottom: (h as f64 * scale) as i32 };
        let _ = AdjustWindowRect(&mut r, style, false);
        let (ow, oh) = (r.right - r.left, r.bottom - r.top);
        let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
        let _ = SetWindowPos(hwnd, None, (sw - ow) / 2, (sh - oh) / 2, ow, oh, SWP_NOZORDER);

        let mut m = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, m.cbSize, Some(&mut m as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        m.lfMessageFont.lfHeight = (m.lfMessageFont.lfHeight as f64 * scale / (GetDpiForWindow(GetDesktopWindow()) as f64 / 96.0)).round() as i32;
        let font = CreateFontIndirectW(&m.lfMessageFont);

        let st = w!("STATIC");
        let bt = w!("BUTTON");
        child(hwnd, st, t(Key::Folder), 0, 0, (20, 26, 100, 20), scale, font);
        let path = child(hwnd, st, "", PATH_ELLIPSIS, 0, (120, 26, w - 250, 20), scale, font);
        child(hwnd, bt, t(Key::Choose), BS_PUSHBUTTON as u32 | WS_TABSTOP.0, CHOOSE, (w - 125, 20, 110, 30), scale, font);
        let status = child(hwnd, st, "", 0, 0, (20, 64, w - 160, 36), scale, font);
        let play = child(hwnd, bt, t(Key::Play), BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, PLAY, (w - 125, 60, 110, 30), scale, font);
        // The lobby.
        let cb = w!("COMBOBOX");
        let list = CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0 | WS_TABSTOP.0;
        let push = BS_PUSHBUTTON as u32 | WS_TABSTOP.0;
        child(hwnd, st, "", ETCHED_LINE, 0, (20, 108, w - 40, 2), scale, font);
        let user = child(hwnd, st, "", 0, 0, (20, 126, w - 160, 20), scale, font);
        let sign_in = child(hwnd, bt, t(Key::SignIn), push, SIGN_IN, (w - 125, 120, 110, 30), scale, font);
        child(hwnd, st, t(Key::Games), 0, 0, (20, 160, w - 40, 20), scale, font);
        let games = child(hwnd, cb, "", list, 0, (20, 182, w - 160, 240), scale, font);
        let join = child(hwnd, bt, t(Key::Join), push, JOIN, (w - 125, 180, 110, 30), scale, font);
        let maps = child(hwnd, cb, "", list, 0, (20, 220, w - 270, 240), scale, font);
        let host = child(hwnd, bt, t(Key::Host), push, HOST, (w - 245, 218, 110, 30), scale, font);
        let start = child(hwnd, bt, t(Key::Start), push, START, (w - 125, 218, 110, 30), scale, font);
        let said = child(hwnd, st, "", 0, 0, (20, 258, w - 40, 44), scale, font);
        // The joined game's lobby: its players and chat.
        let room = child(hwnd, st, "", 0, 0, (20, 306, w - 40, 144), scale, font);
        let chat = child(hwnd, w!("EDIT"), "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, 0, (20, 462, w - 160, 24), scale, font);
        let say = child(hwnd, bt, t(Key::Say), push, SAY, (w - 125, 459, 110, 30), scale, font);

        UI.with_borrow_mut(|ui| {
            let settings = Settings::load();
            let lobby = Lobby::start(settings.token.clone());
            let mut u = Ui { path, status, play, settings, lobby, games, maps, join, host, start, user, sign_in, said, room, chat, say, drawn: 0, game_ids: vec![], map_files: vec![] };
            show(&u);
            draw_lobby(&mut u);
            *ui = Some(u);
        });
        SetTimer(Some(hwnd), 1, 500, None);
        let _ = ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(hwnd, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
}
