//! A site on this computer with small made-up files, to try every step without the internet. It
//! breaks each file off once, so that going on is tried too.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use super::models::List;
use super::whole::hex;

#[derive(Clone, Copy, PartialEq)]
pub enum Speed {
    /// About half a minute for a model, so that there is something to see.
    Slow,
    #[cfg_attr(not(test), allow(dead_code))]
    Full,
}

/// The made-up files are so much smaller than the real ones.
const SMALLER: u64 = 1000;
const PIECE: usize = 64 << 10;

fn content(seed: u8, bytes: u64) -> Vec<u8> {
    (0..bytes).map(|at| (at / 251) as u8 ^ at as u8 ^ seed).collect()
}

/// Page and place of everything that was asked for.
pub type Asked = Arc<Mutex<Vec<(String, usize)>>>;

struct Page {
    path: String,
    content: Vec<u8>,
    broken_off: bool,
}

/// The real list with made-up files, and the places that were asked for.
pub fn serve(speed: Speed) -> (List, Asked) {
    let site = TcpListener::bind("127.0.0.1:0").expect("a place on this computer");
    let mut list = List::built_in();
    list.source = format!("http://{}", site.local_addr().expect("it has an address"));
    list.shown = SMALLER as f64;
    list.piece = 1 << 20;
    let mut pages: Vec<Page> = Vec::new();
    let mut models = std::mem::take(&mut list.models);
    for file in models.iter_mut().flat_map(|model| model.model.iter_mut().chain(&mut model.pictures)) {
        file.bytes /= SMALLER;
        let path = format!("/{}/resolve/{}/{}", file.repo, file.commit, file.path);
        let content = match pages.iter().find(|page| page.path == path) {
            Some(page) => page.content.clone(),
            None => content(pages.len() as u8, file.bytes),
        };
        file.sha256 = hex(aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, &content).as_ref());
        if pages.iter().all(|page| page.path != path) {
            pages.push(Page { path, content, broken_off: false });
        }
    }
    list.models = models;
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = asked.clone();
    let pages = Arc::new(Mutex::new(pages));
    std::thread::spawn(move || {
        for visitor in site.incoming().flatten() {
            let (pages, seen) = (pages.clone(), seen.clone());
            std::thread::spawn(move || answer(visitor, &pages, speed, &seen));
        }
    });
    (list, asked)
}

fn answer(mut to: TcpStream, pages: &Mutex<Vec<Page>>, speed: Speed, asked: &Asked) -> std::io::Result<()> {
    let (mut path, mut from, mut end) = (String::new(), 0, usize::MAX);
    for line in BufReader::new(to.try_clone()?).lines() {
        let line = line?;
        if let Some(rest) = line.strip_prefix("GET ") {
            path = rest.split(' ').next().unwrap_or_default().to_owned();
        } else if let Some(range) = line.to_lowercase().strip_prefix("range: bytes=") {
            let (first, last) = range.split_once('-').unwrap_or_default();
            (from, end) = (first.parse().unwrap_or(0), last.parse().map_or(usize::MAX, |last: usize| last + 1));
        } else if line.is_empty() {
            break;
        }
    }
    let found = {
        let mut pages = pages.lock().unwrap_or_else(PoisonError::into_inner);
        pages.iter_mut().find(|page| page.path == path).map(|page| {
            let all = page.content.len();
            let part = page.content[from.min(all)..end.min(all)].to_vec();
            (part, all, std::mem::replace(&mut page.broken_off, true))
        })
    };
    let Some((part, all, broken_off)) = found else {
        return to.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
    };
    asked.lock().unwrap_or_else(PoisonError::into_inner).push((path, from));
    write!(
        to,
        "HTTP/1.1 206 Partial Content\r\nContent-Length: {}\r\nContent-Range: bytes {from}-{}/{all}\r\nConnection: close\r\n\r\n",
        part.len(),
        from + part.len() - 1,
    )?;
    let end = if broken_off { part.len() } else { part.len() * 3 / 5 };
    for piece in part[..end].chunks(PIECE) {
        to.write_all(piece)?;
        if speed == Speed::Slow {
            std::thread::sleep(Duration::from_millis(400));
        }
    }
    Ok(())
}
