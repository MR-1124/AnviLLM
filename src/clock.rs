//! The time of a message, in words.

use std::time::{SystemTime, UNIX_EPOCH};

const DAY: i64 = 24 * 60 * 60;
const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];

/// Seconds since 1970, the same everywhere on earth. This is what is saved.
pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

/// The hour on the clock on the wall.
pub fn hour() -> u32 {
    let time = now();
    let hour = ((time + zone(time)).rem_euclid(DAY) / 3600) as u32;
    // Only for trying the window out.
    #[cfg(not(windows))]
    let hour = std::env::var("ANVILLM_HOUR").ok().and_then(|hour| hour.parse().ok()).unwrap_or(hour);
    hour
}

/// "11:42", with the day when it was not today.
pub fn label(time: i64) -> String {
    let now = now();
    words(time + zone(time), now + zone(now))
}

/// "22 Dec 2026", for a text that is read later.
pub fn day(time: i64) -> String {
    let (year, month, day) = date(time + zone(time));
    format!("{day} {} {year}", MONTHS[month - 1])
}

/// "22 Dec 2026, 11:42"
pub fn full(time: i64) -> String {
    let wall = time + zone(time);
    format!("{}, {:02}:{:02}", day(time), wall.rem_euclid(DAY) / 3600, wall.rem_euclid(3600) / 60)
}

fn words(time: i64, now: i64) -> String {
    let clock = format!("{:02}:{:02}", time.rem_euclid(DAY) / 3600, time.rem_euclid(3600) / 60);
    let (year, month, day) = date(time);
    match now.div_euclid(DAY) - time.div_euclid(DAY) {
        0 => clock,
        1 => format!("Yesterday {clock}"),
        _ if year == date(now).0 => format!("{day} {} {clock}", MONTHS[month - 1]),
        _ => format!("{day} {} {year}", MONTHS[month - 1]),
    }
}

/// Year, month and day. The count starts in March, so that a leap day is the last of its year.
fn date(time: i64) -> (i64, usize, i64) {
    let days = time.div_euclid(DAY) + 719_468;
    let era = days.div_euclid(146_097);
    let day = days.rem_euclid(146_097);
    let year = (day - day / 1_460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    let january = month >= 10;
    let number = if january { month - 9 } else { month + 3 };
    (year + era * 400 + i64::from(january), number as usize, day - (153 * month + 2) / 5 + 1)
}

/// How far the clock on the wall is ahead at that time, in seconds.
#[cfg(windows)]
fn zone(time: i64) -> i64 {
    use windows_sys::Win32::Foundation::SYSTEMTIME;
    use windows_sys::Win32::System::Time::SystemTimeToTzSpecificLocalTime;

    let (year, month, day) = date(time);
    let of_day = time.rem_euclid(DAY);
    let world = SYSTEMTIME {
        wYear: year as u16,
        wMonth: month as u16,
        wDay: day as u16,
        wHour: (of_day / 3600) as u16,
        wMinute: (of_day % 3600 / 60) as u16,
        ..Default::default()
    };
    let mut wall = SYSTEMTIME::default();
    // SAFETY: both point to a time of this function. No time zone means the computer's own.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &world, &mut wall) } == 0 {
        return 0;
    }
    let minutes = |time: &SYSTEMTIME| i64::from(time.wHour) * 60 + i64::from(time.wMinute);
    let days = match (wall.wDay == world.wDay, wall.wDay == world.wDay + 1 || (wall.wDay == 1 && world.wDay > 1)) {
        (true, _) => 0,
        (false, true) => 1,
        (false, false) => -1,
    };
    days * DAY + (minutes(&wall) - minutes(&world)) * 60
}

/// Other systems are only for trying the window out, so they show the time of Greenwich.
#[cfg(not(windows))]
fn zone(_: i64) -> i64 {
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_the_day_only_when_it_helps() {
        // 22 December 2026, 11:42.
        let now = 1_797_939_720;
        assert_eq!(date(now), (2026, 12, 22));
        assert_eq!(words(now, now), "11:42");
        assert_eq!(words(now - 12 * 3600, now), "Yesterday 23:42");
        assert_eq!(words(now - 5 * DAY, now), "17 Dec 11:42");
        assert_eq!(words(now - 360 * DAY, now), "27 Dec 2025");
        assert_eq!(date(1_709_164_800), (2024, 2, 29));
        assert_eq!(date(0), (1970, 1, 1));
    }
}
