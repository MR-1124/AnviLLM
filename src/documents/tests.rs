use super::outline::{page_in, page_mark, parts};
use super::tidy::{clean, cut, wrap};
use super::*;

/// A file that goes away after the test.
pub fn with_file<T>(name: &str, bytes: &[u8], work: impl FnOnce(&Path) -> T) -> T {
    let folder = std::env::temp_dir().join(format!("anvillm-documents-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    std::fs::write(&path, bytes).unwrap();
    let result = work(&path);
    std::fs::remove_dir_all(folder).unwrap();
    result
}

#[test]
fn only_documents_are_documents() {
    assert_eq!(Kind::of(Path::new("a/Report.PDF")), Some(Kind::Pdf));
    assert_eq!(Kind::of(Path::new("letter.docx")), Some(Kind::Word));
    for other in ["pdf", "a.txt", "docx.rs", ""] {
        assert_eq!(Kind::of(Path::new(other)), None);
    }
    with_file("old.doc", b"x", |path| assert!(read(path, &NEVER).unwrap_err().contains("save it as .docx")));
}

#[test]
fn hidden_letters_go_and_joined_ones_come_apart() {
    let mut text = String::new();
    clean("e\u{FB03}cient\u{200B} so\u{AD}ft\u{E0041}\u{A0}\u{F0B7} å\u{0}", &mut text);
    assert_eq!(text, "efficient soft • å");
}

#[test]
fn long_paragraphs_become_lines_and_nothing_is_lost() {
    let long = "ord ".repeat(200);
    let mut text = String::new();
    wrap(&long, "  ", &mut text);
    assert!(text.lines().all(|line| line.chars().count() <= 162) && text.lines().nth(1).unwrap().starts_with("  ord"));
    assert_eq!(text.split_whitespace().count(), 200);
    let mut text = String::new();
    wrap(&"漢".repeat(1000), "", &mut text);
    assert_eq!(text.replace('\n', "").chars().count(), 1000);
    let mut text = "åä\nöö".to_owned();
    assert!(!cut(&mut text, 9) && cut(&mut text, 8));
    assert_eq!(text, "åä\n");
}

#[test]
fn an_outline_has_pages_or_headings() {
    assert_eq!(page_in(&page_mark(3, 12)), Some(3));
    assert_eq!(page_in("--- Page x of 12 ---"), None);
    let text = format!("{}\n\nIntro\nmore\n\n{}\n", page_mark(1, 2), page_mark(2, 2));
    assert_eq!(parts(&text), [(1, "Page 1: Intro".to_owned()), (6, "Page 2".to_owned())]);
    assert_eq!(parts("# One\ntext #\n## 1.1 Two\n#no\n"), [(1, "# One".to_owned()), (3, "## 1.1 Two".to_owned())]);
}
