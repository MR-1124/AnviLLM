use super::*;

fn call(name: &str, arguments: &[(&str, &str)]) -> String {
    let arguments: String = arguments
        .iter()
        .map(|(key, value)| format!("<parameter={key}>\n{value}\n</parameter>\n"))
        .collect();
    format!("<tool_call>\n<function={name}>\n{arguments}</function>\n</tool_call>")
}

fn activity(name: &str, arguments: &[(&str, &str)]) -> Activity {
    let mut reply = parse(&call(name, arguments), true);
    Activity::new(reply.calls.remove(0))
}

/// Run until every call has ended or one asks.
fn run(calls: &mut [Activity], approvals: &mut Approvals, runner: &mut SimulatedRunner) -> Progress {
    loop {
        match advance(calls, approvals, Some(Path::new("p")), runner) {
            Progress::Working => std::thread::sleep(std::time::Duration::from_millis(20)),
            end => return end,
        }
    }
}

#[test]
fn reads_text_and_several_calls() {
    let source = format!(
        "I'll look.\n\n{}\n{}",
        call("list_dir", &[("path", ".")]),
        call("read_file", &[("path", "src/main.rs"), ("limit", "20")]),
    );
    let reply = parse(&source, true);
    assert_eq!(reply.text, "I'll look.");
    let calls: Vec<_> = reply.calls.into_iter().map(Result::unwrap).collect();
    assert_eq!(calls.len(), 2);
    assert_eq!(calls[1].get("limit"), Some("20"));
}

#[test]
fn values_keep_their_lines_and_may_contain_tags() {
    let text = "\n  indented\n</parameter>\nnot the end\n<tool_call>\n";
    let source = call("write_file", &[("path", "a.md"), ("content", text)]);
    let reply = parse(&source, true);
    assert_eq!(reply.calls[0].as_ref().unwrap().get("content"), Some(text));
}

/// Nothing of a call may flash up as text while it is being written.
#[test]
fn a_half_written_call_never_shows_as_text() {
    let source = format!("Text.\n\n{}\nAfter.", call("list_dir", &[("path", ".")]));
    for (end, _) in source.char_indices() {
        let reply = parse(&source[..end], false);
        assert!(!reply.text.contains('<'), "{:?}", reply.text);
        assert!(reply.calls.iter().all(Result::is_ok));
    }
    assert_eq!(parse(&source, true).text, "Text.\n\nAfter.");
}

#[test]
fn talk_about_calls_is_not_a_call() {
    let source = "Write `<tool_call>` first:\n\n```\n<tool_call>\n```\nThat's all.";
    let reply = parse(source, true);
    assert!(reply.calls.is_empty());
    assert_eq!(reply.text, source);
}

/// The same call as the model writes it when it forgets `<tool_call>`.
fn bare(name: &str, arguments: &[(&str, &str)]) -> String {
    call(name, arguments).replace("<tool_call>\n", "").replace("\n</tool_call>", "")
}

#[test]
fn calls_without_their_outer_tag_count_at_the_end() {
    let content = "a\n</parameter>\n</function>\nb";
    let write = bare("write_file", &[("path", "a.md"), ("content", content)]);
    let source = format!("I'll do it.\n\n{}\n{write}", bare("list_dir", &[("path", ".")]));
    for source in [source.clone(), format!("{source}\n</tool_call>\n")] {
        let reply = parse(&source, true);
        assert_eq!((reply.text.as_str(), reply.calls.len()), ("I'll do it.", 2));
        assert_eq!(reply.calls[1].as_ref().unwrap().get("content"), Some(content));
    }
    for (end, _) in source.char_indices() {
        let reply = parse(&source[..end], false);
        assert!(!reply.text.contains('<') && reply.calls.is_empty(), "{:?}", reply.text);
    }
    // They ask like any other call.
    let mut calls: Vec<_> = parse(&source, true).calls.into_iter().map(Activity::new).collect();
    let progress = run(&mut calls, &mut Approvals::default(), &mut SimulatedRunner::new());
    assert!(progress == Progress::Asking);
}

