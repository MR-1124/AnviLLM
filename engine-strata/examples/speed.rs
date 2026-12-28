//! How fast it writes and where the time goes, without the window.
//!
//! `speed <model> [<answers>]`, one letter an answer: b(read), s(tory), c(ode), t(ext of 4,500 tokens), l(ong text of
//! about 9,000), r(ewrite: a part of a file comes back with small changes, so most of the answer is in the chat).
//! Those are chats of their own. e(dit) goes on in one long chat: it gets a part of a page's code and changes it.
//! x forgets the parts read before, as the window does when a chat gets full, and goes on.
//! The words are the same in every run (the dice start from the same number), so runs can be compared.

use std::io::Write;
use std::time::Instant;

use anvillm_engine_strata::{self as strata, Config, Pictures, Role, Step, ThinkEffort, Turn, Writer};
use rusting_strata::decode_clock;

const BREAD: &str = "Write about 200 words about bread.";
const STORY: &str = "Write a story of about 350 words about a lighthouse keeper who finds a letter.";
const CODE: &str = "Write a Rust module of about 80 lines: a cache with a size limit that drops what was used least recently, with two tests. Only the code.";

/// Only Windows is asked. Elsewhere these are 0.
#[cfg(not(windows))]
fn processor_seconds() -> f64 {
    0.0
}

#[cfg(not(windows))]
fn pages() -> (u32, u64) {
    (0, 0)
}

/// Seconds of processor time this program has used, all threads together.
#[cfg(windows)]
fn processor_seconds() -> f64 {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn GetProcessTimes(p: *mut core::ffi::c_void, a: *mut u64, b: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
    }
    let mut times = [0u64; 4];
    let [a, b, kernel, user] = &mut times;
    unsafe { GetProcessTimes(GetCurrentProcess(), a, b, kernel, user) };
    (times[2] + times[3]) as f64 / 1e7
}

/// Pages that were not in this program's own map yet (read from the drive, or only found again in RAM), and MiB of
/// RAM that only this program uses.
#[cfg(windows)]
fn pages() -> (u32, u64) {
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn K32GetProcessMemoryInfo(p: *mut core::ffi::c_void, info: *mut u64, size: u32) -> i32;
    }
    // Size and PageFaultCount, nine sizes, PrivateWorkingSetSize, one more.
    let mut info = [0u64; 12];
    info[0] = 96;
    unsafe { K32GetProcessMemoryInfo(GetCurrentProcess(), info.as_mut_ptr(), 96) };
    ((info[0] >> 32) as u32, info[10] >> 20)
}

/// What all programs together use of the card.
fn card_mib() -> String {
    let out = std::process::Command::new("nvidia-smi").args(["--query-gpu=memory.used", "--format=csv,noheader"]).output();
    out.map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned()).unwrap_or_default()
}

fn text(letters: usize) -> String {
    let docs = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("vendor/rusting_strata/docs/USAGE.md");
    let part: String = std::fs::read_to_string(docs).unwrap().chars().skip(9_000).take(letters).collect();
    format!("{part}\n\nWhat is this text about? Answer in about 250 words.")
}

/// The start of a page's code, to be written again with something added.
fn rewrite() -> String {
    let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/settings/shell.slint");
    let part: String = std::fs::read_to_string(page).unwrap().lines().take(55).map(|line| format!("{line}\n")).collect();
    format!("```\n{part}```\n\nWrite this part of a file again, from the first line to the last. Add a comment of one line above each component and change nothing else. Only the code.")
}

/// Round `round` of the long chat: a part of a page's code, as if a tool had read it, and what to change in it.
fn edit(round: usize) -> String {
    let page = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../ui/settings/shell.slint");
    let page = std::fs::read_to_string(page).unwrap();
    let part: String = page.chars().cycle().skip(round * 7_000).take(9_000).collect();
    let what = ["the texture of the earth", "the light of the sun", "the rings of Saturn", "the labels of the planets"][round % 4];
    format!("{part}\n\nNow write a JavaScript function for three.js that improves {what} in my solar system. Only the code, about 60 lines.")
}

