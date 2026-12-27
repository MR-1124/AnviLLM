//! The user's notes and earlier chats in pieces, and the pieces that fit a question (BM25).
//! Everything stays in memory on this computer.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

const MOST_BYTES: u64 = 4 * 1024 * 1024;
const MOST_FILES: usize = 5_000;
const DEEPEST: usize = 8;
/// Pieces of about this many bytes, cut between lines.
const PIECE: usize = 1_000;
/// Results that share less than this part of the question's meaning don't help.
const LEAST_IN_COMMON: f64 = 0.25;

const ENDINGS: [&str; 25] = [
    "txt", "md", "markdown", "rst", "org", "log", "rs", "py", "js", "ts", "tsx", "jsx", "toml",
    "json", "csv", "html", "htm", "c", "h", "cpp", "hpp", "java", "go", "sh", "ps1",
];
/// Made by tools, and never a note.
const SKIPPED: [&str; 3] = ["target", "node_modules", "__pycache__"];

/// Words that say nothing about the subject, in English and Swedish.
const COMMON: &str = " hello hi hey thanks thank please ok okay yes no yeah nope cool great good bye the \
    and for are but not you all any can had her was one our out with this that from have what when \
    where which who how why will would there their they them then than into its an of to in on at is \
    as by be or we he she do did does it if so my me your about och att det som en ett är på för med \
    jag du den har inte om av till vad hur när var kan ska vi de han hon hej tack ja nej ";

struct Piece {
    line: usize,
    text: String,
    words: HashMap<String, u32>,
    length: usize,
}

struct Source {
    name: String,
    /// Time and size of the file, to see when it changes.
    stamp: (Option<SystemTime>, u64),
    pieces: Vec<Piece>,
}

/// A piece of a note that fits the question.
#[derive(Debug, PartialEq)]
pub struct Found {
    /// Such as `ideas.md:12`.
    pub place: String,
    pub text: String,
}

#[derive(Default)]
pub struct Library {
    sources: HashMap<PathBuf, Source>,
}

impl Library {
    /// Read what is new or changed in the folder, and forget what is gone. `chat` gives the
    /// title and text of a saved chat.
    pub fn refresh(&mut self, notes: &Path, chats: &[PathBuf], chat: impl Fn(&Path) -> Option<(String, String)>) {
        let mut files = Vec::new();
        list(notes, 0, &mut files);
        let known: HashSet<&PathBuf> = files.iter().chain(chats).collect();
        self.sources.retain(|path, _| known.contains(path));
        for path in &files {
            let name = path.strip_prefix(notes).unwrap_or(path).to_string_lossy().replace('\\', "/");
            self.read(path, || Some((name, std::fs::read_to_string(path).ok()?)));
        }
        for path in chats {
            self.read(path, || chat(path).map(|(title, text)| (format!("Chat “{title}”"), text)));
        }
    }

    fn read(&mut self, path: &Path, text: impl FnOnce() -> Option<(String, String)>) {
        let Ok(info) = path.metadata() else {
            return;
        };
        let stamp = (info.modified().ok(), info.len());
        if self.sources.get(path).is_some_and(|source| source.stamp == stamp) {
            return;
        }
        let (name, text) = match info.len() <= MOST_BYTES {
            true => text().unwrap_or_default(),
            false => Default::default(),
        };
        self.sources.insert(path.to_owned(), Source { name, stamp, pieces: cut(&text) });
    }

    pub fn count(&self) -> usize {
        self.sources.values().filter(|source| !source.pieces.is_empty()).count()
    }

    /// The best pieces for a question, best first. `without` is the chat it is asked in.
    pub fn find(&self, question: &str, without: Option<&Path>, most: usize) -> Vec<Found> {
        let wanted: HashSet<String> = words(question).into_iter().collect();
        let sources = || self.sources.iter().filter(|(path, _)| Some(path.as_path()) != without);
        let pieces = || sources().flat_map(|(_, source)| source.pieces.iter().map(move |piece| (source, piece)));
        let count = pieces().count() as f64;
        let average = pieces().map(|(_, piece)| piece.length).sum::<usize>() as f64 / count.max(1.0);
        // Rare words say more than those that are everywhere.
        let weights: HashMap<&String, f64> = wanted
            .iter()
            .map(|word| {
                let with = pieces().filter(|(_, piece)| piece.words.contains_key(word)).count() as f64;
                (word, ((count - with + 0.5) / (with + 0.5) + 1.0).ln())
            })
            .collect();
        let all: f64 = weights.values().sum();
        let mut hits: Vec<(f64, &Source, &Piece)> = pieces()
            .filter_map(|(source, piece)| {
                let (mut score, mut shared) = (0.0, 0.0);
                for (word, weight) in &weights {
                    if let Some(&times) = piece.words.get(*word) {
                        let times = times as f64;
                        let long = 0.25 + 0.75 * piece.length as f64 / average;
                        score += weight * times * 2.2 / (times + 1.2 * long);
                        shared += weight;
                    }
                }
                (shared > 0.0 && shared >= all * LEAST_IN_COMMON).then_some((score, source, piece))
            })
            .collect();
        hits.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        hits.truncate(most);
        let found = hits.into_iter().map(|(_, source, piece)| Found {
            place: format!("{}:{}", source.name, piece.line),
            text: piece.text.clone(),
        });
        found.collect()
    }
}

fn list(folder: &Path, depth: usize, files: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        // Links are not followed, so the notes can't lead anywhere else.
        let Ok(kind) = entry.file_type() else {
            continue;
        };
        if files.len() >= MOST_FILES || name.starts_with('.') || SKIPPED.contains(&name.as_str()) {
            continue;
        }
        let path = entry.path();
        let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        if kind.is_dir() && depth < DEEPEST {
            list(&path, depth + 1, files);
        } else if kind.is_file() && ENDINGS.contains(&ending.as_str()) {
            files.push(path);
        }
    }
}

/// Cut a text into pieces, at an empty line if there is one in the second half of a piece.
fn cut(text: &str) -> Vec<Piece> {
    let lines: Vec<&str> = text.lines().collect();
    let mut pieces = Vec::new();
    let mut start = 0;
    while start < lines.len() {
        let mut end = start;
        let mut length = 0;
        while end < lines.len() && (end == start || length + lines[end].len() < PIECE) {
            length += lines[end].len() + 1;
            end += 1;
            if length > PIECE / 2 && lines.get(end).is_some_and(|line| line.trim().is_empty()) {
                break;
            }
        }
        let first = lines[start..end].iter().position(|line| !line.trim().is_empty());
        if let Some(first) = first {
            let text: String = lines[start + first..end].join("\n").chars().take(2 * PIECE).collect();
            let mut counts = HashMap::new();
            let all = words(&text);
            let length = all.len();
            for word in all {
                *counts.entry(word).or_insert(0) += 1;
            }
            let line = start + first + 1;
            pieces.push(Piece { line, text: text.trim_end().to_owned(), words: counts, length });
        }
        start = end;
    }
    pieces
}

fn words(text: &str) -> Vec<String> {
    let text = text.to_lowercase();
    let words = text.split(|letter: char| !letter.is_alphanumeric());
    let says_something = |word: &&str| word.chars().count() > 1 && !COMMON.contains(&format!(" {word} "));
    words.filter(says_something).map(str::to_owned).collect()
}
