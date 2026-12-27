//! After an answer, the model on this computer already reads the chat as the next question will
//! bring it. Mostly it knows all of it. When room was just made, that is the wait of 20 to 30
//! seconds which would otherwise come with the next question.

use crate::app::App;

impl App {
    pub fn read_ahead(&mut self) {
        if self.busy {
            return;
        }
        // As for a question, see `replying::begin`.
        self.instructions = self.project_instructions().to_owned();
        let (chat, pictures) = (self.chat_for_model(), self.picture_folder());
        self.model.read_ahead(&chat, &pictures, self.effort);
    }
}
