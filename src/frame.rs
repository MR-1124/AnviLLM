//! Native behaviour for the custom top bar on Windows.
//!
//! The window has no system title bar, but Windows is still told which parts act as one.
//! That keeps dragging, edge snapping, double-click, the Alt+Space menu and the Windows 11
//! layout menu over the maximise button working like in any other window.
//!
//! Auto tune (`tuner/`) uses this file too, so it knows nothing about either window.

use std::cell::{Cell, RefCell};

use crate::icon;

type Handle = isize;

const WM_NCHITTEST: u32 = 0x0084;
const WM_NCMOUSEMOVE: u32 = 0x00A0;
const WM_NCLBUTTONDOWN: u32 = 0x00A1;
const WM_NCLBUTTONUP: u32 = 0x00A2;
const WM_NCLBUTTONDBLCLK: u32 = 0x00A3;
const WM_NCMOUSELEAVE: u32 = 0x02A2;
const WM_MOUSEMOVE: u32 = 0x0200;
const WM_NCDESTROY: u32 = 0x0082;
const WM_DPICHANGED: u32 = 0x02E0;
const HTCLIENT: isize = 1;
const HTCAPTION: isize = 2;
const HTMAXBUTTON: isize = 9;
const TME_LEAVE: u32 = 0x2;
const TME_NONCLIENT: u32 = 0x10;

/// In logical pixels, as in `ui/title_bar.slint`.
const BAR: f32 = 40.0;
const WINDOW_BUTTON: f32 = 46.0;
const RESIZE_EDGE: f32 = 6.0;

/// How far the buttons reach into the top bar from both ends, in logical pixels. The rest of the
/// bar moves the window, and clicks there never reach it.
#[derive(Clone, Copy, Default)]
pub struct Buttons {
    pub left: f32,
    pub right: f32,
}

#[repr(C)]
#[derive(Default)]
struct Rect {
    left: i32,
    top: i32,
    right: i32,
    bottom: i32,
}

#[repr(C)]
struct TrackMouse {
    size: u32,
    flags: u32,
    window: Handle,
    hover_time: u32,
}

type SubclassProc = unsafe extern "system" fn(Handle, u32, usize, isize, usize, usize) -> isize;

#[link(name = "comctl32")]
extern "system" {
    fn SetWindowSubclass(window: Handle, proc: SubclassProc, id: usize, data: usize) -> i32;
    fn RemoveWindowSubclass(window: Handle, proc: SubclassProc, id: usize) -> i32;
    fn DefSubclassProc(window: Handle, message: u32, wparam: usize, lparam: isize) -> isize;
}

#[link(name = "user32")]
extern "system" {
    fn GetWindowRect(window: Handle, rect: *mut Rect) -> i32;
    fn GetDpiForWindow(window: Handle) -> u32;
    fn IsZoomed(window: Handle) -> i32;
    fn TrackMouseEvent(event: *mut TrackMouse) -> i32;
}

pub enum Event {
    MaximizeHover(bool),
    MaximizeClick,
}

thread_local! {
    static LISTENER: RefCell<Option<Box<dyn Fn(Event)>>> = const { RefCell::new(None) };
    static BUTTONS: Cell<Buttons> = const { Cell::new(Buttons { left: 0.0, right: 0.0 }) };
    static SCALE: Cell<fn() -> f32> = const { Cell::new(|| 1.0) };
    static ON_MAXIMIZE: Cell<bool> = const { Cell::new(false) };
}

/// Take over hit testing for `window`. Call on the thread that owns the window. `scale` tells the
/// screen pixels for one of Slint's.
pub fn attach(window: Handle, buttons: Buttons, scale: fn() -> f32, listener: impl Fn(Event) + 'static) {
    BUTTONS.set(buttons);
    SCALE.set(scale);
    LISTENER.with(|slot| *slot.borrow_mut() = Some(Box::new(listener)));
    // SAFETY: `window` is a live window of this thread, and the procedure removes itself
    // when the window is destroyed.
    unsafe { SetWindowSubclass(window, procedure, 1, 0) };
    // SAFETY: as above.
    icon::give_to(window as _, unsafe { GetDpiForWindow(window) });
}

fn notify(event: Event) {
    LISTENER.with(|slot| {
        if let Some(listener) = &*slot.borrow() {
            listener(event);
        }
    });
}

