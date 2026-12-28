//! What the user adds to a message, pictures, text files and documents: by button, by dropping a file,
//! with `/file` or from the clipboard.

use std::panic::{catch_unwind, AssertUnwindSafe};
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
    /// How many threads are still reading.
    reading: usize,
    /// The chat whose message was sent while they were. It goes as soon as they are done.
    held: Option<String>,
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
    let files = dialogs::files(ui, app);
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
    {
        let app = &mut *app.borrow_mut();
        app.notice = None;
        app.attached.reading += 1;
    }
    std::thread::spawn(move || {
        // Whatever happens, the message must not wait forever.
        let item = catch_unwind(AssertUnwindSafe(read)).unwrap_or_else(|_| Err("The file could not be read".to_owned()));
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
        app.attached.reading = app.attached.reading.saturating_sub(arrived.len());
        for item in arrived {
            let problem = match item {
                Ok(_) if app.attached.ready.len() >= MOST => format!("A message can have up to {MOST} files"),
                Ok(item) => {
                    if let Item::File(file) = &item {
                        app.notice = file.is_long().or(app.notice.take());
                    }
                    app.attached.ready.push(item);
                    continue;
                }
                Err(problem) => problem,
            };
            app.notice = Some(problem);
            // The user decides whether the message goes without it.
            app.attached.held = None;
        }
    }
    show(ui, app);
    say_if_blind(app);
    status::refresh(ui, app);
}

/// A message was sent while its files are still being read. It stays in the box until they are
/// there. Returns false when there is nothing to wait for.
pub fn hold(ui: &AppWindow, app: &Shared, text: &str) -> bool {
    {
        let app = &mut *app.borrow_mut();
        if app.attached.reading == 0 {
            return false;
        }
        app.attached.held = Some(app.chats[app.current].id.clone());
        app.notice = Some("The message is sent as soon as its file has been read".to_owned());
    }
    ui.invoke_put_text(text.into());
    status::refresh(ui, app);
    true
}

/// The message that was held, once all files are there and its chat is still on screen.
pub fn held(ui: &AppWindow, app: &Shared) -> Option<String> {
    {
        let app = &mut *app.borrow_mut();
        if app.attached.reading > 0 {
            return None;
        }
        let chat = app.attached.held.take()?;
        app.notice = None;
        if chat != app.chats[app.current].id {
            return None;
        }
    }
    let text = ui.invoke_input_text().into();
    ui.invoke_put_text("".into());
    Some(text)
}

/// While the message can still wait for a model that sees.
fn say_if_blind(app: &Shared) {
    let app = &mut *app.borrow_mut();
    let picture = app.attached.ready.iter().any(|item| matches!(item, Item::Picture(_)));
    if picture && app.notice.is_none() {
        app.notice = app.blind().map(|why| format!("The model can't see this image: {why}"));
    }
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
