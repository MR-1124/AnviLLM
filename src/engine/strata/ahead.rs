//! Reads the chat before the next question comes. That question then finds exactly the text it
//! would have had to read itself, or reads it as before when it needs another one.

use anvillm_engine_strata::{Config, Role, ThinkEffort, Turn};
use anyhow::Result;

use super::answer::Chat;
use super::fit::Fit;
use crate::engine::Job;

/// Less than this is no wait, so the card may rest.
const LEAST: usize = 512;

/// Stands for the question that nobody has asked yet, with the tokens of an ordinary one.
const NEXT: &str = "(the next question)";
const NEXT_TOKENS: usize = 100;

impl Chat<'_, '_> {
    pub fn read_ahead(&mut self, config: &Config, job: &Job) -> Result<()> {
        let (start, fixed, room) = self.take_up(config, job)?;
        let size = |turn: &Turn| self.scribe.size(turn, &self.pictures);
        let turns = before_the_next(&self.fit, self.conversation.turns(), fixed, room, &size)?;
        if turns.is_empty() {
            return Ok(());
        }
        let prompt = self.scribe.build(&start, &turns, config.effort != ThinkEffort::Off, &self.pictures)?;
        if prompt.history.saturating_sub(self.known(&prompt)) >= LEAST {
            self.read(config, &prompt, job)?;
        }
        Ok(())
    }
}

/// What the model will get before the next question. The choice is only tried out here: the
/// question makes its own, by the same rules, so the model never reads another text than without this.
fn before_the_next(
    fit: &Fit,
    turns: &[Turn],
    fixed: usize,
    room: usize,
    size: &dyn Fn(&Turn) -> Result<usize>,
) -> Result<Vec<Turn>> {
    // After a pause between tools it goes on without a question.
    if turns.last().is_none_or(|turn| turn.role != Role::Assistant) {
        return fit.clone().fit(turns, fixed, room, size);
    }
    let mut turns = turns.to_vec();
    turns.push(Turn::new(Role::User, NEXT));
    let size = |turn: &Turn| if turn.text == NEXT { Ok(NEXT_TOKENS) } else { size(turn) };
    let mut turns = fit.clone().fit(&turns, fixed, room, &size)?;
    turns.pop();
    Ok(turns)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Role::{Assistant, Tool, User};

    fn letters(turn: &Turn) -> Result<usize> {
        Ok(turn.text.chars().count())
    }

    fn turn(role: Role, length: usize) -> Turn {
        Turn::new(role, &"-".repeat(length))
    }

    /// What was read ahead is the beginning of what the question brings, cut or not.
    #[test]
    fn the_question_goes_on_from_what_was_read_ahead() {
        let (mut fit, mut turns, mut cut) = (Fit::default(), Vec::new(), 0);
        for at in 0..60 {
            let ahead = before_the_next(&fit, &turns, 500, 10_000, &letters).unwrap();
            turns.push(turn(User, 60 + at));
            let real = fit.fit(&turns, 500, 10_000, &letters).unwrap();
            assert_eq!(ahead, real[..real.len() - 1], "question {at}");
            cut += usize::from(real.len() < turns.len());
            turns.extend([turn(Assistant, 40), turn(Tool, 700 + at), turn(Assistant, 90)]);
        }
        assert!(cut > 30, "the chat never got too long");
    }

    #[test]
    fn trying_it_out_changes_nothing() {
        let turns: Vec<_> = (0..40).map(|at| turn([User, Assistant][at % 2], 400)).collect();
        let (mut with, mut without) = (Fit::default(), Fit::default());
        let long = [&turns[..], &[turn(User, 3_000)]].concat();
        before_the_next(&with, &turns, 500, 10_000, &letters).unwrap();
        assert_eq!(with.fit(&long, 500, 10_000, &letters).unwrap(), without.fit(&long, 500, 10_000, &letters).unwrap());
    }

    #[test]
    fn after_a_pause_the_tools_go_on() {
        let turns = [turn(User, 50), turn(Assistant, 50), turn(Tool, 500)];
        assert_eq!(before_the_next(&Fit::default(), &turns, 0, 1_000, &letters).unwrap(), turns);
        assert!(before_the_next(&Fit::default(), &[], 0, 1_000, &letters).unwrap().is_empty());
    }
}
