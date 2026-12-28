//! How much a service may send. All of it is kept in memory, so one that never stops would fill the
//! computer. No real answer comes near these.

const MEGABYTE: usize = 1024 * 1024;
/// The list of models, or the reason for a refusal.
const MOST_AT_ONCE: usize = 16 * MEGABYTE;
/// One line of an answer. Some services send a whole file in one.
const MOST_IN_LINE: usize = 16 * MEGABYTE;
/// Thoughts, text and calls of one answer.
const MOST_IN_ANSWER: usize = 32 * MEGABYTE;

fn check(size: usize, most: usize, host: &str) -> Result<(), String> {
    if size <= most { Ok(()) } else { Err(format!("{host} sent far too much data, so AnviLLM closed the connection")) }
}

/// Take in more of something that is only read when it is whole.
pub fn add(body: &mut Vec<u8>, bytes: &[u8], host: &str) -> Result<(), String> {
    check(body.len() + bytes.len(), MOST_AT_ONCE, host)?;
    body.extend_from_slice(bytes);
    Ok(())
}

/// `line` is a line that has not ended yet, and `answer` all that was read before it.
pub fn answer(line: usize, answer: usize, host: &str) -> Result<(), String> {
    check(line, MOST_IN_LINE, host)?;
    check(answer, MOST_IN_ANSWER, host)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn more_than_enough_is_too_much() {
        let mut body = vec![0; MOST_AT_ONCE - 1];
        assert!(add(&mut body, &[0], "a.b").is_ok());
        assert!(add(&mut body, &[0], "a.b").unwrap_err().starts_with("a.b sent far too much"));
        assert_eq!(body.len(), MOST_AT_ONCE);
        assert!(answer(MOST_IN_LINE, MOST_IN_ANSWER, "a.b").is_ok());
        assert!(answer(MOST_IN_LINE + 1, 0, "a.b").is_err() && answer(0, MOST_IN_ANSWER + 1, "a.b").is_err());
    }
}
