//! `--report FILE` measures this process for 20 seconds, adds one line to FILE and closes.
//!
//! Task Manager and `GetProcessTimes` count in clock ticks of 1/64 second. This window often
//! wakes on such a tick, works for a millisecond and is then charged for the whole tick. So on
//! Windows the report counts processor cycles instead, and gives the tick number beside it.

use std::io::Write;
use std::time::{Duration, Instant};

use slint::TimerMode;

use crate::app::Timers;
use crate::{memory, wakeups};

const SETTLE: Duration = Duration::from_secs(10);
const MEASURE: Duration = Duration::from_secs(20);

pub fn report(file: String, state: String, timers: &std::rc::Rc<Timers>) {
    let mut start: Option<(Instant, Used, wakeups::Counts)> = None;
    let again = std::rc::Rc::downgrade(timers);
    timers.report.start(TimerMode::Repeated, SETTLE, move || {
        let Some((began, before, counted)) = &start else {
            start = Some((Instant::now(), Used::now(), wakeups::counts()));
            if let Some(timers) = again.upgrade() {
                timers.report.set_interval(MEASURE);
            }
            return;
        };
        let counts = wakeups::counts();
        let line = format!(
            "{} {state}: {}, {:.1} MB, {} wake-ups ({} by timers), {} repaints, {} mouse events, \
             {} other events\n",
            env!("CARGO_PKG_VERSION"),
            Used::now().since(&before, began.elapsed()),
            memory::private_bytes().unwrap_or_default() as f64 / 1_048_576.0,
            counts.wakeups - counted.wakeups,
            counts.timers - counted.timers,
            counts.repaints - counted.repaints,
            counts.mouse - counted.mouse,
            counts.other_events - counted.other_events,
        );
        let written = std::fs::File::options()
            .create(true)
            .append(true)
            .open(&file)
            .and_then(|mut file| file.write_all(line.as_bytes()));
        if let Err(error) = written {
            crate::problem::show(&format!("Could not write {file}: {error}"));
        }
        let _ = slint::quit_event_loop();
    });
}

/// Processor time used so far.
#[cfg(windows)]
struct Used {
    cycles: u64,
    clock: u64,
    /// In units of 100 nanoseconds.
    ticks: u64,
}

#[cfg(windows)]
impl Used {
    fn now() -> Self {
        #[link(name = "kernel32")]
        extern "system" {
            fn GetCurrentProcess() -> isize;
            fn QueryProcessCycleTime(process: isize, cycles: *mut u64) -> i32;
            fn GetProcessTimes(
                process: isize,
                created: *mut u64,
                exited: *mut u64,
                kernel: *mut u64,
                user: *mut u64,
            ) -> i32;
        }
        let (mut cycles, mut kernel, mut user, mut unused) = (0, 0, 0, [0; 2]);
        let [created, exited] = &mut unused;
        // SAFETY: every pointer is to a local eight-byte value, the size of a FILETIME.
        let clock = unsafe {
            QueryProcessCycleTime(GetCurrentProcess(), &mut cycles);
            GetProcessTimes(GetCurrentProcess(), created, exited, &mut kernel, &mut user);
            std::arch::x86_64::_rdtsc()
        };
        Self { cycles, clock, ticks: kernel + user }
    }

    fn since(&self, before: &Self, time: Duration) -> String {
        let cycles = (self.cycles - before.cycles) as f64 / (self.clock - before.clock) as f64;
        let ticks = (self.ticks - before.ticks) as f64 / 1e7 / time.as_secs_f64();
        format!("{:.2}% of one core by cycles, {:.2}% by ticks", cycles * 100.0, ticks * 100.0)
    }
}

#[cfg(not(windows))]
struct Used(f64);

#[cfg(not(windows))]
impl Used {
    /// Seconds from the first number in schedstat, which is exact.
    fn now() -> Self {
        let text = std::fs::read_to_string("/proc/self/schedstat").unwrap_or_default();
        let nanoseconds = text.split(' ').next().and_then(|first| first.parse::<f64>().ok());
        Self(nanoseconds.unwrap_or_default() / 1e9)
    }

    fn since(&self, before: &Self, time: Duration) -> String {
        format!("{:.2}% of one core", (self.0 - before.0) / time.as_secs_f64() * 100.0)
    }
}
