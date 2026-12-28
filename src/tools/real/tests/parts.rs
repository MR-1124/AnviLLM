//! Long files that come in parts must never lose one without saying so.

use super::*;

fn part<'a>(path: &'a str, content: &'a str, part: &'a str) -> [(&'a str, &'a str); 3] {
    [("path", path), ("content", content), ("part", part)]
}

#[test]
fn every_spelling_of_a_path_is_the_same_file() {
    let mut project = Project::new(&[]);
    project.good("write_file", &part("a/b.txt", "1", "more"));
    project.good("write_file", &part("./a//b.txt", "2", "more"));
    project.good("write_file", &part("a/./b.txt", "3", "last"));
    assert_eq!(project.read("a/b.txt"), "1\n2\n3\n");
}

#[test]
fn a_part_that_fails_does_not_take_the_others_with_it() {
    let mut project = Project::new(&[]);
    project.good("write_file", &part("a.txt", "1", "more"));
    // Someone else makes the file meanwhile.
    std::fs::write(project.folder.join("a.txt"), "other\n").unwrap();
    for _ in 0..2 {
        let answer = project.bad("write_file", &part("a.txt", "2", "last"));
        assert!(answer.contains("there already") && answer.contains("earlier parts are kept"), "{answer}");
    }
    let [path, content, last] = part("a.txt", "2", "last");
    project.good("write_file", &[path, content, last, ("mode", "replace")]);
    assert_eq!(project.read("a.txt"), "1\n2\n");
    // Nothing is left of it for the next file.
    assert!(project.good("write_file", &[path, ("content", "x"), ("part", "cancel")]).contains("no parts"));
}

#[test]
fn a_file_that_could_not_be_saved_keeps_its_parts() {
    let mut project = Project::new(&[("a.txt", "old\n")]);
    let folder = project.folder.clone();
    let [path, content, last] = part("a.txt", "2", "last");
    project.good("write_file", &[path, ("content", "1"), ("part", "more"), ("mode", "replace")]);
    let call = Project::call("write_file", &[path, content, last]);
    project.runner.preview(&call, &folder).unwrap();
    std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
    let answer = project.bad("write_file", &[path, content, last]);
    assert!(answer.contains("while the user was deciding") && answer.contains("parts are kept"), "{answer}");
    project.good("write_file", &[path, content, last]);
    assert_eq!(project.read("a.txt"), "1\n2\n");
}

#[test]
fn too_much_is_refused_without_losing_what_was_there() {
    let mut project = Project::new(&[]);
    project.good("write_file", &part("a.txt", "1", "more"));
    let answer = project.bad("write_file", &part("a.txt", &"x".repeat(2 * 1024 * 1024), "more"));
    assert!(answer.contains("2 MB") && answer.contains("parts are kept"), "{answer}");
    project.good("write_file", &part("a.txt", "2", "last"));
    assert_eq!(project.read("a.txt"), "1\n2\n");
}

#[cfg(unix)]
#[test]
fn names_that_differ_in_large_letters_are_two_files() {
    let mut project = Project::new(&[]);
    project.good("write_file", &part("a.txt", "small", "more"));
    project.good("write_file", &part("A.txt", "LARGE", "last"));
    assert_eq!(project.read("A.txt"), "LARGE\n");
    project.good("write_file", &part("a.txt", "end", "last"));
    assert_eq!(project.read("a.txt"), "small\nend\n");
}
