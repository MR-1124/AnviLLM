//! Drives on Linux.

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

pub fn free(folder: &Path) -> Option<u64> {
    let out = std::process::Command::new("df").args(["-B1", "--output=avail", "--"]).arg(folder).output().ok()?;
    String::from_utf8(out.stdout).ok()?.lines().nth(1)?.trim().parse().ok()
}

/// Other drives where this user can write, not the system's own and not one in the network.
pub fn drives() -> Vec<PathBuf> {
    let mounts = std::fs::read_to_string("/proc/self/mounts").unwrap_or_default();
    places(&mounts).into_iter().filter(|place| writable(place)).collect()
}

fn places(mounts: &str) -> Vec<PathBuf> {
    let places = mounts.lines().filter_map(|line| {
        let mut parts = line.split(' ');
        let (device, place, kind) = (parts.next()?, parts.next()?, parts.next()?);
        let usual = ["/mnt/", "/media/", "/run/media/", "/data", "/srv"].iter().any(|start| place.starts_with(start));
        // One large file has no room on vfat.
        (device.starts_with("/dev/") && usual && kind != "vfat").then(|| PathBuf::from(plain(place)))
    });
    places.collect()
}

/// The kernel writes a space as `\040`, and so on.
fn plain(place: &str) -> String {
    [("\\040", " "), ("\\011", "\t"), ("\\012", "\n"), ("\\134", "\\")].iter().fold(place.to_owned(), |text, (from, to)| text.replace(from, to))
}

fn writable(place: &Path) -> bool {
    std::process::Command::new("test").arg("-w").arg(place).status().is_ok_and(|status| status.success())
}

/// `false` too when the kernel doesn't know, such as for some file systems on several drives.
pub fn turns(folder: &Path) -> bool {
    let Ok(about) = std::fs::metadata(folder) else { return false };
    // As the kernel's `major` and `minor`.
    let device = about.dev();
    let major = ((device >> 8) & 0xfff) | ((device >> 32) & !0xfff);
    let minor = (device & 0xff) | ((device >> 12) & !0xff);
    std::fs::canonicalize(format!("/sys/dev/block/{major}:{minor}")).is_ok_and(|place| any_turns(&place))
}

/// Goes from a partition to its drive, and from an encrypted or combined one to those below it.
fn any_turns(place: &Path) -> bool {
    if let Ok(below) = std::fs::read_dir(place.join("slaves")) {
        let below: Vec<_> = below.flatten().filter_map(|entry| std::fs::canonicalize(entry.path()).ok()).collect();
        if !below.is_empty() {
            return below.iter().any(|place| any_turns(place));
        }
    }
    let drive = if place.join("partition").exists() { place.parent().unwrap_or(place) } else { place };
    std::fs::read_to_string(drive.join("queue/rotational")).is_ok_and(|text| text.trim() == "1")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_users_other_drives() {
        let mounts = "/dev/nvme0n1p2 / ext4 rw 0 0\n/dev/sda1 /media/me/My\\040disk ext4 rw 0 0\n\
            tmpfs /run/media tmpfs rw 0 0\nserver:/x /mnt/net nfs rw 0 0\n/dev/sdb1 /media/me/STICK vfat rw 0 0\n";
        assert_eq!(places(mounts), [PathBuf::from("/media/me/My disk")]);
    }

    #[test]
    fn a_partition_on_an_encrypted_drive_is_as_slow_as_the_drive() {
        let top = std::env::temp_dir().join(format!("anvillm-disk-{}", std::process::id()));
        let (drive, part, crypt) = (top.join("sda"), top.join("sda/sda1"), top.join("dm-0"));
        std::fs::create_dir_all(drive.join("queue")).unwrap();
        std::fs::create_dir_all(&part).unwrap();
        std::fs::create_dir_all(crypt.join("slaves")).unwrap();
        std::fs::write(part.join("partition"), "1").unwrap();
        std::os::unix::fs::symlink(&part, crypt.join("slaves/sda1")).unwrap();
        for (text, slow) in [("1\n", true), ("0\n", false)] {
            std::fs::write(drive.join("queue/rotational"), text).unwrap();
            assert_eq!((any_turns(&part), any_turns(&crypt)), (slow, slow));
        }
        std::fs::remove_dir_all(top).unwrap();
    }
}
