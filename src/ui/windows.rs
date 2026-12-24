//! Win32: the window in three columns as macOS's (ui/common.rs says what
//! they show): on the left the user (Sign in, Sign out) and the menu —
//! Games, Lobby, Warcraft III; in the middle the menu's page; on the right
//! the chat. Laid out by hand in 96-DPI units scaled to the screen's DPI,
//! the system's message font; the tables list views, the pop-ups combo
//! boxes, the folder chosen by the shell's folder dialog. A page is a
//! window of its own holding its controls (shown, hidden as one), sending
//! what they say on to the main window. Drawn again from the lobby on a
//! timer; a control's notice while the window draws (the state borrowed)
//! isn't acted on. The system's theme, light or dark, followed as it
//! changes (see `Theme`).

use super::common::{self, PAGES, Page, ROWS, Who};
use crate::lobby::{Hosted, Lobby, MapQuery, Room, SiteMap};
use crate::text::{Key, t};
use crate::{Settings, check, lobby_game, play, status};
use std::cell::RefCell;
use std::cell::Cell;
use windows::core::BOOL;
use windows::Win32::Foundation::{COLORREF, ERROR_SUCCESS, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Dwm::{DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute};
use windows::Win32::Graphics::Gdi::{COLOR_WINDOW, COLOR_WINDOWTEXT, CreateFontIndirectW, CreateSolidBrush, DeleteObject, FillRect, GetSysColor, GetSysColorBrush, GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, HBITMAP, HBRUSH, HDC, HFONT, InvalidateRect, RDW_ALLCHILDREN, RDW_ERASE, RDW_FRAME, RDW_INVALIDATE, RedrawWindow, SetBkColor, SetBkMode, SetTextColor, TRANSPARENT};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::System::Com::{CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress, LoadLibraryW};
use windows::Win32::UI::Controls::*;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{EnableWindow, GetFocus, SetFocus};
use windows::Win32::UI::Shell::{DefSubclassProc, FOS_FORCEFILESYSTEM, FOS_PICKFOLDERS, FileOpenDialog, IFileOpenDialog, SIGDN_FILESYSPATH, SetWindowSubclass};
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::core::{HSTRING, PCSTR, PCWSTR, PWSTR, w};

/// The window's size, its columns' widths (96-DPI units).
const W: i32 = 1200;
const H: i32 = 720;
/// The strip over the side and the pages: the header; the window's height
/// with it.
const BAR: i32 = 40;
const FULL: i32 = H + BAR;
const SIDE: i32 = 230;
const CHAT: i32 = 380;
/// The middle column's width, its pages' margins.
const MID: i32 = W - SIDE - CHAT;
const PAD: i32 = 24;

// The controls' ids (1, 2 are the dialogs' Enter and Escape).
const SIGN_IN: usize = 100;
const MENU: usize = 101;
const SEARCH: usize = 102;
const FILTERS: usize = 103;
const HOSTED: usize = 104;
const PLAYERS: usize = 105;
const LAYOUT: usize = 106;
const HIDE: usize = 107;
/// The maps' cards (a list view of icons).
const CARDS: usize = 108;
const GAMES: usize = 109;
const JOIN: usize = 110;
const HOST: usize = 111;
const START: usize = 112;
const LEAVE: usize = 113;
const CHOOSE: usize = 114;
const PLAY: usize = 115;
const ROOMS: usize = 116;
const CHAT_LINE: usize = 117;
const SAY: usize = 118;
const REPORTS: usize = 119;
const UPDATE: usize = 122;
const CHAT_IN_GAME: usize = 125;
const COLORS_TO_SITE: usize = 126;
const SHOW_REPORT: usize = 120;
const COPY_REPORT: usize = 121;
const BACK: usize = 123;
const QUICK: usize = 124;
/// The graphics settings' controls: `GRAPHICS + setting` (graphics.rs).
const GRAPHICS: usize = 300;
/// A slot's pop-ups: `SLOTS + row * 5 + (who, team, color, race, handicap)`.
const SLOTS: usize = 200;
const SLOT_WHAT: [&str; 5] = ["who", "team", "color", "race", "handicap"];

/// `SS_ETCHEDVERT`: a line down; `SS_PATHELLIPSIS`: a path shortened in its middle.
const ETCHED_VERT: u32 = 0x11;
/// `SS_ETCHEDHORZ`: a line across.
const ETCHED_HORZ: u32 = 0x10;
const PATH_ELLIPSIS: u32 = 0x8000;
/// `SS_ENDELLIPSIS`: a text cut at its end with "…".
const END_ELLIPSIS: u32 = 0x4000;
/// `SS_EDITCONTROL`: lines wrapped as an edit's (`SS_ENDELLIPSIS` would
/// make it one line); `SS_BITMAP`: a picture.
const EDIT_CONTROL: u32 = 0x2000;
const SS_BITMAP: u32 = 0xE;

/// A map's card: its picture's side, the cards' spacing (three in a row).
const CARD: i32 = 150;
const CARD_X: i32 = 172;
const CARD_Y: i32 = 222;
/// The map's page's picture.
const PICTURE: i32 = 176;

/// A slot's row: its colour (a label painted), its pop-ups.
struct Row {
    swatch: HWND,
    popups: [HWND; 5],
    whos: Vec<Who>,
}

struct Ui {
    scale: f64,
    settings: Settings,
    lobby: Lobby,
    // The side.
    user: HWND,
    sign_in: HWND,
    menu: HWND,
    said: HWND,
    /// The version and its update (the side's bottom).
    version: HWND,
    update: HWND,
    pages: [HWND; 5],
    /// The graphics settings' controls, a setting each.
    graphics: Vec<HWND>,
    // Games.
    search: HWND,
    filters: HWND,
    filter_row: Vec<HWND>,
    filters_shown: bool,
    players: HWND,
    layout: HWND,
    hosted: HWND,
    hide: HWND,
    hidden_said: HWND,
    tag_names: Vec<String>,
    /// The maps' list (search, filters, cards) and a map's page: one shown.
    browse: HWND,
    map_view: HWND,
    map_list: Vec<SiteMap>,
    all_games: Vec<Hosted>,
    maps_answered: u64,
    /// The cards: their list, its pictures; those drawn, whose picture's on.
    cards: HWND,
    images: HIMAGELIST,
    cards_drawn: Vec<common::Card>,
    card_shown: Vec<bool>,
    no_maps: HWND,
    /// The map chosen (its post): its page shown.
    chosen: Option<String>,
    map_title: HWND,
    map_facts: HWND,
    map_text: HWND,
    map_image: HWND,
    /// The page's picture (ours, the control's copy apart), whose (its path).
    map_bitmap: HBITMAP,
    map_image_of: Option<String>,
    quick_about: HWND,
    host_about: HWND,
    map_said: HWND,
    map_games: HWND,
    games: HWND,
    game_list: Vec<Hosted>,
    join: HWND,
    quick: HWND,
    host: HWND,
    // Lobby.
    room: HWND,
    room_map: HWND,
    not_in: HWND,
    rows: Vec<Row>,
    start: HWND,
    leave: HWND,
    room_drawn: Option<Room>,
    joined_drawn: Option<String>,
    // Warcraft III.
    path: HWND,
    status: HWND,
    play: HWND,
    /// The launcher's colours to the site (colors.rs).
    colors_to_site: HWND,
    // The chat: beside the game or not (the switch), its room, its lines.
    in_game: HWND,
    chat_rooms: HWND,
    room_ids: Vec<String>,
    chat_log: HWND,
    chat: HWND,
    chat_drawn: (String, usize, String),
    drawn: u64,
    // Reports: their list, the chosen one's text.
    report_list: HWND,
    report_text: HWND,
}

/// The game's size in the window's pixels, while it runs.
static GAME_AT: std::sync::Mutex<Option<(i32, i32)>> = std::sync::Mutex::new(None);
/// Alt+Enter in the game: the whole screen, or the window back (posted
/// from the game's events' turn, done at the window's own).
const FULL_SCREEN: u32 = WM_APP + 40;

thread_local! {
    static UI: RefCell<Option<Ui>> = const { RefCell::new(None) };
    /// The reports listed (their files), as the list's rows.
    static REPORT_LIST: RefCell<Vec<std::path::PathBuf>> = const { RefCell::new(Vec::new()) };
    /// The swatches' brushes (their labels' colour), apart from the state:
    /// asked while the window draws.
    static SWATCHES: RefCell<Vec<(HWND, HBRUSH)>> = const { RefCell::new(Vec::new()) };
    /// The scale (the screen's DPI / 96) and the message font.
    static FONTS: RefCell<(f64, HFONT)> = RefCell::new((1.0, HFONT::default()));
    /// The cards' badges (a card each) and their font, drawn on the
    /// pictures as the list draws (`card_badge`).
    static BADGES: RefCell<(Vec<String>, HFONT)> = RefCell::new((Vec::new(), HFONT::default()));
    /// The labels said in the accent's colour (what's going on).
    static ACCENTS: RefCell<Vec<HWND>> = const { RefCell::new(Vec::new()) };
}

// The system's theme. Win32's controls have no dark look of their own:
// Windows' own programs (Explorer, the file dialogs) get it by the themes
// `DarkMode_Explorer` and `DarkMode_CFD` (scroll bars, buttons, lists,
// edits and combo boxes), uxtheme's `SetPreferredAppMode` (ordinal 135,
// since 1903) letting them be dark, the title bar by DWM's
// `DWMWA_USE_IMMERSIVE_DARK_MODE`; the backgrounds and the text the
// window's own (`WM_CTLCOLOR*`, `WM_ERASEBKGND`). Light: the system's
// colours, the controls' default themes. `WC3_LAUNCHER_THEME=dark` or
// `light` instead of the system's (to try).

/// Windows 11's dark colours: the window, a field (lists, edits), text.
const DARK_BACK: COLORREF = COLORREF(0x20_20_20);
const DARK_FIELD: COLORREF = COLORREF(0x2B_2B_2B);
const DARK_TEXT: COLORREF = COLORREF(0xF0_F0_F0);

#[derive(Clone, Copy)]
struct Theme {
    dark: bool,
    back: HBRUSH,
    field: HBRUSH,
}

thread_local! {
    static THEME: Cell<Theme> = Cell::new(Theme { dark: false, back: HBRUSH::default(), field: HBRUSH::default() });
}

/// Apps in dark mode (Settings > Personalization > Colors: "app mode").
fn system_dark() -> bool {
    match std::env::var("WC3_LAUNCHER_THEME").as_deref() {
        Ok("dark") => return true,
        Ok("light") => return false,
        _ => {}
    }
    let mut v = 1u32;
    let mut size = 4u32;
    let key = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize");
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, w!("AppsUseLightTheme"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
    got == ERROR_SUCCESS && v == 0
}

/// The launcher's look (colors.rs): the system's dark or light, the
/// window's background, its fields and text as they're drawn, the accent (Settings >
/// Personalization > Colors: DWM's `AccentColor`, 0xAABBGGRR).
fn look() -> crate::colors::Look {
    let dark = system_dark();
    let back = if dark { DARK_BACK.0 } else { unsafe { GetSysColor(COLOR_WINDOW) } };
    let mut v = 0u32;
    let mut size = 4u32;
    let got = unsafe { RegGetValueW(HKEY_CURRENT_USER, w!("Software\\Microsoft\\Windows\\DWM"), w!("AccentColor"), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut _), Some(&mut size)) };
    // Windows' own blue when none is said.
    let accent = if got == ERROR_SUCCESS { v } else { 0x00D4_7800 };
    let rgb = |c: u32| [(c & 0xFF) as u8, (c >> 8 & 0xFF) as u8, (c >> 16 & 0xFF) as u8];
    let (text, field) = if dark { (DARK_TEXT.0, DARK_FIELD.0) } else { unsafe { (GetSysColor(COLOR_WINDOWTEXT), GetSysColor(COLOR_WINDOW)) } };
    crate::colors::Look::of_colors(rgb(back), rgb(accent), Some(rgb(field)), Some(rgb(text)), None)
}

/// The theme read again; whether it changed.
fn read_theme() -> bool {
    let dark = system_dark();
    let was = THEME.get();
    if was.dark == dark && !was.back.is_invalid() {
        return false;
    }
    unsafe {
        // uxtheme's SetPreferredAppMode: 2 ForceDark, 3 ForceLight.
        if let Ok(ux) = LoadLibraryW(w!("uxtheme.dll"))
            && let Some(f) = GetProcAddress(ux, PCSTR(135 as *const u8))
        {
            let f: extern "system" fn(i32) -> i32 = std::mem::transmute(f);
            f(if dark { 2 } else { 3 });
        }
        if !was.back.is_invalid() && was.back != GetSysColorBrush(COLOR_WINDOW) {
            let _ = DeleteObject(was.back.into());
            let _ = DeleteObject(was.field.into());
        }
        let (back, field) = if dark { (CreateSolidBrush(DARK_BACK), CreateSolidBrush(DARK_FIELD)) } else { (GetSysColorBrush(COLOR_WINDOW), GetSysColorBrush(COLOR_WINDOW)) };
        THEME.set(Theme { dark, back, field });
    }
    true
}

/// uxtheme's AllowDarkModeForWindow (ordinal 133): a control's theme its
/// dark variant.
fn allow_dark(h: HWND, dark: bool) {
    unsafe {
        if let Ok(ux) = LoadLibraryW(w!("uxtheme.dll"))
            && let Some(f) = GetProcAddress(ux, PCSTR(133 as *const u8))
        {
            let f: extern "system" fn(HWND, BOOL) -> BOOL = std::mem::transmute(f);
            let _ = f(h, BOOL::from(dark));
        }
    }
}

/// A window and its controls in the theme, drawn again.
fn apply_theme(root: HWND) {
    let dark = BOOL::from(THEME.get().dark);
    unsafe {
        let _ = DwmSetWindowAttribute(root, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark as *const BOOL as *const _, size_of::<BOOL>() as u32);
        let _ = EnumChildWindows(Some(root), Some(theme_control), LPARAM(0));
        let _ = RedrawWindow(Some(root), None, None, RDW_ERASE | RDW_INVALIDATE | RDW_FRAME | RDW_ALLCHILDREN);
    }
}

extern "system" fn theme_control(h: HWND, _: LPARAM) -> BOOL {
    let dark = THEME.get().dark;
    let mut name = [0u16; 64];
    let n = unsafe { GetClassNameW(h, &mut name) } as usize;
    let class = String::from_utf16_lossy(&name[..n]);
    let style = unsafe { GetWindowLongW(h, GWL_STYLE) } as u32;
    let set = |theme: Option<PCWSTR>| unsafe {
        let _ = match theme {
            Some(t) => SetWindowTheme(h, t, PCWSTR::null()),
            None => SetWindowTheme(h, PCWSTR::null(), PCWSTR::null()),
        };
    };
    match class.as_str() {
        // A check box's text takes the window's colour only unthemed ("",
        // "": no theme at all).
        "Button" if style & 0xF == BS_AUTOCHECKBOX as u32 => unsafe {
            let _ = if dark { SetWindowTheme(h, w!(""), w!("")) } else { SetWindowTheme(h, PCWSTR::null(), PCWSTR::null()) };
        },
        "Button" | "ListBox" => set(dark.then_some(w!("DarkMode_Explorer"))),
        // A multi-line edit's scroll bar is Explorer's.
        "Edit" if style & ES_MULTILINE as u32 != 0 => set(dark.then_some(w!("DarkMode_Explorer"))),
        "Edit" | "ComboBox" => set(dark.then_some(w!("DarkMode_CFD"))),
        "SysListView32" => {
            set(dark.then_some(w!("DarkMode_Explorer")));
            let (back, text) = if dark { (DARK_FIELD.0, DARK_TEXT.0) } else { unsafe { (GetSysColor(COLOR_WINDOW), GetSysColor(COLOR_WINDOWTEXT)) } };
            unsafe {
                SendMessageW(h, LVM_SETBKCOLOR, None, Some(LPARAM(back as isize)));
                SendMessageW(h, LVM_SETTEXTBKCOLOR, None, Some(LPARAM(back as isize)));
                SendMessageW(h, LVM_SETTEXTCOLOR, None, Some(LPARAM(text as isize)));
                let header = HWND(SendMessageW(h, LVM_GETHEADER, None, None).0 as *mut _);
                // The header's text light only with dark mode allowed it.
                allow_dark(header, dark);
                // Its text drawn light by the list (`header_text`).
                let _ = SetWindowSubclass(h, Some(header_text), 1, 0);
                let _ = if dark { SetWindowTheme(header, w!("ItemsView"), PCWSTR::null()) } else { SetWindowTheme(header, PCWSTR::null(), PCWSTR::null()) };
            }
        }
        _ => {}
    }
    BOOL(1)
}

/// A list view's header's text: the theme's (the header's own theme draws
/// it dark on dark), by its custom draw, which comes to the list.
extern "system" fn header_text(h: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    if msg == WM_NOTIFY && THEME.get().dark {
        let n = unsafe { &*(lparam.0 as *const NMHDR) };
        if n.code == NM_CUSTOMDRAW && unsafe { SendMessageW(h, LVM_GETHEADER, None, None) }.0 as *mut core::ffi::c_void == n.hwndFrom.0 {
            let cd = unsafe { &*(lparam.0 as *const NMCUSTOMDRAW) };
            if cd.dwDrawStage == CDDS_PREPAINT {
                return LRESULT(CDRF_NOTIFYITEMDRAW as isize);
            }
            if cd.dwDrawStage == CDDS_ITEMPREPAINT {
                unsafe { SetTextColor(cd.hdc, DARK_TEXT) };
                return LRESULT(CDRF_DODEFAULT as isize);
            }
        }
    }
    unsafe { DefSubclassProc(h, msg, wparam, lparam) }
}

/// The window's background (its class has none: the theme's).
fn erase(hwnd: HWND, wparam: WPARAM) -> LRESULT {
    unsafe {
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        FillRect(HDC(wparam.0 as *mut _), &r, THEME.get().back);
    }
    LRESULT(1)
}

/// An edit's or a list's colours (`WM_CTLCOLOREDIT`, `WM_CTLCOLORLISTBOX`):
/// the theme's when dark, else the system's.
fn field_color(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    let th = THEME.get();
    if !th.dark {
        return unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) };
    }
    unsafe {
        let dc = HDC(wparam.0 as *mut _);
        SetTextColor(dc, DARK_TEXT);
        SetBkColor(dc, DARK_FIELD);
    }
    LRESULT(th.field.0 as isize)
}

