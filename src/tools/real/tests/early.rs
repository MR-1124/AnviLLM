use super::*;

#[test]
fn only_a_file_that_is_there_is_refused_early() {
    let mut project = Project::new(&[("a.html", "old\n")]);
    let folder = project.folder.clone();
    let mut refuses = |arguments: &[(&str, &str)]| {
        let arguments = arguments.iter().map(|(key, value)| (key.to_string(), value.to_string()));
        project.runner.refuses(&Call::known("write_file", arguments.collect()).unwrap(), &folder)
    };
    assert!(refuses(&[("path", "new.html")]).is_none());
    assert!(refuses(&[("path", "../secret.txt")]).is_none(), "that is refused where it always was");
    for mode in ["replace", "append"] {
        assert!(refuses(&[("path", "a.html"), ("mode", mode)]).is_none());
    }
    let reason = refuses(&[("path", "a.html")]).unwrap();
    assert!(reason.contains("mode replace before content"), "{reason}");
    assert!(refuses(&[("path", "./A.html"), ("mode", "create")]).is_none(), "only once, in case mode comes last");
    project.runner.new_question();
    assert!(project.runner.refuses(&Project::call("write_file", &[("path", "a.html"), ("content", "")]), &folder).is_some());
    assert_eq!(project.read("a.html"), "old\n");
}

#[test]
fn the_parts_of_a_long_file_go_on() {
    let mut project = Project::new(&[("a.txt", "old\n")]);
    let folder = project.folder.clone();
    project.good("write_file", &[("path", "a.txt"), ("mode", "replace"), ("content", "one"), ("part", "more")]);
    let next = Call::known("write_file", vec![("path".into(), "a.txt".into())]).unwrap();
    assert!(project.runner.refuses(&next, &folder).is_none());
}
