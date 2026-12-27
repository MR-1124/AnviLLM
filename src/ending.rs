//! Ends the program while the model still works.
//!
//! The usual way out lets every library clean up after itself. CUDA then takes down what the
//! model's thread is still using, and the program crashes. Nothing needs that cleaning: the chat is
//! saved, and the system gives back all memory, on the graphics card too.

#[cfg(windows)]
pub fn at_once() -> ! {
    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn TerminateProcess(process: isize, code: u32) -> i32;
    }
    // SAFETY: It stops all threads of this program and doesn't return. `abort` is never reached.
    unsafe { TerminateProcess(GetCurrentProcess(), 0) };
    std::process::abort()
}

#[cfg(not(windows))]
pub fn at_once() -> ! {
    extern "C" {
        fn _exit(code: i32) -> !;
    }
    // SAFETY: It ends the program without running anything else.
    unsafe { _exit(0) }
}
