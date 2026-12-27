//! What the user adds to a message, pictures and text files: by button, by dropping a file,
//! with `/file` or from the clipboard.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use slint::{ComponentHandle, ModelRc, VecModel};

use crate::app::Shared;
use crate::files::File;
use crate::pictures::{self, Prepared, Source};
use crate::{dialogs, status, Attachment, AppWindow};

/// More would fill the model's context and take minutes to read.
const MOST: usize = 4;

pub enum Item {
    Picture(Prepared),
    File(File),
}

/// What belongs to the message that is being written.
#[derive(Default)]
pub struct Attached {
    ready: Vec<Item>,
    /// Filled by the threads that read the files.
    inbox: Arc<Mutex<Vec<Result<Item, String>>>>,
}

impl Attached {
    pub fn take(&mut self) -> Vec<Item> {
        std::mem::take(&mut self.ready)
    }

    pub fn is_empty(&self) -> bool {
        self.ready.is_empty()
    }

    /// Items that were taken but not sent, before those that came later.
    pub fn put_back(&mut self, items: Vec<Item>) {
        self.ready.splice(0..0, items);
    }
}

pub fn choose(ui: &AppWindow, app: &Shared) {
    let files = dialogs::files(ui);
    let (weak, app) = (ui.as_weak(), app.clone());
    let _ = slint::spawn_local(async move {
        let files = files.await;
        if let Some(ui) = weak.upgrade() {
            for file in files {
                add_file(&ui, &app, file);
            }
            ui.invoke_focus_input();
        }
    });
}

pub fn add_file(ui: &AppWindow, app: &Shared, file: PathBuf) {
    add(ui, app, move || match is_picture(&file) {
        true => pictures::prepare(Source::File(file)).map(Item::Picture),
        false => File::read(&file).map(Item::File),
    });
}

/// Returns false when the clipboard has no picture, or has text that is meant instead.
pub fn paste(ui: &AppWindow, app: &Shared, also_beside_text: bool) -> bool {
    let picture = pictures::clipboard::picture(also_beside_text);
    let found = picture.is_some();
    if let Some(picture) = picture {
        add(ui, app, || pictures::prepare(Source::Bitmap(picture)).map(Item::Picture));
    }
    found
}

fn is_picture(file: &Path) -> bool {
    let ending = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    pictures::ENDINGS.contains(&ending.as_str())
}

/// Read on a thread of its own. A photo can take a tenth of a second.
fn add(ui: &AppWindow, app: &Shared, read: impl FnOnce() -> Result<Item, String> + Send + 'static) {
    let (weak, inbox) = (ui.as_weak(), app.borrow().attached.inbox.clone());
    app.borrow_mut().notice = None;
    std::thread::spawn(move || {
        let item = read();
        if let Ok(mut inbox) = inbox.lock() {
            inbox.push(item);
        }
        let _ = weak.upgrade_in_event_loop(|ui| ui.invoke_attachments_ready());
    });
}

/// Take in what the threads have finished.
pub fn collect(ui: &AppWindow, app: &Shared) {
    {
        let app = &mut *app.borrow_mut();
        let arrived = match app.attached.inbox.lock() {
            Ok(mut inbox) => std::mem::take(&mut *inbox),
            Err(_) => return,
        };
        for item in arrived {
            match item {
                Ok(_) if app.attached.ready.len() >= MOST => {
                    app.notice = Some(format!("A message can have {MOST} files"));
                }
                Ok(item) => app.attached.ready.push(item),
                Err(problem) => app.notice = Some(problem),
            }
        }
    }
    show(ui, app);
    status::refresh(ui, app);
}

/// Something that needs no reading. Returns false when the message is full.
pub fn add_ready(ui: &AppWindow, app: &Shared, item: Item) -> bool {
    if app.borrow().attached.ready.len() >= MOST {
        return false;
    }
    app.borrow_mut().attached.ready.push(item);
    show(ui, app);
    true
}

/// Take a pasted text out again.
pub fn take_pasted(ui: &AppWindow, app: &Shared, index: usize) -> Option<String> {
    let pasted = matches!(app.borrow().attached.ready.get(index), Some(Item::File(file)) if file.pasted);
    if !pasted {
        return None;
    }
    let item = app.borrow_mut().attached.ready.remove(index);
    show(ui, app);
    match item {
        Item::File(file) => Some(file.text),
        Item::Picture(_) => None,
    }
}

pub fn remove(ui: &AppWindow, app: &Shared, index: usize) {
    app.borrow_mut().attached.ready.remove(index);
    show(ui, app);
    ui.invoke_focus_input();
}

/// The whole file of a picture in the message box.
pub fn picture_bytes(app: &Shared, index: usize) -> Option<Vec<u8>> {
    match app.borrow().attached.ready.get(index)? {
        Item::Picture(picture) => Some(picture.bytes.clone()),
        Item::File(_) => None,
    }
}

pub fn show(ui: &AppWindow, app: &Shared) {
    let app = app.borrow();
    let items = app.attached.ready.iter().map(|item| match item {
        Item::Picture(picture) => Attachment { image: picture.image(), ..Default::default() },
        Item::File(file) => {
            Attachment { file: file.label().into(), pasted: file.pasted, ..Default::default() }
        }
    });
    ui.set_attached(ModelRc::new(VecModel::from(items.collect::<Vec<_>>())));
}