fn set_text(h: HWND, s: &str) {
    unsafe {
        let _ = SetWindowTextW(h, &HSTRING::from(s));
    }
}

fn text(h: HWND) -> String {
    unsafe {
        let n = GetWindowTextLengthW(h) as usize;
        let mut buf = vec![0u16; n + 1];
        let n = GetWindowTextW(h, &mut buf) as usize;
        String::from_utf16_lossy(&buf[..n])
    }
}

fn shown(h: HWND, yes: bool) {
    unsafe {
        let _ = ShowWindow(h, if yes { SW_SHOW } else { SW_HIDE });
    }
}

fn enabled(h: HWND, yes: bool) {
    unsafe {
        let _ = EnableWindow(h, yes);
    }
}

// Combo boxes.

/// A combo box's items made again only when they changed, `at` chosen
/// (left as it is while its list is open).
fn items(h: HWND, list: &[String], at: Option<usize>) {
    unsafe {
        if SendMessageW(h, CB_GETDROPPEDSTATE, None, None).0 != 0 {
            return;
        }
        let n = SendMessageW(h, CB_GETCOUNT, None, None).0.max(0) as usize;
        let now: Vec<String> = (0..n)
            .map(|i| {
                let len = SendMessageW(h, CB_GETLBTEXTLEN, Some(WPARAM(i)), None).0.max(0) as usize;
                let mut buf = vec![0u16; len + 1];
                SendMessageW(h, CB_GETLBTEXT, Some(WPARAM(i)), Some(LPARAM(buf.as_mut_ptr() as isize)));
                String::from_utf16_lossy(&buf[..len])
            })
            .collect();
        if now != list {
            SendMessageW(h, CB_RESETCONTENT, None, None);
            for it in list {
                let w = HSTRING::from(it.as_str());
                SendMessageW(h, CB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
            }
        }
        let i = at.filter(|&a| a < list.len()).unwrap_or(usize::MAX);
        SendMessageW(h, CB_SETCURSEL, Some(WPARAM(i)), None);
    }
}

fn chosen(h: HWND) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(h, CB_GETCURSEL, None, None) }.0).ok()
}

// List views.

/// Its columns, the last one taking what's left of `width`.
fn columns(h: HWND, cols: &[(&str, Key, i32)], scale: f64, width: i32) {
    let mut left = width - 24;
    for (i, (_, key, w)) in cols.iter().enumerate() {
        let w = if i + 1 == cols.len() { left.max(60) } else { *w };
        left -= w;
        let mut title: Vec<u16> = t(*key).encode_utf16().chain([0]).collect();
        let c = LVCOLUMNW { mask: LVCF_TEXT | LVCF_WIDTH, cx: (w as f64 * scale) as i32, pszText: PWSTR(title.as_mut_ptr()), ..Default::default() };
        unsafe { SendMessageW(h, LVM_INSERTCOLUMNW, Some(WPARAM(i)), Some(LPARAM(&c as *const _ as isize))) };
    }
}

/// A list view's rows made again (a row's cells), `at` chosen.
fn rows(h: HWND, cells: &[Vec<String>], at: Option<usize>) {
    unsafe {
        SendMessageW(h, LVM_DELETEALLITEMS, None, None);
        for (r, row) in cells.iter().enumerate() {
            for (c, cell) in row.iter().enumerate() {
                let mut text: Vec<u16> = cell.encode_utf16().chain([0]).collect();
                let item = LVITEMW { mask: LVIF_TEXT, iItem: r as i32, iSubItem: c as i32, pszText: PWSTR(text.as_mut_ptr()), ..Default::default() };
                let msg = if c == 0 { LVM_INSERTITEMW } else { LVM_SETITEMTEXTW };
                SendMessageW(h, msg, Some(WPARAM(r)), Some(LPARAM(&item as *const _ as isize)));
            }
        }
    }
    choose(h, at);
}

fn choose(h: HWND, at: Option<usize>) {
    if list_chosen(h) == at {
        return;
    }
    unsafe {
        let both = LIST_VIEW_ITEM_STATE_FLAGS(LVIS_SELECTED.0 | LVIS_FOCUSED.0);
        let off = LVITEMW { stateMask: both, ..Default::default() };
        SendMessageW(h, LVM_SETITEMSTATE, Some(WPARAM(usize::MAX)), Some(LPARAM(&off as *const _ as isize)));
        if let Some(a) = at {
            let on = LVITEMW { state: both, stateMask: both, ..Default::default() };
            SendMessageW(h, LVM_SETITEMSTATE, Some(WPARAM(a)), Some(LPARAM(&on as *const _ as isize)));
            SendMessageW(h, LVM_ENSUREVISIBLE, Some(WPARAM(a)), Some(LPARAM(0)));
        }
    }
}

fn list_chosen(h: HWND) -> Option<usize> {
    usize::try_from(unsafe { SendMessageW(h, LVM_GETNEXTITEM, Some(WPARAM(usize::MAX)), Some(LPARAM(LVNI_SELECTED as isize))) }.0).ok()
}

// Pictures.

/// Where a picture's still to come: a square a little off the field's.
fn placeholder() -> COLORREF {
    if THEME.get().dark { COLORREF(0x3A_3A_3A) } else { COLORREF(0xE4_E4_E4) }
}

/// A picture as a bitmap `side` pixels square (cut to a square from its
/// middle, as the site's cards), on `back`; none: `back` alone.
fn bitmap(p: Option<&crate::lobby::Image>, side: i32, back: COLORREF) -> HBITMAP {
    use image::imageops::{FilterType, crop_imm, resize};
    use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateDIBSection, DIB_RGB_COLORS};
    let side = side.max(1) as u32;
    let img = p.and_then(|p| image::RgbaImage::from_raw(p.width, p.height, p.rgba.clone())).filter(|i| i.width() > 0 && i.height() > 0).map(|i| {
        let s = i.width().min(i.height());
        let square = crop_imm(&i, (i.width() - s) / 2, (i.height() - s) / 2, s, s).to_image();
        resize(&square, side, side, FilterType::Triangle)
    });
    let (br, bg, bb) = (back.0 & 0xFF, back.0 >> 8 & 0xFF, back.0 >> 16 & 0xFF);
    let mut px = vec![0u8; (side * side * 4) as usize];
    for (k, o) in px.chunks_exact_mut(4).enumerate() {
        let (r, g, b, a) = img.as_ref().map_or((0, 0, 0, 0), |i| {
            let q = &i.as_raw()[k * 4..k * 4 + 4];
            (q[0] as u32, q[1] as u32, q[2] as u32, q[3] as u32)
        });
        // On the background (its alpha taken out: the list's own blending aside).
        let mix = |c: u32, under: u32| ((c * a + under * (255 - a)) / 255) as u8;
        o.copy_from_slice(&[mix(b, bb), mix(g, bg), mix(r, br), 255]);
    }
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: side as i32, biHeight: -(side as i32), biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    unsafe {
        match CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0) {
            Ok(b) if !bits.is_null() => {
                std::ptr::copy_nonoverlapping(px.as_ptr(), bits as *mut u8, px.len());
                b
            }
            _ => HBITMAP::default(),
        }
    }
}