#[test]
fn text_that_looks_like_a_bare_call_stays_text() {
    let read = bare("read_file", &[("path", "a.md")]);
    let unfinished = read.replace("</function>", "");
    for source in [
        format!("{read}\nThat is how a call looks."),
        format!("Like this: {read}"),
        format!("```\n{read}\n```"),
        format!("    {}", read.replace('\n', "\n    ")),
        bare("no_such_tool", &[("path", "a.md")]),
        unfinished,
    ] {
        let reply = parse(&source, true);
        assert!(reply.calls.is_empty(), "{source}");
        assert_eq!(reply.text, source);
    }
}

#[test]
fn broken_calls_tell_the_model_what_to_change() {
    let message = |source: &str| {
        let calls = parse(source, true).calls;
        assert_eq!(calls.len(), 1, "{source}");
        calls[0].as_ref().err().map(|broken| broken.0.clone()).expect(source)
    };
    assert!(message(&call("read_file", &[("limit", "2")])).contains("needs path"));
    assert!(message(&call("delete_file", &[("path", "a")])).contains("no tool delete_file"));
    assert!(message(&call("list_dir", &[("path", "."), ("all", "1")])).contains("parameter all"));
    assert!(message(&call("run_command", &[("argv", "cargo test")])).contains("argv"));
    for second in ["path", "path ", "path as=json"] {
        assert!(message(&call("read_file", &[("path", "a"), (second, "\"b\"")])).contains("two values for path"), "{second}");
    }
    assert!(message(&call("react", &[("emoji", "great")])).contains("one emoji"));
    assert!(message("<tool_call>\n<function=read_file>\n<parameter=path>\nsr").contains("cut off"));
    assert!(message("<tool_call>\n{\"name\": \"x\"}\n</tool_call>").contains("<function=name>"));
}

#[test]
fn a_call_after_code_counts() {
    let read = call("read_file", &[("path", "a.rs")]);
    for before in ["```cargo test``` ran.\n", "```\ncode\n```\n", "So:\n```\ncode that never ends\n", "````\n```\n````\n"] {
        let reply = parse(&format!("{before}{read}"), true);
        assert_eq!((reply.calls.len(), reply.text.contains("tool_call")), (1, false), "{before}");
    }
    let two = parse(&format!("```\ncode\n{read}\n{read}"), true);
    assert_eq!(two.calls.len(), 2);
    // An example stays an example, and so does one that goes on after it.
    for example in [format!("```\n{read}\n```"), format!("````\n```\n{read}\n```\n````"), format!("```\n{read}\nmore")] {
        assert_eq!(parse(&example, true).calls.len(), 0, "{example}");
    }
    assert_eq!(parse(&format!("```\n{read}"), false).calls.len(), 0, "the end may still come");
}

