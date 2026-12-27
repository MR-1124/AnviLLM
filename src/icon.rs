//! The program's icon, in exactly the size that Windows shows. Slint would hand over one size for
//! everything, and Windows makes pixels blurry when it resizes them.

use std::ptr::{null, null_mut, without_provenance};

use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    DestroyIcon, LoadImageW, SendMessageW, HICON, ICON_BIG, ICON_SMALL, IMAGE_ICON, LR_DEFAULTCOLOR, WM_SETICON,
};

/// The number that the build gives to the icon.
const NUMBER: *const u16 = without_provenance(1);
/// Beside a title, and on the taskbar of Windows 11, for a screen at 100 %.
const SIZES: [(u32, u32); 2] = [(ICON_SMALL, 16), (ICON_BIG, 24)];

/// `size` in screen pixels. Whoever calls it owns the icon.
pub fn load(size: i32) -> HICON {
    // SAFETY: the icon is part of the program. Null is an answer that Windows accepts as "none".
    unsafe { LoadImageW(GetModuleHandleW(null()), NUMBER, IMAGE_ICON, size, size, LR_DEFAULTCOLOR) as HICON }
}

/// For a new window, and when it moves to a screen with other pixels.
pub fn give_to(window: HWND, dots_per_inch: u32) {
    for (place, size) in SIZES {
        let icon = load((size * dots_per_inch / 96) as i32);
        // SAFETY: `window` belongs to this thread. The icon that comes back is an older one from here.
        unsafe {
            let old = SendMessageW(window, WM_SETICON, place as usize, icon as isize) as HICON;
            if old != null_mut() {
                DestroyIcon(old);
            }
        }
    }
}
