//! Prepared replies that use tools. They are written exactly as the model writes them, so the
//! window reads the calls the same way it will with the real engine.

use crate::script::{Next, Reply};

const fn end(text: &'static str) -> Reply {
    Reply { thinking: "", text, next: None }
}

const FIXED: Reply = end("The test passes now. `speed` divided by zero when no time had passed, and that gives infinity instead of `0.0`. It checks for that first.");

const NOT_TESTED: Reply = end("The change is saved, but I haven't run the test. You can do it yourself with `cargo test`.");

const NOT_FIXED: Reply = end("Then I'll leave the file as it is. The problem is that `speed` divides by zero when no time has passed. This line at the top of the function would fix it:\n\n```rust\nif seconds <= 0.0 { return 0.0; }\n```");

const TEST: Reply = Reply {
    thinking: "Now run the test again.",
    text: "<tool_call>\n<function=run_command>\n<parameter=argv>\n[\"cargo\", \"test\"]\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next { worked: &FIXED, denied: &NOT_TESTED }),
};

const EDIT: Reply = Reply {
    thinking: "The function divides by zero when seconds is 0. Return early.",
    text: "Found it: `speed` divides by zero when no time has passed.\n\n<tool_call>\n<function=edit_file>\n<parameter=path>\nsrc/speed.rs\n</parameter>\n<parameter=old_string>\n    tokens as f32 / seconds\n</parameter>\n<parameter=new_string>\n    if seconds <= 0.0 {\n        return 0.0; // nothing decoded yet\n    }\n    tokens as f32 / seconds\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next { worked: &TEST, denied: &NOT_FIXED }),
};

const CANT_LOOK: Reply = end("Without looking at the project I can't tell why the test fails. You can paste the test and its error here instead.");

pub const FIX: Reply = Reply {
    thinking: "Look at the project first, then the failing function.",
    text: "I'll look at the code first.\n\n<tool_call>\n<function=list_dir>\n<parameter=path>\n.\n</parameter>\n</function>\n</tool_call>\n<tool_call>\n<function=search_file>\n<parameter=pattern>\nspeed(\n</parameter>\n</function>\n</tool_call>\n<tool_call>\n<function=read_file>\n<parameter=path>\nsrc/speed.rs\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next { worked: &EDIT, denied: &CANT_LOOK }),
};

const WRITTEN: Reply = end("The new readme says what the program does, how to run it and how to test it.");

pub const WRITE: Reply = Reply {
    thinking: "Replace the short readme with one that shows how to run the program.",
    text: "I'll write a better one.\n\n<tool_call>\n<function=write_file>\n<parameter=path>\nREADME.md\n</parameter>\n<parameter=content>\n# speedtest\n\nMeasures how many tokens per second a model writes.\n\n## Run it\n\n    cargo run --release\n\n## Test it\n\n    cargo test\n\nNo time measured means no speed, so `speed` returns 0 then.\n</parameter>\n<parameter=mode>\nreplace\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next { worked: &WRITTEN, denied: &end("No problem, the readme stays as it was.") }),
};

const REPAIRED: Reply = Reply {
    thinking: "The path was missing. Send it again.",
    text: "<tool_call>\n<function=read_file>\n<parameter=path>\nREADME.md\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next {
        worked: &end("My first call was missing the file name. The window told me what was wrong, and the second one worked."),
        denied: &end("All right, I won't read it."),
    }),
};

pub const BROKEN: Reply = Reply {
    thinking: "",
    text: "<tool_call>\n<function=read_file>\n<parameter=limit>\n20\n</parameter>\n</function>\n</tool_call>",
    next: Some(&Next { worked: &REPAIRED, denied: &REPAIRED }),
};

pub const PICTURE: Reply = end("Your picture has arrived and is saved with this chat. This is a prepared answer, so I can't look at it yet. The real model can.");

pub const THANKS: Reply = Reply {
    thinking: "",
    text: "<tool_call>\n<function=react>\n<parameter=emoji>\n🎉\n</parameter>\n</function>\n</tool_call>\nGlad it helped! Tell me when you want to go on.",
    next: None,
};
