use super::actions::Action;
use super::commands::{matching, read, Line};
use crate::effort::Effort;

#[test]
fn commands_are_told_from_messages() {
    assert_eq!(read("/file"), Line::Command(Action::AddFiles));
    assert_eq!(read(" /FILE  \"C:\\my notes.md\" "), Line::File("\"C:\\my notes.md\""));
    assert_eq!(read("/effort low"), Line::Command(Action::Effort(Effort::Low)));
    assert_eq!(read("/effort huge"), Line::Unknown("/effort huge"));
    assert_eq!(read("/rag"), Line::Command(Action::Notes));
    assert_eq!(read("/rag C:\\my notes"), Line::Notes("C:\\my notes"));
    assert_eq!(read("/nothing"), Line::Unknown("/nothing"));
    for text in ["hello", "/", "/usr/bin is a folder", "/home/me", "/etc", "a /file", "/new ideas please"] {
        let expected = if text == "/etc" { Line::Unknown("/etc") } else { Line::Message };
        assert_eq!(read(text), expected, "{text}");
    }
}

#[test]
fn the_menu_narrows_down_while_typing() {
    assert!(matching("/").len() > 5);
    assert_eq!(matching("/co").len(), 2);
    assert!(matching("/file x").is_empty());
}