/// The cards' list drawn: each card's badge (the players, the games
/// hosted) on its picture's top left, after the list's own drawing.
fn card_badge(lparam: LPARAM) -> LRESULT {
    use windows::Win32::Graphics::Gdi::{DT_CALCRECT, DT_NOPREFIX, DT_SINGLELINE, DT_VCENTER, DrawTextW, SelectObject};
    let cd = unsafe { &*(lparam.0 as *const NMLVCUSTOMDRAW) };
    match cd.nmcd.dwDrawStage {
        CDDS_PREPAINT => LRESULT(CDRF_NOTIFYITEMDRAW as isize),
        CDDS_ITEMPREPAINT => LRESULT(CDRF_NOTIFYPOSTPAINT as isize),
        CDDS_ITEMPOSTPAINT => {
            let i = cd.nmcd.dwItemSpec;
            let Some((badge, font)) = BADGES.with_borrow(|b| b.0.get(i).cloned().map(|s| (s, b.1))) else { return LRESULT(CDRF_DODEFAULT as isize) };
            let scale = FONTS.with_borrow(|f| f.0);
            let s = |v: i32| (v as f64 * scale).round() as i32;
            unsafe {
                let mut icon = RECT { left: LVIR_ICON as i32, ..Default::default() };
                SendMessageW(cd.nmcd.hdr.hwndFrom, LVM_GETITEMRECT, Some(WPARAM(i)), Some(LPARAM(&mut icon as *mut _ as isize)));
                // The picture centred in the icon's place.
                let side = s(CARD);
                let x = icon.left + (icon.right - icon.left - side) / 2;
                let y = icon.top + ((icon.bottom - icon.top - side) / 2).max(0);
                let dc = cd.nmcd.hdc;
                let old = SelectObject(dc, font.into());
                let mut words: Vec<u16> = badge.encode_utf16().collect();
                let mut r = RECT { left: 0, top: 0, right: side, bottom: s(20) };
                DrawTextW(dc, &mut words, &mut r, DT_CALCRECT | DT_SINGLELINE | DT_NOPREFIX);
                let mut back = RECT { left: x + s(6), top: y + s(6), right: x + s(6) + r.right + s(10), bottom: y + s(6) + r.bottom + s(4) };
                let brush = CreateSolidBrush(COLORREF(0x1E_1E_1E));
                FillRect(dc, &back, brush);
                let _ = DeleteObject(brush.into());
                SetBkMode(dc, TRANSPARENT);
                SetTextColor(dc, COLORREF(0xFF_FF_FF));
                back.left += s(5);
                DrawTextW(dc, &mut words, &mut back, DT_SINGLELINE | DT_NOPREFIX | DT_VCENTER);
                SelectObject(dc, old);
            }
            LRESULT(CDRF_DODEFAULT as isize)
        }
        _ => LRESULT(CDRF_DODEFAULT as isize),
    }
}

impl Ui {
    fn show_page(&self, page: Page) {
        for (p, h) in PAGES.iter().zip(self.pages) {
            shown(h, *p == page);
        }
        unsafe { SendMessageW(self.menu, LB_SETCURSEL, Some(WPARAM(page.index())), None) };
        if page == Page::Reports {
            self.draw_reports();
        }
    }

