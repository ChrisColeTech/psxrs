//! RFC 3339 text for libSceRtc, as pure functions over a tick (microseconds from 0001-01-01).
//!
//! - Formatting: the UTC tick moved by the zone, as `YYYY-MM-DDThh:mm:ss.cc` (two fraction
//!   digits: hundredths of a second), then `Z` for zone 0 or `+hh:mm` / `-hh:mm`; the zone
//!   text is cut to seven characters (the console builds it in an 8-byte buffer). A local time
//!   before year 1 or after year 9999 is the invalid-value error.
//! - Parsing: six fields read as C's `%hu` (white space and a sign allowed, the value narrowed
//!   to 16 bits) separated by `-`, `-`, `T`, `:`, `:`; an optional `.fraction` (the first six
//!   digits count, fewer are scaled up); the date-time is checked like `sceRtcCheckValid`;
//!   then `Z` or the end (UTC), or a sign and `hh:mm` read as `%02d` each. The local tick is
//!   stored before the zone is read, so a bad zone fails with the local tick written.
//!
//! reference-matched: rps5e `ps5hle/src/rtc.rs:771-797` (format), `:905-976` (parse and its
//! store-then-fail order), `:22,42` (codes, the greatest tick); the scans are `ps5_rtc_scan`.

use crate::ps5_rtc_scan::Cursor;
use crate::startup_rtc_calendar::DateTime;

pub(crate) const INVALID_VALUE: u64 = 0x80b5_0003;
/// 9999-12-31 23:59:59.999999.
pub(crate) const GREATEST_TICK: u64 = 315_537_897_599_999_999;
const MICROS_PER_MINUTE: i128 = 60_000_000;
const ZONE_TEXT: usize = 7;

/// `utc` moved by `minutes`, when the result is a tick of years 1..=9999.
pub(crate) fn zoned(utc: u64, minutes: i32) -> Option<u64> {
    let local = i128::from(utc) + i128::from(minutes) * MICROS_PER_MINUTE;
    u64::try_from(local)
        .ok()
        .filter(|tick| *tick <= GREATEST_TICK)
}

pub(crate) fn format(utc: u64, zone_minutes: i32) -> Result<String, u64> {
    let local = zoned(utc, zone_minutes).ok_or(INVALID_VALUE)?;
    let time = DateTime::from_tick(local);
    let mut zone = if zone_minutes == 0 {
        String::from("Z")
    } else {
        let sign = if zone_minutes < 0 { '-' } else { '+' };
        let minutes = zone_minutes.unsigned_abs();
        format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
    };
    zone.truncate(ZONE_TEXT);
    Ok(format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:02}{zone}",
        time.year,
        time.month,
        time.day,
        time.hour,
        time.minute,
        time.second,
        time.microsecond / 10_000
    ))
}

/// What a parse leaves: the tick to store, if the text got that far, and the status.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Parsed {
    pub(crate) tick: Option<u64>,
    pub(crate) status: u64,
}

pub(crate) fn parse(text: &[u8]) -> Parsed {
    let fail = |tick| Parsed {
        tick,
        status: INVALID_VALUE,
    };
    let mut cursor = Cursor { text, at: 0 };
    let mut fields = [0u16; 6];
    for (index, field) in fields.iter_mut().enumerate() {
        let Some(value) = cursor.unsigned_short() else {
            return fail(None);
        };
        *field = value;
        if let Some(separator) = b"--T::".get(index)
            && !cursor.take(*separator)
        {
            return fail(None);
        }
    }
    let [year, month, day, hour, minute, second] = fields;
    let microsecond = if cursor.take(b'.') {
        cursor.fraction()
    } else {
        0
    };
    let time = DateTime {
        year,
        month,
        day,
        hour,
        minute,
        second,
        microsecond,
    };
    if let Err(status) = time.check() {
        return Parsed { tick: None, status };
    }
    let local = time.tick();
    if cursor.peek().is_none() || cursor.take(b'Z') {
        return Parsed {
            tick: Some(local),
            status: 0,
        };
    }
    let negative = cursor.take(b'-');
    if !negative && !cursor.take(b'+') {
        return fail(Some(local));
    }
    let Some(hours) = cursor.two_wide() else {
        return fail(Some(local));
    };
    let minutes = cursor.take(b':').then(|| cursor.two_wide()).flatten();
    let Some(minutes) = minutes else {
        return fail(Some(local));
    };
    let zone = (hours * 60 + minutes) * if negative { -1 } else { 1 };
    let utc = i128::from(local) - i128::from(zone) * MICROS_PER_MINUTE;
    match u64::try_from(utc) {
        Ok(tick) => Parsed {
            tick: Some(tick),
            status: 0,
        },
        Err(_) => fail(Some(local)),
    }
}
