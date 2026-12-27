//! What the window knows: chats, projects and the parts that show them.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Instant;

use slint::{Rgb8Pixel, SharedPixelBuffer, Timer, VecModel};

use crate::attaching::Attached;
use crate::brain::BrainState;
use crate::cloud::{self, Cloud};
use crate::context::Counted;
use crate::editing::Editing;
use crate::effort::Effort;
use crate::{project_settings, pulse};
use crate::engine::Connection;
use crate::forge::Forge;
use crate::loading::Progress;
use crate::menus::Menu;
use crate::message_bar::Bar;
use crate::notes::Notes;
use crate::notify::Notify;
use crate::options::Options;
use crate::page_check::PageCheck;
use crate::projects::Project;
use crate::settings::ModelPage;
use crate::script::{self, PROJECTS, SAMPLES};
use crate::scrolling::Scroll;
use crate::search::Search;
use crate::sidebar::Sidebar;
use crate::stats::Stats;
use crate::storage::{self, new_id, Storage};
use crate::thinking::Stopwatch;
use crate::tooling::Tooling;
use crate::tools::{self, Limit, Opening};
use crate::transcript::{Message, Transcript};
use crate::tune::Tuning;
use crate::waiting::Waiting;
use crate::welcome;
use crate::{Chip, Panel, Shape, SideItem, TextRun, Thumb};
use crate::zoom::TextSize;

/// The title until the first question.
pub const NEW_CHAT: &str = "New chat";

pub struct Chat {
    /// Name of its file.
    pub id: String,
    pub title: String,
    pub project: Option<usize>,
    /// Empty while the chat is only on the disk.
    pub messages: Vec<Message>,
    pub loaded: bool,
    /// The last try to save it failed, so the messages are only in memory.
    pub unsaved: bool,
    /// The model's count after the last answer.
    pub context: Option<Counted>,
    /// The service that has got everything in this chat. `None` once something was only said to
    /// a model on this computer.
    pub shared: Option<String>,
    /// A random name for cloud services, made when one is used.
    pub conversation: Option<String>,
}

impl Chat {
    pub fn new(project: Option<usize>) -> Self {
        let title = NEW_CHAT.to_owned();
        Self { id: new_id(), title, project, messages: Vec::new(), loaded: true, unsaved: false, context: None, shared: None, conversation: None }
    }

    /// Nothing was written in it yet.
    pub fn is_new(&self) -> bool {
        self.loaded && self.messages.is_empty()
    }
}

pub struct App {
    pub projects: Vec<Project>,
    pub chats: Vec<Chat>,
    pub sidebar: Sidebar,
    pub search: Search,
    pub current: usize,
    pub transcript: Transcript,
    pub model: Connection,
    pub cloud: Cloud,
    pub tooling: Tooling,
    /// Room is made early in long jobs, see `src/tidy/long_task.rs`.
    pub room_early: bool,
    /// How long the model may work with its tools before it pauses.
    pub tool_limit: Limit,
    pub effort: Effort,
    /// `None` when nothing should or can be saved.
    pub storage: Option<Storage>,
    pub save_problem: Option<String>,
    /// Something the user should know once.
    pub notice: Option<String>,
    pub attached: Attached,
    /// The user's next message, while a reply is written.
    pub waiting: Option<Waiting>,
    /// The question that is being changed.
    pub editing: Option<Editing>,
    /// The project whose settings are open.
    pub settings: Option<project_settings::Open>,
    pub model_page: ModelPage,
    /// What the model was told about the project with the last question.
    pub instructions: String,
    pub bar: Bar,
    pub menu: Option<Menu>,
    pub notes: Notes,
    pub notify: Notify,
    /// It opens when the user is back.
    pub result: Option<PathBuf>,
    pub page_check: PageCheck,
    pub forge: Forge,
    pub text_size: TextSize,
    pub tune: Tuning,
    /// Buttons don't explain themselves.
    pub tips_off: bool,
    /// The chat whose delete button was pressed once.
    pub confirm_delete: Option<usize>,
    /// Id of the chat that gets another name.
    pub renaming: Option<String>,
    /// A reply is on its way.
    pub busy: bool,
    pub scroll: Scroll,
    pub dragging: bool,
    pub pulse: Option<pulse::Spot>,
    pub wait: pulse::Wait,
    pub thinking: Stopwatch,
    pub stats: Stats,
    pub loading: Progress,
    pub pointer: (f32, f32),
    pub last_press: Option<(Instant, f32, f32, u32)>,
    pub brain: BrainState,
    pub brain_buffers: [SharedPixelBuffer<Rgb8Pixel>; 2],
    pub side_items: Rc<VecModel<SideItem>>,
    pub panels: Rc<VecModel<Panel>>,
    pub runs: Rc<VecModel<TextRun>>,
    pub chips: Rc<VecModel<Chip>>,
    pub shapes: Rc<VecModel<Shape>>,
    pub thumbs: Rc<VecModel<Thumb>>,
}

