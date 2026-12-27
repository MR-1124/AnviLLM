//! AnviLLM's own top bar in place of the one of Windows, and the icon on the taskbar.

use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer};

use crate::{Frame, TuneWindow};

/// What Slint goes by when it is set. AnviLLM hands it on, with the text size that the user picked.
#[cfg(windows)]
const SCALE: &str = "SLINT_SCALE_FACTOR";

pub fn connect(ui: &TuneWindow) {
    let view = ui.global::<Frame>();
    view.set_native(cfg!(windows));
    view.set_logo(logo());
    let weak = ui.as_weak();
    view.on_minimize(move || weak.unwrap().window().set_minimized(true));
    let weak = ui.as_weak();
    view.on_maximize(move || toggle_maximized(&weak.unwrap()));
    let weak = ui.as_weak();
    view.on_resized(move || {
        let ui = weak.unwrap();
        ui.global::<Frame>().set_is_maximized(ui.window().is_maximized());
    });
    #[cfg(windows)]
    {
        use slint::winit_030::WinitWindowAccessor;
        let weak = ui.as_weak();
        let _ = slint::spawn_local(async move {
            let ui = weak.unwrap();
            if ui.window().winit_window().await.is_ok() {
                attach(&ui);
            }
        });
    }
}

fn toggle_maximized(ui: &TuneWindow) {
    let maximized = !ui.window().is_maximized();
    ui.window().set_maximized(maximized);
    ui.global::<Frame>().set_is_maximized(maximized);
}

fn logo() -> Image {
    let picture = image::load_from_memory(include_bytes!("../../assets/logo/icon-48.png")).expect("the picture is part of the program");
    let picture = picture.into_rgba8();
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(picture.as_raw(), picture.width(), picture.height()))
}

#[cfg(windows)]
thread_local! {
    static WINDOW: std::cell::RefCell<slint::Weak<TuneWindow>> = std::cell::RefCell::default();
}

/// Screen pixels for one of Slint's.
#[cfg(windows)]
fn scale() -> f32 {
    use slint::winit_030::WinitWindowAccessor;
    let set = std::env::var(SCALE).ok().and_then(|text| text.parse().ok()).filter(|scale: &f32| *scale > 0.0);
    let of_screen = || {
        let ui = WINDOW.with_borrow(|weak| weak.upgrade())?;
        ui.window().with_winit_window(|window| window.scale_factor() as f32)
    };
    set.or_else(of_screen).unwrap_or(1.0)
}

#[cfg(windows)]
fn attach(ui: &TuneWindow) {
    use crate::frame::{Buttons, Event};
    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::WinitWindowAccessor;
    let handle = ui.window().with_winit_window(|window| match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    });
    let Some(Some(handle)) = handle else {
        return;
    };
    WINDOW.set(ui.as_weak());
    let buttons = Buttons { left: 0.0, right: ui.global::<crate::WindowButtonsPlace>().get_width() };
    let weak = ui.as_weak();
    crate::frame::attach(handle, buttons, scale, move |event| {
        // The message can arrive in the middle of a Slint call, so answer from the event loop.
        let _ = weak.upgrade_in_event_loop(move |ui| match event {
            Event::MaximizeHover(hover) => ui.global::<Frame>().set_maximize_hover(hover),
            Event::MaximizeClick => toggle_maximized(&ui),
        });
    });
}
