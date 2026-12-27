//! A picture from the clipboard, such as a screenshot.

/// The bitmap without its file header. When there is text as well, the text is usually meant.
#[cfg(windows)]
pub fn picture(also_beside_text: bool) -> Option<Vec<u8>> {
    use std::ffi::c_void;

    #[link(name = "user32")]
    extern "system" {
        fn IsClipboardFormatAvailable(format: u32) -> i32;
        fn OpenClipboard(window: isize) -> i32;
        fn GetClipboardData(format: u32) -> *mut c_void;
        fn CloseClipboard() -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GlobalLock(memory: *mut c_void) -> *const u8;
        fn GlobalUnlock(memory: *mut c_void) -> i32;
        fn GlobalSize(memory: *mut c_void) -> usize;
    }
    const BITMAP: u32 = 8;
    const TEXT: u32 = 13;

    // SAFETY: the memory belongs to the clipboard and is only read while the clipboard is open
    // and the memory is locked. Every step that worked is undone before returning.
    unsafe {
        if IsClipboardFormatAvailable(BITMAP) == 0
            || (!also_beside_text && IsClipboardFormatAvailable(TEXT) != 0)
            || OpenClipboard(0) == 0
        {
            return None;
        }
        let memory = GetClipboardData(BITMAP);
        let bytes = if memory.is_null() { std::ptr::null() } else { GlobalLock(memory) };
        let copy = (!bytes.is_null()).then(|| {
            let copy = std::slice::from_raw_parts(bytes, GlobalSize(memory)).to_vec();
            GlobalUnlock(memory);
            copy
        });
        CloseClipboard();
        copy
    }
}

#[cfg(not(windows))]
pub fn picture(_also_beside_text: bool) -> Option<Vec<u8>> {
    None
}