#[derive(Default)]
pub struct Timers {
    pub stream: Timer,
    pub brain: Timer,
    pub drag: Timer,
    pub status: Timer,
    pub copied: Timer,
    pub measure: Timer,
    pub report: Timer,
}

pub type Shared = Rc<RefCell<App>>;

/// Nothing drawn yet, or no longer needed.
pub fn no_picture() -> [SharedPixelBuffer<Rgb8Pixel>; 2] {
    [SharedPixelBuffer::new(1, 1), SharedPixelBuffer::new(1, 1)]
}

/// What a new window begins with.
pub enum Contents {
    /// The user's own chats, or a welcome at the first start.
    Own,
    /// All examples and this many empty chats, to measure. Nothing is read or saved.
    Examples { extra_chats: usize },
}

pub fn build(fonts: parley::FontContext, contents: Contents) -> Shared {
    let (samples, projects, extra_chats) = match contents {
        Contents::Own => (&SAMPLES[..1], &[][..], 0),
        Contents::Examples { extra_chats } => (SAMPLES, PROJECTS, extra_chats),
    };
    let mut chats: Vec<Chat> = samples.iter().map(sample_chat).collect();
    chats.extend((1..=extra_chats).map(|number| Chat {
        title: format!("Old chat {number}"),
        ..Chat::new(None)
    }));

    // Read first, because it says which model was used last.
    let opened = match contents {
        Contents::Own => Storage::default_folder().map(Storage::open),
        Contents::Examples { .. } => None,
    };
    let saved = opened.as_ref().and_then(|opened| opened.as_ref().ok()?.1.as_ref());
    // The model reads the list of its tools while it is loaded.
    tools::set_opening(saved.and_then(|list| Opening::named(list.open_results.as_ref()?)).unwrap_or_default());
    let (active, model) = cloud::at_start(saved);
    let model = Connection::open(model);
    if matches!(contents, Contents::Own) && !model.simulated() {
        chats = vec![welcome::chat()];
    }
    let mut app = App {
        projects: projects
            .iter()
            .enumerate()
            .map(|(index, name)| Project {
                id: new_id(),
                name: (*name).to_owned(),
                open: index == 0,
                folder: None,
                instructions: String::new(),
            })
            .collect(),
        chats,
        sidebar: Sidebar::default(),
        search: Search::default(),
        current: 0,
        transcript: Transcript::new(fonts),
        tooling: Tooling::new(model.simulated()),
        room_early: true,
        tool_limit: Limit::default(),
        cloud: Cloud::starting_with(active),
        effort: Effort::default(),
        storage: None,
        save_problem: None,
        notice: None,
        attached: Attached::default(),
        waiting: None,
        editing: None,
        settings: None,
        model_page: ModelPage::default(),
        instructions: String::new(),
        bar: Bar::default(),
        menu: None,
        notes: Notes::default(),
        notify: Notify::default(),
        result: None,
        page_check: PageCheck::default(),
        forge: Forge::default(),
        text_size: TextSize::default(),
        tune: Tuning::default(),
        tips_off: false,
        confirm_delete: None,
        renaming: None,
        busy: false,
        scroll: Scroll::default(),
        dragging: false,
        pulse: None,
        wait: pulse::Wait::default(),
        thinking: Stopwatch::default(),
        stats: Stats::default(),
        loading: Progress::default(),
        pointer: (0.0, 0.0),
        last_press: None,
        brain: BrainState::new(model.experts()),
        model,
        brain_buffers: no_picture(),
        side_items: Rc::default(),
        panels: Rc::default(),
        runs: Rc::default(),
        chips: Rc::default(),
        shapes: Rc::default(),
        thumbs: Rc::default(),
    };
    app.note_options();
    if let Some(opened) = opened {
        storage::start(&mut app, opened);
    }
    Rc::new(RefCell::new(app))
}

impl App {
    /// The model on this computer is loaded with the settings as they are now.
    pub fn note_options(&mut self) {
        let now = Options::read().unwrap_or_default();
        self.model_page.started.get_or_insert_with(|| now.clone());
        self.model_page.loaded = now;
    }
}

fn sample_chat(sample: &script::Sample) -> Chat {
    let mut messages = Vec::new();
    for (question, reply) in sample.turns {
        messages.push(Message::user(question));
        messages.push(Message {
            thinking: reply.thinking.to_owned(),
            text: reply.text.to_owned(),
            note: "Prepared example".to_owned(),
            ..Message::default()
        });
    }
    Chat { title: sample.title.to_owned(), messages, ..Chat::new(sample.project) }
}

impl Message {
    pub fn user(text: &str) -> Self {
        Self {
            from_user: true,
            text: text.trim().to_owned(),
            ..Self::default()
        }
    }
}
