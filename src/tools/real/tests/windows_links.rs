//! Links on Windows. Junctions need no special rights, so a project can easily hold one.

use super::*;

/// A junction at `link` that leads to `target`.
pub fn junction(link: &Path, target: &Path) {
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .args([link, target])
        .output()
        .unwrap();
    assert!(made.status.success(), "{}", String::from_utf8_lossy(&made.stderr));
}

#[test]
fn junctions_lead_nowhere_outside() {
    let mut project = Project::new(&[("a.txt", "one\n"), (".git/config", "x\n")]);
    junction(&project.folder.join("up"), &project.around);
    junction(&project.folder.join("docs"), &project.folder.join(".git"));

    for path in ["up/secret.txt", "up\\secret.txt", "UP/secret.txt", "../secret.txt"] {
        assert!(project.bad("read_file", &[("path", path)]).contains("out of the project"), "{path}");
        let write = [("path", path), ("content", "x"), ("mode", "replace")];
        assert!(project.bad("write_file", &write).contains("out of the project"), "{path}");
        let edit = [("path", path), ("old_string", "secret"), ("new_string", "x")];
        assert!(project.bad("edit_file", &edit).contains("out of the project"), "{path}");
    }
    assert!(project.bad("list_dir", &[("path", "up")]).contains("out of the project"));
    assert!(project.bad("search_file", &[("pattern", "s"), ("path", "up")]).contains("out of the project"));
    assert!(!project.run("write_file", &[("path", "up/new.txt"), ("content", "x")]).worked);
    let command = [("argv", r#"["rustc", "--version"]"#), ("cwd", "up")];
    assert!(project.bad("run_command", &command).contains("out of the project"));
    assert!(!project.around.join("new.txt").exists());

    // A link inside the project can't hide that a sensitive file is changed.
    let write = [("path", "docs/config"), ("content", "y"), ("mode", "replace")];
    assert!(project.bad("write_file", &write).contains(".git/config"));
    // Searching everything does not follow the links.
    assert!(project.good("search_file", &[("pattern", "secret")]).starts_with("Nothing found"));
    assert_eq!(std::fs::read_to_string(project.around.join("secret.txt")).unwrap(), "secret\n");
}
