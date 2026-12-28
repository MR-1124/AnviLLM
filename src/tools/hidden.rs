//! Letters that can't be seen, or that turn the direction of the text around them. In a path or a
//! command they make the question before a tool show something else than what would run.

pub fn is_hidden(letter: char) -> bool {
    letter.is_control()
        || matches!(letter,
            // Turn the direction.
            '\u{061C}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}'
            // Take no room. U+200C and U+200D stay allowed: some scripts and emoji need them.
            | '\u{00AD}' | '\u{200B}' | '\u{2060}'..='\u{2064}' | '\u{FEFF}'
            // Other ends of a line.
            | '\u{2028}' | '\u{2029}')
}

#[cfg(test)]
mod tests {
    use super::is_hidden;

    #[test]
    fn only_what_cannot_be_seen_is_hidden() {
        assert!("\n\u{202E}\u{2066}\u{200B}\u{FEFF}".chars().all(is_hidden));
        assert!(!"a Å é 中 ש ع 👩\u{200D}🚀 –".chars().any(is_hidden));
    }
}
