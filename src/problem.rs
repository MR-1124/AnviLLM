//! Shows why the program had to stop. A window program has no terminal to print to, so without
//! this it would just disappear.

#[cfg(not(windows))]
mod desktop_box;

/// Show crashes too, from any thread.
pub fn show_crashes() {
    std::panic::set_hook(Box::new(|crash| {
        // With the strata engine a panic on the model thread is caught and shown in the window.
        #[cfg(feature = "strata")]
        if std::thread::current().name() == Some("model") {
            eprintln!("{crash}");
            return;
        }
        show(&crash.to_string());
    }));
}

pub fn show(message: &str) {
    const ERROR: u32 = 0x10;
    open("AnviLLM had to close", message, ERROR);
}

/// Something the user should know before there is a window.
pub fn tell(message: &str) {
    const INFORMATION: u32 = 0x40;
    open("AnviLLM", message, INFORMATION);
}

#[cfg(windows)]
fn open(title: &str, message: &str, kind: u32) {
    #[link(name = "user32")]
    extern "system" {
        fn MessageBoxW(window: isize, text: *const u16, title: *const u16, kind: u32) -> i32;
    }
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (text, title) = (wide(message), wide(title));
    // SAFETY: both texts end with a zero and live until the call returns.
    unsafe { MessageBoxW(0, text.as_ptr(), title.as_ptr(), kind) };
}

#[cfg(not(windows))]
fn open(title: &str, message: &str, _: u32) {
    eprintln!("{title}: {message}");
    desktop_box::open(title, message);
}
