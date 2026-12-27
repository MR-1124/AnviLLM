//! Counts what wakes the window up, for `--report`, and turns off raw mouse input.
//!
//! winit asks Windows for raw input by default. The window would then wake up for every report
//! of the mouse, up to a thousand a second, on top of the normal mouse messages.

use std::cell::Cell;

use slint::winit_030::winit::event::{StartCause, WindowEvent};
use slint::winit_030::winit::event_loop::{ActiveEventLoop, DeviceEvents};
use slint::winit_030::winit::window::{Window, WindowId};
use slint::winit_030::{CustomApplicationHandler, EventResult};

use crate::notify;

/// Totals since the window opened.
#[derive(Clone, Copy, Default)]
pub struct Counts {
    pub wakeups: u32,
    /// Of those, the ones for a timer: text cursor, status line, stream or brain.
    pub timers: u32,
    pub repaints: u32,
    pub mouse: u32,
    pub other_events: u32,
}

thread_local! {
    static COUNTS: Cell<Counts> = const {
        Cell::new(Counts { wakeups: 0, timers: 0, repaints: 0, mouse: 0, other_events: 0 })
    };
}

pub fn counts() -> Counts {
    COUNTS.get()
}

fn count(change: impl FnOnce(&mut Counts)) {
    let mut counts = COUNTS.get();
    change(&mut counts);
    COUNTS.set(counts);
}

pub struct Watcher;

impl CustomApplicationHandler for Watcher {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) -> EventResult {
        event_loop.listen_device_events(DeviceEvents::Never);
        EventResult::Propagate
    }

    fn new_events(&mut self, _: &ActiveEventLoop, cause: StartCause) -> EventResult {
        count(|counts| {
            counts.wakeups += 1;
            counts.timers += u32::from(matches!(cause, StartCause::ResumeTimeReached { .. }));
        });
        EventResult::Propagate
    }

    fn window_event(
        &mut self,
        _: &ActiveEventLoop,
        _: WindowId,
        _: Option<&Window>,
        _: Option<&slint::Window>,
        event: &WindowEvent,
    ) -> EventResult {
        if matches!(event, WindowEvent::Focused(true)) {
            notify::seen();
        }
        count(|counts| match event {
            WindowEvent::RedrawRequested => counts.repaints += 1,
            WindowEvent::CursorMoved { .. }
            | WindowEvent::CursorEntered { .. }
            | WindowEvent::CursorLeft { .. }
            | WindowEvent::MouseInput { .. }
            | WindowEvent::MouseWheel { .. } => counts.mouse += 1,
            _ => counts.other_events += 1,
        });
        EventResult::Propagate
    }
}
