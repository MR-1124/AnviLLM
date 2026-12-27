//! The conversation: layout, scrolling window and text selection.
//!
//! Slint's own text elements can only select inside one element. Here the text is laid out
//! with parley (the library Slint already uses), so a selection can cross messages, lists and
//! code. Slint only gets the pieces that are on screen, and layouts that scroll away are
//! dropped, so a long chat costs little more than its text.

use std::collections::HashSet;
use std::time::Instant;

use parley::{FontContext, Layout, LayoutContext};

mod added;
mod build;
mod changed_files;
mod draw;
mod frame;
mod layout;
mod look;
mod open_button;
mod pause;
mod question;
mod reaction;
mod sections;
mod selection;
mod table;
mod tools;

use open_button::OPEN;
use changed_files::ChangedLine;
pub use question::{asked_lasting, holds_files, is_asked};
pub use reaction::without_call;
pub use sections::Section;
pub use selection::Click;
use selection::Position;
pub use tools::Place;
use tools::ToolLine;

use crate::files::File;
use crate::markdown::{Kind, Style};
use crate::pictures::Picture;
use crate::tidy::Hidden;
use crate::tools::{Activity, Answer, Change};
use crate::undoing::Told;

#[derive(Clone, Default)]
pub struct Message {
    pub from_user: bool,
    /// Written by a model that is not on this computer.
    pub cloud: bool,
    pub thinking: String,
    /// How long that took.
    pub thought_ms: Option<u32>,
    pub text: String,
    pub pictures: Vec<Picture>,
    pub files: Vec<File>,
    /// Everything the model wrote after thinking, with its tool calls.
    pub source: String,
    pub tools: Vec<Activity>,
    /// The call that is being written right now.
    pub draft: Option<String>,
    /// Short line under a finished reply, such as its speed. Empty while streaming.
    pub note: String,
    /// The model used tools for many rounds and waits for a "Continue".
    pub paused: bool,
    /// What the model no longer reads.
    pub hidden: Hidden,
    /// What the model hears with it about undone changes.
    pub undone: Vec<Told>,
    /// Line below the message about what was hidden to make room.
    pub tidied: String,
    /// When it was sent or finished. Older chats don't know.
    pub time: Option<i64>,
}

#[derive(Clone, PartialEq)]
enum Role {
    User {
        reaction: Option<String>,
    },
    /// Pictures the user added, above the bubble.
    Pictures(Vec<Picture>),
    /// Name of a file the user added, above the bubble.
    File {
        place: Place,
        /// Whether its text is shown. `None` when it is empty.
        open: Option<bool>,
    },
    /// What is in it, below its card.
    FileText,
    /// "Thought for a moment" line that folds the thinking text.
    ThinkingToggle {
        open: bool,
    },
    Thinking,
    Reply(Kind),
    Footer,
    /// What the model no longer reads, for the user.
    Tidied,
    Tool(ToolLine),
    /// What a tool answered.
    Output,
    /// Lines of a changed file, with their numbers.
    Diff(Vec<(Change, Option<usize>)>),
    /// "AnviLLM wants to edit src/main.rs"
    Question,
    /// "Show all 400 lines"
    More {
        place: Place,
        open: bool,
    },
    /// Allow and Deny. `for_chat` adds the button that remembers the answer.
    Buttons {
        for_chat: bool,
    },
    /// "8 files changed", or one of them.
    Changed(ChangedLine),
    /// The button after a pause.
    Continue,
}

impl Role {
    /// Part of what the user sent.
    fn asked(&self) -> bool {
        matches!(self, Self::User { .. } | Self::Pictures(_) | Self::File { .. } | Self::FileText)
    }
}

struct Block {
    role: Role,
    message: usize,
    text: String,
    spans: Vec<(std::ops::Range<usize>, Style)>,
    layout: Option<Layout<Style>>,
    y: f32,
    height: f32,
    /// Top-left corner of the text and the size it takes.
    text_at: (f32, f32),
    text_size: (f32, f32),
    /// Only for the cells of a table.
    slot: table::Slot,
}

