//! Made-up chats and replies. AnviLLM's engine would take this module's place.

use crate::demo;

pub struct Reply {
    pub thinking: &'static str,
    /// Everything after the thinking, with tool calls as the model writes them.
    pub text: &'static str,
    /// What the model says once its calls have ended.
    pub next: Option<&'static Next>,
}

pub struct Next {
    pub worked: &'static Reply,
    /// The user did not allow a call.
    pub denied: &'static Reply,
}

pub struct Sample {
    pub title: &'static str,
    pub project: Option<usize>,
    pub turns: &'static [(&'static str, Reply)],
}

const WINDOW: Reply = Reply {
    thinking: "They want to know what this window can do. Keep it short and show each text style once, including a code block.",
    text: "This is a **working mock-up** of an AnviLLM window. The replies are written in advance, but everything around them is real.\n\n## Things to try\n\n- Drag with the mouse from *this list* up into your own message. The selection crosses messages, and `Ctrl+C` copies it.\n- Ask it to *fix the failing test* or to *write a readme*, and say *thanks* afterwards. The tools work on made-up files, nothing on your computer is touched.\n- `Shift+Tab` switches between Default, Auto and YOLO.\n- Press `Ctrl+B` and send another message to watch the experts fire.\n- Drag the top bar to the edge of the screen, or double-click it.\n\nCode gets its own card with a copy button:\n\n```rust\n/// Tokens per second for one reply.\nfn speed(tokens: u32, seconds: f32) -> f32 {\n    if seconds <= 0.0 {\n        return 0.0; // nothing decoded yet\n    }\n    tokens as f32 / seconds\n}\n```\n\nThe text is laid out once and only the lines on screen are kept, so long chats stay cheap.",
    next: None,
};

const CODE: Reply = Reply {
    thinking: "A small, complete example is best here. Count words, sort by count, print the top ones. Mention how ties are handled.",
    text: "Here is a small program that counts the words in a file and prints the ten most common ones:\n\n```rust\nuse std::collections::HashMap;\n\nfn main() -> std::io::Result<()> {\n    let path = std::env::args().nth(1).expect(\"usage: words FILE\");\n    let text = std::fs::read_to_string(path)?.to_lowercase();\n\n    let mut counts: HashMap<&str, usize> = HashMap::new();\n    for word in text.split(|c: char| !c.is_alphanumeric()) {\n        if !word.is_empty() {\n            *counts.entry(word).or_default() += 1;\n        }\n    }\n\n    let mut words: Vec<_> = counts.into_iter().collect();\n    // Most common first, then alphabetically.\n    words.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(b.0)));\n    for (word, count) in words.iter().take(10) {\n        println!(\"{count:>6}  {word}\");\n    }\n    Ok(())\n}\n```\n\nThree details worth knowing:\n\n1. `split` borrows from `text`, so no word is copied.\n2. `or_default` starts a new word at zero before adding one.\n3. The second sort key keeps the order **stable between runs**, because a `HashMap` has no fixed order.",
    next: None,
};

const STORY: Reply = Reply {
    thinking: "A short scene, quiet tone. A lighthouse, one odd detail, and an ending that turns it.",
    text: "The lighthouse had been dark for eleven years when the lamp came on by itself.\n\nMarta saw it from the kitchen window, one slow sweep across the water, then another. She put down her cup. The key still hung on its nail by the door, green with salt, and nobody else had one.\n\nOn the stairs she counted, as her father had taught her. *Ninety-one, ninety-two.* At the top the great lens was turning without a sound, and in the dust on the floor there was a single line of footprints. They led from the lamp to the glass, and stopped.\n\nShe stood where they ended and looked out. Far off, where the chart showed only deep water, a second light was **answering**.",
    next: None,
};

const EXPERTS: Reply = Reply {
    thinking: "Explain mixture of experts simply and tie it to the brain picture.",
    text: "Think of each layer as a room with 256 specialists. For every word piece, a small router picks the 8 that fit best, and only those do any work. The rest stay asleep.\n\n## What the brain shows\n\n- Every dot is one expert in one layer, always in the same place.\n- A dot flashes **only when the model uses that expert**.\n- Blue means the expert was already on the graphics card. **White** means it had to be copied there first, which costs time.\n- The first layer sits at the back and the last at the front, so activity travels forward.\n\nClick a glowing dot, or press `↑` and `↓`, to see which expert it is.",
    next: None,
};

pub const PROJECTS: &[&str] = &["AnviLLM", "Rust learning", "Short stories"];

pub const SAMPLES: &[Sample] = &[
    Sample {
        title: "Welcome to the prototype",
        project: None,
        turns: &[("What can this window do?", WINDOW)],
    },
    Sample {
        title: "How experts work",
        project: Some(0),
        turns: &[("Can you explain mixture of experts like I'm new to it?", EXPERTS)],
    },
    Sample {
        title: "Ideas for the window",
        project: Some(0),
        turns: &[("What should the window be able to do?", WINDOW)],
    },
    Sample {
        title: "Count words in a file",
        project: Some(1),
        turns: &[("Write a Rust program that counts the most common words in a file.", CODE)],
    },
    Sample {
        title: "The lighthouse",
        project: Some(2),
        turns: &[("Write a short, quiet scene about a lighthouse.", STORY)],
    },
    Sample {
        title: "Mixture of experts, again",
        project: None,
        turns: &[("Which experts light up when the model thinks?", EXPERTS)],
    },
    Sample {
        title: "Sorting a HashMap by value",
        project: None,
        turns: &[("How do I sort the words by how common they are?", CODE)],
    },
    Sample {
        title: "A story before bed",
        project: None,
        turns: &[("Tell me something calm.", STORY)],
    },
];

/// The question for `LONG_THOUGHT`.
pub const THINK_LONG: &str = "Think about this for a while";

macro_rules! thought {
    ($($again:tt)*) => {
        concat!($(stringify!($again), ". The router looks at every word piece and picks the experts that fit \
            best for it. Most of them rest, and that is why so large a model can run on a small computer. \
            Which of them is busy says something about the text, but not in words that anyone chose.\n"),*)
    };
}

/// Longer than a measurement takes.
const LONG_THOUGHT: Reply = Reply {
    thinking: thought!(1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30),
    text: "That took a while.",
    next: None,
};

/// Pick a prepared reply that fits the message, or the next one in turn.
pub fn reply_to(message: &str, turn: usize) -> &'static Reply {
    if message == THINK_LONG {
        return &LONG_THOUGHT;
    }
    let message = message.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| message.contains(word));
    if has(&["fix", "test", "bug", "tool"]) {
        &demo::FIX
    } else if has(&["readme"]) {
        &demo::WRITE
    } else if has(&["broken"]) {
        &demo::BROKEN
    } else if has(&["thanks", "thank you", "tack"]) {
        &demo::THANKS
    } else if has(&["code", "rust", "program", "function", "kod"]) {
        &CODE
    } else if has(&["expert", "brain", "neuron", "moe", "hjärna"]) {
        &EXPERTS
    } else if has(&["story", "scene", "write", "berätt"]) {
        &STORY
    } else {
        [&EXPERTS, &CODE, &STORY, &WINDOW][turn % 4]
    }
}