fn main() -> anyhow::Result<()> {
    let mut arguments = std::env::args().skip(1);
    let model = arguments.next().expect("the model file");
    let answers = arguments.next().unwrap_or_else(|| "bsctsc".into());
    let mut config = Config { model: model.into(), effort: ThinkEffort::Off, max_tokens: 400, ..Config::default() };
    let number = |name: &str| std::env::var(name).ok().and_then(|value| value.parse::<usize>().ok());
    if let Some(threads) = number("SPEED_THREADS") {
        config.threads = threads;
    }
    // 50 is Eco.
    config.rest = number("SPEED_REST").unwrap_or(0);
    // Tokens read in one go, and a fixed room for experts in MiB: with another chunk the automatic one isn't measured.
    if let Some(chunk) = number("SPEED_CHUNK") {
        config.chunk = chunk;
    }
    config.copy_guesses = number("SPEED_COPY") == Some(1);
    config.expert_mib = number("SPEED_ROOM").or(config.expert_mib);
    if std::env::var_os("SPEED_GREEDY").is_some() {
        (config.temperature, config.repeat_penalty) = (0.0, 1.0);
    }
    let shown = std::env::var_os("SPEED_TEXT").is_some();
    strata::with_model(&config, |loaded| {
        let (runner, tokenizer, family, mut copies) = (loaded.runner, loaded.tokenizer, loaded.family, loaded.copies);
        let scribe = strata::Scribe::new(family, tokenizer);
        let start = tokenizer.encode(&strata::start_text(family, "You are a helpful assistant.", "", ThinkEffort::Off)?)?;
        let pictures = Pictures::new(&config, |_| {});
        let (mut chat, mut round) = (Vec::<Turn>::new(), 0);
        for kind in answers.chars() {
            let question = match kind {
                'e' | 'x' => edit(round),
                'b' => BREAD.to_owned(),
                's' => STORY.to_owned(),
                'c' => CODE.to_owned(),
                'r' => rewrite(),
                'l' => text(32_000),
                _ => text(16_000),
            };
            let long = matches!(kind, 'e' | 'x');
            if kind == 'x' {
                for turn in chat.iter_mut().step_by(2) {
                    *turn = Turn::new(Role::User, "[This old result was removed to make room.]");
                }
            }
            let mut turns = if long { std::mem::take(&mut chat) } else { Vec::new() };
            turns.push(Turn::new(Role::User, &question));
            let prompt = scribe.build(&start, &turns, false, &pictures)?;
            let length = prompt.real_tokens().len();
            let read = strata::read(runner, &prompt, &|| false, &|_, _| {})?.expect("nobody stops it");
            let mut sampler = strata::sampler(&config, family, tokenizer);
            sampler.rng = 0x5eed;
            let before = runner.counts();
            let (busy, processor, begin) = (runner.expert_time(), processor_seconds(), Instant::now());
            let faults = pages().0;
            decode_clock::take();
            let (mut steps, mut answer) = (0usize, String::new());
            let mut trace = std::env::var("SPEED_TRACE").ok().map(|file| {
                std::io::BufWriter::new(std::fs::OpenOptions::new().create(true).append(true).open(file).unwrap())
            });
            if let Some(file) = &mut trace {
                writeln!(file, "answer {kind}").unwrap();
            }
            let mut watch = |runner: &mut (dyn strata::Runner + '_), step: Step| {
                steps += usize::from(step == Step::After);
                let Some(observer) = runner.observer() else { return };
                observer.on = trace.is_some() && step == Step::Before;
                if step == Step::After {
                    if let Some(file) = &mut trace {
                        for used in observer.take() {
                            write!(file, "{} ", used.layer as usize * 256 + used.expert as usize).unwrap();
                        }
                        writeln!(file).unwrap();
                    }
                }
            };
            let copied = copies.as_ref().map(|copies| copies.copied).unwrap_or_default();
            let for_reply = copies.as_mut().map(|copies| copies.for_reply(prompt.real_tokens()));
            let most = if kind == 'r' { 800 } else { 400 };
            let written = Writer { runner: &mut *runner, family, tokenizer, sampler: &mut sampler, copies: for_reply, watch: &mut watch }
                .write(&read.logits, most, false, &|| false, &mut |piece| answer += piece)?;
            let time = begin.elapsed().as_secs_f64();
            let processor = processor_seconds() - processor;
            let after = runner.counts();
            let (hits, misses) = (after.hits - before.hits, after.misses - before.misses);
            let each = |seconds: f64| 1000.0 * seconds / steps as f64;
            let sum = answer.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |sum, byte| (sum ^ byte as u64).wrapping_mul(0x100_0000_01b3));
            print!(
                "SPEED {kind} chat {length:>5} read {:>5} at {:>5.1} | decode {:>3} at {:>5.1} tok/s | step {:>5.1} ms, {:.2} tokens | on card {:>4.1} %, swaps {:>4} | experts {:>4.1} ms | cores {:.2} | faults {:>5} | RAM {} MiB, card {} |",
                read.new, read.new as f64 / read.time.as_secs_f64(), written.tokens.len(), written.tokens.len() as f64 / time,
                each(time), written.tokens.len() as f64 / steps as f64, 100.0 * hits as f64 / (hits + misses).max(1) as f64,
                after.swaps - before.swaps, each((runner.expert_time() - busy).as_secs_f64()), processor / time,
                pages().0.wrapping_sub(faults) as usize / steps, pages().1, card_mib(),
            );
            for (name, seconds) in decode_clock::take() {
                print!(" {name} {:.1}", each(seconds));
            }
            if let Some(copies) = &copies {
                let now = copies.copied;
                print!(" | copied in {} steps {} of {}", now.steps - copied.steps, now.right - copied.right, now.guessed - copied.guessed);
            }
            println!(" | {sum:016x}");
            if shown {
                println!("{answer}\n");
            }
            if long {
                turns.push(Turn::new(Role::Assistant, &answer));
                (chat, round) = (turns, round + 1);
            }
        }
        Ok(())
    })
}
