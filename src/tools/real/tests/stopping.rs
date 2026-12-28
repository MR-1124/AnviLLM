//! Stop while a tool is at work.

use super::Project;
use crate::tools::{answer, stop, Activity, Answer, Approvals, State, ToolRunner};

/// Starts the call as the window does, and presses Stop at once.
fn stopped(project: &mut Project, name: &str, arguments: &[(&str, &str)]) -> Activity {
    let mut activity = Activity::new(Ok(Project::call(name, arguments)));
    project.runner.copies = Some(project.around.join("copies"));
    let folder = project.folder.clone();
    project.runner.start(activity.call.as_ref().unwrap(), &folder);
    activity.state = State::Running;
    stop(std::slice::from_mut(&mut activity), &mut project.runner);
    activity
}

#[test]
fn a_file_that_was_being_saved_can_be_undone() {
    let mut project = Project::new(&[("a.txt", "old\n")]);
    let activity = stopped(&mut project, "write_file", &[("path", "a.txt"), ("mode", "replace"), ("content", "new")]);
    assert_eq!(project.read("a.txt"), "new\n");
    assert!(activity.state == State::Done && !activity.changes.is_empty() && activity.undo.is_some());
    // The next change of this answer goes on from it, so undo leads to the first state.
    let next = project.run("write_file", &[("path", "a.txt"), ("mode", "replace"), ("content", "newer")]);
    assert_eq!(next.undo.unwrap().copy, activity.undo.unwrap().copy);
}

#[test]
fn what_changes_no_file_is_just_stopped() {
    let mut project = Project::new(&[("a.txt", "old\n")]);
    assert_eq!(stopped(&mut project, "read_file", &[("path", "a.txt")]).state, State::Stopped);
    // It is there already, so nothing is saved.
    assert_eq!(stopped(&mut project, "write_file", &[("path", "a.txt"), ("content", "new")]).state, State::Stopped);
    assert_eq!(project.read("a.txt"), "old\n");
}

#[test]
fn what_was_shown_for_a_refused_change_counts_no_more() {
    let mut project = Project::new(&[("a.txt", "old\n")]);
    let arguments = [("path", "a.txt"), ("mode", "replace"), ("content", "new")];
    let mut asked = Activity::new(Ok(Project::call("write_file", &arguments)));
    let folder = project.folder.clone();
    project.runner.preview(asked.call.as_ref().unwrap(), &folder).unwrap();
    asked.state = State::Asking;
    answer(std::slice::from_mut(&mut asked), Answer::Deny, &mut Approvals::default(), Some(&folder), &mut project.runner);
    // The user changes the file, and lets the next change run without a question.
    std::fs::write(folder.join("a.txt"), "by hand\n").unwrap();
    project.good("write_file", &arguments);
    assert_eq!(project.read("a.txt"), "new\n");
}
