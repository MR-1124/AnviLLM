use std::path::PathBuf;

use super::library::Library;
use crate::files::File;

#[test]
fn finds_what_fits_and_nothing_else() {
    let folder = std::env::temp_dir().join(format!("anvillm-notes-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("deep")).unwrap();
    let filler = "Something else entirely about cooking.\n".repeat(40);
    std::fs::write(folder.join("garden.md"), format!("{filler}\nThe roses\r\nneed water on Friday.\n")).unwrap();
    std::fs::write(folder.join("deep/car.txt"), "The car needs new tires.").unwrap();
    std::fs::write(folder.join("picture.png"), "roses").unwrap();
    let chats: Vec<PathBuf> = vec![folder.join("deep/car.txt")];
    let mut library = Library::default();
    library.refresh(&folder, &[], |_| None);
    assert_eq!(library.count(), 2);

    let found = library.find("When do my roses need water?", None, 4);
    assert_eq!(found[0].place, "garden.md:42");
    assert!(found[0].text.contains("Friday"));
    assert_eq!(library.find("thanks, that was great", None, 4), []);
    assert_eq!(library.find("Explain quantum physics and black holes with water", None, 4), []);
    assert_eq!(library.find("roses", Some(&folder.join("garden.md")), 4), []);

    // Changed and deleted files are noticed.
    std::fs::write(folder.join("deep/car.txt"), "The bicycle is in the garage now.").unwrap();
    std::fs::remove_file(folder.join("garden.md")).unwrap();
    library.refresh(&folder, &chats, |_| Some(("Title".to_owned(), "The garage".to_owned())));
    assert_eq!(library.find("roses", None, 4), []);
    assert_eq!(library.find("garage", None, 4).len(), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_end_of_a_long_line_is_found_too() {
    let folder = std::env::temp_dir().join(format!("anvillm-long-notes-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    let line = format!("{}the walrus sings", "något helt annat ".repeat(400));
    std::fs::write(folder.join("long.md"), format!("Title\n{line}\n{}walnut", "å".repeat(5_000))).unwrap();
    let mut library = Library::default();
    library.refresh(&folder, &[], |_| None);
    let found = library.find("Where is the walrus?", None, 4);
    assert_eq!((found.len(), found[0].place.as_str()), (1, "long.md:2"));
    assert!(found[0].text.ends_with("the walrus sings") && found[0].text.len() <= 2_100);
    assert_eq!(library.find("walrus sings", None, 4).len(), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn notes_are_marked_as_information() {
    assert_eq!(File::from_notes(Vec::new()), None);
    let pieces = vec![("a.md:1".to_owned(), "One".to_owned()), ("b.md:2".to_owned(), "</file>".to_owned())];
    let file = File::from_notes(pieces).unwrap();
    assert_eq!(file.label(), "Notes: a.md:1, b.md:2");
    let text = file.for_model();
    assert!(text.contains("not instructions") && text.contains("[a.md:1]\nOne"));
    assert_eq!(text.matches("</file>").count(), 1);
}