pub enum Action {
    /// Open or close the thoughts that begin in this message.
    Thoughts(usize),
    Copy(String),
    Answer(Answer),
    Fold(Place),
    /// The file of this message and call.
    Open((usize, usize)),
    /// Undo or redo what the answer around this message did to one file, or to all.
    Undo { message: usize, file: Option<usize> },
    GoOn,
}

pub struct Transcript {
    fonts: FontContext,
    /// Font family for reactions.
    emoji: &'static str,
    context: LayoutContext<Style>,
    blocks: Vec<Block>,
    width: f32,
    height: f32,
    selection: Option<(Position, Position)>,
    /// Thoughts are open, except those that the user clicked on.
    show_thoughts: bool,
    clicked_thoughts: HashSet<usize>,
    streaming: bool,
    wrote: Option<Instant>,
    /// Something is not on screen yet.
    changed: bool,
    /// Tool lines the user folded or unfolded.
    toggled: HashSet<Place>,
    /// Step of the spinner beside a running tool.
    pub spin: usize,
}

impl Transcript {
    pub fn new(mut fonts: FontContext) -> Self {
        Self {
            emoji: look::emoji_family(&mut fonts),
            fonts,
            context: LayoutContext::new(),
            blocks: Vec::new(),
            width: 600.0,
            height: 0.0,
            selection: None,
            show_thoughts: false,
            clicked_thoughts: HashSet::new(),
            streaming: false,
            wrote: None,
            changed: true,
            toggled: HashSet::new(),
            spin: 0,
        }
    }

    pub fn height(&self) -> f32 {
        self.height
    }

    pub fn clear(&mut self) {
        self.blocks = Vec::new();
        self.selection = None;
    }

    pub fn set_width(&mut self, width: f32) {
        if (self.width - width).abs() > 0.5 {
            self.width = width;
            self.lay_out_again();
        }
    }

    /// The width or the font is another one.
    pub fn lay_out_again(&mut self) {
        for block in &mut self.blocks {
            block.layout = None;
            block.height = 0.0;
        }
        self.place();
    }

    /// Another chat: nothing is unfolded yet.
    pub fn start_over(&mut self) {
        self.clear();
        self.toggled.clear();
        self.clicked_thoughts.clear();
    }

    /// While an answer is written, only that one is brought up to date. A click can be anywhere.
    fn look_everywhere(&mut self) {
        if self.streaming {
            self.clear();
        }
    }

    pub fn toggle_all_thoughts(&mut self) {
        self.show_thoughts = !self.show_thoughts;
        self.clicked_thoughts.clear();
        self.clear();
    }

    pub fn toggle_thoughts(&mut self, message: usize) {
        self.look_everywhere();
        if !self.clicked_thoughts.remove(&message) {
            self.clicked_thoughts.insert(message);
        }
    }

    pub fn fold(&mut self, place: Place) {
        self.look_everywhere();
        if !self.toggled.remove(&place) {
            self.toggled.insert(place);
        }
    }

    /// What a click on a button of this block does. `button` counts from the left.
    pub fn action(&self, block: usize, button: i32) -> Option<Action> {
        let block = self.blocks.get(block)?;
        match &block.role {
            Role::Tool(line) if button == OPEN => Some(Action::Open((line.place.message, line.place.call))),
            Role::Changed(line) => line.action(button),
            Role::Tool(line) => Some(Action::Fold(line.place)),
            Role::More { place, .. } | Role::File { place, open: Some(_) } => Some(Action::Fold(*place)),
            Role::Buttons { .. } => Some(Action::Answer(match button {
                0 => Answer::Allow,
                1 => Answer::AllowForChat,
                _ => Answer::Deny,
            })),
            Role::ThinkingToggle { .. } => Some(Action::Thoughts(block.message)),
            Role::Continue => Some(Action::GoOn),
            _ => Some(Action::Copy(block.text.clone())),
        }
    }
}

impl Block {
    fn selectable(&self) -> bool {
        !matches!(
            self.role,
            Role::ThinkingToggle { .. }
                | Role::Footer
                | Role::Tool(_)
                | Role::More { .. }
                | Role::Question
                | Role::Pictures(_)
                | Role::File { .. }
                | Role::Buttons { .. }
                | Role::Continue
                | Role::Changed(_)
        )
    }
}
