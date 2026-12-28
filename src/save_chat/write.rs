//! Writes a file as a whole or not at all.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;

use crate::storage::new_id;

/// Write beside the file and swap them, so an older file stays as it is when this fails. The name
/// beside it is a new one, so nothing of the user's is hit.
pub fn whole(file: &Path, bytes: &[u8]) -> io::Result<()> {
    let beside = file.with_file_name(format!("anvillm-{}.tmp", new_id()));
    let done = write_then_swap(file, &beside, bytes);
    if done.is_err() {
        let _ = fs::remove_file(&beside);
    }
    done
}

fn write_then_swap(file: &Path, beside: &Path, bytes: &[u8]) -> io::Result<()> {
    // A saved chat is private from the moment the bytes are written.
    let keep = fs::metadata(file).ok();
    let mut out = create_private(beside)?;
    out.write_all(bytes)?;
    out.sync_all()?;
    drop(out);
    if let Some(info) = keep.as_ref() {
        preserve(beside, info)?;
    }
    fs::rename(beside, file)
}

/// What the replaced file had, when another group can't be given the same access.
fn preserve(path: &Path, info: &fs::Metadata) -> io::Result<()> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let mode = info.permissions().mode();
        let group = fs::metadata(path)?.gid();
        if mode & 0o070 != 0 && info.gid() != group {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "The file replaced belongs to another group, so its access could not be kept",
            ));
        }
    }
    fs::set_permissions(path, info.permissions())
}

/// New files are only for their owner. Windows has no such bits.
fn create_private(path: &Path) -> io::Result<File> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)
    }
    #[cfg(not(unix))]
    {
        File::create_new(path)
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    #[test]
    fn a_saved_chat_stays_private() {
        use std::os::unix::fs::PermissionsExt;
        let folder = std::env::temp_dir().join(format!("anvillm-export-{}", new_id()));
        fs::create_dir_all(&folder).unwrap();
        let file = folder.join("chat.md");
        whole(&file, b"one").unwrap();
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o077, 0, "no group or others may read it");
        fs::set_permissions(&file, fs::Permissions::from_mode(0o640)).unwrap();
        whole(&file, b"two").unwrap();
        assert_eq!(fs::metadata(&file).unwrap().permissions().mode() & 0o777, 0o640, "keeps the file's mode");
        assert_eq!(fs::read(&file).unwrap(), b"two");
        fs::remove_dir_all(folder).unwrap();
    }
}
