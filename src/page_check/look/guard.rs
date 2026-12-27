//! Decides what a page may load. It gets files of its own project and nothing else, so nothing
//! that the model has written can tell anybody anything.

use std::path::{Path, PathBuf};

use super::library;

/// Only letters come from here, and a page without them looks nearly the same.
const FONTS: &str = "https://fonts.googleapis.com/";

pub enum Answer {
    /// It is a part of the page itself.
    Load,
    /// A file of the project.
    File(PathBuf),
    /// The page has a mistake: there is no such file.
    Missing,
    Refuse,
    /// This text in place of what is at the address.
    Give(&'static [u8]),
}

pub struct Guard {
    /// The project's folder, without links in it.
    folder: PathBuf,
    page: PathBuf,
    /// Without these the page can't be judged: scripts, styles and data from the internet.
    pub missed: Vec<String>,
    /// Pictures, letters and sounds that are missing in the picture.
    pub left_out: Vec<String>,
    pub other_light: bool,
}

impl Guard {
    /// Both paths exist.
    pub fn new(folder: &Path, page: &Path) -> std::io::Result<Self> {
        let (folder, page) = (folder.canonicalize()?, page.canonicalize()?);
        Ok(Self { folder, page, missed: Vec::new(), left_out: Vec::new(), other_light: false })
    }

    /// `kind` is the browser's word for what it wants to load.
    pub fn decide(&mut self, address: &str, kind: &str) -> Answer {
        if ["data:", "blob:", "about:"].iter().any(|start| address.starts_with(start)) {
            return Answer::Load;
        }
        if let Some(file) = path_of(address) {
            // Links are followed first, because one in the folder can lead anywhere.
            return match file.canonicalize() {
                Ok(file) if file.starts_with(&self.folder) => Answer::File(file),
                Ok(_) => self.refuse(address, false),
                Err(_) if file.starts_with(plain(&self.folder)) => Answer::Missing,
                Err(_) => self.refuse(address, false),
            };
        }
        if let Some(given) = library::find(address) {
            self.other_light |= given.other_light;
            return Answer::Give(given.text);
        }
        let online = address.starts_with("http:") || address.starts_with("https:");
        let small = ["Image", "Font", "Media"].contains(&kind) || address.starts_with(FONTS);
        self.refuse(address, online && !small)
    }

    fn refuse(&mut self, address: &str, matters: bool) -> Answer {
        let list = if matters { &mut self.missed } else { &mut self.left_out };
        let short: String = address.split(['?', '#']).next().unwrap_or_default().chars().take(120).collect();
        if !list.contains(&short) {
            list.push(short);
        }
        Answer::Refuse
    }

    pub fn address(&self) -> String {
        address_of(&plain(&self.page))
    }

    /// The address of the folder that the page is in, with a stroke at its end.
    pub fn page_folder(&self) -> String {
        let address = self.address();
        address[..=address.rfind('/').unwrap_or(0)].to_owned()
    }
}

/// Without the `\\?\` that Windows puts in front.
fn plain(path: &Path) -> PathBuf {
    match path.to_str().and_then(|path| path.strip_prefix(r"\\?\")) {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => rest.into(),
        _ => path.to_owned(),
    }
}

fn address_of(path: &Path) -> String {
    let path = path.to_string_lossy().replace('\\', "/");
    let mut address = "file://".to_owned();
    if !path.starts_with('/') {
        address.push('/');
    }
    for byte in path.bytes() {
        match byte {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'/' | b':' | b'-' | b'_' | b'.' | b'~' => address.push(byte as char),
            _ => address.push_str(&format!("%{byte:02X}")),
        }
    }
    address
}

/// `None` for anything but a file on this computer. Windows would log in at another one.
fn path_of(address: &str) -> Option<PathBuf> {
    let path = address.strip_prefix("file:///")?.split(['?', '#']).next()?;
    let mut bytes = Vec::with_capacity(path.len());
    let mut rest = path.bytes();
    while let Some(byte) = rest.next() {
        bytes.push(match byte {
            b'%' => {
                let digits = [rest.next()?, rest.next()?];
                u8::from_str_radix(std::str::from_utf8(&digits).ok()?, 16).ok()?
            }
            byte => byte,
        });
    }
    let path = String::from_utf8(bytes).ok()?;
    match cfg!(windows) {
        // Not `//server/share` after three strokes either.
        true => (path.as_bytes().get(1) == Some(&b':')).then(|| PathBuf::from(path.replace('/', "\\"))),
        false => Some(PathBuf::from(format!("/{path}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn project() -> (PathBuf, Guard) {
        let place = std::env::temp_dir().join(format!("anvillm-guard-{}", crate::storage::new_id()));
        let folder = place.join("my pröject");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("a page.html"), "").unwrap();
        std::fs::write(place.join("secret.txt"), "").unwrap();
        let guard = Guard::new(&folder, &folder.join("a page.html")).unwrap();
        (place, guard)
    }

    #[test]
    fn only_files_of_the_project_load() {
        let (place, mut guard) = project();
        let page = guard.address();
        assert!(page.ends_with("/my%20pr%C3%B6ject/a%20page.html"), "{page}");
        let near = |name: &str| guard.page_folder() + name;
        let (missing, outside) = (near("missing.png"), near("../secret.txt"));
        for address in ["data:image/png;base64,AA", "blob:null/1"] {
            assert!(matches!(guard.decide(address, "Image"), Answer::Load), "{address}");
        }
        assert!(matches!(guard.decide(&page, "Document"), Answer::File(_)));
        assert!(matches!(guard.decide(&missing, "Image"), Answer::Missing));
        for address in [&outside, "file://server/share/x.png", "file:////server/share/x.png", "chrome://version", "ftp://a/b"] {
            assert!(matches!(guard.decide(address, "Image"), Answer::Refuse), "{address}");
        }
        assert!(guard.missed.is_empty(), "no internet is needed for these");
        let _ = std::fs::remove_dir_all(place);
    }

    #[cfg(unix)]
    #[test]
    fn a_link_out_of_the_project_does_not_load() {
        let (place, mut guard) = project();
        std::os::unix::fs::symlink(place.join("secret.txt"), place.join("my pröject/link.txt")).unwrap();
        let link = guard.page_folder() + "link.txt";
        assert!(matches!(guard.decide(&link, "Image"), Answer::Refuse));
        let _ = std::fs::remove_dir_all(place);
    }

    #[test]
    fn says_what_the_page_needs_from_the_internet() {
        let (place, mut guard) = project();
        let three = "https://unpkg.com/three@0.150.0/build/three.module.js";
        assert!(matches!(guard.decide(three, "Script"), Answer::Give(_)) && guard.other_light);
        guard.decide("https://a.b/picture.png?size=2", "Image");
        guard.decide("https://fonts.googleapis.com/css2?family=Inter", "Stylesheet");
        assert_eq!(guard.left_out, ["https://a.b/picture.png", "https://fonts.googleapis.com/css2"]);
        assert!(guard.missed.is_empty());
        guard.decide("https://cdn.tailwindcss.com/", "Script");
        guard.decide("https://a.b/data", "Fetch");
        assert_eq!(guard.missed, ["https://cdn.tailwindcss.com/", "https://a.b/data"]);
        let _ = std::fs::remove_dir_all(place);
    }
}
