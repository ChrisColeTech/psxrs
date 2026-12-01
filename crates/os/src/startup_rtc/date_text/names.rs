//! The names in a date text, and `sceRtcFormatRFC2822`'s text, which uses their first letters.

use crate::startup_rtc_calendar::{DateTime, MICROS_PER_DAY};

pub(super) const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
pub(super) const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The text for a local tick of years 1000 to 9999 and its zone.
pub(in crate::startup_rtc) fn rfc2822(local: u64, zone: i32) -> String {
    let date = DateTime::from_tick(local);
    let weekday = WEEKDAYS[((local / MICROS_PER_DAY + 1) % 7) as usize];
    let month = MONTHS[usize::from(date.month) - 1];
    let (sign, offset) = (if zone < 0 { '-' } else { '+' }, zone.unsigned_abs());
    format!(
        "{}, {:02} {} {:04} {:02}:{:02}:{:02} {sign}{:02}{:02}",
        &weekday[..3],
        date.day,
        &month[..3],
        date.year,
        date.hour,
        date.minute,
        date.second,
        offset / 60,
        offset % 60
    )
}
