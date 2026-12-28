//! Makes a long chat fit: which turns the model still gets, and staying with that choice.
//!
//! Old exchanges go
//! first, and at once so many that the next questions fit too. The newest question always stays,
//! then its newest rounds of tools. Only the middle of a message that is too long by itself is cut.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use anvillm_engine_strata::{Role, Turn};
use anyhow::{bail, Result};

const CUT: &str = "\n... (truncated) ...\n";

/// Tokens of one turn.
type Cost<'a> = &'a dyn Fn(&Turn) -> Result<usize>;

/// The first turn that the model still got, by its content: the window may leave some out itself.
#[derive(Clone, PartialEq, Debug)]
struct First {
    key: u64,
    /// So many equal turns are before it.
    equal_before: usize,
}

#[derive(Clone, Default)]
pub struct Fit {
    /// Without it the beginning would be another one each time, and all would be read again.
    first: Option<First>,
}

impl Fit {
    /// The turns for the model. `fixed` tokens come on top of them, and `room` is there for all.
    pub fn fit(&mut self, turns: &[Turn], fixed: usize, room: usize, cost: Cost) -> Result<Vec<Turn>> {
        let costs = turns.iter().map(cost).collect::<Result<Vec<_>>>()?;
        let from = |start: usize| fixed + costs[start..].iter().sum::<usize>();
        let Some(question) = turns.iter().rposition(|turn| turn.role == Role::User) else {
            return Ok(turns.to_vec());
        };
        let mut start = self.known_start(turns).unwrap_or(0).min(question);
        if from(start) > room {
            while from(start) > room * 3 / 5 && start < question {
                start = next_exchange(turns, start, question);
            }
        }
        self.first = (start > 0).then(|| First::of(turns, start));
        if from(start) <= room {
            return Ok(turns[start..].to_vec());
        }
        let rounds = rounds(turns, question + 1);
        // One round at least: it holds the results the model has just asked for.
        for keep in (1..rounds.len().max(1)).rev() {
            let shorter = last_rounds(turns, question, &rounds, keep);
            if fixed + sum(&shorter, cost)? <= room {
                return Ok(shorter);
            }
        }
        let mut shorter = last_rounds(turns, question, &rounds, rounds.len().min(1));
        let text = std::mem::take(&mut shorter[0].text);
        let letters: Vec<char> = text.chars().collect();
        let mut keep = letters.len();
        while fixed + sum(&shorter[1..], cost)? < room && keep > 1 {
            keep /= 2;
            let (head, tail) = (keep / 2, keep - keep / 2);
            shorter[0].text = letters[..head].iter().chain(CUT.chars().collect::<Vec<_>>().iter())
                .chain(&letters[letters.len() - tail..]).collect();
            if fixed + sum(&shorter, cost)? <= room {
                return Ok(shorter);
            }
        }
        bail!("the last message is too long for the model. Send a shorter one, or increase the context length in the settings")
    }

    fn known_start(&self, turns: &[Turn]) -> Option<usize> {
        let first = self.first.as_ref()?;
        let equal = turns.iter().enumerate().filter(|(_, turn)| key(turn) == first.key);
        equal.map(|(at, _)| at).nth(first.equal_before)
    }
}

impl First {
    fn of(turns: &[Turn], at: usize) -> Self {
        let key_here = key(&turns[at]);
        Self { key: key_here, equal_before: turns[..at].iter().filter(|turn| key(turn) == key_here).count() }
    }
}

/// Without the exact tokens, which are only known for the newest answers.
fn key(turn: &Turn) -> u64 {
    let mut hasher = DefaultHasher::new();
    (turn.role as u8, turn.text.trim(), &turn.pictures).hash(&mut hasher);
    hasher.finish()
}

fn sum(turns: &[Turn], cost: Cost) -> Result<usize> {
    turns.iter().map(cost).sum()
}

/// Behind a question with everything that belongs to it, but not behind the newest one.
fn next_exchange(turns: &[Turn], start: usize, question: usize) -> usize {
    (start + 1..question).find(|&at| turns[at].role == Role::User).unwrap_or(question)
}

/// Where each answer with its tool results begins: a call and its results stay together.
fn rounds(turns: &[Turn], from: usize) -> Vec<usize> {
    (from..turns.len()).filter(|&at| at == from || turns[at].role != Role::Tool).collect()
}

