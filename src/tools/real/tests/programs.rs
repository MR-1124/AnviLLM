//! Commands and checks.

use super::*;

#[test]
fn only_harmless_commands_may_run() {
    let ok = |words: &[&str]| rules::check(&words.iter().map(|word| word.to_string()).collect::<Vec<_>>());
    for words in [
        &["cargo", "test"][..],
        &["cargo", "--color", "never", "build", "--release"],
        &["cargo", "+nightly", "check", "--manifest-path", "sub/Cargo.toml"],
        &["rustc", "--crate-type", "lib", "src/a.rs", "-o", "out/a"],
        &["rustc", "-gCopt-level=2", "-Oa", "-V"],
        &["cargo", "-vv", "test", "-qp", "x"],
        &["gcc", "-O2", "-Wall", "-o", "a.exe", "a.c", "-lm"],
        &["cl.exe", "/O2", "/Fe:a.exe", "a.c"],
        &["cl", "/nologo", "/W4", "/EHsc", "/std:c++20", "/bigobj", "/Zi", "/MD", "a.cpp"],
        &["cl", "-O2", "-DNAME=1", "/analyze", "/Iinclude", "-c", "a.c"],
        &["clang", "-std=c++20", "-g", "-Iinclude", "-pedantic", "-pthread", "-c", "a.cpp"],
    ] {
        assert_eq!(ok(words), Ok(()), "{words:?}");
    }
    for words in [
        &["cmd", "/C", "dir"][..],
        &["powershell", "x"],
        &["python", "a.py"],
        &["./cargo", "test"],
        &["C:\\x\\cargo.exe", "test"],
        &["cargo", "install", "x"],
        &["cargo", "--color", "never", "publish"],
        &["cargo", "-C", "sub", "build"],
        &["cargo", "watch"],
        &["rustc", "a\u{202E}sr.b"],
        &["cargo", "build", "--config", "x"],
        &["cargo", "build", "-Zunstable"],
        &["cargo", "build", "--manifest-path", "../Cargo.toml"],
        &["cargo", "build", "--target-dir=C:\\x"],
        &["rustc", "-Clinker=x", "a.rs"],
        &["rustc", "-C", "linker=x", "a.rs"],
        &["rustc", "-OClinker=./evil", "a.rs"],
        &["rustc", "-gOC", "linker=x", "a.rs"],
        &["cargo", "build", "-qZunstable"],
        &["rustc", "--codegen=link-arg=x", "a.rs"],
        &["rustc", "--codegen", "link-arg=x", "a.rs"],
        &["rustc", "--crate-type", "proc-macro", "a.rs"],
        &["rustc", "--crate-type=cdylib", "a.rs"],
        &["rustc", "--extern", "n=x", "a.rs"],
        &["rustc", "--emit=link=../x", "a.rs"],
        &["gcc", "@words"],
        &["gcc", "-B.", "a.c"],
        &["gcc", "-o/x", "a.c"],
        &["gcc", "-o../x", "a.c"],
        &["gcc", "-oC:x", "a.c"],
        &["gcc", "-MF/abs", "a.c"],
        &["gcc", "-Wp,-MD,/abs", "a.c"],
        &["gcc", "-I/usr/include", "a.c"],
        &["gcc", "-fplugin=x", "a.c"],
        &["gcc", "-Wl,x", "a.c"],
        &["gcc", "-specs", "x", "a.c"],
        &["gcc", "~/a.c"],
        &["cl", "/Fe:C:\\x.exe", "a.c"],
        &["cl", "/usr/a.c"],
        &["cl", "a.c", "/link", "x"],
        &["cl", "a.c", "-link", "x"],
        &["cl", "/LD", "a.c"],
        &["CL.EXE", "-LDd", "a.c"],
        &["cl", "/LN", "a.c"],
        &["cl", "/analyze:plugin", "x.dll", "a.c"],
        &["cl", "-analyze:pluginx.dll", "a.c"],
        &["cl", "/B1x.dll", "a.c"],
        &["cl", "/B2", "x.dll", "a.c"],
        &["cl", "-Bxx.dll", "a.c"],
        &["cl", "@words"],
        &["clang", "-plugin", "x", "a.c"],
        &["clang", "-add-plugin", "x", "a.c"],
        &["clang", "-ccc-gcc-name", "x", "a.c"],
        &["clang", "--driver-mode=cl", "a.c"],
        &["gcc", "--specs=x", "a.c"],
        &["gcc", "--prefix=sub", "a.c"],
        &["gcc", "--shared", "a.c"],
        &["gcc", "--for-linker=x", "a.c"],
        &["gcc", "\\\\server\\a.c"],
    ] {
        assert!(ok(words).is_err(), "{words:?}");
    }
    assert!(ok(&["rustc", &"a".repeat(600)]).is_err());
}

