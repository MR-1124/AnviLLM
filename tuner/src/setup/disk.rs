//! Where a model can go: how much room there is, and which drives are too slow for one.

use std::path::{Path, PathBuf};

const FOLDER: &str = "AnviLLM models";

/// The part of a path that is there already.
fn existing(folder: &Path) -> Option<&Path> {
    folder.ancestors().find(|folder| folder.is_dir())
}

/// Bytes that can still be written there.
pub fn free(folder: &Path) -> Option<u64> {
    system::free(existing(folder)?)
}

/// A hard disk with a turning plate. A part of the model is read from there while it answers.
pub fn is_slow(folder: &Path) -> bool {
    existing(folder).is_some_and(system::turns)
}

/// The user's own folder, or the drive with the most room if it is too full there. Never the
/// folder of the program, because that goes away with it.
pub fn suggested(enough: impl Fn(&Path) -> bool) -> PathBuf {
    let home = std::env::home_dir().unwrap_or_default().join(FOLDER);
    if enough(&home) {
        return home;
    }
    let mut others: Vec<_> = system::drives().iter().map(|drive| drive.join(FOLDER)).collect();
    others.retain(|folder| enough(folder) && !is_slow(folder));
    others.into_iter().max_by_key(|folder| free(folder)).unwrap_or(home)
}

#[cfg(windows)]
mod system {
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Component, Path, PathBuf, Prefix};

    use windows_sys::Win32::Foundation::{CloseHandle, INVALID_HANDLE_VALUE};
    use windows_sys::Win32::Storage::FileSystem::{
        CreateFileW, GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
    };
    use windows_sys::Win32::System::Ioctl::{
        PropertyStandardQuery, StorageDeviceSeekPenaltyProperty, DEVICE_SEEK_PENALTY_DESCRIPTOR, IOCTL_STORAGE_QUERY_PROPERTY,
        STORAGE_PROPERTY_QUERY,
    };
    use windows_sys::Win32::System::IO::DeviceIoControl;

    /// A drive in this computer, not a stick or one in the network.
    const FIXED: u32 = 3;

    fn wide(path: &Path) -> Vec<u16> {
        path.as_os_str().encode_wide().chain([0]).collect()
    }

    pub fn free(folder: &Path) -> Option<u64> {
        let mut bytes = 0;
        // SAFETY: the name ends with a zero, and the number is there until the call returns.
        let found = unsafe { GetDiskFreeSpaceExW(wide(folder).as_ptr(), &mut bytes, std::ptr::null_mut(), std::ptr::null_mut()) };
        (found != 0).then_some(bytes)
    }

    pub fn drives() -> Vec<PathBuf> {
        // SAFETY: neither call keeps anything, and the names end with a zero.
        let (there, fixed) = (unsafe { GetLogicalDrives() }, |drive: &PathBuf| unsafe { GetDriveTypeW(wide(drive).as_ptr()) } == FIXED);
        let named = |at: u8| PathBuf::from(format!("{}:\\", (b'A' + at) as char));
        (0..26).filter(|at| there & (1 << at) != 0).map(named).filter(fixed).collect()
    }

    /// `false` too when Windows doesn't know.
    pub fn turns(folder: &Path) -> bool {
        let Some(Component::Prefix(prefix)) = folder.components().next() else { return false };
        let (Prefix::Disk(letter) | Prefix::VerbatimDisk(letter)) = prefix.kind() else { return false };
        let name = wide(Path::new(&format!(r"\\.\{}:", letter as char)));
        let query = STORAGE_PROPERTY_QUERY {
            PropertyId: StorageDeviceSeekPenaltyProperty,
            QueryType: PropertyStandardQuery,
            AdditionalParameters: [0],
        };
        // SAFETY: the drive is only asked, without the right to read it. Both structures are plain
        // numbers, their sizes are given along, and they are there until the calls return.
        unsafe {
            let mut answer: DEVICE_SEEK_PENALTY_DESCRIPTOR = std::mem::zeroed();
            let shared = FILE_SHARE_READ | FILE_SHARE_WRITE;
            let drive = CreateFileW(name.as_ptr(), 0, shared, std::ptr::null(), OPEN_EXISTING, 0, std::ptr::null_mut());
            if drive == INVALID_HANDLE_VALUE {
                return false;
            }
            let mut length = 0;
            let known = DeviceIoControl(
                drive,
                IOCTL_STORAGE_QUERY_PROPERTY,
                (&raw const query).cast(),
                size_of_val(&query) as u32,
                (&raw mut answer).cast(),
                size_of_val(&answer) as u32,
                &mut length,
                std::ptr::null_mut(),
            );
            CloseHandle(drive);
            known != 0 && answer.IncursSeekPenalty
        }
    }
}

/// Only to try the window.
#[cfg(not(windows))]
mod system {
    use std::path::{Path, PathBuf};

    pub fn free(folder: &Path) -> Option<u64> {
        let out = std::process::Command::new("df").args(["-B1", "--output=avail"]).arg(folder).output().ok()?;
        String::from_utf8(out.stdout).ok()?.lines().nth(1)?.trim().parse().ok()
    }

    pub fn drives() -> Vec<PathBuf> {
        Vec::new()
    }

    pub fn turns(_folder: &Path) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asks_for_a_folder_that_is_not_made_yet() {
        let folder = std::env::temp_dir().join("not/made/yet");
        assert!(free(&folder) > Some(0) && !folder.exists());
    }

    #[test]
    fn the_users_own_folder_comes_first() {
        assert!(suggested(|_| true).ends_with(FOLDER));
        assert!(suggested(|_| false).ends_with(FOLDER), "then it says that there is too little room");
    }
}
