//! Whether the user has AnviLLM in front.

use slint::winit_030::winit::window::Window;
use slint::winit_030::WinitWindowAccessor;
use slint::ComponentHandle;

use crate::AppWindow;

pub fn is_minimized(ui: &AppWindow) -> bool {
    ui.window().with_winit_window(Window::is_minimized).flatten().unwrap_or(false)
}

/// On Linux a minimized window can still count as focused.
pub fn in_front(ui: &AppWindow) -> bool {
    let focused = ui.window().with_winit_window(Window::has_focus).unwrap_or(true);
    (focused || owns_front()) && !is_minimized(ui)
}

/// The window in front is one of this program, such as the choice of a file.
#[cfg(windows)]
fn owns_front() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

    let mut owner = 0;
    // SAFETY: a window that is gone or null leaves `owner` at 0, which is no program.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut owner) };
    owner == std::process::id()
}

#[cfg(not(windows))]
fn owns_front() -> bool {
    false
}