#[test]
fn runs_a_compiler_and_reports_errors() {
    let mut project = Project::new(&[("good.rs", "fn main() {}\n"), ("sub/bad.rs", "fn main() { x }\n")]);
    let good = project.good("run_command", &[("argv", "[\"rustc\", \"good.rs\"]")]);
    assert_eq!(good, "Exit code 0.\nIt printed nothing.");
    let bad = project.bad("run_command", &[("argv", "[\"rustc\", \"bad.rs\"]"), ("cwd", "sub")]);
    assert!(bad.starts_with("Exit code 1.") && bad.contains("cannot find value `x`"), "{bad}");
    assert!(project.bad("run_command", &[("argv", "[\"rustc\", \"--version\"]"), ("cwd", "no")]).contains("no"));
}

#[cfg(unix)]
#[test]
fn a_stopped_program_takes_its_children_with_it() {
    let project = Project::new(&[]);
    let script = "sleep 30 & echo $!; echo $SECRET_FOR_TEST; wait";
    std::env::set_var("SECRET_FOR_TEST", "secret");
    let words = ["-c".to_owned(), script.to_owned()];
    let started = std::time::Instant::now();
    let run = |most| process::run(Path::new("/bin/sh"), &words, &project.folder, most, &AtomicBool::new(false));
    let finished = run(Duration::from_millis(300)).unwrap();
    assert!(finished.too_slow && finished.code.is_none());
    assert!(started.elapsed() < Duration::from_secs(5));
    let child = finished.output.trim();
    assert!(child.chars().all(|c| c.is_ascii_digit()), "a secret got through: {child}");
    std::thread::sleep(Duration::from_millis(100));
    let state = std::fs::read_to_string(format!("/proc/{child}/stat")).unwrap_or_default();
    assert!(state.is_empty() || state.contains(") Z"), "still running: {state}");
}

#[test]
fn checks_files_without_running_them() {
    let mut project = Project::new(&[
        ("good.json", "{\"a\": 1}"),
        ("bad.json", "{\"a\": }"),
        ("good.py", "open('ran.txt', 'w')\n"),
        ("bad.py", "x = 1\ndef f(:\n"),
        ("good.js", "require('fs').writeFileSync('ran.txt', '')\n"),
        ("bad.html", "<html>\n<script type=\"application/json\">nope(</script>\n<script>\nlet a = ;\n</script>\n"),
    ]);
    project.good("verify_file", &[("path", "good.json")]);
    assert!(project.bad("verify_file", &[("path", "bad.json")]).contains("line 1 column 7"));
    // Windows has a placeholder instead of Python until someone installs it.
    if ["python", "python3"].iter().any(|name| process::find(name, &project.folder).is_ok()) {
        project.good("verify_file", &[("path", "good.py")]);
        assert!(project.bad("verify_file", &[("path", "bad.py")]).contains("bad.py\", line 2"));
    } else {
        assert!(project.bad("verify_file", &[("path", "good.py")]).contains("not installed"));
    }
    project.good("verify_file", &[("path", "good.js")]);
    let page = project.bad("verify_file", &[("path", "bad.html")]);
    assert!(page.contains("bad.html:4"), "{page}");
    assert!(!project.folder.join("ran.txt").exists());
}

#[cfg(windows)]
#[test]
fn a_slow_program_is_ended_and_a_quick_one_is_read() {
    let project = Project::new(&[]);
    let shell = PathBuf::from(std::env::var_os("COMSPEC").unwrap());
    let run = |script: &str| {
        let words = ["/C".to_owned(), script.to_owned()];
        let most = Duration::from_secs(3);
        process::run(&shell, &words, &project.folder, most, &AtomicBool::new(false)).unwrap()
    };
    let quick = run("echo hello& exit 3");
    assert_eq!((quick.code, quick.output.trim()), (Some(3), "hello"));
    let started = std::time::Instant::now();
    let slow = run("ping -n 60 127.0.0.1");
    assert!(slow.too_slow && started.elapsed() < Duration::from_secs(20));
}
