//! Keeps Windows from slowing this process down while it is in the background.
//!
//! Windows 11 puts a process whose window is covered or small into "efficiency mode": lower clocks,
//! efficiency cores and coarse timers. RustingStrata's own program opts out for good in `main.rs`;
//! here it is switched off while the model works. After that Windows decides again, as at the start
//! of the program.

use std::sync::Mutex;

/// How many guards are alive. The lock is held while Windows is told, so the last call always wins.
static AWAKE: Mutex<usize> = Mutex::new(0);

/// EXECUTION_SPEED of PROCESS_POWER_THROTTLING_STATE.
const SPEED: u32 = 1;
/// The same with IGNORE_TIMER_RESOLUTION.
const BOTH: u32 = SPEED | 4;

/// Which of the two we decide ourselves, always as "don't throttle". 0 gives both back to Windows.
/// A state bit that is set would throttle the program even in front, so the state stays 0.
#[cfg(windows)]
fn decide(control: u32) -> bool {
    #[repr(C)]
    struct State {
        version: u32,
        control: u32,
        state: u32,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetCurrentProcess() -> *mut core::ffi::c_void;
        fn SetProcessInformation(p: *mut core::ffi::c_void, class: i32, info: *mut core::ffi::c_void, size: u32) -> i32;
    }
    let mut state = State { version: 1, control, state: 0 };
    // ProcessPowerThrottling = 4.
    unsafe { SetProcessInformation(GetCurrentProcess(), 4, (&raw mut state).cast(), size_of::<State>() as u32) != 0 }
}

#[cfg(not(windows))]
fn decide(_control: u32) -> bool {
    true
}

/// Asks Windows for full speed for this process until dropped. Guards may nest.
pub struct Awake(());

/// Starts a guard for one piece of work of the model.
pub fn awake() -> Awake {
    let mut alive = AWAKE.lock().unwrap_or_else(|held| held.into_inner());
    // Before Windows 11 the timer bit is not known: then the speed alone.
    if *alive == 0 && !decide(BOTH) {
        decide(SPEED);
    }
    *alive += 1;
    Awake(())
}

impl Drop for Awake {
    fn drop(&mut self) {
        let mut alive = AWAKE.lock().unwrap_or_else(|held| held.into_inner());
        *alive -= 1;
        if *alive == 0 {
            decide(0);
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn guards_nest_and_windows_accepts_both_ways() {
        assert!(decide(BOTH));
        assert!(decide(0));
        let outer = awake();
        drop(awake());
        assert_eq!(*AWAKE.lock().unwrap(), 1);
        drop(outer);
        assert_eq!(*AWAKE.lock().unwrap(), 0);
    }
}
