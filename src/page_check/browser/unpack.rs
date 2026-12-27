//! Unpacks a ZIP file whose SHA-256 was right. It knows only what such a file needs: folders, and
//! files that are packed with "deflate" or not at all.

use std::fs::File;
use std::io::{self, copy, Read, Seek, SeekFrom};
use std::path::{Component, Path, PathBuf};

use flate2::read::DeflateDecoder;

const END: &[u8] = b"PK\x05\x06";
const ENTRY: &[u8] = b"PK\x01\x02";
const FILE: &[u8] = b"PK\x03\x04";
const END_SIZE: u64 = 22;
/// Texts of the browser's own menus in every language, which nobody sees.
const LANGUAGES: &str = "locales";
const KEPT_LANGUAGE: &str = "en-US";

struct Entry {
    name: String,
    deflated: bool,
    packed: u64,
    bytes: u64,
    at: u64,
}

/// Everything goes right into `folder`, without the folder that is around it in the file.
pub fn all(zip: &Path, folder: &Path) -> io::Result<()> {
    let mut zip = File::open(zip)?;
    for entry in list(&mut zip)? {
        let Some(inside) = inside(&entry.name)? else { continue };
        let place = folder.join(inside);
        if let Some(around) = place.parent() {
            std::fs::create_dir_all(around)?;
        }
        zip.seek(SeekFrom::Start(entry.at))?;
        let head = read::<30>(&mut zip)?;
        if !head.starts_with(FILE) {
            return Err(broken());
        }
        zip.seek(SeekFrom::Current(i64::from(two(&head, 26)) + i64::from(two(&head, 28))))?;
        let packed = (&mut zip).take(entry.packed);
        let mut file = File::create(place)?;
        let written = match entry.deflated {
            true => copy(&mut DeflateDecoder::new(packed), &mut file)?,
            false => copy(&mut { packed }, &mut file)?,
        };
        if written != entry.bytes {
            return Err(broken());
        }
    }
    Ok(())
}

/// The list at the end of the file.
fn list(zip: &mut File) -> io::Result<Vec<Entry>> {
    zip.seek(SeekFrom::End(-(END_SIZE as i64)))?;
    let end = read::<{ END_SIZE as usize }>(zip)?;
    if !end.starts_with(END) {
        return Err(broken());
    }
    zip.seek(SeekFrom::Start(four(&end, 16).into()))?;
    let mut entries = Vec::new();
    for _ in 0..two(&end, 10) {
        let head = read::<46>(zip)?;
        let method = two(&head, 10);
        if !head.starts_with(ENTRY) || !matches!(method, 0 | 8) {
            return Err(broken());
        }
        let mut name = vec![0; two(&head, 28).into()];
        zip.read_exact(&mut name)?;
        zip.seek(SeekFrom::Current(i64::from(two(&head, 30)) + i64::from(two(&head, 32))))?;
        entries.push(Entry {
            name: String::from_utf8(name).map_err(|_| broken())?,
            deflated: method == 8,
            packed: four(&head, 20).into(),
            bytes: four(&head, 24).into(),
            at: four(&head, 42).into(),
        });
    }
    Ok(entries)
}

/// Where a file goes, or `None` when it isn't needed. A path that leads out is an error.
fn inside(name: &str) -> io::Result<Option<PathBuf>> {
    if name.ends_with('/') {
        return Ok(None);
    }
    let parts: Vec<_> = Path::new(name).components().collect();
    let plain = parts.iter().all(|part| matches!(part, Component::Normal(_)));
    if !plain || name.contains(['\\', ':']) || parts.len() < 2 {
        return Err(broken());
    }
    let inside: PathBuf = parts[1..].iter().collect();
    let other_language = inside.starts_with(LANGUAGES) && !name.contains(KEPT_LANGUAGE);
    Ok((!other_language).then_some(inside))
}

fn read<const COUNT: usize>(from: &mut File) -> io::Result<[u8; COUNT]> {
    let mut bytes = [0; COUNT];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn two(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

fn four(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}

fn broken() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "the packed file is not as expected")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_gets_out_of_the_folder() {
        for wrong in ["a/../../b", "/etc/b", "a/..", r"a/..\b", "a/C:b", "b"] {
            assert!(inside(wrong).is_err(), "{wrong}");
        }
        assert_eq!(inside("a/b/c.pak").unwrap(), Some(PathBuf::from("b/c.pak")));
        assert_eq!(inside("a/locales/en-US.pak").unwrap(), Some(PathBuf::from("locales/en-US.pak")));
        assert_eq!(inside("a/locales/sv.pak").unwrap(), None);
        assert_eq!(inside("a/b/").unwrap(), None);
    }
}
