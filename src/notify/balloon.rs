//! A Windows notification without an installer or a service: an icon beside the clock can show
//! one. The icon is only there until the user is back, and a click on it opens the window as well.

use std::cell::RefCell;
use std::ptr::{null, null_mut};

use windows_sys::core::w;
use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_INFO, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIIF_RESPECT_QUIET_TIME,
    NIIF_LARGE_ICON, NIIF_USER, NIM_ADD, NIM_DELETE, NIM_SETVERSION, NIN_BALLOONUSERCLICK, NIN_SELECT,
    NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, GetSystemMetrics, RegisterClassW, HICON, HWND_MESSAGE, SM_CXICON, SM_CXSMICON,
    WM_APP, WNDCLASSW,
};

use crate::icon as program_icon;

const FROM_ICON: u32 = WM_APP + 1;
/// The icon was chosen with the keyboard.
const NIN_KEYSELECT: u32 = NIN_SELECT + 1;

struct Balloon {
    /// Never seen. It only receives the clicks.
    window: HWND,
    shown: bool,
    open: Option<Box<dyn Fn()>>,
}

thread_local! {
    /// Beside the clock, and in the notification.
    static ICONS: [HICON; 2] =
        // SAFETY: it only answers with a number.
        [SM_CXSMICON, SM_CXICON].map(|size| program_icon::load(unsafe { GetSystemMetrics(size) }));
    static BALLOON: RefCell<Balloon> =
        const { RefCell::new(Balloon { window: null_mut(), shown: false, open: None }) };
}

/// A newer notification takes the place of an older one.
pub fn show(title: &str, text: &str, open: impl Fn() + 'static) {
    remove();
    let Some(window) = receiver() else {
        return;
    };
    let mut data = icon(window);
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP | NIF_INFO;
    data.uCallbackMessage = FROM_ICON;
    // With the anvil, whose size Windows checks, and not while the user has asked Windows for quiet.
    data.dwInfoFlags = NIIF_USER | NIIF_LARGE_ICON | NIIF_RESPECT_QUIET_TIME;
    data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    copy(&mut data.szTip, "AnviLLM");
    copy(&mut data.szInfoTitle, title);
    copy(&mut data.szInfo, text);
    [data.hIcon, data.hBalloonIcon] = ICONS.with(|icons| *icons);
    // SAFETY: `data` is filled in and has its own size. The icons are kept.
    let shown = unsafe {
        let shown = Shell_NotifyIconW(NIM_ADD, &data) != 0;
        Shell_NotifyIconW(NIM_SETVERSION, &data);
        shown
    };
    BALLOON.with_borrow_mut(|balloon| {
        balloon.shown = shown;
        balloon.open = Some(Box::new(open));
    });
}

pub fn remove() {
    let window = BALLOON.with_borrow_mut(|balloon| std::mem::take(&mut balloon.shown).then_some(balloon.window));
    if let Some(window) = window {
        // SAFETY: names the icon that `show` has added.
        unsafe { Shell_NotifyIconW(NIM_DELETE, &icon(window)) };
    }
}

fn icon(window: HWND) -> NOTIFYICONDATAW {
    NOTIFYICONDATAW {
        cbSize: size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: window,
        uID: 1,
        ..Default::default()
    }
}

/// As much of the text as fits, with the zero that ends it.
fn copy(to: &mut [u16], text: &str) {
    let room = to.len() - 1;
    let mut used = 0;
    for letter in text.chars() {
        if used + letter.len_utf16() > room {
            break;
        }
        used += letter.encode_utf16(&mut to[used..]).len();
    }
    to[used] = 0;
}

/// Made with the first notification.
fn receiver() -> Option<HWND> {
    let known = BALLOON.with_borrow(|balloon| balloon.window);
    if !known.is_null() {
        return Some(known);
    }
    let name = w!("AnviLLM notifications");
    // SAFETY: the class name and the procedure live as long as the program.
    let window = unsafe {
        let program = GetModuleHandleW(null());
        let class = WNDCLASSW {
            lpfnWndProc: Some(receive),
            hInstance: program,
            lpszClassName: name,
            ..Default::default()
        };
        RegisterClassW(&class);
        CreateWindowExW(0, name, name, 0, 0, 0, 0, 0, HWND_MESSAGE, null_mut(), program, null())
    };
    BALLOON.with_borrow_mut(|balloon| balloon.window = window);
    (!window.is_null()).then_some(window)
}

unsafe extern "system" fn receive(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    if message != FROM_ICON {
        return DefWindowProcW(window, message, wide, long);
    }
    if matches!(long as u32 & 0xffff, NIN_BALLOONUSERCLICK | NIN_SELECT | NIN_KEYSELECT) {
        BALLOON.with_borrow(|balloon| {
            if let Some(open) = &balloon.open {
                open();
            }
        });
    }
    0
}
