//! Pictures with the real model: `cargo test --profile strata --features strata real_pictures --
//! --ignored --nocapture`, with what `real_model.rs` needs, and `pictures` in
//! `anvillm-model.json`. `ANVILLM_TEST_PICTURE` can name a screenshot of the window.

use std::path::{Path, PathBuf};
use std::thread::sleep;
use std::time::{Duration, Instant};

use image::{Rgb, RgbImage};

use super::Strata;
use crate::effort::Effort;
use crate::engine::{Connection, News};
use crate::pictures;
use crate::transcript::Message;

struct Chat {
    model: Connection,
    messages: Vec<Message>,
    folder: PathBuf,
}

impl Chat {
    fn ask(&mut self, text: &str, picture: Option<&str>) -> (Duration, String) {
        eprintln!("[ask] {picture:?}");
        let pictures = picture.map(|name| pictures::load(&self.folder, name.to_owned())).into_iter().collect();
        self.messages.push(Message { pictures, ..Message::user(text) });
        self.model.start(&self.messages, &self.folder, Effort::Off);
        let asked = Instant::now();
        let (mut first, mut done) = (None, false);
        let mut looked = Duration::ZERO;
        let mut answer = Message::default();
        while !done {
            sleep(Duration::from_millis(20));
            if self.model.looking() {
                looked += Duration::from_millis(20);
            }
            for news in self.model.poll() {
                first.get_or_insert_with(|| asked.elapsed());
                match news {
                    News::Thinking(piece) => answer.thinking += &piece,
                    News::Text(piece) => answer.source += &piece,
                    News::Done(usage) => {
                        println!("context {}", usage.context);
                        done = true;
                    }
                    News::Failed(problem) => panic!("{problem}"),
                }
            }
        }
        let first = first.unwrap_or_default();
        // Without a new picture it only looks when it has to read the chat again.
        println!("looked about {looked:.0?}");
        assert!(picture.is_none() || looked > Duration::from_secs(1), "it did not say that it looked");
        println!("{first:.1?}, {}: {}", self.model.speed(), answer.source.replace('\n', " "));
        answer.text = answer.source.trim().to_owned();
        let text = answer.text.to_lowercase();
        self.messages.push(answer);
        (first, text)
    }
}

/// A square of one colour on white, at the left or the right.
fn draw(file: &Path, colour: [u8; 3], left: bool) {
    let inside = |x: u32, y: u32| (150..350).contains(&y) && (if left { 50..250 } else { 550..750 }).contains(&x);
    let picture = RgbImage::from_fn(800, 500, |x, y| Rgb(if inside(x, y) { colour } else { [255; 3] }));
    picture.save(file).unwrap();
}

#[test]
#[ignore = "needs the model and the graphics card"]
fn sees_pictures_and_remembers_them() {
    let folder = std::env::temp_dir().join(format!("anvillm-real-pictures-{}", crate::storage::new_id()));
    std::fs::create_dir_all(&folder).unwrap();
    draw(&folder.join("one.png"), [220, 20, 20], true);
    draw(&folder.join("two.png"), [20, 60, 220], false);
    let model = Connection::open(Box::new(Strata::beside_program()));
    let mut chat = Chat { model, messages: Vec::new(), folder: folder.clone() };
    let quick = Duration::from_secs(4);

    chat.ask("Hello. One short sentence.", None);
    let (_, text) = chat.ask("What shape and colour is this?", Some("one.png"));
    assert!(text.contains("red") && text.contains("square"), "{text}");
    let (first, text) = chat.ask("Is it on the left or the right side of the picture? One word.", None);
    assert!(first < quick && text.contains("left"), "{first:.1?} {text}");
    let (_, text) = chat.ask("And this one? Give shape, colour and side.", Some("two.png"));
    assert!(text.contains("blue") && text.contains("right"), "{text}");
    let (first, text) = chat.ask("What colour was the first picture, and what colour the second?", None);
    assert!(first < quick && text.contains("red") && text.contains("blue"), "{first:.1?} {text}");
    let (_, text) = chat.ask("Write 100 words about the sea.", None);
    assert!(text.contains("sea"));

    // Reading everything again gives the same picture.
    chat.messages.truncate(4);
    chat.messages.remove(0);
    chat.messages.remove(0);
    let (_, text) = chat.ask("Which colour did I show you? One word.", None);
    assert!(text.contains("red"), "{text}");

    if let Some(file) = std::env::var_os("ANVILLM_TEST_PICTURE") {
        std::fs::copy(file, folder.join("window.png")).unwrap();
        chat.messages.clear();
        chat.ask("What does this window ask me? Quote it, and name the buttons.", Some("window.png"));
    }

    // Looking can't be interrupted, but the window must close anyway.
    draw(&folder.join("three.png"), [20, 160, 20], true);
    chat.messages = vec![Message { pictures: vec![pictures::load(&folder, "three.png".into())], ..Message::user("Look") }];
    chat.model.start(&chat.messages, &folder, Effort::Off);
    sleep(Duration::from_secs(4));
    let closing = Instant::now();
    chat.model.close();
    println!("closed while looking after {:.1?}", closing.elapsed());
    let _ = std::fs::remove_dir_all(&folder);
}
