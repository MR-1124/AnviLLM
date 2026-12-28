//! Paths in the arguments of compilers.

use super::*;

fn check(words: &[&str]) -> Result<(), String> {
    rules::check(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>())
}

#[test]
fn a_path_right_behind_an_option_is_seen() {
    for words in [
        &["clang", "-MJ/x", "a.c"][..],
        &["clang", "-MJC:x", "a.c"],
        &["clang", "-include-pch/x", "a.c"],
        &["clang", "-ivfsoverlay/x", "a.c"],
        &["clang", "-iprefix/x", "a.c"],
        &["clang", "-isystem-after/x", "a.c"],
        &["clang", "-iwithprefix/x", "a.c"],
        &["clang", "-unknown/x", "a.c"],
        &["gcc", "-Wp,-MD/x", "a.c"],
        &["gcc", "-Wa,-o/x", "a.c"],
        &["cl", "-Fo/x", "a.c"],
        &["cl", "-FI\\x", "a.c"],
        &["cl", "/FoC:x", "a.c"],
        &["cl", "-external:I/x", "a.c"],
        &["cl", "/Fe:/x", "a.c"],
        &["cl", "-I/x", "a.c"],
        &["cl", "/IC:\\x", "a.c"],
        &["cl", "-Tc/x"],
    ] {
        assert!(check(words).is_err(), "{words:?}");
    }
}

#[test]
fn usual_commands_still_run() {
    for words in [
        &["gcc", "-Isrc/include", "-Llib/x", "-osub/a.exe", "-c", "src/a.c"][..],
        &["gcc", "-MMD", "-MFout/a.d", "-isystemlib/include", "-includesrc/all.h", "-DNAME=a/b", "a.c"],
        &["gcc", "-ffile-prefix-map=src/a=b", "-fsanitize=address,undefined", "-march=native", "a.c"],
        &["gcc", "-Wa,-adhln=out/a.s", "-Wextra", "-Wno-unused", "-l:x.a", "a.c", "-o", "nul"],
        &["clang", "-MJout/a.json", "--target=x86_64-pc-windows-msvc", "-fcolor-diagnostics", "a.c"],
        &["clang", "--sysroot=lib/sys", "-", "a.c"],
        &["rustc", "-Lnative=lib/x", "-Aclippy::all", "-Copt-level=3", "--out-dir", "out/x", "--emit=obj=out/a.o", "a.rs"],
        &["cl", "/Iinclude", "-Isrc/include", "-Foout/a.obj", "/Fe:a.exe", "-Fd:out/a.pdb", "/std:c++20", "/W4", "/O2", "a.c"],
        &["cargo", "test", "-p", "x", "--features", "a/b", "--manifest-path", "sub/Cargo.toml", "--", "some/name"],
        &["cargo", "run", "--", "-input/x"],
    ] {
        assert_eq!(check(words), Ok(()), "{words:?}");
    }
}

/// `up` leads out of the project, `in` to another folder of it.
#[cfg(any(unix, windows))]
fn project_with_links() -> Project {
    let project = Project::new(&[("src/a.rs", "fn main() {}\n"), ("a.rs", "fn main() {}\n")]);
    for (name, target) in [("up", project.around.clone()), ("in", project.folder.join("src"))] {
        let link = project.folder.join(name);
        #[cfg(unix)]
        std::os::unix::fs::symlink(target, link).unwrap();
        #[cfg(windows)]
        windows_links::junction(&link, &target);
    }
    project
}

#[test]
fn compilers_do_not_follow_links_out() {
    let mut project = project_with_links();
    for argv in [
        r#"["rustc", "-o", "up/x.exe", "a.rs"]"#,
        r#"["rustc", "-oup/x.exe", "a.rs"]"#,
        r#"["rustc", "-Ooup/x.exe", "a.rs"]"#,
        r#"["rustc", "-OL", "up", "a.rs"]"#,
        r#"["rustc", "--out-dir=up", "a.rs"]"#,
        r#"["rustc", "--emit=obj=up/new/x.o", "a.rs"]"#,
        r#"["rustc", "up/secret.txt"]"#,
        r#"["rustc", ".\\up\\secret.txt"]"#,
        r#"["cargo", "build", "--target-dir", "up"]"#,
        r#"["cargo", "new", "up/x"]"#,
    ] {
        assert!(project.bad("run_command", &[("argv", argv)]).contains("a link in it leads out"), "{argv}");
    }
    let from_sub = [("argv", r#"["rustc", "-o", "x", "a.rs"]"#), ("cwd", "in")];
    project.good("run_command", &from_sub);
    project.good("run_command", &[("argv", r#"["rustc", "in/a.rs", "-o", "in/y"]"#)]);
    assert!(project.folder.join("src/x").exists() && project.folder.join("src/y").exists());
    assert_eq!(std::fs::read_dir(&project.around).unwrap().count(), 2, "the project and the secret");
}

#[test]
fn a_link_named_like_a_command_or_a_package_is_no_path() {
    let project = project_with_links();
    let root = project.folder.canonicalize().unwrap();
    let led_out = |words: &[&str]| {
        let words: Vec<_> = words.iter().map(|word| word.to_string()).collect();
        crate::tools::real::inside::led_out("cargo", &words, &root, &root).map(str::to_owned)
    };
    assert_eq!(led_out(&["--color", "never", "build", "-p", "up"]), None);
    assert_eq!(led_out(&["up", "--release"]), None, "as if there were a command of this name");
    assert_eq!(led_out(&["build", "--manifest-path", "up/Cargo.toml"]).as_deref(), Some("up/Cargo.toml"));
}

#[test]
fn a_link_right_behind_an_option_of_cl_is_followed() {
    let project = project_with_links();
    let root = project.folder.canonicalize().unwrap();
    for argument in ["/Tcup/x.c", "-Tpup/x.cpp"] {
        assert!(crate::tools::real::inside::led_out("cl", &[argument.to_owned()], &root, &root).is_some(), "{argument}");
    }
    assert_eq!(crate::tools::real::inside::led_out("cl", &["/Tcin/x.c".to_owned()], &root, &root), None);
}
