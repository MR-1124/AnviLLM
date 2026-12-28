//! PDF and Word files with the tools that read.

use super::*;
use crate::documents::a_word_file;
use crate::tools::lent;

fn project() -> Project {
    let paragraphs: Vec<_> = (1..=400).map(|number| format!("Paragraph {number} is about ship {number}.")).collect();
    let project = Project::new(&[("notes.txt", "a ship\n"), ("broken.docx", "no zip")]);
    std::fs::write(project.folder.join("ships.docx"), a_word_file("Ships", &paragraphs)).unwrap();
    std::fs::write(project.around.join("outside.docx"), a_word_file("Outside", &paragraphs[..1])).unwrap();
    project
}

#[test]
fn a_word_file_is_read_part_by_part() {
    let mut project = project();
    let first = project.good("read_file", &[("path", "ships.docx")]);
    assert!(first.starts_with("   1  # Ships\n") && first.contains("Go on with offset"), "{first}");
    let later = project.good("read_file", &[("path", "ships.docx"), ("offset", "801"), ("limit", "1")]);
    assert!(later.starts_with(" 801  Paragraph 400 is about ship 400."), "{later}");
    assert_eq!(project.good("get_file_outline", &[("path", "ships.docx")]), "802 lines\n   1  # Ships");
    assert!(project.bad("read_file", &[("path", "broken.docx")]).starts_with("broken.docx can't be read: it is not a Word file"));
}

#[test]
fn a_pdf_has_its_pages_in_the_outline() {
    let mut project = project();
    std::fs::write(project.folder.join("letter.pdf"), include_bytes!("../../../../tests/documents/letter.pdf")).unwrap();
    assert_eq!(project.good("get_file_outline", &[("path", "letter.pdf")]), "8 lines\n   1  Page 1: Räksmörgås\n   6  Page 2: Second page");
    let page = project.good("read_file", &[("path", "letter.pdf"), ("offset", "6"), ("limit", "3")]);
    assert_eq!(page, "   6  --- Page 2 of 2 ---\n   7  \n   8  Second page");
}

#[test]
fn a_search_looks_into_documents_too() {
    let mut project = project();
    let found = project.good("search_file", &[("pattern", "ship 399|a ship")]);
    assert_eq!(found, "notes.txt:1: a ship\nships.docx:799: Paragraph 399 is about ship 399.\n[1 PDF or Word files could not be read.]");
    assert!(project.bad("search_file", &[("pattern", "x"), ("path", "broken.docx")]).contains("can't be read"));
}

#[test]
fn documents_are_never_written() {
    let mut project = project();
    for (tool, more) in [("edit_file", [("old_string", "Ships"), ("new_string", "x")]), ("write_file", [("mode", "replace"), ("content", "x")])] {
        let call = [[("path", "ships.docx")].as_slice(), &more].concat();
        assert!(project.bad(tool, &call).contains("nothing here can change it"));
    }
    assert!(project.bad("write_file", &[("path", "new.pdf"), ("content", "x")]).contains("only write text files"));
    assert!(!project.folder.join("new.pdf").exists());
}

/// The tools run on threads of their own, so this looks at what they find first.
#[test]
fn only_a_lent_document_is_read_outside_the_folder() {
    let project = project();
    let find = |path: &str| readable::find(&project.folder, path).map(|found| (found.name, found.path));
    assert!(find("added/outside.docx").is_err());
    let outside = project.around.join("outside.docx");
    lent::lend(vec![outside.clone()]);
    assert_eq!(find("added/outside.docx"), Ok(("added/outside.docx".to_owned(), outside.clone())));
    assert!(find("added/secret.txt").is_err() && find("../outside.docx").is_err() && find("outside.docx").is_err());
    assert!(place::find_to_change(&project.folder, "added/outside.docx").is_ok_and(|place| !place.exists), "never for a change");
    std::fs::remove_file(outside).unwrap();
    assert!(find("added/outside.docx").unwrap_err().contains("add it again"));
}