#[test]
fn each_mode_asks_for_the_right_calls() {
    let ask = |mode, name: &str, arguments: &[(&str, &str)]| {
        let mut approvals = Approvals::default();
        approvals.mode = mode;
        !approvals.may_run(activity(name, arguments).call.as_ref().unwrap())
    };
    let edit = |path| [("path", path), ("old_string", "a"), ("new_string", "b")];
    assert!(ask(Mode::Default, "read_file", &[("path", "README.md")]));
    assert!(!ask(Mode::Default, "react", &[("emoji", "👍")]));
    assert!(!ask(Mode::Auto, "read_file", &[("path", "README.md")]));
    assert!(!ask(Mode::Auto, "edit_file", &edit("src/main.rs")));
    for risky in ["Cargo.toml", "src\\BUILD.rs", "./.cargo/config.toml", "x/.git/hooks/a", ".vscode/tasks.json", ".vscode/./tasks.json", "x\\.VSCODE//tasks.json"] {
        assert!(ask(Mode::Auto, "edit_file", &edit(risky)), "{risky}");
    }
    assert!(ask(Mode::Auto, "run_command", &[("argv", "[\"cargo\", \"test\"]")]));
    // Two calls of rustc are enough to run code: one builds a macro, the next one uses it.
    let compile = [("argv", "[\"rustc\", \"-L\", \".\", \"use.rs\"]")];
    assert!(ask(Mode::Auto, "run_command", &compile) && !ask(Mode::Yolo, "run_command", &compile));
    let mut approvals = Approvals::default();
    approvals.mode = Mode::Auto;
    let call = activity("run_command", &compile).call.unwrap();
    approvals.allow_for_chat(&call);
    assert!(!approvals.may_run(&call), "rustc is looked at every time, like cargo");
    let call = activity("run_command", &[("argv", "[\"gcc\", \"-c\", \"a.c\"]")]).call.unwrap();
    approvals.allow_for_chat(&call);
    assert!(approvals.may_run(&call));
    for part in ["last", " last "] {
        assert!(ask(Mode::Auto, "write_file", &[("path", "a.txt"), ("content", "x"), ("part", part)]));
    }
    assert!(!ask(Mode::Yolo, "run_command", &[("argv", "[\"cargo\", \"test\"]")]));
}

#[test]
fn permission_for_the_chat_never_covers_changes_or_cargo() {
    let mut approvals = Approvals::default();
    let may_run_again = |approvals: &mut Approvals, name: &str, arguments: &[(&str, &str)]| {
        let mut calls = [activity(name, arguments), activity(name, arguments)];
        let mut runner = SimulatedRunner::new();
        assert_eq!(run(&mut calls, approvals, &mut runner), Progress::Asking);
        answer(&mut calls, Answer::AllowForChat, approvals, Some(Path::new("p")), &mut runner);
        run(&mut calls, approvals, &mut runner) == Progress::Finished
    };
    let add = [("path", "README.md"), ("content", "More."), ("mode", "append")];
    assert!(may_run_again(&mut approvals, "list_dir", &[("path", ".")]));
    assert!(!may_run_again(&mut approvals, "write_file", &add));
    assert!(!may_run_again(&mut approvals, "run_command", &[("argv", "[\"cargo\", \"test\"]")]));
    let read = activity("read_file", &[("path", "README.md")]);
    assert!(approvals.may_run(read.call.as_ref().unwrap()), "one answer covers all reading");
    let others: [(&str, &[(&str, &str)]); 2] = [("verify_file", &[("path", "a.py")]), ("run_command", &[("argv", "[\"git\", \"log\"]")])];
    for (name, arguments) in others {
        assert!(!approvals.may_run(activity(name, arguments).call.as_ref().unwrap()), "{name}");
    }
    approvals.forget();
    let mut calls = [activity("list_dir", &[("path", ".")])];
    assert_eq!(advance(&mut calls, &mut approvals, Some(Path::new("p")), &mut SimulatedRunner::new()), Progress::Asking);
}

#[test]
fn denied_and_stopped_calls_change_nothing() {
    let edit = [("path", "README.md"), ("old_string", "tokens"), ("new_string", "words")];
    let (mut approvals, mut runner) = (Approvals::default(), SimulatedRunner::new());
    let mut calls = [activity("edit_file", &edit), activity("list_dir", &[("path", ".")])];
    run(&mut calls, &mut approvals, &mut runner);
    assert!(!calls[0].changes.is_empty(), "the question shows the change");
    answer(&mut calls, Answer::Deny, &mut approvals, Some(Path::new("p")), &mut runner);
    assert_eq!(run(&mut calls, &mut approvals, &mut runner), Progress::Asking);
    stop(&mut calls, &mut runner);
    assert_eq!([calls[0].state, calls[1].state], [State::Denied, State::Stopped]);
    approvals.mode = Mode::Yolo;
    let mut read = [activity("read_file", &[("path", "README.md")])];
    run(&mut read, &mut approvals, &mut runner);
    assert!(read[0].result.contains("tokens per second"));
}

