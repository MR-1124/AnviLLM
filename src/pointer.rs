//! Keeps a fast mouse from using the processor.
//!
//! Every move makes Slint look up what is under the pointer. Windows can report hundreds of
//! moves a second, and nobody sees more than one per screen refresh.

use std::cell::Cell;
use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::platform::{PointerEventButton, WindowEvent};
use slint::winit_030::winit::dpi::PhysicalPosition;
use slint::winit_030::winit::event::{ElementState, MouseButton, MouseScrollDelta, WindowEvent as NativeEvent};
use slint::winit_030::{EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, LogicalPosition, Timer, TimerMode};

use crate::app::Shared;
use crate::{attaching, forge, notify, results, tips, zoom, AppWindow};

const PAUSE: Duration = Duration::from_millis(16);

/// Slint's own idea of where the pointer is does not follow the moves that are held back here. So
/// what the user presses or turns after such a move is told with the place it really belongs to.
#[derive(Default)]
struct Pointer {
    at: Cell<PhysicalPosition<f64>>,
    /// Slint thinks that it is somewhere else.
    moved: Cell<bool>,
    /// A button is down. Nothing is held back then, so letting go is always in the right place.
    down: Cell<bool>,
    /// That press was told from here, and so will be its end.
    told_here: Cell<bool>,
}

/// Slows down the moves, and takes in files that are dropped on the window.
pub fn watch(ui: &AppWindow, app: &Shared) {
    let (weak, app) = (ui.as_weak(), app.clone());
    let pointer: Rc<Pointer> = Rc::default();
    // A move was held back. It is always delivered, only a little later.
    let held: Rc<Cell<bool>> = Rc::default();
    let last = Cell::new(Instant::now());
    let later = Timer::default();
    let tell = {
        let (weak, pointer) = (weak.clone(), pointer.clone());
        move |event: &dyn Fn(LogicalPosition) -> WindowEvent| {
            if let Some(ui) = weak.upgrade() {
                let at = pointer.at.get().to_logical::<f32>(ui.window().scale_factor().into());
                ui.window().dispatch_event(event(LogicalPosition::new(at.x, at.y)));
            }
        }
    };
    let deliver = {
        let (held, tell) = (held.clone(), tell.clone());
        move || {
            if held.take() {
                tell(&|position| WindowEvent::PointerMoved { position });
            }
        }
    };
    ui.window().on_winit_window_event(move |_, event| {
        if let Some(ui) = weak.upgrade() {
            tips::watch(&ui, event);
        }
        match event {
            NativeEvent::CursorMoved { position, .. } => {
                pointer.at.set(*position);
                if pointer.down.get() || last.get().elapsed() >= PAUSE && !later.running() {
                    last.set(Instant::now());
                    held.set(false);
                    pointer.moved.set(false);
                    return EventResult::Propagate;
                }
                held.set(true);
                pointer.moved.set(true);
                if !later.running() {
                    later.start(TimerMode::SingleShot, PAUSE, deliver.clone());
                }
                return EventResult::PreventDefault;
            }
            // Slint leaves this to us, because of `zoom::prepare`.
            NativeEvent::ScaleFactorChanged { .. } => {
                if let Some(ui) = weak.upgrade() {
                    zoom::apply(&ui, app.borrow().text_size);
                }
            }
            NativeEvent::Focused(in_front) => {
                notify::focus(&app, *in_front);
                if let Some(ui) = weak.upgrade() {
                    forge::in_front(&ui, &app, *in_front);
                    if *in_front {
                        results::user_is_back(&ui, &app);
                    }
                }
            }
            NativeEvent::DroppedFile(file) => {
                if let Some(ui) = weak.upgrade() {
                    attaching::add_file(&ui, &app, file.clone());
                }
            }
            NativeEvent::CursorLeft { .. } => {
                held.set(false);
                // Slint keeps following a pressed pointer, but it doesn't know of this press.
                if pointer.told_here.get() {
                    return EventResult::PreventDefault;
                }
            }
            NativeEvent::MouseInput { state, button, .. } => {
                deliver();
                let button = named(*button);
                let pressed = *state == ElementState::Pressed;
                pointer.down.set(pressed);
                if pressed && pointer.moved.get() {
                    pointer.told_here.set(true);
                    tell(&|position| WindowEvent::PointerPressed { position, button });
                    return EventResult::PreventDefault;
                }
                if pointer.told_here.take() && !pressed {
                    tell(&|position| WindowEvent::PointerReleased { position, button });
                    return EventResult::PreventDefault;
                }
            }
            NativeEvent::MouseWheel { delta, .. } => {
                deliver();
                if pointer.moved.get() {
                    let scale = weak.upgrade().map_or(1.0, |ui| ui.window().scale_factor());
                    let (delta_x, delta_y) = match delta {
                        // As far as Slint goes for a line.
                        MouseScrollDelta::LineDelta(x, y) => (x * 60.0, y * 60.0),
                        MouseScrollDelta::PixelDelta(by) => (by.x as f32 / scale, by.y as f32 / scale),
                    };
                    tell(&|position| WindowEvent::PointerScrolled { position, delta_x, delta_y });
                    return EventResult::PreventDefault;
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

fn named(button: MouseButton) -> PointerEventButton {
    match button {
        MouseButton::Left => PointerEventButton::Left,
        MouseButton::Right => PointerEventButton::Right,
        MouseButton::Middle => PointerEventButton::Middle,
        MouseButton::Back => PointerEventButton::Back,
        MouseButton::Forward => PointerEventButton::Forward,
        MouseButton::Other(_) => PointerEventButton::Other,
    }
}
