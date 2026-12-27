//! Whether a file is exactly the one that was meant, by its SHA-256.

use std::io::Read;
use std::path::Path;

use aws_lc_rs::digest::{Context, SHA256};

/// `so_far` gets the bytes that were read, and says whether to go on. `None` when it didn't want to.
pub fn is_right(file: &Path, sha256: &str, so_far: &mut dyn FnMut(u64) -> bool) -> std::io::Result<Option<bool>> {
    let mut from = std::fs::File::open(file)?;
    let (mut hash, mut buffer, mut done) = (Context::new(&SHA256), vec![0; 4 << 20], 0);
    loop {
        if !so_far(done) {
            return Ok(None);
        }
        let count = from.read(&mut buffer)?;
        if count == 0 {
            break;
        }
        hash.update(&buffer[..count]);
        done += count as u64;
    }
    Ok(Some(hex(hash.finish().as_ref()) == sha256.to_lowercase()))
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_right_file() {
        let file = std::env::temp_dir().join(format!("anvillm-whole-{}", std::process::id()));
        std::fs::write(&file, "abc").unwrap();
        let abc = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
        assert_eq!(is_right(&file, abc, &mut |_| true).unwrap(), Some(true));
        assert_eq!(is_right(&file, &abc.replace("ba", "bb"), &mut |_| true).unwrap(), Some(false));
        assert_eq!(is_right(&file, abc, &mut |_| false).unwrap(), None);
        std::fs::remove_file(file).unwrap();
    }
}
