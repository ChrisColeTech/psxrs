//! Date texts for libSceRtc, as pure functions. `parse` reads `sceRtcParseDateTime`'s three forms:
//!
//! - RFC 3339: `2024-02-29T12:34:56`, an optional fraction, then `Z` or `+hh:mm` / `-hh:mm`;
//! - RFC 2822: `Thu, 29 Feb 2024 12:34:56`, with the weekday whole or in three letters, then
//!   nothing, or a space and `+hhmm`, `-hhmm`, `GMT`, `UT`, `UTC` or `Z`;
//! - asctime: `Thu Feb 29 12:34:56 2024`, or `Thu Jan  1 ...`, which is UTC.
//!
//! **Only what is settled is answered. Anything looser that rps5e or AnyPS5-ps4 reads stops by
//! name**, because the references differ on it: blanks in front, lower case, other separators, one
//! digit for two, a year of two digits, whole month names, no seconds, zone names and letters, a
//! blank with no zone after it, bad zone digits, zones past 23:59, and dates that are not valid
//! in the last two forms. A text that none of the forms fits is BAD_PARSE.
//!
//! reference-matched: rps5e `ps5hle/src/rtc.rs:1195-1469`, AnyPS5-ps4 `libSceRtc/Export.cpp:
//! 186-353,647-659`, PS4Recomp `pkg/runtime/modules/libSceRtc/ps4_rtc.c:534-575`.
//!
//! **The zone is subtracted. shadPS4Plus (`rtc/rtc.cpp:743-836`) adds it in both RFC forms.** The
//! three above subtract it, and so do:
//! - pspautotests' expected results (`tests/rtc/convert.expected`): `2010-09-20T07:12:15.00+01:00`
//!   is 06:12:15 UTC. They also refuse a date without a zone, a space for the `T`, no weekday, and
//!   extra spaces, and read a whole weekday;
//! - a PS5 (13.60) for an RFC 3339 text (AnyPS5 `docs/dev/debt/libSceRtc.md:31`), which also
//!   takes a second of 60, keeps the tick that was there and moves it by the zone;
//! - RFC 3339 (4.2) and RFC 2822 (3.3): the offset is local time minus UTC.
//!
//! The RFC 2822 offset has no console result of its own. A fraction is RFC 3339's (5.6), as in
//! the three above; shadPS4Plus takes its first two digits as microseconds. The PS5's answer to
//! a blank without a zone depends on the byte after the text (the same notes, line 9).

mod names;
mod scan;

pub(super) use self::names::rfc2822;
use self::names::{MONTHS, WEEKDAYS};
use self::scan::Text;
use crate::startup_rtc_calendar::{DateTime, INVALID_SECOND};

pub(super) const BAD_PARSE: u64 = 0x80b5_0007;
const LEAP_SECOND: u16 = 60;

/// Why there is no answer from a text, or no text from a date.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Refused {
    /// The function's answer.
    Code(u64),
    /// What the references differ on.
    Unsettled(&'static str),
}

pub(super) const BAD: Refused = Refused::Code(BAD_PARSE);

/// The date and its zone, in minutes east of UTC.
pub(super) fn parse(bytes: &[u8]) -> Result<(DateTime, i64), Refused> {
    let mut text = Text::new(bytes);
    if text.blanks() > 0 {
        text.loose("blanks in front");
    }
    let parsed = if text.peek().is_ascii_digit() {
        rfc3339(&mut text)?
    } else {
        named(&mut text)?
    };
    text.settled(parsed)
}

fn rfc3339(text: &mut Text<'_>) -> Result<(DateTime, i64), Refused> {
    let mut date = DateTime {
        year: text.exactly(4)?,
        ..DateTime::default()
    };
    text.take(b"-")?;
    date.month = text.exactly(2)?;
    text.take(b"-")?;
    date.day = text.exactly(2)?;
    text.usual(b"Tt", "a lower-case t or z")?;
    date.hour = text.exactly(2)?;
    text.take(b":")?;
    date.minute = text.exactly(2)?;
    text.take(b":")?;
    date.second = text.exactly(2)?;
    if text.take(b".").is_ok() {
        date.microsecond = text.fraction();
    }
    let zone = match text.peek() {
        sign @ (b'+' | b'-') => {
            text.take(b"+-")?;
            let hours = text.exactly(2)?;
            text.take(b":")?;
            let minutes = text.exactly(2)?;
            text.zone(sign, hours, minutes)
        }
        _ => {
            text.usual(b"Zz", "a lower-case t or z")?;
            0
        }
    };
    match date.check() {
        Err(INVALID_SECOND) if date.second == LEAP_SECOND => Ok((date, zone)),
        Err(code) => Err(Refused::Code(code)),
        Ok(()) => Ok((date, zone)),
    }
}

/// A weekday, and then one of the two forms that begin with it.
fn named(text: &mut Text<'_>) -> Result<(DateTime, i64), Refused> {
    let (_, whole) = text.name(&WEEKDAYS)?;
    let comma = text.take(b",").is_ok();
    let blanks = text.blanks();
    let rfc2822 = text.peek().is_ascii_digit();
    if whole && !rfc2822 {
        text.loose("a whole weekday in an asctime date");
    }
    if comma != rfc2822 || blanks != 1 {
        text.loose("the text between the weekday and the date");
    }
    let parsed = if rfc2822 {
        rfc2822_date(text)?
    } else {
        (asctime(text)?, 0)
    };
    if parsed.0.check().is_err() {
        text.loose("a date that is not valid");
    }
    Ok(parsed)
}

fn rfc2822_date(text: &mut Text<'_>) -> Result<(DateTime, i64), Refused> {
    let mut date = DateTime {
        day: text.two()?,
        ..DateTime::default()
    };
    text.usual(b" -", "a date with hyphens")?;
    date.month = text.month(&MONTHS)?;
    text.usual(b" -", "a date with hyphens")?;
    date.year = match text.digits(4) {
        (year, 4) => year,
        (year, 2) => {
            text.loose("a year of two digits");
            year
        }
        _ => return Err(BAD),
    };
    text.take(b" ")?;
    date.hour = text.two()?;
    if date.hour > 25 {
        return Err(BAD);
    }
    text.take(b":")?;
    date.minute = text.two()?;
    if text.take(b" :")? == b' ' {
        text.loose("a time without seconds");
        return Ok((date, 0));
    }
    date.second = text.two()?;
    Ok((date, text.rfc2822_zone()?))
}

fn asctime(text: &mut Text<'_>) -> Result<DateTime, Refused> {
    let mut date = DateTime {
        month: text.month(&MONTHS)?,
        ..DateTime::default()
    };
    text.take(b" ")?;
    date.day = match text.take(b" ") {
        Ok(_) => text.exactly(1)?,
        Err(_) => text.two()?,
    };
    text.take(b" ")?;
    date.hour = text.two()?;
    text.take(b":")?;
    date.minute = text.two()?;
    text.take(b":")?;
    date.second = text.two()?;
    text.take(b" ")?;
    date.year = text.exactly(4)?;
    Ok(date)
}
