//! One message of a chat.

use crate::files::File;
use crate::page_check::Check;
use crate::pictures::Picture;
use crate::tidy::Hidden;
use crate::tools::Activity;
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
    /// A look at a page that the model has made. Such a message has no text of its own.
    pub check: Option<Check>,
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
    /// Other programs whose tools were there for this question.
    pub programs: Vec<String>,
    /// Line below the message about what was hidden to make room.
    pub tidied: String,
    /// When it was sent or finished. Older chats don't know.
    pub time: Option<i64>,
}
