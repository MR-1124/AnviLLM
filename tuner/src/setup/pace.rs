//! How fast a download goes and how long it still takes, from the last half minute.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

const LOOK_BACK: Duration = Duration::from_secs(30);
/// Before that, a guess would only jump around.
const AT_LEAST: Duration = Duration::from_secs(3);

#[derive(Default)]
pub struct Pace(VecDeque<(Instant, u64)>);

impl Pace {
    /// Bytes in a second.
    pub fn add(&mut self, now: Instant, done: u64) -> Option<f64> {
        self.0.push_back((now, done));
        while self.0.front().is_some_and(|&(then, _)| now - then > LOOK_BACK) {
            self.0.pop_front();
        }
        let &(then, before) = self.0.front()?;
        let speed = done.saturating_sub(before) as f64 / (now - then).as_secs_f64();
        (now - then >= AT_LEAST && speed > 0.0).then_some(speed)
    }

    /// After a break, or for another kind of work.
    pub fn forget(&mut self) {
        self.0.clear();
    }
}

pub fn time_left(seconds: f64) -> String {
    let minutes = (seconds / 60.0).ceil() as u64;
    match minutes {
        0 | 1 => "about a minute left".to_owned(),
        2..60 => format!("about {minutes} minutes left"),
        _ if minutes % 60 == 0 => format!("about {} h left", minutes / 60),
        _ => format!("about {} h {} min left", minutes / 60, minutes % 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn goes_by_the_last_half_minute() {
        let (start, mut pace) = (Instant::now(), Pace::default());
        assert_eq!(pace.add(start, 0), None);
        assert_eq!(pace.add(start + Duration::from_secs(10), 1000), Some(100.0));
        assert_eq!(pace.add(start + Duration::from_secs(40), 1300), Some(10.0));
        assert_eq!(pace.add(start + Duration::from_secs(80), 1300), None, "nothing comes any more");
    }

    #[test]
    fn says_the_time_in_words() {
        let words = [20.0, 1800.0, 7200.0, 8000.0].map(time_left);
        assert_eq!(words, ["about a minute left", "about 30 minutes left", "about 2 h left", "about 2 h 14 min left"]);
    }
}
