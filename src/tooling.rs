//! Lets the calls of a reply run, asks the user when needed, and hands the results back.

use std::path::Path;
use std::rc::Rc;

use slint::Color;

use crate::app::{App, Shared, Timers};
use crate::conversation::refresh;
use crate::notify::{self, Reason};
use crate::palette::COLORS;
use crate::finishing::{finish, End};
use crate::replying::keep_going;
use crate::tools::{self, Answer, Approvals, Lasting, Mode, Progress, RealRunner, SimulatedRunner, ToolRunner};
use crate::transcript::{asked_lasting, is_asked};
use crate::{menus, results, status, AppWindow};

pub struct Tooling {
    runner: Box<dyn ToolRunner>,
    pub approvals: Approvals,
    /// Times the model has used tools for the current question, or since its last pause.
    pub rounds: usize,
    /// The chat of the last question, by its id. What the runner remembers belongs to that one.
    chat: String,
    /// The model waits for its calls.
    pub active: bool,
}

impl Tooling {
    /// Made-up tools go with made-up replies only.
    pub fn new(simulated: bool) -> Self {
        let runner: Box<dyn ToolRunner> = match simulated {
            true => Box::new(SimulatedRunner::new()),
            false => Box::<RealRunner>::default(),
        };
        Self {
            runner,
            approvals: Approvals::default(),
            rounds: 0,
            chat: String::new(),
            active: false,
        }
    }

    pub fn new_question(&mut self, chat: &str) {
        self.chat.clear();
        self.go_on(chat);
    }

    /// A call that is still being written, when it can't work anyway. See `src/tools/early.rs`.
    pub fn refuse_early(&mut self, source: &mut String, open: &str, folder: &Path) -> Option<tools::Activity> {
        tools::refuse_early(source, open, folder, self.runner.as_mut())
    }

    /// After a pause. A file that is being written in parts stays open, unless another chat had a
    /// question in between: its changes and parts are not those of this answer.
    pub fn go_on(&mut self, chat: &str) {
        if self.chat != chat {
            self.runner.new_question();
            self.chat = chat.to_owned();
        }
        self.rounds = 0;
        self.active = false;
    }
}

impl App {
    /// The model itself is at work, not one of its tools or the check of its page.
    pub fn writing(&self) -> bool {
        self.busy && !self.tooling.active && !self.page_check.running()
    }

    pub fn stop_tools(&mut self) {
        if std::mem::take(&mut self.tooling.active) {
            if let Some(message) = self.chats[self.current].messages.last_mut() {
                tools::stop(&mut message.tools, self.tooling.runner.as_mut());
            }
        }
    }
}

/// One step for the calls of the last message.
pub fn work(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) {
    let mut end = None;
    {
        let app = &mut *app.borrow_mut();
        let (folder, pictures) = (app.folder(), app.picture_folder());
        let own = app.chats[app.current].project.is_none() && !app.model.simulated();
        if let Some(sandbox) = folder.as_ref().filter(|_| own) {
            let _ = std::fs::create_dir_all(sandbox);
        }
        let messages = &mut app.chats[app.current].messages;
        let Some(message) = messages.last_mut() else {
            return;
        };
        let tooling = &mut app.tooling;
        let progress = tools::advance(
            &mut message.tools,
            &mut tooling.approvals,
            folder.as_deref(),
            tooling.runner.as_mut(),
        );
        match progress {
            Progress::Working => app.transcript.spin += 1,
            // Nothing moves until the user has answered.
            Progress::Asking => timers.stream.stop(),
            Progress::Finished => {
                tooling.active = false;
                tooling.rounds += 1;
                if !tools::needs_answer(&message.tools, &message.text) {
                    end = Some(End::Done);
                } else if tools::only_denied(&message.tools) {
                    end = Some(End::Denied);
                } else if app.tool_limit.reached(tooling.rounds) {
                    end = Some(End::Paused);
                } else {
                    app.make_room_between_tools();
                    let chat = app.chat_for_model();
                    app.model.go_on(&chat, &pictures, app.effort);
                }
            }
        }
        app.transcript.update(&app.chats[app.current].messages, true);
        // The files on disk have changed, so the chat should say so even after a crash.
        if progress == Progress::Finished {
            app.save_chat_later();
        }
    }
    results::tools_run(ui, app);
    refresh(ui, app);
    if let Some(end) = end {
        finish(ui, app, timers, end);
    } else if asking(app) {
        status::refresh(ui, app);
        notify::tell(ui, app, Reason::Asking);
    }
}

