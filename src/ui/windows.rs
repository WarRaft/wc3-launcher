//! Win32: a window of fixed size laid out by hand (scaled to the screen's
//! DPI), the system's message font, the folder chosen by the shell's
//! folder dialog.

use crate::text::{Key, t};
use crate::{Settings, check, play, status};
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
/// `SS_PATHELLIPSIS`: a path shortened in its middle.
const PATH_ELLIPSIS: u32 = 0x8000;

struct Ui {
    path: HWND,
    status: HWND,
    play: HWND,
    settings: Settings,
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
        let (w, h) = (560, 150);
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
        let status = child(hwnd, st, "", 0, 0, (20, 64, w - 40, 36), scale, font);
        let play = child(hwnd, bt, t(Key::Play), BS_DEFPUSHBUTTON as u32 | WS_TABSTOP.0, PLAY, (w - 125, 106, 110, 30), scale, font);

        UI.with_borrow_mut(|ui| {
            let u = Ui { path, status, play, settings: Settings::load() };
            show(&u);
            *ui = Some(u);
        });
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