#[test]
fn the_question_shows_a_long_path_to_its_end() {
    let path = format!("{}/the-end.rs", "folder/".repeat(20));
    let mut calls = [activity("edit_file", &[("path", &path), ("old_string", "a"), ("new_string", "b")])];
    calls[0].state = State::Asking;
    assert_eq!(calls[0].label(), format!("AnviLLM wants to edit {path}"));
    calls[0].state = State::Done;
    assert!(calls[0].label().ends_with('…'), "a line in the chat stays short");
}

#[test]
fn a_lone_reaction_needs_no_further_answer() {
    let reaction = [activity("react", &[("emoji", "🎉")])];
    assert!(!needs_answer(&reaction, "Glad it helped!"));
    assert!(needs_answer(&reaction, " "));
    let both = [activity("react", &[("emoji", "🎉")]), activity("list_dir", &[("path", ".")])];
    assert!(needs_answer(&both, "Looking."));
}

#[test]
fn a_diff_rebuilds_both_versions() {
    let old = "a\nb\nc\nd\ne\nf\ng\nh\ni";
    let new = "a\nb\nc\nd\nE\nx\nf\ng\nh\ni";
    let lines = diff::compare(old, new);
    let texts = |change| -> Vec<_> {
        lines.iter().filter(|line| line.change == change).map(|line| line.text.as_str()).collect()
    };
    assert_eq!(texts(Change::Removed), ["e"]);
    assert_eq!(texts(Change::Added), ["E", "x"]);
    assert_eq!(texts(Change::Same), ["c", "d", "f", "g"]);
    assert!(diff::compare(old, old).is_empty());
    assert_eq!(diff::compare("", "one\ntwo").len(), 2);
}

#[test]
fn a_call_being_written_says_how_far_it_is() {
    let open = "\n<function=write_file>\n<parameter=path>\nsrc/a.rs\n</parameter>\n<parameter=content>\n";
    assert_eq!(describe(open, 0).unwrap(), "Writing src/a.rs");
    let long = format!("{open}{}", "line\n".repeat(40));
    assert_eq!(describe(&long, 0).unwrap(), "Writing src/a.rs · 40 lines");
    assert_eq!(describe(open, 240).unwrap(), "Writing src/a.rs · 240 lines");
    let command = "<function=run_command>\n<parameter=argv>\n[";
    assert_eq!(describe(command, 0).unwrap(), "Preparing to run");
    assert_eq!(describe("\n<function=react>\n<para", 0), None);
}

#[test]
fn nothing_runs_outside_the_folder_or_without_one() {
    let mut approvals = Approvals::default();
    approvals.mode = Mode::Yolo;
    let mut runner = SimulatedRunner::new();
    let mut calls = [activity("read_file", &[("path", "../secret.txt")])];
    assert_eq!(run(&mut calls, &mut approvals, &mut runner), Progress::Finished);
    assert_eq!(calls[0].state, State::Failed);
    let mut calls = [activity("read_file", &[("path", "README.md")])];
    assert_eq!(advance(&mut calls, &mut approvals, None, &mut runner), Progress::Finished);
    assert!(calls[0].result.contains("no folder"));
}

#[test]
fn after_a_picture_every_call_asks_except_in_yolo() {
    let read = activity("read_file", &[("path", "README.md")]);
    let call = read.call.as_ref().unwrap();
    let mut approvals = Approvals::default();
    approvals.mode = Mode::Auto;
    approvals.allow_for_chat(call);
    assert!(approvals.may_run(call));
    approvals.untrusted = true;
    assert!(!approvals.may_run(call));
    approvals.mode = Mode::Yolo;
    assert!(approvals.may_run(call));
}
