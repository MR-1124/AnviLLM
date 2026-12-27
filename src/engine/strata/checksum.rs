//! FNV-1a over a file, to notice a changed saved start text.

use std::fs::File;
use std::io::Read;
use std::path::Path;

const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
const PRIME: u64 = 0x0000_0100_0000_01b3;

fn step(sum: u64, byte: u64) -> u64 {
    (sum ^ byte).wrapping_mul(PRIME)
}

/// The hash of the whole file, in 8-byte words; `None` if it can't be read.
pub fn of_file(path: &Path) -> Option<u64> {
    let mut file = File::open(path).ok()?;
    let mut buf = vec![0u8; 1 << 20];
    let mut pending = [0u8; 8];
    let (mut sum, mut have) = (OFFSET, 0usize);
    loop {
        let n = file.read(&mut buf).ok()?;
        if n == 0 {
            break;
        }
        let mut i = 0;
        if have > 0 {
            let take = (8 - have).min(n);
            pending[have..have + take].copy_from_slice(&buf[..take]);
            have += take;
            i = take;
            if have == 8 {
                sum = step(sum, u64::from_le_bytes(pending));
                have = 0;
            }
        }
        while i + 8 <= n {
            sum = step(sum, u64::from_le_bytes(buf[i..i + 8].try_into().ok()?));
            i += 8;
        }
        if i < n {
            have = n - i;
            pending[..have].copy_from_slice(&buf[i..n]);
        }
    }
    for &byte in &pending[..have] {
        sum = step(sum, u64::from(byte));
    }
    Some(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_a_changed_byte_and_keeps_the_same_for_the_same_bytes() {
        let folder = std::env::temp_dir().join(format!("anvillm-checksum-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let file = folder.join("data.bin");
        let data: Vec<u8> = (0..100_003u32).map(|i| (i * 7 % 251) as u8).collect();
        std::fs::write(&file, &data).unwrap();
        let first = of_file(&file).unwrap();
        assert_eq!(of_file(&file), Some(first));
        assert_eq!(of_file(&folder.join("none.bin")), None);
        for at in [0usize, data.len() / 2, data.len() - 1] {
            let mut changed = data.clone();
            changed[at] ^= 1;
            std::fs::write(&file, &changed).unwrap();
            assert_ne!(of_file(&file), Some(first), "byte {at}");
        }
        std::fs::remove_dir_all(folder).unwrap();
    }
}