    /// The reports listed again, the newest chosen and shown.
    fn draw_reports(&self) {
        let all = crate::report::list();
        unsafe { SendMessageW(self.report_list, LB_RESETCONTENT, None, None) };
        for r in &all {
            let w = HSTRING::from(r.title.as_str());
            unsafe { SendMessageW(self.report_list, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize))) };
        }
        if all.is_empty() {
            set_text(self.report_text, t(Key::NoReports));
        } else {
            unsafe { SendMessageW(self.report_list, LB_SETCURSEL, Some(WPARAM(0)), None) };
            set_text(self.report_text, &crate::report::text(&all[0].path).replace("\r\n", "\n").replace('\n', "\r\n"));
        }
        REPORT_LIST.with_borrow_mut(|l| *l = all.into_iter().map(|r| r.path).collect());
    }

    /// The report chosen in the list, if one is.
    fn chosen_report(&self) -> Option<std::path::PathBuf> {
        let i = usize::try_from(unsafe { SendMessageW(self.report_list, LB_GETCURSEL, None, None) }.0).ok()?;
        REPORT_LIST.with_borrow(|l| l.get(i).cloned())
    }

    /// The folder, what's there, whether Play can.
    fn show(&self) {
        set_text(self.path, &self.settings.game.as_deref().map(|g| g.display().to_string()).unwrap_or_default());
        let (said, ready) = status(self.settings.game.as_deref());
        set_text(self.status, &said);
        enabled(self.play, ready);
    }

    fn hosted_only(&self) -> bool {
        unsafe { SendMessageW(self.hosted, BM_GETCHECK, None, None) }.0 == 1
    }

    /// The search, a filter or the hosted box changed: the maps asked again.
    fn search(&self) {
        let at = |h: HWND, list: &[&str]| chosen(h).and_then(|i| list.get(i)).copied().unwrap_or("").to_string();
        let q = MapQuery { q: text(self.search), players: at(self.players, &common::PLAYERS), layout: at(self.layout, &common::LAYOUTS), hosted: self.hosted_only(), hide: self.settings.hide.clone() };
        let on = !q.players.is_empty() || !q.layout.is_empty() || !q.hide.is_empty();
        set_text(self.filters, &common::filters_title(on));
        self.lobby.ask_maps(q);
    }

    /// The filters' row shown or not; the cards moved under it.
    fn lay_filters(&self) {
        for h in &self.filter_row {
            shown(*h, self.filters_shown);
        }
        let top = if self.filters_shown { 170 } else { 100 };
        let s = |v: i32| (v as f64 * self.scale).round() as i32;
        unsafe {
            let _ = SetWindowPos(self.cards, None, s(PAD), s(top), s(MID - 2 * PAD), s(H - 12 - top), SWP_NOZORDER);
            let _ = SetWindowPos(self.no_maps, None, s(PAD), s(top + 10), s(MID - 2 * PAD), s(60), SWP_NOZORDER);
        }
    }

    /// The map chosen (its page shown), as listed.
    fn chosen_map(&self) -> Option<SiteMap> {
        let post = self.chosen.as_ref()?;
        self.map_list.iter().find(|m| m.post == *post).cloned()
    }

    /// A map's page shown (none: the maps).
    fn choose_map(&mut self, post: Option<String>) {
        self.chosen = post;
        self.map_image_of = None;
        shown(self.map_view, self.chosen.is_some());
        shown(self.browse, self.chosen.is_none());
        let v = self.lobby.view();
        self.draw_map(&v);
    }

    /// A card chosen (its row): its map's page.
    fn pick_card(&mut self, row: usize) {
        let post = self.map_list.get(row).map(|m| m.post.clone());
        if post.is_some() {
            self.choose_map(post);
        }
    }

    /// Play (`quick`) or Host: the chosen map's lobby.
    fn host_chosen(&self, quick: bool) {
        if let Some(m) = self.chosen_map() {
            let (dir, play) = lobby_game();
            self.lobby.host(&m.file, quick, dir, play);
        }
    }

    /// The lobby as it is now, if it changed.
    fn draw(&mut self) {
        let v = self.lobby.view();
        if v.version == self.drawn && v.version != 0 {
            return;
        }
        self.drawn = v.version;
        if self.joined_drawn != v.joined {
            self.joined_drawn = v.joined.clone();
            if v.joined.is_some() {
                self.show_page(Page::Lobby);
            }
        }
        let answered = v.maps_answered != self.maps_answered;
        self.maps_answered = v.maps_answered;
        if self.map_list != v.maps || self.all_games != v.games || answered {
            self.map_list = v.maps.clone();
            self.all_games = v.games.clone();
            self.draw_cards();
        }
        self.draw_pictures();
        self.draw_map(&v);
        self.draw_room(v.room.as_ref());
        self.draw_chat(&v);
        set_text(self.said, &v.said);
        set_text(self.version, &v.update.text());
        let (title, can) = v.update.button();
        set_text(self.update, title);
        enabled(self.update, can);
    }

    /// The maps' cards made again (the list or its games changed); with
    /// none, why.
    fn draw_cards(&mut self) {
        let cards = common::cards(&self.map_list, &self.all_games);
        let asked = common::Asked {
            words: !text(self.search).trim().is_empty(),
            filtered: chosen(self.players).unwrap_or(0) > 0 || chosen(self.layout).unwrap_or(0) > 0 || !self.settings.hide.is_empty(),
            hosted: self.hosted_only(),
        };
        let none = common::no_maps(cards.len(), self.maps_answered > 0, &asked);
        set_text(self.no_maps, &none);
        shown(self.no_maps, !none.is_empty());
        shown(self.cards, none.is_empty());
        if self.cards_drawn == cards {
            return;
        }
        let side = (CARD as f64 * self.scale).round() as i32;
        let blank = bitmap(None, side, placeholder());
        unsafe {
            SendMessageW(self.cards, LVM_DELETEALLITEMS, None, None);
            let _ = ImageList_Remove(self.images, -1);
            for (i, c) in cards.iter().enumerate() {
                ImageList_Add(self.images, blank, None);
                let mut label: Vec<u16> = format!("{}\r\n{}", c.title, c.sub).encode_utf16().chain([0]).collect();
                let item = LVITEMW { mask: LVIF_TEXT | LVIF_IMAGE, iItem: i as i32, iImage: i as i32, pszText: PWSTR(label.as_mut_ptr()), ..Default::default() };
                SendMessageW(self.cards, LVM_INSERTITEMW, None, Some(LPARAM(&item as *const _ as isize)));
            }
            let _ = DeleteObject(blank.into());
            // The first row in view.
            SendMessageW(self.cards, LVM_ENSUREVISIBLE, Some(WPARAM(0)), Some(LPARAM(0)));
        }
        BADGES.with_borrow_mut(|b| b.0 = cards.iter().map(common::badge).collect());
        self.card_shown = vec![false; cards.len()];
        self.cards_drawn = cards;
        self.draw_pictures();
    }

    /// The pictures come: each card's put on it, the map's page's.
    fn draw_pictures(&mut self) {
        let side = (CARD as f64 * self.scale).round() as i32;
        let mut put = false;
        for (i, c) in self.cards_drawn.iter().enumerate() {
            if self.card_shown[i] {
                continue;
            }
            if let Some(p) = self.lobby.picture(&c.picture) {
                let b = bitmap(Some(&p), side, placeholder());
                unsafe {
                    let _ = ImageList_Replace(self.images, i as i32, b, None);
                    let _ = DeleteObject(b.into());
                }
                self.card_shown[i] = true;
                put = true;
            }
        }
        if put {
            unsafe {
                let _ = InvalidateRect(Some(self.cards), None, false);
            }
        }
        if let Some(m) = self.chosen_map()
            && self.map_image_of.as_deref() != Some(m.preview.as_str())
        {
            let p = self.lobby.picture(&m.preview);
            if p.is_some() || m.preview.is_empty() {
                self.map_image_of = Some(m.preview.clone());
            }
            let b = bitmap(p.as_deref(), (PICTURE as f64 * self.scale).round() as i32, placeholder());
            unsafe {
                let was = HBITMAP(SendMessageW(self.map_image, STM_SETIMAGE, Some(WPARAM(IMAGE_BITMAP.0 as usize)), Some(LPARAM(b.0 as isize))).0 as *mut _);
                // The control's own copy (of a 32-bit bitmap) given back, ours apart.
                if !was.is_invalid() && was != self.map_bitmap {
                    let _ = DeleteObject(was.into());
                }
                if !self.map_bitmap.is_invalid() {
                    let _ = DeleteObject(self.map_bitmap.into());
                }
            }
            self.map_bitmap = b;
        }
    }

    /// The chosen map's page: its words, what's going on; its games, the
    /// buttons, the chat's rooms.
    fn draw_map(&mut self, v: &crate::lobby::View) {
        match self.chosen_map() {
            Some(m) => {
                let games = v.games.iter().filter(|g| g.post == m.post).count();
                let p = common::map_page(&m, games);
                let set = |h: HWND, s: &str| {
                    if text(h) != s {
                        set_text(h, s);
                    }
                };
                set(self.map_title, &p.title);
                set(self.map_facts, &p.facts);
                set(self.map_text, &p.description.replace("\r\n", "\n").replace('\n', "\r\n"));
                set(self.quick_about, &p.quick_about);
                set(self.host_about, &p.host_about);
                set(self.map_games, &p.games_said);
                set(self.map_said, &v.said);
                self.draw_pictures();
            }
            // Gone from the list (searched away): the maps again.
            None if self.chosen.as_ref().is_some_and(|c| !v.maps.is_empty() && !v.maps.iter().any(|m| m.post == *c)) => {
                self.chosen = None;
                shown(self.map_view, false);
                shown(self.browse, true);
            }
            None => {}
        }
        let was = list_chosen(self.games).and_then(|i| self.game_list.get(i).map(|g| g.id.clone()));
        let (list, at) = common::map_games(v, self.chosen.as_deref(), was.as_deref());
        if self.game_list != list {
            let cells: Vec<Vec<String>> = list.iter().map(|g| common::GAME_COLUMNS.iter().map(|(c, ..)| common::game_cell(g, c)).collect()).collect();
            rows(self.games, &cells, at);
            self.game_list = list;
        } else {
            choose(self.games, at);
        }
        self.buttons(v);
        self.draw_rooms(v);
    }

    fn buttons(&self, v: &crate::lobby::View) {
        let b = common::buttons(v, list_chosen(self.games).is_some(), !self.game_list.is_empty(), self.chosen_map().is_some());
        set_text(self.join, b.join);
        enabled(self.join, b.join_enabled);
        shown(self.join, b.join_shown);
        enabled(self.host, b.host_enabled);
        enabled(self.quick, b.quick_enabled);
        enabled(self.start, b.start_enabled);
        shown(self.leave, b.leave_shown);
        enabled(self.games, b.games_enabled);
        set_text(self.user, &b.user);
        set_text(self.sign_in, b.sign_in);
    }

    fn draw_rooms(&mut self, v: &crate::lobby::View) {
        let r = common::rooms(v, self.chosen_map().as_ref(), &self.room_ids);
        items(self.chat_rooms, &r.titles, Some(r.shown));
        self.lobby.chat_rooms(&r.ids, &r.ids[r.shown]);
        self.room_ids = r.ids;
    }

    fn draw_chat(&mut self, v: &crate::lobby::View) {
        let now = common::chat_key(v);
        if self.chat_drawn == now {
            return;
        }
        self.chat_drawn = now;
        // Win32's edit wants CR LF; the last line in view.
        set_text(self.chat_log, &common::chat_lines(v).join("\r\n"));
        unsafe { SendMessageW(self.chat_log, WM_VSCROLL, Some(WPARAM(SB_BOTTOM.0 as usize)), None) };
    }

    fn draw_room(&mut self, room: Option<&Room>) {
        if self.room_drawn.as_ref() == room {
            return;
        }
        self.room_drawn = room.cloned();
        let (title, sub) = common::room_title(room);
        set_text(self.room, &title);
        set_text(self.room_map, &sub);
        shown(self.not_in, room.is_none());
        let slots = room.map(common::slot_rows).unwrap_or_default();
        for (i, row) in self.rows.iter_mut().enumerate() {
            let slot = slots.get(i);
            let taken = slot.is_some_and(|s| s.taken);
            shown(row.swatch, slot.is_some());
            shown(row.popups[0], slot.is_some());
            for p in &row.popups[1..] {
                shown(*p, taken);
            }
            let Some(s) = slot else { continue };
            let choices = [&s.who, &s.team, &s.color, &s.race, &s.handicap];
            for (p, c) in row.popups.iter().zip(choices).take(if taken { 5 } else { 1 }) {
                items(*p, &c.items, c.at);
                enabled(*p, c.enabled);
            }
            row.whos = s.whos.clone();
            // The colour; an open slot's paled (as macOS's at 35%).
            let (r, g, b) = s.rgb;
            let pale = |c: u8| if taken { c } else { (c as f64 * 0.35 + 255.0 * 0.65) as u8 };
            let brush = unsafe { CreateSolidBrush(COLORREF(pale(r) as u32 | (pale(g) as u32) << 8 | (pale(b) as u32) << 16)) };
            SWATCHES.with_borrow_mut(|sw| {
                if let Some(at) = sw.iter_mut().find(|(h, _)| *h == row.swatch) {
                    unsafe {
                        let _ = DeleteObject(at.1.into());
                    }
                    at.1 = brush;
                } else {
                    sw.push((row.swatch, brush));
                }
            });
            unsafe {
                let _ = InvalidateRect(Some(row.swatch), None, true);
            }
        }
    }

    /// The hidden sets: the pop-up's items (its title chosen), the line.
    fn draw_hidden(&self) {
        items(self.hide, &common::hide_items(&self.settings.hide), Some(0));
        set_text(self.hidden_said, &common::hidden_said(&self.settings.hide));
    }

    /// A control said something (`id`, `code`: its notice).
    fn command(&mut self, id: usize, code: u32) {
        match (id, code) {
            (SIGN_IN, _) => {
                if self.lobby.view().user.is_some() {
                    self.lobby.sign_out()
                } else {
                    self.lobby.sign_in()
                }
            }
            (MENU, LBN_SELCHANGE) => {
                let i = unsafe { SendMessageW(self.menu, LB_GETCURSEL, None, None) }.0;
                if let Some(p) = usize::try_from(i).ok().and_then(|i| PAGES.get(i)) {
                    self.show_page(*p);
                }
            }
            (UPDATE, BN_CLICKED) => crate::update::pressed(&self.lobby),
            (COLORS_TO_SITE, BN_CLICKED) => {
                self.settings.colors_to_site = unsafe { SendMessageW(self.colors_to_site, BM_GETCHECK, None, None) }.0 == 1;
                if let Err(e) = self.settings.save() {
                    set_text(self.said, &e.to_string());
                }
            }
            (CHAT_IN_GAME, BN_CLICKED) => {
                self.settings.chat_in_game = unsafe { SendMessageW(self.in_game, BM_GETCHECK, None, None) }.0 == 1;
                if let Err(e) = self.settings.save() {
                    set_text(self.said, &e.to_string());
                }
            }
            (SEARCH, EN_CHANGE) => self.search(),
            (REPORTS, LBN_SELCHANGE) => {
                let text = self.chosen_report().map(|p| crate::report::text(&p)).unwrap_or_default();
                set_text(self.report_text, &text.replace("\r\n", "\n").replace('\n', "\r\n"));
            }
            (SHOW_REPORT, BN_CLICKED) => {
                if let Err(e) = crate::report::show(self.chosen_report().as_deref()) {
                    set_text(self.said, &e);
                }
            }
            (COPY_REPORT, BN_CLICKED) => unsafe {
                // The edit's own Copy of all its text.
                SendMessageW(self.report_text, EM_SETSEL, Some(WPARAM(0)), Some(LPARAM(-1)));
                SendMessageW(self.report_text, WM_COPY, None, None);
                set_text(self.said, t(Key::Copied));
            },
            (FILTERS, BN_CLICKED) => {
                self.filters_shown = !self.filters_shown;
                self.lay_filters();
            }
            (HOSTED, BN_CLICKED) | (PLAYERS | LAYOUT, CBN_SELCHANGE) => self.search(),
            (JOIN, BN_CLICKED) => self.join(),
            (HOST, BN_CLICKED) => self.host_chosen(false),
            (QUICK, BN_CLICKED) => self.host_chosen(true),
            (BACK, BN_CLICKED) => self.choose_map(None),
            (START, BN_CLICKED) => self.lobby.start_mine(),
            (LEAVE, BN_CLICKED) => self.lobby.leave(),
            (ROOMS, CBN_SELCHANGE) => {
                if let Some(room) = chosen(self.chat_rooms).and_then(|i| self.room_ids.get(i)).cloned() {
                    self.lobby.chat_rooms(&self.room_ids, &room);
                    self.drawn = 0;
                    self.draw();
                }
            }
            (SAY, BN_CLICKED) => self.say(),
            // Enter: said, when in the chat's line; else on a map's page, Play.
            (1, _) => {
                if unsafe { GetFocus() } == self.chat {
                    self.say();
                } else if unsafe { IsWindowVisible(self.map_view) }.as_bool() {
                    self.host_chosen(true);
                }
            }
            (PLAY, BN_CLICKED) => {
                if let Some(crate::Game::Ready(_, folder)) = self.settings.game.as_deref().map(check) {
                    set_text(self.status, &play(&folder).map_or_else(|e| e, |()| t(Key::Started).to_string()));
                }
            }
            (n, BN_CLICKED | CBN_SELCHANGE) if (GRAPHICS..GRAPHICS + crate::graphics::SETTINGS.len()).contains(&n) => {
                let at = n - GRAPHICS;
                let h = self.graphics[at];
                let i = match crate::graphics::SETTINGS[at].kind {
                    crate::graphics::Kind::Switch => usize::from(unsafe { SendMessageW(h, BM_GETCHECK, None, None) }.0 == 1),
                    crate::graphics::Kind::Choice(_) => {
                        let Some(i) = chosen(h) else { return };
                        i
                    }
                };
                crate::graphics::choose(&mut self.settings.graphics, at, i);
                if let Err(e) = self.settings.save() {
                    set_text(self.said, &e.to_string());
                }
            }
            (n, CBN_SELCHANGE) if (SLOTS..SLOTS + ROWS * 5).contains(&n) => {
                let (row, what) = ((n - SLOTS) / 5, (n - SLOTS) % 5);
                let Some(k) = chosen(self.rows[row].popups[what]) else { return };
                // Drawn again from the site's answer (a choice refused put back).
                self.room_drawn = Some(Room::default());
                if what == 0 {
                    common::slot_who(&self.lobby, row, self.rows[row].whos.get(k).copied());
                } else {
                    self.lobby.set_slot(row, SLOT_WHAT[what], common::slot_value(SLOT_WHAT[what], k));
                }
            }
            _ => {}
        }
    }

    fn join(&self) {
        if self.lobby.view().joined.is_some() {
            return self.lobby.leave();
        }
        if let Some(id) = list_chosen(self.games).and_then(|i| self.game_list.get(i).map(|g| g.id.clone())) {
            let (dir, play) = lobby_game();
            self.lobby.join(&id, dir, play);
        }
    }

    fn say(&self) {
        self.lobby.chat_say(&text(self.chat));
        set_text(self.chat, "");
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

/// The state, if the window isn't drawing (a notice sent while it draws
/// is its own doing: not acted on).
fn with_ui<R>(f: impl FnOnce(&mut Ui) -> R) -> Option<R> {
    UI.with(|u| u.try_borrow_mut().ok().and_then(|mut u| u.as_mut().map(f)))
}

/// The labels on the window's own background (not the dialogs' grey); a
/// swatch its colour.
fn label_color(wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    unsafe {
        let dc = HDC(wparam.0 as *mut _);
        SetBkMode(dc, TRANSPARENT);
        let h = HWND(lparam.0 as *mut _);
        let swatch = SWATCHES.with_borrow(|sw| sw.iter().find(|(s, _)| *s == h).map(|(_, b)| *b));
        let th = THEME.get();
        if ACCENTS.with_borrow(|a| a.contains(&h)) {
            // The system's blue (Windows 11's accent, lighter on dark).
            SetTextColor(dc, if th.dark { COLORREF(0xFF_CD_60) } else { COLORREF(0xB8_67_00) });
        } else if th.dark {
            SetTextColor(dc, DARK_TEXT);
        }
        LRESULT(swatch.unwrap_or(th.back).0 as isize)
    }
}

extern "system" fn proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wparam.0 & 0xFFFF, ((wparam.0 >> 16) & 0xFFFF) as u32);
            match (id, code) {
                (CHOOSE, BN_CLICKED) => {
                    if let Some(folder) = choose_folder(hwnd) {
                        with_ui(|ui| {
                            ui.settings.game = Some(folder.into());
                            if let Err(e) = ui.settings.save() {
                                eprintln!("wc3-launcher: settings not saved: {e}");
                            }
                            ui.show();
                        });
                    }
                }
                (HIDE, CBN_SELCHANGE) => hide_chosen(hwnd),
                _ => {
                    with_ui(|ui| ui.command(id, code));
                }
            }
            LRESULT(0)
        }
        WM_NOTIFY => {
            let h = unsafe { &*(lparam.0 as *const NMHDR) };
            match (h.idFrom, h.code) {
                (CARDS, NM_CUSTOMDRAW) => return card_badge(lparam),
                // A card clicked, or Enter on one: its map's page.
                (CARDS, NM_CLICK) => {
                    let n = unsafe { &*(lparam.0 as *const NMITEMACTIVATE) };
                    if let Ok(row) = usize::try_from(n.iItem) {
                        with_ui(|ui| ui.pick_card(row));
                    }
                }
                (CARDS, LVN_ITEMACTIVATE) => {
                    with_ui(|ui| {
                        if let Some(row) = list_chosen(ui.cards) {
                            ui.pick_card(row);
                        }
                    });
                }
                (GAMES, LVN_ITEMCHANGED) => {
                    with_ui(|ui| ui.buttons(&ui.lobby.view()));
                }
                (GAMES, NM_DBLCLK) => {
                    with_ui(|ui| ui.join());
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_TIMER => {
            let asked = with_ui(|ui| {
                // A game that stopped: said, its report shown.
                if let Some(said) = crate::report::stopped() {
                    set_text(ui.status, &said);
                    set_text(ui.said, &said);
                    ui.show_page(Page::Reports);
                }
                if common::play_at_start() {
                    ui.command(PLAY, BN_CLICKED);
                }
                ui.draw();
                if ui.settings.colors_to_site {
                    ui.lobby.send_look(look());
                }
                crate::update::step(&ui.lobby);
                crate::game::asked().filter(|_| !crate::game::running())
            })
            .flatten();
            // Outside the state's borrow: the game's pumps send the window
            // its messages (this one's timer too) as it runs.
            if let Some(a) = asked {
                start_game(hwnd, a);
            }
            crate::drive::step(&Driven(hwnd));
            LRESULT(0)
        }
        FULL_SCREEN if crate::game::running() => {
            let on = with_ui(|ui| {
                let on = !crate::graphics::full_screen(&ui.settings.graphics);
                crate::graphics::set_full_screen(&mut ui.settings, on);
                on
            });
            if let Some((gw, gh)) = on.and_then(|on| lay_out_game(hwnd, on)) {
                wc3_run::win::host::embed_resize((0, 0), (gw as u32, gh as u32));
            }
            LRESULT(0)
        }
        // Closing while the game runs asks the game (in a game it asks first).
        WM_CLOSE if crate::game::running() => {
            crate::game::close();
            LRESULT(0)
        }
        // A click on the game (a child window of winit's): the keys its.
        WM_PARENTNOTIFY if crate::game::running() && matches!((wparam.0 & 0xFFFF) as u32, WM_LBUTTONDOWN | WM_RBUTTONDOWN | WM_MBUTTONDOWN) => {
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            if GAME_AT.lock().unwrap().is_some_and(|g| x < g.0) {
                game_focus(hwnd);
            }
            LRESULT(0)
        }
        // The window active again (its own focus: Windows gives it the
        // window itself): the keys the game's.
        WM_SETFOCUS if crate::game::running() => {
            game_focus(hwnd);
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => label_color(wparam, lparam),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => field_color(hwnd, msg, wparam, lparam),
        WM_CTLCOLORBTN if THEME.get().dark => LRESULT(THEME.get().back.0 as isize),
        WM_ERASEBKGND => erase(hwnd, wparam),
        // Settings > Colors changed: the theme read again.
        WM_SETTINGCHANGE => {
            let what = if lparam.0 == 0 { String::new() } else { unsafe { PCWSTR(lparam.0 as *const u16).to_string() }.unwrap_or_default() };
            if what == "ImmersiveColorSet" && read_theme() {
                apply_theme(hwnd);
            }
            unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) }
        }
        WM_DESTROY => {
            unsafe { PostQuitMessage(0) };
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// A page: its controls' notices sent on to the main window.
extern "system" fn page_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND | WM_NOTIFY | WM_CTLCOLORSTATIC | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORBTN => unsafe { SendMessageW(GetParent(hwnd).unwrap_or_default(), msg, Some(wparam), Some(lparam)) },
        WM_ERASEBKGND => erase(hwnd, wparam),
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// The hidden sets' pop-up chosen: New set… (asked), a set shown again.
fn hide_chosen(hwnd: HWND) {
    let Some((at, names)) = with_ui(|ui| (chosen(ui.hide), ui.tag_names.clone())) else { return };
    match at {
        Some(1) => {
            with_ui(|ui| ui.draw_hidden());
            let names = if names.is_empty() { crate::lobby::tags().unwrap_or_default() } else { names };
            let set = ask_set(hwnd, &names);
            with_ui(|ui| {
                ui.tag_names = names;
                if let Some(set) = set {
                    common::add_set(&mut ui.settings, set);
                    ui.draw_hidden();
                    ui.search();
                }
            });
        }
        Some(n) if n >= 2 => {
            with_ui(|ui| {
                common::remove_set(&mut ui.settings, n - 2);
                ui.draw_hidden();
                ui.search();
            });
        }
        _ => {}
    }
}

// A new set of tags to hide: its own small window, modal.

const SET_EDIT: usize = 300;
const SET_LIST: usize = 301;

struct Asking {
    edit: HWND,
    list: HWND,
    note: HWND,
    names: Vec<String>,
    offered: Vec<String>,
    /// None: still asked; Some(None): cancelled.
    answer: Option<Option<Vec<String>>>,
}

thread_local! {
    static ASKING: RefCell<Option<Asking>> = const { RefCell::new(None) };
    /// A tag offered and clicked: the line it makes (set after the click's
    /// notice, its own EN_CHANGE then coming to a free state).
    static NEXT: RefCell<Option<(HWND, String)>> = const { RefCell::new(None) };
}

extern "system" fn set_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let (id, code) = (wparam.0 & 0xFFFF, ((wparam.0 >> 16) & 0xFFFF) as u32);
            ASKING.with(|a| {
                let Ok(mut a) = a.try_borrow_mut() else { return };
                let Some(a) = a.as_mut() else { return };
                match (id, code) {
                    // Enter, OK: each tag checked on the site.
                    (1, _) => match common::typed_set(&text(a.edit)) {
                        Ok(set) => a.answer = Some(set),
                        Err(e) => set_text(a.note, &e),
                    },
                    (2, _) => a.answer = Some(None),
                    // The site's tags offered as the last one's typed.
                    (SET_EDIT, EN_CHANGE) => {
                        let typed = text(a.edit);
                        let part = typed.rsplit(',').next().unwrap_or("").trim().to_string();
                        a.offered = if part.trim_start_matches('#').is_empty() { Vec::new() } else { common::completions(&a.names, &part) };
                        unsafe {
                            SendMessageW(a.list, LB_RESETCONTENT, None, None);
                            for n in &a.offered {
                                let w = HSTRING::from(format!("#{n}"));
                                SendMessageW(a.list, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
                            }
                        }
                    }
                    // One clicked: put in for the part typed.
                    (SET_LIST, LBN_SELCHANGE) => {
                        let i = unsafe { SendMessageW(a.list, LB_GETCURSEL, None, None) }.0;
                        if let Some(name) = usize::try_from(i).ok().and_then(|i| a.offered.get(i)).cloned() {
                            let typed = text(a.edit);
                            let head = typed.rfind(',').map_or(String::new(), |i| format!("{}, ", typed[..i].trim_end()));
                            NEXT.with_borrow_mut(|n| *n = Some((a.edit, format!("{head}{name}, "))));
                            unsafe {
                                let _ = PostMessageW(Some(hwnd), WM_APP, WPARAM(0), LPARAM(0));
                            }
                        }
                    }
                    _ => {}
                }
            });
            LRESULT(0)
        }
        WM_APP => {
            if let Some((edit, now)) = NEXT.with_borrow_mut(|n| n.take()) {
                set_text(edit, &now);
                unsafe {
                    let len = now.encode_utf16().count();
                    SendMessageW(edit, EM_SETSEL, Some(WPARAM(len)), Some(LPARAM(len as isize)));
                    let _ = SetFocus(Some(edit));
                }
            }
            LRESULT(0)
        }
        WM_CTLCOLORSTATIC => label_color(wparam, lparam),
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => field_color(hwnd, msg, wparam, lparam),
        WM_CTLCOLORBTN if THEME.get().dark => LRESULT(THEME.get().back.0 as isize),
        WM_ERASEBKGND => erase(hwnd, wparam),
        WM_CLOSE => {
            ASKING.with_borrow_mut(|a| {
                if let Some(a) = a.as_mut() {
                    a.answer = Some(None);
                }
            });
            LRESULT(0)
        }
        _ => unsafe { DefWindowProcW(hwnd, msg, wparam, lparam) },
    }
}

/// Asked over `owner` (it disabled meanwhile): the set typed and checked,
/// none if cancelled or nothing typed.
fn ask_set(owner: HWND, names: &[String]) -> Option<Vec<String>> {
    let (scale, font) = FONTS.with_borrow(|f| (f.0, f.1));
    let (w, h) = (440, 260);
    unsafe {
        let instance = GetModuleHandleW(None).unwrap();
        let style = WS_POPUP | WS_CAPTION | WS_SYSMENU;
        let mut r = RECT { left: 0, top: 0, right: (w as f64 * scale) as i32, bottom: (h as f64 * scale) as i32 };
        let _ = AdjustWindowRect(&mut r, style, false);
        let mut o = RECT::default();
        let _ = GetWindowRect(owner, &mut o);
        let (ow, oh) = (r.right - r.left, r.bottom - r.top);
        let x = o.left + ((o.right - o.left) - ow) / 2;
        let y = o.top + ((o.bottom - o.top) - oh) / 3;
        let dialog = CreateWindowExW(WS_EX_DLGMODALFRAME | WS_EX_CONTROLPARENT, w!("WC3LauncherSet"), &HSTRING::from(t(Key::HideTags)), style, x, y, ow, oh, Some(owner), None, Some(instance.into()), None).unwrap();
        let st = w!("STATIC");
        child(dialog, st, t(Key::HideTagsAbout), 0, 0, (16, 14, w - 32, 54), scale, font);
        let edit = child(dialog, w!("EDIT"), "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, SET_EDIT, (16, 72, w - 32, 24), scale, font);
        let list = child(dialog, w!("LISTBOX"), "", (LBS_NOTIFY as u32) | WS_VSCROLL.0 | WS_BORDER.0, SET_LIST, (16, 100, w - 32, 90), scale, font);
        let note = child(dialog, st, "", 0, 0, (16, 194, w - 32, 22), scale, font);
        child(dialog, w!("BUTTON"), t(Key::Cancel), BS_PUSHBUTTON as u32 | WS_TABSTOP.0, 2, (w - 220, h - 40, 100, 28), scale, font);
        child(dialog, w!("BUTTON"), t(Key::Ok), BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, 1, (w - 112, h - 40, 96, 28), scale, font);
        apply_theme(dialog);
        ASKING.with_borrow_mut(|a| *a = Some(Asking { edit, list, note, names: names.to_vec(), offered: Vec::new(), answer: None }));
        let _ = EnableWindow(owner, false);
        let _ = ShowWindow(dialog, SW_SHOW);
        let _ = SetFocus(Some(edit));
        let mut msg = MSG::default();
        while ASKING.with_borrow(|a| a.as_ref().is_some_and(|a| a.answer.is_none())) && GetMessageW(&mut msg, None, 0, 0).as_bool() {
            if !IsDialogMessageW(dialog, &msg).as_bool() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        let _ = EnableWindow(owner, true);
        let _ = DestroyWindow(dialog);
        let _ = SetForegroundWindow(owner);
        ASKING.with_borrow_mut(|a| a.take()).and_then(|a| a.answer).flatten()
    }
}

/// A child control of `class` at (x, y, w, h) in 96-DPI units.
#[allow(clippy::too_many_arguments)]
fn child(parent: HWND, class: PCWSTR, text: &str, style: u32, id: usize, r: (i32, i32, i32, i32), scale: f64, font: HFONT) -> HWND {
    let s = |v: i32| (v as f64 * scale).round() as i32;
    unsafe {
        let h = CreateWindowExW(WINDOW_EX_STYLE(0), class, &HSTRING::from(text), WINDOW_STYLE(style) | WS_CHILD | WS_VISIBLE, s(r.0), s(r.1), s(r.2), s(r.3), Some(parent), Some(HMENU(id as *mut _)), None, None).unwrap();
        SendMessageW(h, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1)));
        h
    }
}

/// A list view in report mode, a row chosen at a time.
fn table(parent: HWND, id: usize, r: (i32, i32, i32, i32), cols: &[(&str, Key, i32)], scale: f64, font: HFONT) -> HWND {
    let style = (LVS_REPORT | LVS_SINGLESEL | LVS_SHOWSELALWAYS | LVS_NOSORTHEADER) as u32;
    let h = child(parent, WC_LISTVIEWW, "", style | WS_BORDER.0 | WS_TABSTOP.0, id, r, scale, font);
    let ex = (LVS_EX_FULLROWSELECT | LVS_EX_DOUBLEBUFFER) as usize;
    unsafe { SendMessageW(h, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(ex)), Some(LPARAM(ex as isize))) };
    columns(h, cols, scale, r.2);
    h
}

