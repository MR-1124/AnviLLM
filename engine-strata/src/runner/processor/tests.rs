//! With a real small model: `ANVILLM_SMALL_MODEL=<file> cargo test --release processor`.

use std::path::PathBuf;

use super::*;
use crate::{with_model, Config, Pictures, Role, RunOn, Scribe, ThinkEffort, Turn};

fn model() -> Option<PathBuf> {
    std::env::var_os("ANVILLM_SMALL_MODEL").map(PathBuf::from)
}

fn prompt(tokens: &[u32], start: usize, history: usize) -> Prompt {
    Prompt { tokens: tokens.to_vec(), start, history, shown: None }
}

fn read(runner: &mut dyn Runner, prompt: &Prompt) -> (Vec<f32>, usize) {
    runner.read(prompt, &mut |_| Ok(())).unwrap()
}

/// Whatever it goes on from, the numbers are those of reading everything.
#[test]
fn going_back_is_the_same_as_reading_again() {
    let Some(model) = model() else { return };
    let threads = std::thread::available_parallelism().unwrap().get();
    let config = Config { model, run_on: RunOn::Processor, threads, ..Config::default() };
    let file = std::env::temp_dir().join(format!("anvillm-processor-{}.bin", std::process::id()));
    with_model(&config, |loaded| {
        let words = |text: &str| loaded.tokenizer.encode(text).unwrap();
        let start = words("You are a helpful assistant who knows a lot about lighthouses, bread and old books.");
        let first = [&start[..], &words(" The first question is about the sea and its many colors at night.")].concat();
        let second = [&start[..], &words(" Another chat begins here and asks for a recipe with rye and honey.")].concat();
        let runner = loaded.runner;
        let fresh = |runner: &mut dyn Runner, tokens: &[u32]| {
            assert!(!runner.restore(&[1], &file.with_extension("absent")));
            read(runner, &prompt(tokens, start.len(), tokens.len() - 1)).0
        };
        let (one, two) = (fresh(runner, &first), fresh(runner, &second));

        fresh(runner, &first);
        assert_eq!(runner.known(&prompt(&second, start.len(), second.len() - 1)), start.len());
        assert_eq!(read(runner, &prompt(&second, start.len(), second.len() - 1)), (two.clone(), start.len()));
        // An answer, and the same question again.
        let mut row = 0;
        words(" Rye bread needs time.").iter().for_each(|&token| { runner.force(token, &mut row).unwrap(); });
        assert_eq!(read(runner, &prompt(&second, start.len(), second.len() - 1)), (two.clone(), second.len() - 1));
        // Going on behind the answer.
        let more = words(" Rye bread needs time.");
        more.iter().for_each(|&token| { runner.force(token, &mut row).unwrap(); });
        let longer = [&second[..], &more, &words(" And honey?")].concat();
        let (after, known) = read(runner, &prompt(&longer, start.len(), longer.len() - 1));
        assert_eq!(known, second.len() + more.len());
        assert_eq!(after, fresh(runner, &longer));

        // The start text from a file.
        let next = [&start[..], &first[start.len()..=start.len()]].concat();
        runner.read_start(&next, start.len(), &mut |_| Ok(())).unwrap();
        runner.save(&file).unwrap();
        fresh(runner, &second);
        assert!(!runner.restore(&second[..start.len() - 1], &file), "another start text");
        assert!(runner.restore(&start, &file));
        assert_eq!(read(runner, &prompt(&first, start.len(), first.len() - 1)), (one, start.len()));
        Ok(())
    })
    .unwrap();
    std::fs::remove_file(file).unwrap();
}

/// It sees a picture, remembers it, and going back past it changes nothing.
/// `ANVILLM_SMALL_PICTURES=<its mmproj file>` besides the model.
#[test]
fn sees_a_picture_and_remembers_it() {
    let (Some(model), Some(mmproj)) = (model(), std::env::var_os("ANVILLM_SMALL_PICTURES")) else { return };
    let threads = std::thread::available_parallelism().unwrap().get();
    let config = Config { model, mmproj: Some(mmproj.into()), run_on: RunOn::Processor, threads, effort: ThinkEffort::Off, temperature: 0.0, repeat_penalty: 1.0, ..Config::default() };
    let file = std::env::temp_dir().join(format!("anvillm-processor-{}.png", std::process::id()));
    let square = |x, y| if (50..250).contains(&x) && (150..350).contains(&y) { [220, 20, 20] } else { [255; 3] };
    image::RgbImage::from_fn(800, 500, |x, y| image::Rgb(square(x, y))).save(&file).unwrap();
    with_model(&config, |loaded| {
        let (runner, tokenizer, family) = (loaded.runner, loaded.tokenizer, loaded.family);
        let scribe = Scribe::new(family, tokenizer);
        let start = tokenizer.encode(&crate::start_text(family, "You are a helpful assistant.", "", ThinkEffort::Off)?)?;
        let mut pictures = Pictures::new(&config, |_| {});
        let picture = pictures.add(&file)?;
        let mut turns = vec![Turn { pictures: vec![picture], ..Turn::new(Role::User, "What shape and colour is this? One sentence.") }];
        let mut ask = |turns: &mut Vec<Turn>, question: Option<&str>| -> Result<(String, usize)> {
            turns.extend(question.map(|question| Turn::new(Role::User, question)));
            let prompt = scribe.build(&start, turns, false, &pictures)?;
            let read = pictures.read(&mut *runner, &prompt, &|| false, &|_, _| {})?.expect("nobody stops it");
            let mut sampler = crate::sampler(&config, family, tokenizer);
            let mut answer = String::new();
            let mut watch = |_: &mut (dyn Runner + '_), _: crate::Step| {};
            crate::Writer { runner: &mut *runner, family, tokenizer, sampler: &mut sampler, copies: None, watch: &mut watch }
                .write(&read.logits, 40, false, &|| false, &mut |piece| answer += piece)?;
            println!("{answer}");
            turns.push(Turn::new(Role::Assistant, &answer));
            Ok((answer.to_lowercase(), read.new))
        };
        let (first, _) = ask(&mut turns, None)?;
        assert!(first.contains("red") && first.contains("square"), "{first}");
        let (side, new) = ask(&mut turns, Some("Is it on the left or the right side of the picture? One word."))?;
        assert!(side.contains("left") && new < 60, "{side}, {new} read");
        turns.truncate(1);
        let (again, new) = ask(&mut turns, None)?;
        assert!(again == first && new < 10, "only the beginning of the answer is read again: {new}, {again}");
        Ok(())
    })
    .unwrap();
    std::fs::remove_file(file).unwrap();
}
