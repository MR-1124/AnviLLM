//! Twelve questions for the user to judge, the same for
//! whichever engine is built in. The answers go to the file named in `ANVILLM_QUALITY_OUT`. It
//! needs what `real_picture_limits.rs` needs.

use std::path::Path;
use std::thread::sleep;
use std::time::{Duration, Instant};

use super::real_limits::ready;
use super::{chosen, Connection, News};
use crate::effort::Effort;
use crate::pictures;
use crate::tools::{self, Activity, Answer, Approvals, Progress, RealRunner, State, ToolRunner};
use crate::transcript::Message;

const QUESTIONS: [&str; 12] = [
    "Anna, Bo, Cem, Dina and Eva stand in a queue. Anna is directly in front of Bo. Cem is neither first nor last. Eva is somewhere in front of Dina, and exactly one person stands between them. Dina is not last. In which order do they stand, from first to last?",
    "Pipe A fills an empty tank in 6 hours and pipe B in 4 hours. An open drain empties the full tank in 12 hours. Both pipes and the drain are open for the first hour, then the drain is closed. After how many hours and minutes in total is the tank full?",
    "How many four-digit numbers have four different digits whose sum is 10? Give the number and explain briefly.",
    "Write a JavaScript function `parseCsvLine(line)` for Node that returns the fields of one CSV line. Fields can be in double quotes, with commas inside and with \"\" for a quote. Only the code.",
    "Write a JavaScript function `evaluate(text)` for Node that calculates an expression with + - * / and parentheses, decimal numbers and a minus in front of a number or a parenthesis. It must not use eval or Function, and throws an Error for an invalid expression. Only the code.",
    "Write a complete Rust program without crates that reads all of standard input and prints the three most common words, one per line as `word count`. Words are runs of letters, compared in lower case. Equal counts are sorted by the word. Only the code.",
    "Förklara för en tioåring varför himlen är blå men solnedgången röd. Högst 120 ord.",
    "Skriv ett vänligt men bestämt mejl på svenska till en hyresvärd om att kylskåpet har varit trasigt i två veckor. Be om ett datum för reparationen. Högst 130 ord.",
    "Vad är skillnaden mellan \"de\", \"dem\" och \"dom\"? Ge en enkel regel och tre exempel på svenska.",
    "The program in this folder prints a wrong total. Find the mistake and repair it. Then say in two sentences what was wrong.",
    "Make a file summary.txt with one line for each text file in the folder notes: its name, a colon and what it is about in at most six words. Then tell me what you wrote.",
    "What program is this, what is it doing, and which numbers can you read in the picture? Answer in a short list.",
];

fn fill(folder: &Path) {
    let write = |name: &str, text: &str| std::fs::write(folder.join(name), text).unwrap();
    std::fs::create_dir_all(folder.join("notes")).unwrap();
    write("main.js", "const { total } = require('./cart');\nconst items = [{ price: 20, count: 3 }, { price: 5, count: 2 }];\n// Ten percent off from 50 crowns on.\nconsole.log(total(items)); // should be 63\n");
    write("cart.js", "function total(items) {\n  let sum = 0;\n  for (let i = 1; i < items.length; i++) {\n    sum += items[i].price * items[i].count;\n  }\n  return sum >= 50 ? sum * 0.9 : sum;\n}\nmodule.exports = { total };\n");
    write("notes/a.txt", "Water the tomatoes every second day. The basil needs less. Turn the pots on Sundays.\n");
    write("notes/b.txt", "The train to Lund leaves at 07:42 from track 3. Change in Hässleholm. Tickets are on the phone.\n");
    write("notes/c.txt", "Mix flour, water and salt. Let the dough rest overnight in the fridge. Bake at 230 degrees.\n");
    let screenshot = std::env::var_os("ANVILLM_TEST_PICTURE").expect("ANVILLM_TEST_PICTURE");
    std::fs::copy(screenshot, folder.join("window.png")).unwrap();
}

fn listen(model: &mut Connection, written: &mut usize) -> Message {
    let mut message = Message::default();
    loop {
        sleep(Duration::from_millis(20));
        for news in model.poll() {
            match news {
                News::Thinking(piece) => message.thinking += &piece,
                News::Text(piece) => message.source += &piece,
                News::Done(usage) => {
                    *written += usage.written;
                    return message;
                }
                News::Failed(problem) => panic!("{problem}"),
            }
        }
    }
}

/// Runs the tools of one answer. Everything is allowed: the folder was made for the test.
fn work(calls: &mut [Activity], folder: &Path, approvals: &mut Approvals, runner: &mut RealRunner) {
    loop {
        match tools::advance(calls, approvals, Some(folder), runner) {
            Progress::Working => sleep(Duration::from_millis(5)),
            Progress::Asking => {
                tools::answer(calls, Answer::Allow, approvals, Some(folder), runner);
            }
            Progress::Finished => return,
        }
    }
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn real_quality() {
    let out = std::env::var_os("ANVILLM_QUALITY_OUT").expect("ANVILLM_QUALITY_OUT");
    let mut model = Connection::open(chosen());
    ready(&model);
    let mut answers = Vec::new();
    for (at, question) in QUESTIONS.into_iter().enumerate() {
        let folder = std::env::temp_dir().join(format!("anvillm-quality-{}", crate::storage::new_id()));
        std::fs::create_dir_all(&folder).unwrap();
        fill(&folder);
        let mut chat = vec![Message::user(question)];
        if at == 11 {
            chat[0].pictures = vec![pictures::load(&folder, "window.png".to_owned())];
        }
        let (mut approvals, mut runner) = (Approvals::default(), RealRunner::default());
        runner.new_question();
        let (begin, mut written, mut steps, mut text) = (Instant::now(), 0, Vec::new(), String::new());
        model.start(&chat, &folder, Effort::High);
        for _ in 0..tools::Limit::Standard.rounds().unwrap() {
            let mut message = listen(&mut model, &mut written);
            let parsed = tools::parse(&message.source, true);
            message.text = parsed.text;
            message.tools = parsed.calls.into_iter().map(Activity::new).collect();
            work(&mut message.tools, &folder, &mut approvals, &mut runner);
            for tool in &message.tools {
                steps.push(format!("{}{}", tool.label(), if tool.state == State::Done { "" } else { " (not done)" }));
            }
            text += &message.text;
            let goes_on = !message.tools.is_empty() && tools::needs_answer(&message.tools, &message.text);
            chat.push(message);
            if !goes_on {
                break;
            }
            text += "\n\n";
            model.go_on(&chat, &folder, Effort::High);
        }
        let read = |name: &str| std::fs::read_to_string(folder.join(name)).unwrap_or_default();
        println!("LIMIT question {:>2}: {written} tokens, {:.0} s, {} tools", at + 1, begin.elapsed().as_secs_f64(), steps.len());
        answers.push(serde_json::json!({
            "question": question, "answer": text.trim(), "tools": steps,
            "cart": read("cart.js"), "summary": read("summary.txt"),
        }));
        let _ = std::fs::remove_dir_all(&folder);
    }
    model.close();
    std::fs::write(out, serde_json::to_string_pretty(&answers).unwrap()).unwrap();
}