pub fn run() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let _ = InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_STANDARD_CLASSES | ICC_LISTVIEW_CLASSES });
        let instance = GetModuleHandleW(None).unwrap();
        let class = w!("WC3Launcher");
        // The icon (resource 1, launcher.rc) at the sizes the system asks.
        let icon = |w: SYSTEM_METRICS_INDEX, h: SYSTEM_METRICS_INDEX| {
            LoadImageW(Some(instance.into()), PCWSTR(1 as _), IMAGE_ICON, GetSystemMetrics(w), GetSystemMetrics(h), LR_DEFAULTCOLOR).map(|i| HICON(i.0)).unwrap_or_default()
        };
        let cursor = LoadCursorW(None, IDC_ARROW).unwrap();
        read_theme();
        // None: the theme's, in WM_ERASEBKGND.
        let background = HBRUSH::default();
        let class_of = |name: PCWSTR, proc: WNDPROC, with_icon: bool| WNDCLASSEXW {
            cbSize: size_of::<WNDCLASSEXW>() as u32,
            lpfnWndProc: proc,
            hInstance: instance.into(),
            lpszClassName: name,
            hCursor: cursor,
            hIcon: if with_icon { icon(SM_CXICON, SM_CYICON) } else { HICON::default() },
            hIconSm: if with_icon { icon(SM_CXSMICON, SM_CYSMICON) } else { HICON::default() },
            hbrBackground: background,
            ..Default::default()
        };
        RegisterClassExW(&class_of(class, Some(proc), true));
        let page_class = w!("WC3LauncherPage");
        RegisterClassExW(&class_of(page_class, Some(page_proc), false));
        RegisterClassExW(&class_of(w!("WC3LauncherSet"), Some(set_proc), true));
        let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let hwnd = CreateWindowExW(WS_EX_CONTROLPARENT, class, &HSTRING::from(t(Key::Title)), style, CW_USEDEFAULT, CW_USEDEFAULT, 0, 0, None, None, Some(instance.into()), None).unwrap();
        // Sized for the screen's DPI (smaller where it wouldn't fit the
        // screen's work area), centred on it.
        let mut work = RECT::default();
        let _ = SystemParametersInfoW(SPI_GETWORKAREA, 0, Some(&mut work as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let fit = ((work.right - work.left) as f64 * 0.96 / W as f64).min((work.bottom - work.top) as f64 * 0.92 / FULL as f64);
        let scale = (GetDpiForWindow(hwnd) as f64 / 96.0).min(fit);
        let mut r = RECT { left: 0, top: 0, right: (W as f64 * scale) as i32, bottom: (FULL as f64 * scale) as i32 };
        let _ = AdjustWindowRect(&mut r, style, false);
        let (ow, oh) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = (work.left + ((work.right - work.left) - ow).max(0) / 2, work.top + ((work.bottom - work.top) - oh).max(0) / 2);
        let _ = SetWindowPos(hwnd, None, x, y, ow, oh, SWP_NOZORDER);

        // The message font; bold for the user's name, larger for a page's title.
        let mut m = NONCLIENTMETRICSW { cbSize: size_of::<NONCLIENTMETRICSW>() as u32, ..Default::default() };
        let _ = SystemParametersInfoW(SPI_GETNONCLIENTMETRICS, m.cbSize, Some(&mut m as *mut _ as *mut _), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0));
        let mut lf = m.lfMessageFont;
        lf.lfHeight = (lf.lfHeight as f64 * scale / (GetDpiForWindow(GetDesktopWindow()) as f64 / 96.0)).round() as i32;
        let font = CreateFontIndirectW(&lf);
        let mut bold_lf = lf;
        bold_lf.lfWeight = 700;
        let bold = CreateFontIndirectW(&bold_lf);
        let mut big_lf = bold_lf;
        big_lf.lfHeight = (lf.lfHeight as f64 * 1.9).round() as i32;
        let big = CreateFontIndirectW(&big_lf);
        FONTS.with_borrow_mut(|f| *f = (scale, font));
        let set_font = |h: HWND, f: HFONT| {
            SendMessageW(h, WM_SETFONT, Some(WPARAM(f.0 as usize)), Some(LPARAM(1)));
        };

        let st = w!("STATIC");
        let bt = w!("BUTTON");
        let cb = w!("COMBOBOX");
        let ed = w!("EDIT");
        let push = BS_PUSHBUTTON as u32 | WS_TABSTOP.0;
        let list = CBS_DROPDOWNLIST as u32 | WS_VSCROLL.0 | WS_TABSTOP.0;
        let ellipsis = END_ELLIPSIS;
        let heading = |parent: HWND, text: &str| {
            let h = child(parent, st, text, ellipsis, 0, (PAD, 16, MID - 2 * PAD, 40), scale, font);
            set_font(h, big);
            h
        };

        // The strip: the header.
        let header = child(hwnd, st, t(Key::Header), ellipsis, 0, (22, 11, SIDE + MID - 44, 20), scale, font);
        set_font(header, bold);
        child(hwnd, st, "", ETCHED_HORZ, 0, (0, BAR - 2, SIDE + MID, 2), scale, font);

        // The side: the user, Sign in (out), the menu, what was done last.
        let user = child(hwnd, st, "", ellipsis, 0, (22, BAR + 22, SIDE - 40, 22), scale, font);
        set_font(user, bold);
        let sign_in = child(hwnd, bt, t(Key::SignIn), push, SIGN_IN, (16, BAR + 50, SIDE - 32, 30), scale, font);
        let menu = child(hwnd, w!("LISTBOX"), "", LBS_NOTIFY as u32 | WS_TABSTOP.0, MENU, (16, BAR + 96, SIDE - 32, 160), scale, font);
        SendMessageW(menu, LB_SETITEMHEIGHT, Some(WPARAM(0)), Some(LPARAM((30.0 * scale) as isize)));
        for p in PAGES {
            let w = HSTRING::from(format!("  {}", p.title()));
            SendMessageW(menu, LB_ADDSTRING, None, Some(LPARAM(w.as_ptr() as isize)));
        }
        let said = child(hwnd, st, "", 0, 0, (16, FULL - 220, SIDE - 32, 120), scale, font);
        // The version and its update: the side's bottom.
        let version = child(hwnd, st, "", 0, 0, (16, FULL - 92, SIDE - 32, 36), scale, font);
        let update = child(hwnd, bt, t(Key::UpdateCheck), push, UPDATE, (16, FULL - 50, SIDE - 32, 30), scale, font);
        child(hwnd, st, "", ETCHED_VERT, 0, (SIDE, BAR, 2, H), scale, font);
        child(hwnd, st, "", ETCHED_VERT, 0, (SIDE + MID, 0, 2, FULL), scale, font);

        // The pages, each a window of its own in the middle column.
        let page = || CreateWindowExW(WS_EX_CONTROLPARENT, page_class, w!(""), WS_CHILD | WS_CLIPCHILDREN, (SIDE as f64 * scale) as i32 + 2, (BAR as f64 * scale) as i32 + 1, (MID as f64 * scale) as i32 - 2, (H as f64 * scale) as i32, Some(hwnd), None, Some(instance.into()), None).unwrap();
        let right = MID - PAD;
        let wide = MID - 2 * PAD;

        // Games: the site's maps (searched, filtered, the hosted only) as
        // cards; a map's own page (Play, Host, its games). Each a window in
        // the page, one shown.
        let games_page = page();
        let part = |shown_now: bool| {
            let style = WS_CHILD | WS_CLIPCHILDREN | if shown_now { WS_VISIBLE } else { WINDOW_STYLE(0) };
            CreateWindowExW(WS_EX_CONTROLPARENT, page_class, w!(""), style, 0, 0, (MID as f64 * scale) as i32 - 2, (H as f64 * scale) as i32, Some(games_page), None, Some(instance.into()), None).unwrap()
        };
        let browse = part(true);
        heading(browse, Page::Games.title());
        let search = child(browse, ed, "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, SEARCH, (PAD, 64, 240, 26), scale, font);
        let cue = HSTRING::from(t(Key::SearchMaps));
        SendMessageW(search, EM_SETCUEBANNER, Some(WPARAM(1)), Some(LPARAM(cue.as_ptr() as isize)));
        let filters = child(browse, bt, t(Key::Filters), push, FILTERS, (PAD + 250, 62, 110, 30), scale, font);
        let hosted = child(browse, bt, t(Key::HostedOnly), BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, HOSTED, (PAD + 374, 64, wide - 374, 26), scale, font);
        let players_label = child(browse, st, t(Key::ColPlayers), 0, 0, (PAD, 108, 70, 20), scale, font);
        let players = child(browse, cb, "", list, PLAYERS, (PAD + 72, 104, 110, 300), scale, font);
        let layout_label = child(browse, st, t(Key::ColType), 0, 0, (PAD + 200, 108, 50, 20), scale, font);
        let layout = child(browse, cb, "", list, LAYOUT, (PAD + 252, 104, 150, 300), scale, font);
        let hide = child(browse, cb, "", list, HIDE, (PAD, 136, 200, 300), scale, font);
        let hidden_said = child(browse, st, "", ellipsis, 0, (PAD + 210, 140, wide - 210, 20), scale, font);
        items(players, &common::players_items(), Some(0));
        items(layout, &common::layout_items(), Some(0));
        // The cards: a list of icons (the pictures), the name and the line
        // under as each one's text, the badge drawn on (`card_badge`).
        let card_style = (LVS_ICON | LVS_SINGLESEL | LVS_AUTOARRANGE) as u32;
        let cards = child(browse, WC_LISTVIEWW, "", card_style | WS_TABSTOP.0, CARDS, (PAD, 100, wide, H - 112), scale, font);
        let ex = LVS_EX_DOUBLEBUFFER as usize;
        SendMessageW(cards, LVM_SETEXTENDEDLISTVIEWSTYLE, Some(WPARAM(ex)), Some(LPARAM(ex as isize)));
        let side = (CARD as f64 * scale).round() as i32;
        let images = ImageList_Create(side, side, ILC_COLOR32, 16, 16);
        SendMessageW(cards, LVM_SETIMAGELIST, Some(WPARAM(LVSIL_NORMAL as usize)), Some(LPARAM(images.0 as isize)));
        let spacing = ((CARD_X as f64 * scale) as isize & 0xFFFF) | ((CARD_Y as f64 * scale) as isize) << 16;
        SendMessageW(cards, LVM_SETICONSPACING, None, Some(LPARAM(spacing)));
        let no_maps = child(browse, st, "", 0, 0, (PAD, 110, wide, 60), scale, font);

        // A map's page: back, its name, what it is, its picture and
        // description; Play, Host and what they do; what's going on; its
        // games, Join.
        let map_view = part(false);
        child(map_view, bt, t(Key::Back), push, BACK, (PAD - 6, 14, 160, 28), scale, font);
        let map_title = child(map_view, st, "", ellipsis, 0, (PAD, 48, wide, 40), scale, font);
        set_font(map_title, big);
        let map_image = child(map_view, st, "", SS_BITMAP, 0, (PAD, 96, PICTURE, PICTURE), scale, font);
        let tx = PAD + PICTURE + 16;
        let map_facts = child(map_view, st, "", ellipsis, 0, (tx, 96, right - tx, 20), scale, font);
        let map_text = child(map_view, st, "", EDIT_CONTROL, 0, (tx, 122, right - tx, PICTURE - 26), scale, font);
        let quick = child(map_view, bt, t(Key::Play), BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, QUICK, (PAD, 288, 170, 40), scale, font);
        set_font(quick, bold);
        let quick_about = child(map_view, st, "", 0, 0, (PAD + 184, 286, wide - 184, 80), scale, font);
        let host = child(map_view, bt, t(Key::Host), push, HOST, (PAD, 372, 170, 32), scale, font);
        let host_about = child(map_view, st, "", 0, 0, (PAD + 184, 370, wide - 184, 40), scale, font);
        let map_said = child(map_view, st, "", 0, 0, (PAD, 416, wide, 38), scale, font);
        set_font(map_said, bold);
        ACCENTS.with_borrow_mut(|a| a.push(map_said));
        let map_games = child(map_view, st, "", 0, 0, (PAD, 456, wide, 36), scale, font);
        set_font(map_games, bold);
        let games = table(map_view, GAMES, (PAD, 494, wide, H - 494 - 60), &common::GAME_COLUMNS, scale, font);
        let join = child(map_view, bt, t(Key::Join), push, JOIN, (right - 110, H - 50, 110, 30), scale, font);
        BADGES.with_borrow_mut(|b| b.1 = bold);

        // Lobby: the joined game's name, its map (the countdown), a row a slot.
        let lobby_page = page();
        let room = heading(lobby_page, t(Key::MenuLobby));
        let room_map = child(lobby_page, st, "", 0, 0, (PAD, 60, wide, 20), scale, font);
        let not_in = child(lobby_page, st, t(Key::NotInGame), 0, 0, (PAD, 90, wide, 40), scale, font);
        let mut slot_rows = Vec::new();
        for i in 0..ROWS {
            let y = 90 + i as i32 * 32;
            let swatch = child(lobby_page, st, "", 0, 0, (PAD, y + 4, 14, 18), scale, font);
            let at = [(PAD + 22, 170), (PAD + 198, 100), (PAD + 304, 110), (PAD + 420, 92), (PAD + 518, 66)];
            let popups = std::array::from_fn(|k| child(lobby_page, cb, "", list, SLOTS + i * 5 + k, (at[k].0, y, at[k].1, 300), scale, font));
            shown(swatch, false);
            for p in popups {
                shown(p, false);
            }
            slot_rows.push(Row { swatch, popups, whos: Vec::new() });
        }
        let leave = child(lobby_page, bt, t(Key::Leave), push, LEAVE, (right - 240, H - 50, 110, 30), scale, font);
        let start = child(lobby_page, bt, t(Key::Start), push, START, (right - 110, H - 50, 110, 30), scale, font);

        // Warcraft III: the folder, what's there, Play.
        let game_page = page();
        heading(game_page, t(Key::MenuGame));
        child(game_page, st, t(Key::Folder), 0, 0, (PAD, 70, wide, 20), scale, font);
        let path = child(game_page, st, "", PATH_ELLIPSIS, 0, (PAD, 94, wide, 20), scale, font);
        child(game_page, bt, t(Key::Choose), push, CHOOSE, (PAD, 122, 130, 30), scale, font);
        let status_label = child(game_page, st, "", 0, 0, (PAD, 166, wide, 40), scale, font);
        let play_button = child(game_page, bt, t(Key::Play), push, PLAY, (PAD, 212, 130, 30), scale, font);

        // Settings: the game's graphics (graphics.rs), a row each.
        let settings_page = page();
        heading(settings_page, t(Key::MenuSettings));
        child(settings_page, st, t(Key::SettingsNote), 0, 0, (PAD, 64, wide, 20), scale, font);
        let kept = Settings::load().graphics;
        let mut graphics = Vec::new();
        for (at, g) in crate::graphics::SETTINGS.iter().enumerate() {
            let y = 100 + at as i32 * 34;
            let shown_now = crate::graphics::shown(&kept, at);
            let words = crate::graphics::words(g.title);
            let h = match g.kind {
                crate::graphics::Kind::Switch => {
                    let c = child(settings_page, bt, words, BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, GRAPHICS + at, (PAD, y, wide, 26), scale, font);
                    SendMessageW(c, BM_SETCHECK, Some(WPARAM(shown_now)), None);
                    c
                }
                crate::graphics::Kind::Choice(_) => {
                    child(settings_page, st, words, 0, 0, (PAD, y + 4, 220, 20), scale, font);
                    let c = child(settings_page, cb, "", list, GRAPHICS + at, (PAD + 230, y, 220, 300), scale, font);
                    items(c, &g.choices().iter().map(|c| c.to_string()).collect::<Vec<_>>(), Some(shown_now));
                    c
                }
            };
            graphics.push(h);
        }
        // The launcher's colours to the site (colors.rs).
        let colors_y = 100 + crate::graphics::SETTINGS.len() as i32 * 34 + 16;
        let colors_to_site = child(settings_page, bt, t(Key::ColorsToSite), BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, COLORS_TO_SITE, (PAD, colors_y, wide, 26), scale, font);
        SendMessageW(colors_to_site, BM_SETCHECK, Some(WPARAM(usize::from(Settings::load().colors_to_site))), None);
        child(settings_page, st, t(Key::ColorsToSiteAbout), 0, 0, (PAD + 20, colors_y + 30, wide - 20, 56), scale, font);

        // Reports: each run of the game's (report.rs), its text, the file.
        let reports_page = page();
        heading(reports_page, t(Key::MenuReports));
        let report_list = child(reports_page, w!("LISTBOX"), "", LBS_NOTIFY as u32 | WS_VSCROLL.0 | WS_BORDER.0 | WS_TABSTOP.0, REPORTS, (PAD, 70, wide, 150), scale, font);
        let text_style = WS_BORDER.0 | WS_VSCROLL.0 | WS_HSCROLL.0 | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32 | ES_AUTOHSCROLL as u32;
        let report_text = child(reports_page, ed, "", text_style, 0, (PAD, 230, wide, H - 230 - 64), scale, font);
        child(reports_page, bt, t(Key::OpenFolder), push, SHOW_REPORT, (PAD, H - 50, 190, 30), scale, font);
        child(reports_page, bt, t(Key::Copy), push, COPY_REPORT, (PAD + 200, H - 50, 130, 30), scale, font);

        // The chat: its room, its lines, a line to say.
        let cx = SIDE + MID + 16;
        let cw = CHAT - 32;
        // The switch: the chat beside the game, or the game the whole window.
        let in_game = child(hwnd, bt, t(Key::ChatInGame), BS_AUTOCHECKBOX as u32 | WS_TABSTOP.0, CHAT_IN_GAME, (cx, 12, cw, 24), scale, font);
        let chat_rooms = child(hwnd, cb, "", list, ROOMS, (cx, 42, cw, 300), scale, font);
        let log_style = WS_BORDER.0 | WS_VSCROLL.0 | ES_MULTILINE as u32 | ES_READONLY as u32 | ES_AUTOVSCROLL as u32;
        let chat_log = child(hwnd, ed, "", log_style, 0, (cx, 78, cw, FULL - 78 - 64), scale, font);
        let chat = child(hwnd, ed, "", WS_BORDER.0 | WS_TABSTOP.0 | ES_AUTOHSCROLL as u32, CHAT_LINE, (cx, FULL - 48, cw - 84, 26), scale, font);
        child(hwnd, bt, t(Key::Say), push, SAY, (cx + cw - 76, FULL - 50, 76, 30), scale, font);

        let settings = Settings::load();
        SendMessageW(in_game, BM_SETCHECK, Some(WPARAM(usize::from(settings.chat_in_game))), None);
        let lobby = Lobby::start(settings.token.clone());
        crate::update::start(lobby.clone());
        let mut ui = Ui {
            scale,
            settings,
            lobby,
            user,
            sign_in,
            menu,
            said,
            version,
            update,
            pages: [games_page, lobby_page, game_page, settings_page, reports_page],
            graphics,
            search,
            filters,
            filter_row: vec![players_label, players, layout_label, layout, hide, hidden_said],
            filters_shown: false,
            players,
            layout,
            hosted,
            hide,
            hidden_said,
            tag_names: Vec::new(),
            browse,
            map_view,
            map_list: Vec::new(),
            all_games: Vec::new(),
            maps_answered: 0,
            cards,
            images,
            cards_drawn: Vec::new(),
            card_shown: Vec::new(),
            no_maps,
            chosen: None,
            map_title,
            map_facts,
            map_text,
            map_image,
            map_bitmap: HBITMAP::default(),
            map_image_of: None,
            quick_about,
            host_about,
            map_said,
            map_games,
            games,
            game_list: Vec::new(),
            join,
            quick,
            host,
            room,
            room_map,
            not_in,
            rows: slot_rows,
            start,
            leave,
            room_drawn: Some(Room::default()),
            joined_drawn: None,
            path,
            status: status_label,
            play: play_button,
            in_game,
            colors_to_site,
            chat_rooms,
            room_ids: Vec::new(),
            chat_log,
            chat,
            chat_drawn: Default::default(),
            drawn: 0,
            report_list,
            report_text,
        };
        crate::report::check_last();
        ui.show_page(Page::Games);
        ui.show();
        ui.draw_hidden();
        ui.lay_filters();
        if !ui.settings.hide.is_empty() {
            set_text(ui.filters, &common::filters_title(true));
        }
        ui.draw();
        UI.with_borrow_mut(|u| *u = Some(ui));
        apply_theme(hwnd);
        SetTimer(Some(hwnd), 1, 250, None);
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

/// The game in the window (`lay_out_game`), a child window of winit's at
/// the window's left (wc3-run's `embed_in`). Never returns (the game's end
/// starts the launcher again).
fn start_game(hwnd: HWND, a: crate::game::Asked) {
    let full = with_ui(|ui| crate::graphics::full_screen(&ui.settings.graphics)).unwrap_or(false);
    let Some((gw, gh)) = lay_out_game(hwnd, full) else { return };
    // Enter in the chat's line says it (IsDialogMessage's IDOK isn't
    // there: the game's pumps take the window's messages).
    if let Some(chat) = with_ui(|ui| ui.chat) {
        let _ = unsafe { SetWindowSubclass(chat, Some(chat_enter), 2, 0) };
    }
    static LAUNCHER: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
    LAUNCHER.store(hwnd.0 as isize, std::sync::atomic::Ordering::Relaxed);
    wc3_run::win::host::on_fullscreen_key(|| {
        let hwnd = HWND(LAUNCHER.load(std::sync::atomic::Ordering::Relaxed) as *mut _);
        let _ = unsafe { PostMessageW(Some(hwnd), FULL_SCREEN, WPARAM(0), LPARAM(0)) };
    });
    wc3_run::win::host::embed_in(hwnd.0 as isize, (0, 0), (gw as u32, gh as u32));
    crate::game::run(a);
}

/// The window laid out for the game, the chat beside it (the side and the
/// pages hidden): the game 4:3, three quarters of the work area's height,
/// the chat within its width; or (`full`) the window the whole screen it's
/// on, with no frame, the game all of it but the chat. The game's size.
fn lay_out_game(hwnd: HWND, full: bool) -> Option<(i32, i32)> {
    let (scale, chat_ids, with_chat) = with_ui(|ui| (ui.scale, [ui.chat_rooms, ui.chat_log, ui.chat], ui.settings.chat_in_game))?;
    let px = |v: i32| (v as f64 * scale).round() as i32;
    unsafe {
        let mut screen = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        let _ = GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut screen);
        let (work, screen) = (screen.rcWork, screen.rcMonitor);
        let (ww, wh) = ((work.right - work.left) as f64, (work.bottom - work.top) as f64);
        // The chat beside it (the switch), or the game the whole window.
        let chat_w = if with_chat { px(CHAT) } else { 0 };
        let (gw, gh) = if full {
            (screen.right - screen.left - chat_w, screen.bottom - screen.top)
        } else {
            let gh = ((wh * 0.75).min((ww * 0.95 - chat_w as f64) * 0.75) / 8.0).floor() as i32 * 8;
            ((gh as f64 * 4.0 / 3.0).round() as i32, gh)
        };
        let was = GAME_AT.lock().unwrap().replace((gw, gh));
        let say = GetDlgItem(Some(hwnd), SAY as i32).unwrap_or_default();
        let chat: Vec<HWND> = if with_chat { chat_ids.into_iter().chain([say]).collect() } else { Vec::new() };
        // The rest hidden (the side, the pages, the lines between), once:
        // the game's window is among them later.
        let mut c = if was.is_none() { GetWindow(hwnd, GW_CHILD).unwrap_or_default() } else { HWND::default() };
        while !c.is_invalid() {
            if !chat.contains(&c) {
                let _ = ShowWindow(c, SW_HIDE);
            }
            c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
        }
        // The chat's column at the game's right, as tall as it.
        let (cx, cw) = (gw + px(16), px(CHAT - 32));
        let place = |h: HWND, y: i32, w: i32, hh: i32, x: i32| {
            let _ = SetWindowPos(h, None, x, y, w, hh, SWP_NOZORDER);
        };
        place(chat_ids[0], px(20), cw, px(300), cx);
        place(chat_ids[1], px(56), cw, gh - px(56 + 64), cx);
        place(chat_ids[2], gh - px(48), cw - px(84), px(26), cx);
        place(say, gh - px(50), px(76), px(30), cx + cw - px(76));
        let frame = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
        let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
        let style = if full { WINDOW_STYLE(style.0 & !frame.0) | WS_POPUP } else { WINDOW_STYLE(style.0 & !WS_POPUP.0) | frame };
        SetWindowLongW(hwnd, GWL_STYLE, style.0 as i32);
        if full {
            let _ = SetWindowPos(hwnd, Some(HWND_TOP), screen.left, screen.top, gw + chat_w, gh, SWP_FRAMECHANGED);
            let _ = InvalidateRect(Some(hwnd), None, true);
            return Some((gw, gh));
        }
        let mut r = RECT { left: 0, top: 0, right: gw + chat_w, bottom: gh };
        let _ = AdjustWindowRect(&mut r, style, false);
        let (ow, oh) = (r.right - r.left, r.bottom - r.top);
        let (x, y) = (work.left + ((work.right - work.left) - ow).max(0) / 2, work.top + ((work.bottom - work.top) - oh).max(0) / 2);
        let _ = SetWindowPos(hwnd, None, x, y, ow, oh, SWP_NOZORDER | SWP_FRAMECHANGED);
        let _ = InvalidateRect(Some(hwnd), None, true);
        Some((gw, gh))
    }
}

/// The chat's line in the game: Enter says it, the keys the game's again.
extern "system" fn chat_enter(h: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM, _: usize, _: usize) -> LRESULT {
    unsafe {
        if msg == WM_CHAR && wparam.0 == 13 {
            let parent = GetParent(h).unwrap_or_default();
            with_ui(|ui| ui.command(SAY, BN_CLICKED));
            game_focus(parent);
            return LRESULT(0);
        }
        DefSubclassProc(h, msg, wparam, lparam)
    }
}

/// The keys the game's: its child window (at the window's left) focused.
fn game_focus(hwnd: HWND) {
    let Some((gw, gh)) = *GAME_AT.lock().unwrap() else { return };
    unsafe {
        // The visible one there (the hidden pages are under it too).
        let child = ChildWindowFromPointEx(hwnd, windows::Win32::Foundation::POINT { x: gw / 2, y: gh / 2 }, CWP_SKIPINVISIBLE | CWP_SKIPTRANSPARENT);
        if child != hwnd && !child.is_invalid() {
            let _ = SetFocus(Some(child));
        }
    }
}

/// The window as `drive.rs` sees it.
struct Driven(HWND);

impl Driven {
    fn class(h: HWND) -> String {
        let mut b = [0u16; 64];
        let n = unsafe { GetClassNameW(h, &mut b) }.max(0) as usize;
        String::from_utf16_lossy(&b[..n])
    }

    fn style(h: HWND) -> u32 {
        unsafe { GetWindowLongW(h, GWL_STYLE) as u32 }
    }

    /// Its controls seen, page by page.
    fn walk(&self) -> Vec<HWND> {
        fn into(p: HWND, out: &mut Vec<HWND>) {
            unsafe {
                let mut c = GetWindow(p, GW_CHILD).unwrap_or_default();
                while !c.is_invalid() {
                    if IsWindowVisible(c).as_bool() {
                        match Driven::class(c).as_str() {
                            "Button" | "Edit" | "ComboBox" | "ListBox" | "SysListView32" | "Static" => out.push(c),
                            _ => into(c, out),
                        }
                    }
                    c = GetWindow(c, GW_HWNDNEXT).unwrap_or_default();
                }
            }
        }
        let mut out = Vec::new();
        into(self.0, &mut out);
        out
    }

    /// A list's rows by its messages: how many, a row's length, its text.
    fn rows(h: HWND, count: u32, len: u32, get: u32) -> Vec<String> {
        unsafe {
            let n = SendMessageW(h, count, None, None).0.max(0) as usize;
            (0..n)
                .map(|i| {
                    let l = SendMessageW(h, len, Some(WPARAM(i)), None).0.max(0) as usize;
                    let mut b = vec![0u16; l + 1];
                    SendMessageW(h, get, Some(WPARAM(i)), Some(LPARAM(b.as_mut_ptr() as isize)));
                    String::from_utf16_lossy(&b[..l])
                })
                .collect()
        }
    }

    fn table_rows(h: HWND) -> Vec<String> {
        unsafe {
            let n = SendMessageW(h, LVM_GETITEMCOUNT, None, None).0.max(0) as usize;
            let header = HWND(SendMessageW(h, LVM_GETHEADER, None, None).0 as *mut _);
            // (A list of icons has none: its items' text.)
            let cols = SendMessageW(header, HDM_GETITEMCOUNT, None, None).0.max(1);
            (0..n)
                .map(|r| {
                    let cell = |c: isize| {
                        let mut b = vec![0u16; 512];
                        let item = LVITEMW { iSubItem: c as i32, pszText: PWSTR(b.as_mut_ptr()), cchTextMax: 512, ..Default::default() };
                        let l = SendMessageW(h, LVM_GETITEMTEXTW, Some(WPARAM(r)), Some(LPARAM(&item as *const _ as isize))).0.max(0) as usize;
                        String::from_utf16_lossy(&b[..l.min(512)])
                    };
                    (0..cols).map(cell).collect::<Vec<_>>().join(" | ").replace("\r\n", " · ")
                })
                .collect()
        }
    }

    /// Its parent told of it, as after the user's hand.
    fn told(h: HWND, code: u32) {
        unsafe {
            let id = GetDlgCtrlID(h) as usize & 0xFFFF;
            SendMessageW(GetParent(h).unwrap_or_default(), WM_COMMAND, Some(WPARAM(id | (code as usize) << 16)), Some(LPARAM(h.0 as isize)));
        }
    }
}

impl crate::drive::Window for Driven {
    fn controls(&self) -> Vec<crate::drive::Control> {
        use crate::drive::{Control, Kind};
        use windows::Win32::Foundation::POINT;
        use windows::Win32::Graphics::Gdi::ScreenToClient;
        self.walk()
            .into_iter()
            .map(|h| {
                let mut r = RECT::default();
                let mut p = POINT::default();
                unsafe {
                    let _ = GetWindowRect(h, &mut r);
                    p = POINT { x: r.left + p.x, y: r.top + p.y };
                    let _ = ScreenToClient(self.0, &mut p);
                }
                let on = Self::style(h) & WS_DISABLED.0 == 0;
                let mut c = Control { kind: Kind::Text, name: String::new(), value: String::new(), enabled: on, at: (p.x, p.y, r.right - r.left, r.bottom - r.top), rows: Vec::new(), chosen: None };
                let at = |msg: u32| usize::try_from(unsafe { SendMessageW(h, msg, None, None) }.0).ok();
                match Self::class(h).as_str() {
                    "Button" => {
                        c.name = text(h);
                        // BS_CHECKBOX, BS_AUTOCHECKBOX.
                        if matches!(Self::style(h) & 0xF, 2 | 3) {
                            c.kind = Kind::Switch;
                            c.value = if at(BM_GETCHECK) == Some(1) { "on" } else { "off" }.into();
                        } else {
                            c.kind = Kind::Button;
                        }
                    }
                    // ES_READONLY: a text.
                    "Edit" if Self::style(h) & 0x800 == 0 => {
                        c.kind = Kind::Field;
                        c.value = text(h);
                        let mut b = [0u16; 128];
                        unsafe { SendMessageW(h, EM_GETCUEBANNER, Some(WPARAM(b.as_mut_ptr() as usize)), Some(LPARAM(128))) };
                        c.name = String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0).unwrap_or(0)]);
                    }
                    "ComboBox" => {
                        c.kind = Kind::Popup;
                        c.rows = Self::rows(h, CB_GETCOUNT, CB_GETLBTEXTLEN, CB_GETLBTEXT);
                        c.chosen = at(CB_GETCURSEL);
                        c.value = c.chosen.and_then(|i| c.rows.get(i).cloned()).unwrap_or_default();
                    }
                    "ListBox" => {
                        c.kind = Kind::List;
                        c.rows = Self::rows(h, LB_GETCOUNT, LB_GETTEXTLEN, LB_GETTEXT).iter().map(|r| r.trim().to_string()).collect();
                        c.chosen = at(LB_GETCURSEL);
                    }
                    "SysListView32" => {
                        c.kind = Kind::List;
                        c.rows = Self::table_rows(h);
                        c.chosen = list_chosen(h);
                    }
                    _ => c.name = text(h),
                }
                c
            })
            .collect()
    }

    fn press(&self, i: usize) {
        if let Some(&h) = self.walk().get(i) {
            // (Not BM_CLICK: a window not in front may not take it.)
            unsafe {
                if matches!(Self::style(h) & 0xF, 2 | 3) {
                    let was = SendMessageW(h, BM_GETCHECK, None, None).0 == 1;
                    SendMessageW(h, BM_SETCHECK, Some(WPARAM(usize::from(!was))), None);
                }
            }
            Self::told(h, BN_CLICKED);
        }
    }

    fn choose(&self, i: usize, row: usize) {
        let Some(&h) = self.walk().get(i) else { return };
        match Self::class(h).as_str() {
            "ComboBox" => {
                unsafe { SendMessageW(h, CB_SETCURSEL, Some(WPARAM(row)), None) };
                Self::told(h, CBN_SELCHANGE);
            }
            "ListBox" => {
                unsafe { SendMessageW(h, LB_SETCURSEL, Some(WPARAM(row)), None) };
                Self::told(h, LBN_SELCHANGE);
            }
            // It tells its parent itself (LVN_ITEMCHANGED); a card opens
            // (as clicked).
            _ => {
                choose(h, Some(row));
                if unsafe { GetDlgCtrlID(h) } as usize == CARDS {
                    with_ui(|ui| ui.pick_card(row));
                }
            }
        }
    }

    fn enter(&self, i: usize, s: &str) {
        if let Some(&h) = self.walk().get(i) {
            set_text(h, s);
            if unsafe { GetDlgCtrlID(h) } as usize == CHAT_LINE {
                with_ui(|ui| ui.say());
            }
        }
    }

    fn shot(&self, file: &std::path::Path) -> Result<(), String> {
        use windows::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, CreateCompatibleBitmap, CreateCompatibleDC, DIB_RGB_COLORS, DeleteDC, GetDC, GetDIBits, ReleaseDC, SelectObject};
        use windows::Win32::Storage::Xps::{PRINT_WINDOW_FLAGS, PrintWindow};
        unsafe {
            let mut r = RECT::default();
            GetClientRect(self.0, &mut r).map_err(|e| e.to_string())?;
            let (w, h) = (r.right, r.bottom);
            let screen = GetDC(None);
            let dc = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(dc, bmp.into());
            // PW_CLIENTONLY | PW_RENDERFULLCONTENT: drawn whatever's over it.
            let drawn = PrintWindow(self.0, dc, PRINT_WINDOW_FLAGS(3)).as_bool();
            SelectObject(dc, old);
            let mut px = vec![0u8; (w * h * 4) as usize];
            let mut info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
            let lines = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut _), &mut info, DIB_RGB_COLORS);
            let _ = (DeleteObject(bmp.into()), DeleteDC(dc), ReleaseDC(None, screen));
            if !drawn || lines == 0 {
                return Err("not drawn".into());
            }
            wc3_run::win::host::write_bmp(file, w as u32, h as u32, &px, true);
        }
        Ok(())
    }

    fn close(&self) {
        unsafe {
            let _ = PostMessageW(Some(self.0), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }

    fn others(&self) -> Vec<String> {
        unsafe extern "system" fn one(h: HWND, all: LPARAM) -> windows::core::BOOL {
            // SAFETY: the list `others` gave, alive through the call.
            let (mine, out) = unsafe { &mut *(all.0 as *mut (HWND, Vec<String>)) };
            if h != *mine && unsafe { IsWindowVisible(h) }.as_bool() {
                out.push(text(h));
            }
            true.into()
        }
        let mut all = (self.0, Vec::new());
        unsafe {
            let _ = EnumThreadWindows(windows::Win32::System::Threading::GetCurrentThreadId(), Some(one), LPARAM(&mut all as *mut _ as isize));
        }
        all.1
    }
}