/// Tell the window only about changes: the mouse sends hundreds of moves a second.
fn hover_maximize(hover: bool) {
    if ON_MAXIMIZE.replace(hover) != hover {
        notify(Event::MaximizeHover(hover));
    }
}

/// Which part of a window frame the point is on, in window pixels.
fn hit_test(
    (x, y): (f32, f32),
    (width, height): (f32, f32),
    scale: f32,
    maximized: bool,
    buttons: Buttons,
) -> isize {
    let edge = if maximized { 0.0 } else { RESIZE_EDGE * scale };
    let column = if x < edge { 0 } else if x >= width - edge { 2 } else { 1 };
    let row = if y < edge { 0 } else if y >= height - edge { 2 } else { 1 };
    // HTTOPLEFT, HTTOP, HTTOPRIGHT, HTLEFT, HTRIGHT, HTBOTTOMLEFT, HTBOTTOM, HTBOTTOMRIGHT
    const EDGES: [[isize; 3]; 3] = [[13, 12, 14], [10, 0, 11], [16, 15, 17]];
    if EDGES[row][column] != 0 {
        return EDGES[row][column];
    }
    if y >= BAR * scale || x < buttons.left * scale {
        return HTCLIENT;
    }
    let from_right = (width - x) / scale;
    if from_right > WINDOW_BUTTON && from_right <= 2.0 * WINDOW_BUTTON {
        HTMAXBUTTON
    } else if from_right <= buttons.right {
        HTCLIENT
    } else {
        HTCAPTION
    }
}

unsafe extern "system" fn procedure(
    window: Handle,
    message: u32,
    wparam: usize,
    lparam: isize,
    _id: usize,
    _data: usize,
) -> isize {
    let on_maximize = wparam as isize == HTMAXBUTTON;
    match message {
        WM_NCHITTEST => {
            let mut rect = Rect::default();
            GetWindowRect(window, &mut rect);
            // Screen coordinates are signed: monitors can sit left of or above the main one.
            let x = i32::from(lparam as i16) - rect.left;
            let y = i32::from((lparam >> 16) as i16) - rect.top;
            return hit_test(
                (x as f32, y as f32),
                ((rect.right - rect.left) as f32, (rect.bottom - rect.top) as f32),
                SCALE.get()(),
                IsZoomed(window) != 0,
                BUTTONS.get(),
            );
        }
        WM_NCMOUSEMOVE => {
            hover_maximize(on_maximize);
            if on_maximize {
                let mut track = TrackMouse {
                    size: std::mem::size_of::<TrackMouse>() as u32,
                    flags: TME_LEAVE | TME_NONCLIENT,
                    window,
                    hover_time: 0,
                };
                TrackMouseEvent(&mut track);
            }
        }
        WM_DPICHANGED => icon::give_to(window as _, (wparam & 0xFFFF) as u32),
        WM_NCMOUSELEAVE | WM_MOUSEMOVE => hover_maximize(false),
        // The default handling would draw an old-style button here.
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if on_maximize => return 0,
        WM_NCLBUTTONUP if on_maximize => {
            notify(Event::MaximizeClick);
            return 0;
        }
        WM_NCDESTROY => {
            RemoveWindowSubclass(window, procedure, 1);
        }
        _ => {}
    }
    DefSubclassProc(window, message, wparam, lparam)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn top_bar_parts() {
        let buttons = Buttons { left: 76.0, right: 184.0 };
        let hit_in = |x, y, maximized| hit_test((x, y), (1500.0, 900.0), 1.5, maximized, buttons);
        let hit = |x, y| hit_in(x, y, false);
        assert_eq!(hit(2.0, 2.0), 13);
        assert_eq!(hit(1498.0, 450.0), 11);
        assert_eq!(hit(30.0, 30.0), HTCLIENT);
        // The whole of the second button, up to its right edge.
        assert_eq!(hit(1.5 * 73.0, 30.0), HTCLIENT);
        assert_eq!(hit(1.5 * 77.0, 30.0), HTCAPTION);
        assert_eq!(hit(700.0, 30.0), HTCAPTION);
        assert_eq!(hit(1500.0 - 1.5 * 60.0, 30.0), HTMAXBUTTON);
        assert_eq!(hit(1500.0 - 1.5 * 20.0, 30.0), HTCLIENT);
        assert_eq!(hit(700.0, 200.0), HTCLIENT);
        assert_eq!(hit_in(2.0, 2.0, true), HTCLIENT);
        assert_eq!(hit_in(700.0, 0.0, true), HTCAPTION);
    }
}
