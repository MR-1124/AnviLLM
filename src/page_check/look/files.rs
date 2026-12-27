//! Hands the project's files to the browser, which can't read them itself where it is locked in.

use std::path::Path;

/// A larger one would take too long on its way through the pipe.
const MOST_BYTES: u64 = 48 * 1024 * 1024;

const KINDS: [(&str, &str); 27] = [
    ("html", "text/html"), ("htm", "text/html"), ("css", "text/css"), ("js", "text/javascript"),
    ("mjs", "text/javascript"),
    ("json", "application/json"), ("svg", "image/svg+xml"), ("png", "image/png"), ("jpg", "image/jpeg"),
    ("jpeg", "image/jpeg"), ("gif", "image/gif"), ("webp", "image/webp"), ("bmp", "image/bmp"), ("ico", "image/x-icon"),
    ("avif", "image/avif"), ("woff", "font/woff"), ("woff2", "font/woff2"), ("ttf", "font/ttf"), ("otf", "font/otf"),
    ("mp3", "audio/mpeg"), ("wav", "audio/wav"), ("ogg", "audio/ogg"), ("mp4", "video/mp4"), ("webm", "video/webm"),
    ("wasm", "application/wasm"), ("txt", "text/plain"), ("glsl", "text/plain"),
];

pub fn read(file: &Path) -> Option<Vec<u8>> {
    let small = std::fs::metadata(file).is_ok_and(|about| about.is_file() && about.len() <= MOST_BYTES);
    small.then(|| std::fs::read(file).ok())?
}

pub fn kind(file: &Path) -> &'static str {
    let ending = file.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    KINDS.iter().find(|(known, _)| *known == ending).map_or("application/octet-stream", |(_, kind)| kind)
}