fn last_rounds(turns: &[Turn], question: usize, rounds: &[usize], keep: usize) -> Vec<Turn> {
    let left_out = rounds.len() - keep;
    let mut kept = vec![turns[question].clone()];
    match left_out {
        0 => {}
        1 => kept[0].text += "\n\n[1 earlier tool round omitted]",
        count => kept[0].text += &format!("\n\n[{count} earlier tool rounds omitted]"),
    }
    kept.extend_from_slice(rounds.get(left_out).map_or(&[], |&first| &turns[first..]));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use Role::{Assistant, Tool, User};

    /// A letter is a token.
    fn letters(turn: &Turn) -> Result<usize> {
        Ok(turn.text.chars().count())
    }

    fn turn(role: Role, name: &str, length: usize) -> Turn {
        Turn::new(role, &format!("{name:-<length$}"))
    }

    fn names(turns: &[Turn]) -> Vec<String> {
        turns.iter().map(|turn| turn.text.trim_end_matches('-').to_owned()).collect()
    }

    fn chat(questions: usize) -> Vec<Turn> {
        (0..questions).flat_map(|at| [turn(User, &format!("q{at}"), 50), turn(Assistant, &format!("a{at}"), 50)]).collect()
    }

    #[test]
    fn a_chat_that_fits_stays_whole() {
        let mut fit = Fit::default();
        assert_eq!(fit.fit(&chat(5), 100, 600, &letters).unwrap(), chat(5));
        assert_eq!(fit.first, None);
    }

    #[test]
    fn old_exchanges_go_and_the_beginning_stays_the_same_for_a_while() {
        let mut fit = Fit::default();
        let mut turns = chat(10);
        turns.push(turn(User, "new", 50));
        // 1050 and 100 are too much for 1000. 600 is 60 %, so 500 are left for the turns.
        let kept = fit.fit(&turns, 100, 1000, &letters).unwrap();
        assert_eq!(names(&kept)[0], "q6");
        assert_eq!(kept.len(), 9);
        for more in 0..4 {
            turns.extend([turn(Assistant, &format!("b{more}"), 50), turn(User, &format!("r{more}"), 50)]);
            assert_eq!(names(&fit.fit(&turns, 100, 1000, &letters).unwrap())[0], "q6", "{more}");
        }
        turns.extend([turn(Assistant, "c", 50), turn(User, "last", 50)]);
        let kept = fit.fit(&turns, 100, 1000, &letters).unwrap();
        assert!(kept[0].role == User && names(&kept)[0] != "q6");
        assert!(100 + sum(&kept, &letters).unwrap() <= 600);
    }

    #[test]
    fn the_beginning_is_found_again_after_the_window_left_some_out() {
        let mut fit = Fit::default();
        let mut turns = chat(10);
        turns.push(turn(User, "new", 50));
        fit.fit(&turns, 100, 1000, &letters).unwrap();
        let kept = fit.fit(&turns[4..], 100, 1000, &letters).unwrap();
        assert_eq!(names(&kept)[0], "q6");
        // Another chat starts from its own beginning.
        let other = [turn(User, "hello", 50)];
        assert_eq!(fit.fit(&other, 100, 1000, &letters).unwrap(), other);
        assert_eq!(fit.first, None);
    }

    #[test]
    fn equal_messages_are_not_mixed_up() {
        let mut turns: Vec<_> = (0..20).map(|_| turn(User, "continue", 100)).collect();
        let mut fit = Fit::default();
        let kept = fit.fit(&turns, 0, 1000, &letters).unwrap().len();
        assert_eq!(kept, 6);
        turns.push(turn(User, "continue", 100));
        assert_eq!(fit.fit(&turns, 0, 1000, &letters).unwrap().len(), kept + 1);
    }

    #[test]
    fn a_call_and_its_result_go_together() {
        let mut turns = chat(1);
        turns.push(turn(User, "do it", 50));
        for round in 0..6 {
            turns.extend([turn(Assistant, &format!("call{round}"), 50), turn(Tool, &format!("result{round}"), 150)]);
        }
        let kept = Fit::default().fit(&turns, 100, 700, &letters).unwrap();
        let text = names(&kept);
        assert!(text[0].starts_with("do it") && text[0].ends_with("[4 earlier tool rounds omitted]"), "{text:?}");
        assert_eq!(text[1..], ["call4", "result4", "call5", "result5"]);
    }

    #[test]
    fn an_exchange_with_tools_goes_as_a_whole() {
        let mut turns = vec![turn(User, "old", 50), turn(Assistant, "call", 50), turn(Tool, "result", 500), turn(Assistant, "done", 50)];
        turns.push(turn(User, "new", 50));
        assert_eq!(names(&Fit::default().fit(&turns, 0, 600, &letters).unwrap()), ["new"]);
    }

    #[test]
    fn a_message_that_is_too_long_loses_its_middle() {
        let text = format!("begin{}end", "å".repeat(5000));
        let kept = Fit::default().fit(&[Turn::new(User, &text)], 100, 1000, &letters).unwrap();
        let text = &kept[0].text;
        assert!(text.starts_with("begin") && text.ends_with("end") && text.contains("(truncated)"));
        assert!(text.chars().count() <= 900);
        assert!(Fit::default().fit(&[Turn::new(User, text)], 2000, 1000, &letters).is_err());
    }

    /// The result of the last call is all there is, and it doesn't fit.
    #[test]
    fn says_so_when_nothing_helps() {
        let turns = [turn(User, "do it", 50), turn(Assistant, "call", 50), turn(Tool, "result", 5000)];
        assert!(Fit::default().fit(&turns, 0, 1000, &letters).is_err());
    }
}
