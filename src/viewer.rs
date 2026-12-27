//! Shows one picture as large as the window allows.
//!
//! The file is read when the picture is opened, and only as many pixels are kept as fit in the
//! window. Closing gives them back.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use slint::{ComponentHandle, Image};

use crate::app::Shared;
use crate::{attaching, pictures, AppWindow, Viewer};

/// The best copy there is: the file the model gets.
#[derive(Clone)]
enum Best {
    Saved(PathBuf),
    /// Not sent yet.
    Attached(Arc<[u8]>),
}

type Shown = Rc<RefCell<Option<Best>>>;

pub fn connect(ui: &AppWindow, app: &Shared) {
    let shown = Shown::default();
    let viewer = ui.global::<Viewer>();
    let (weak, saved, now) = (ui.as_weak(), app.clone(), shown.clone());
    viewer.on_open_saved(move |name| {
        let file = saved.borrow().picture_folder().join(name.as_str());
        open(&weak.unwrap(), &now, Best::Saved(file));
    });
    let (weak, app, now) = (ui.as_weak(), app.clone(), shown.clone());
    viewer.on_open_attached(move |index| {
        if let Some(bytes) = attaching::picture_bytes(&app, index as usize) {
            open(&weak.unwrap(), &now, Best::Attached(bytes.into()));
        }
    });
    let (weak, now) = (ui.as_weak(), shown.clone());
    viewer.on_resized(move || load(&weak.unwrap(), &now));
    let weak = ui.as_weak();
    viewer.on_close(move || {
        let ui = weak.unwrap();
        let viewer = ui.global::<Viewer>();
        shown.take();
        viewer.set_shown(false);
        viewer.set_picture(Image::default());
    });
}

fn open(ui: &AppWindow, shown: &Shown, best: Best) {
    let viewer = ui.global::<Viewer>();
    viewer.set_problem("".into());
    viewer.set_shown(true);
    *shown.borrow_mut() = Some(best);
    load(ui, shown);
}

/// Read on a thread of its own, because a photo can take a while.
fn load(ui: &AppWindow, shown: &Shown) {
    let Some(best) = shown.borrow().clone() else {
        return;
    };
    let viewer = ui.global::<Viewer>();
    let turn = viewer.get_turn().wrapping_add(1);
    viewer.set_turn(turn);
    let scale = ui.window().scale_factor();
    let pixels = |length: f32| (length * scale).max(1.0) as u32;
    let size = ui.window().size().to_logical(scale);
    let margin = viewer.get_margin();
    let room = (pixels(size.width - 2.0 * margin), pixels(size.height - viewer.get_top() - 2.0 * margin));
    let weak = ui.as_weak();
    std::thread::spawn(move || {
        let picture = match best {
            Best::Saved(file) => std::fs::read(file).ok().and_then(|bytes| pictures::fitting(&bytes, room)),
            Best::Attached(bytes) => pictures::fitting(&bytes, room),
        };
        let _ = weak.upgrade_in_event_loop(move |ui| {
            let viewer = ui.global::<Viewer>();
            // Closed, or another picture or size was wanted since.
            if !viewer.get_shown() || viewer.get_turn() != turn {
                return;
            }
            match picture {
                Some(picture) => viewer.set_picture(Image::from_rgba8(picture)),
                None => viewer.set_problem("This picture's file is missing or can't be read".into()),
            }
        });
    });
}