/// Returns false when nothing is being asked.
pub fn answer(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>, answer: Answer) -> bool {
    if !asking(app) {
        return false;
    }
    {
        let app = &mut *app.borrow_mut();
        let folder = app.folder();
        let messages = &mut app.chats[app.current].messages;
        if let Some(message) = messages.last_mut() {
            let tooling = &mut app.tooling;
            tools::answer(
                &mut message.tools,
                answer,
                &mut tooling.approvals,
                folder.as_deref(),
                tooling.runner.as_mut(),
            );
        }
        app.scroll.follow_end();
    }
    // A quick program can be in front before `work` looks.
    results::tools_run(ui, app);
    work(ui, app, timers);
    if app.borrow().busy && !asking(app) {
        keep_going(ui, app, timers);
    }
    true
}

/// The same as a click on "Allow for this chat", so it does nothing when that isn't offered.
pub fn allow_for_chat(ui: &AppWindow, app: &Shared, timers: &Rc<Timers>) -> bool {
    if !asking(app) {
        return false;
    }
    let lasting = {
        let app = app.borrow();
        asked_lasting(&app.chats[app.current].messages)
    };
    if matches!(lasting, Some(Lasting::Reading | Lasting::Same)) {
        answer(ui, app, timers, Answer::AllowForChat);
    }
    true
}

pub fn asking(app: &Shared) -> bool {
    let app = app.borrow();
    app.tooling.active && is_asked(&app.chats[app.current].messages)
}

pub fn next_mode(ui: &AppWindow, app: &Shared) {
    let mode = app.borrow().tooling.approvals.mode.next();
    set_mode(ui, app, mode);
    menus::mode_changed(ui, app);
}

pub fn set_mode(ui: &AppWindow, app: &Shared, mode: Mode) {
    app.borrow_mut().tooling.approvals.mode = mode;
    show_mode(ui, app);
}

pub fn show_mode(ui: &AppWindow, app: &Shared) {
    let mode = app.borrow().tooling.approvals.mode;
    ui.set_mode(mode.label().into());
    ui.set_mode_open(mode == Mode::Yolo);
    ui.set_mode_color(match mode {
        Mode::Default => COLORS.muted,
        Mode::Auto => COLORS.accent_text,
        Mode::Yolo => Color::from_rgb_u8(0xd3, 0xa0, 0x90),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tools::{Call, Line, Outcome};
    use std::cell::Cell;

    /// Counts how often it has to forget the last answer.
    struct Counting(Rc<Cell<usize>>);

    impl ToolRunner for Counting {
        fn preview(&mut self, _: &Call, _: &Path) -> Result<Vec<Line>, String> {
            Ok(Vec::new())
        }
        fn start(&mut self, _: &Call, _: &Path) {}
        fn poll(&mut self) -> Option<Outcome> {
            None
        }
        fn cancel(&mut self) -> Option<Outcome> {
            None
        }
        fn new_question(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    #[test]
    fn an_answer_that_goes_on_does_not_get_the_changes_of_another_chat() {
        let count = Rc::new(Cell::new(0));
        let mut tooling = Tooling { runner: Box::new(Counting(count.clone())), ..Tooling::new(true) };
        tooling.new_question("a");
        tooling.go_on("a");
        assert_eq!(count.get(), 1, "the same answer goes on");
        tooling.new_question("b");
        tooling.go_on("a");
        assert_eq!(count.get(), 3);
        tooling.new_question("a");
        assert_eq!(count.get(), 4, "a new question in the same chat");
    }
}
