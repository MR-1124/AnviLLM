//! Opens, closes and redraws the brain panel.

use std::rc::Rc;
use std::time::{Duration, Instant};

use slint::{ComponentHandle, Image, SharedPixelBuffer, TimerMode};

use crate::app::{no_picture, App, Shared, Timers};
use crate::brain::color::COLORS;
use crate::brain::{self, Phase};
use crate::connecting::{on, Handles};
use crate::experts::DOES_NOT_FIT;
use crate::{menus, AppWindow, BrainView};

const FRAME: Duration = Duration::from_millis(50);
/// The brain turns very slowly while nothing happens, so fewer frames are enough.
const IDLE_FRAME: Duration = Duration::from_millis(100);

pub fn connect(to: &Handles) {
    let view = to.ui.global::<BrainView>();
    view.set_on_gpu(COLORS.on_gpu.into());
    view.set_copied(COLORS.copied.into());
    view.set_on_cpu(COLORS.on_cpu.into());
    on!(to.BrainView.on_toggle, |ui, app, timers| toggle_brain(&ui, &app, &timers));
    on!(to.BrainView.on_clicked, |ui, app, timers, x, y| {
        let mut app = app.borrow_mut();
        let (width, height) = brain_size(&ui);
        let scale = ui.window().scale_factor();
        let hit = brain::paint::neuron_at(
            &app.brain,
            width as usize,
            height as usize,
            x * scale,
            y * scale,
        );
        app.brain.inspect(hit);
    });
}

pub fn toggle_brain(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let hidden = {
        let app = app.borrow();
        match app.model.cloud() {
            _ if app.brain.visible() => None,
            Some(_) => Some("The brain only works with a model that runs in AnviLLM itself. Other models don't show their experts"),
            None => (!app.brain.fits()).then_some(DOES_NOT_FIT),
        }
    };
    if let Some(why) = hidden {
        return menus::say(ui, app, why);
    }
    let open = {
        let app = &mut *app.borrow_mut();
        app.brain.toggle();
        app.brain.visible()
    };
    ui.global::<BrainView>().set_open(open);
    if open {
        draw_brain(ui, app);
        let (weak, app, again) = (ui.as_weak(), app.clone(), Rc::downgrade(timers));
        timers.brain.start(TimerMode::Repeated, FRAME, move || {
            let ui = weak.unwrap();
            // While a reply is written, the brain is drawn together with its text.
            if !app.borrow().writing() {
                draw_brain(&ui, &app);
            }
            if let Some(timers) = again.upgrade() {
                let moving = app.borrow().busy || app.borrow().brain.is_glowing();
                let frame = if moving { FRAME } else { IDLE_FRAME };
                if timers.brain.interval() != frame {
                    timers.brain.set_interval(frame);
                }
            }
        });
    } else {
        timers.brain.stop();
        ui.global::<BrainView>().set_frame(Image::default());
        app.borrow_mut().brain_buffers = no_picture();
    }
}

/// Size of the brain picture in screen pixels.
pub fn brain_size(ui: &AppWindow) -> (u32, u32) {
    let scale = ui.window().scale_factor();
    let pixels = |length: f32| (length * scale).round().clamp(1.0, 4096.0) as u32;
    (pixels(ui.get_brain_width()), pixels(ui.get_brain_height()))
}

pub fn draw_brain(ui: &AppWindow, app: &Shared) {
    if ui.window().is_minimized() {
        return;
    }
    let app = &mut *app.borrow_mut();
    let phase = phase(app);
    let context = app.context_part();
    app.brain.update(Instant::now(), phase, context);

    // Slint shows one buffer while the other is drawn, so no frame is ever copied.
    let (width, height) = brain_size(ui);
    app.brain_buffers.swap(0, 1);
    let buffer = &mut app.brain_buffers[0];
    if (buffer.width(), buffer.height()) != (width, height) {
        *buffer = SharedPixelBuffer::new(width, height);
    }
    brain::paint::paint(&mut app.brain, buffer.make_mut_slice(), width as usize, height as usize);
    let view = ui.global::<BrainView>();
    view.set_frame(Image::from_rgb8(buffer.clone()));

    let brain = &app.brain;
    view.set_phase(phase.label().into());
    view.set_phase_color(phase.color().into());
    view.set_active(match brain.last_count() {
        0 => "None yet".into(),
        count => format!("{count} in step {}", brain.steps()).into(),
    });
    view.set_cache(match brain.gpu_share() {
        Some(share) => format!("{share:.0}%").into(),
        None => "–".into(),
    });
    view.set_inspect(brain.inspect_summary().unwrap_or_default().into());
    view.set_source(brain.label().into());
    view.set_details(brain.details().into());
    view.set_copies(brain.copies());
}

fn phase(app: &App) -> Phase {
    if !app.writing() || app.model.info().is_none() {
        return Phase::Idle;
    }
    let messages = &app.chats[app.current].messages;
    match messages.last() {
        Some(message) if message.from_user || message.check.is_some() => return Phase::Prefill,
        Some(message) if message.text.is_empty() => return Phase::Think,
        _ => {}
    }
    let fences = messages.last().map_or(0, |message| message.text.matches("```").count());
    if fences % 2 == 1 { Phase::Code } else { Phase::Output }
}
