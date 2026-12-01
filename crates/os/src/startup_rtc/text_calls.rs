//! `sceRtcParseDateTime(utcTick, text)`, `sceRtcFormatRFC2822(text, utcTick, zoneMinutes)` and
//! `sceRtcGetDayOfWeek(year, month, day)`. Where the references differ, each stops by name.
//!
//! - **Parsing** (`date_text.rs` has the forms and their evidence). The tick is stored less
//!   the zone. A second of 60 keeps the tick that was there, and only moves it. A null pointer
//!   is INVALID_POINTER, and so is one that cannot be read or written (AnyPS5
//!   `docs/dev/debt/libSceRtc.md:26`, rps5e `ps5hle/src/rtc.rs:1472-1489`).
//! - **Formatting:** `Thu, 29 Feb 2024 14:04:56 +0130`, the local time and its zone. A null
//!   text is INVALID_POINTER; a null tick is the current time. reference-matched: shadPS4Plus
//!   `rtc/rtc.cpp:108-257`, rps5e `rtc.rs:1044-1099`, AnyPS5-ps4 `libSceRtc/Export.cpp:614-628`,
//!   PS4Recomp `libSceRtc/ps4_rtc.c:248-264`; pspautotests' expected text has the same form.
//!   shadPS4Plus writes these in other ways, or the others refuse them: a zone past 23:59, of
//!   -59 to -1 minutes, or with 1 to 9 minutes past the hour; and years outside 1000 to 9999.
//! - **The day of the week** is 0 for Sunday. The year, the month and the day are checked in
//!   that order. reference-matched: the same four (`rtc.cpp:525-560`, `rtc.rs:531-541`,
//!   `Export.cpp:372-377`, `ps4_rtc.c:341-349`). Years past 9999 depend on the title's SDK
//!   version in two of them.

use super::date_text::{Refused, parse, rfc2822};
use super::{INVALID_POINTER, RTC, now_tick, read_tick, write_tick};
use crate::ps5_rtc::guest_text;
use crate::startup_rtc_calendar::{DateTime, MICROS_PER_DAY};
use crate::{Args, Registry, RegistryError, Value};

const PARSE: &str = "sceRtcParseDateTime";
const FORMAT: &str = "sceRtcFormatRFC2822";
const DAY_OF_WEEK: &str = "sceRtcGetDayOfWeek";
const MICROS_PER_MINUTE: i64 = 60_000_000;
const INVALID_YEAR: u64 = 0x80b5_0008;
const INVALID_MONTH: u64 = 0x80b5_0009;
const INVALID_DAY: u64 = 0x80b5_000a;

type Function = fn(&dyn Args) -> Result<u64, RegistryError>;

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let functions: [(&str, &str, usize, Function); 3] = [
        ("NxEI1KByvCI", PARSE, 2, parse_date_time),
        ("eiuobaF-hK4", FORMAT, 3, format_rfc2822),
        ("CyIK-i4XdgQ", DAY_OF_WEEK, 3, day_of_week),
    ];
    for (nid, name, arity, function) in functions {
        let call = move |args: &dyn Args| function(args).map(Value::Integer);
        registry.register_with_arity(RTC, nid, name, arity, std::sync::Arc::new(call))?;
    }
    Ok(())
}

fn unsettled(name: &str, what: &str) -> RegistryError {
    let detail = format!("{what}, which the references differ on");
    RegistryError::new("Unimplemented", name, detail)
}

fn parse_date_time(args: &dyn Args) -> Result<u64, RegistryError> {
    let (output, input) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if output == 0 || input == 0 {
        return Ok(INVALID_POINTER);
    }
    let Ok(text) = guest_text(args, input) else {
        return Ok(INVALID_POINTER);
    };
    let (date, zone) = match parse(&text) {
        Ok(parsed) => parsed,
        Err(Refused::Code(code)) => return Ok(code),
        Err(Refused::Unsettled(form)) => return Err(unsettled(PARSE, form)),
    };
    let Ok(previous) = read_tick(args, output) else {
        return Ok(INVALID_POINTER);
    };
    let local = date.check().map_or(previous, |()| date.tick());
    let utc = local.wrapping_add_signed(-zone * MICROS_PER_MINUTE);
    Ok(match write_tick(args, output, utc) {
        Ok(()) => 0,
        Err(_) => INVALID_POINTER,
    })
}

fn format_rfc2822(args: &dyn Args) -> Result<u64, RegistryError> {
    let (output, input) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if output == 0 {
        return Ok(INVALID_POINTER);
    }
    let utc = match input {
        0 => now_tick()?,
        input => read_tick(args, input)?,
    };
    let zone = args.integer(2).unwrap_or(0) as u32 as i32;
    if !(-1439..=1439).contains(&zone)
        || (-59..0).contains(&zone)
        || (1..10).contains(&(zone.unsigned_abs() % 60))
    {
        return Err(unsettled(FORMAT, "this time zone"));
    }
    let moved = i128::from(utc) + i128::from(zone) * i128::from(MICROS_PER_MINUTE);
    let first = |year| DateTime {
        year,
        month: 1,
        day: 1,
        ..DateTime::default()
    };
    let years = first(1000).tick()..first(10_000).tick();
    let local = u64::try_from(moved)
        .ok()
        .filter(|local| years.contains(local))
        .ok_or_else(|| unsettled(FORMAT, "a year outside 1000 to 9999"))?;
    let mut text = rfc2822(local, zone).into_bytes();
    text.push(0);
    args.write_memory(output, &text)?;
    Ok(0)
}

fn day_of_week(args: &dyn Args) -> Result<u64, RegistryError> {
    let field = |index| args.integer(index).unwrap_or(0) as u32 as i32;
    let (year, month, day) = (field(0), field(1), field(2));
    if year > 9999 {
        return Err(unsettled(DAY_OF_WEEK, "a year past 9999"));
    }
    let Some(year) = u16::try_from(year).ok().filter(|year| *year > 0) else {
        return Ok(INVALID_YEAR);
    };
    let Some(month) = u16::try_from(month).ok() else {
        return Ok(INVALID_MONTH);
    };
    let date = DateTime {
        year,
        month,
        // A day that does not fit becomes 0, which is refused after the month is checked.
        day: u16::try_from(day).unwrap_or(0),
        ..DateTime::default()
    };
    Ok(match date.check() {
        Ok(()) => (date.tick() / MICROS_PER_DAY + 1) % 7,
        Err(code @ (INVALID_MONTH | INVALID_DAY)) => code,
        Err(_) => INVALID_YEAR,
    })
}
