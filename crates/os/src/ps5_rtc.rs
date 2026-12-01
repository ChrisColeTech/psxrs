//! libSceRtc conversions a PS5 title imports beyond the tick family in `startup_rtc`.
//!
//! - `sceRtcGetCurrentClock(*dateTime, zoneMinutes)`: now, moved by the caller's zone; a null
//!   output is the uninitialized answer, a result outside years 1..=9999 the invalid value.
//! - `sceRtcGetTime_t(*dateTime, *time)`: the checked date-time as seconds from 1970 (a
//!   date before 1970 is 0); `sceRtcSetTime_t(*dateTime, time)`: the reverse, a negative or
//!   unrepresentable time being the invalid value.
//! - `sceRtcFormatRFC3339(*text, *utcTick, zoneMinutes)`: at most 31 characters and the
//!   terminator; a null tick formats the current time. `sceRtcParseRFC3339(*utcTick, *text)`:
//!   the text (up to 4096 bytes) parsed; see `ps5_rtc/rfc3339.rs`.
//!
//! reference-matched: rps5e `ps5hle/src/rtc.rs:459-467` (current clock), `:582-591,731-750`
//! (time_t both ways), `:979-1021` (the RFC 3339 calls), `:20-22,46` (codes, the input limit).

mod rfc3339;
mod scan;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use self::rfc3339::{GREATEST_TICK, INVALID_VALUE};
use crate::startup_rtc_calendar::{DateTime, UNIX_EPOCH_TICKS};
use crate::{Args, Registry, RegistryError, Value};

const RTC: &str = "libSceRtc";
const UNINITIALIZED: u64 = 0x7ffe_f9fe;
const INVALID_POINTER: u64 = 0x80b5_0002;
const MICROS_PER_SECOND: u64 = 1_000_000;
/// The formatted text without its terminator.
const TEXT_LENGTH: usize = 31;
const INPUT_LIMIT: usize = 4096;
const INPUT_STEP: usize = 64;

type Reply = Result<u64, RegistryError>;
type Function = fn(&dyn Args) -> Reply;

fn now_tick() -> Result<u64, RegistryError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| RegistryError::new(RTC, "tick", "host time predates epoch"))?;
    Ok(UNIX_EPOCH_TICKS + now.as_micros() as u64)
}

fn write_date_time(args: &dyn Args, output: u64, tick: u64) -> Reply {
    if tick > GREATEST_TICK {
        return Ok(INVALID_VALUE);
    }
    args.write_memory(output, &DateTime::from_tick(tick).to_bytes())?;
    Ok(0)
}

fn current_clock(args: &dyn Args) -> Reply {
    let output = args.integer(0).unwrap_or(0);
    if output == 0 {
        return Ok(UNINITIALIZED);
    }
    let zone = args.integer(1).unwrap_or(0) as u32 as i32;
    match rfc3339::zoned(now_tick()?, zone) {
        Some(tick) => write_date_time(args, output, tick),
        None => Ok(INVALID_VALUE),
    }
}

fn get_time_t(args: &dyn Args) -> Reply {
    let (input, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if input == 0 || output == 0 {
        return Ok(INVALID_POINTER);
    }
    let mut bytes = [0; 16];
    args.read_memory(input, &mut bytes)?;
    let time = DateTime::from_bytes(&bytes);
    if let Err(code) = time.check() {
        return Ok(code);
    }
    let seconds = time.tick().saturating_sub(UNIX_EPOCH_TICKS) / MICROS_PER_SECOND;
    args.write_memory(output, &seconds.to_le_bytes())?;
    Ok(0)
}

fn set_time_t(args: &dyn Args) -> Reply {
    let output = args.integer(0).unwrap_or(0);
    if output == 0 {
        return Ok(INVALID_POINTER);
    }
    let seconds = args.integer(1).unwrap_or(0);
    let tick = i64::try_from(seconds)
        .ok()
        .and_then(|_| seconds.checked_mul(MICROS_PER_SECOND))
        .and_then(|micros| micros.checked_add(UNIX_EPOCH_TICKS));
    match tick {
        Some(tick) => write_date_time(args, output, tick),
        None => Ok(INVALID_VALUE),
    }
}

fn format(args: &dyn Args) -> Reply {
    let (output, input) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if output == 0 {
        return Ok(INVALID_POINTER);
    }
    let utc = if input == 0 {
        now_tick()?
    } else {
        let mut bytes = [0; 8];
        args.read_memory(input, &mut bytes)?;
        u64::from_le_bytes(bytes)
    };
    let zone = args.integer(2).unwrap_or(0) as u32 as i32;
    let text = match rfc3339::format(utc, zone) {
        Ok(text) => text,
        Err(code) => return Ok(code),
    };
    let mut bytes = text.into_bytes();
    bytes.truncate(TEXT_LENGTH);
    bytes.push(0);
    args.write_memory(output, &bytes)?;
    Ok(0)
}

/// The guest's NUL-terminated text, at most `INPUT_LIMIT` bytes of it.
pub(crate) fn guest_text(args: &dyn Args, address: u64) -> Result<Vec<u8>, RegistryError> {
    let mut text = Vec::new();
    while text.len() < INPUT_LIMIT {
        let mut step = [0; INPUT_STEP];
        let at = address.wrapping_add(text.len() as u64);
        // A step that crosses the end of mapped memory is read a byte at a time.
        if args.read_memory(at, &mut step).is_err() {
            let mut byte = [0];
            args.read_memory(at, &mut byte)?;
            if byte[0] == 0 {
                return Ok(text);
            }
            text.push(byte[0]);
            continue;
        }
        match step.iter().position(|byte| *byte == 0) {
            Some(end) => {
                text.extend_from_slice(&step[..end]);
                return Ok(text);
            }
            None => text.extend_from_slice(&step),
        }
    }
    text.truncate(INPUT_LIMIT);
    Ok(text)
}

fn parse(args: &dyn Args) -> Reply {
    let (output, input) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
    if output == 0 || input == 0 {
        return Ok(INVALID_POINTER);
    }
    let parsed = rfc3339::parse(&guest_text(args, input)?);
    if let Some(tick) = parsed.tick {
        args.write_memory(output, &tick.to_le_bytes())?;
    }
    Ok(parsed.status)
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let functions: [(&str, &str, usize, Function); 5] = [
        ("8lfvnRMqwEM", "sceRtcGetCurrentClock", 2, current_clock),
        ("BtqmpTRXHgk", "sceRtcGetTime_t", 2, get_time_t),
        ("bDEVVP4bTjQ", "sceRtcSetTime_t", 2, set_time_t),
        ("WJ3rqFwymew", "sceRtcFormatRFC3339", 3, format),
        ("99bMGglFW3I", "sceRtcParseRFC3339", 2, parse),
    ];
    for (nid, name, arity, function) in functions {
        registry.register_with_arity(
            RTC,
            nid,
            name,
            arity,
            Arc::new(move |args| function(args).map(Value::Integer)),
        )?;
    }
    Ok(())
}
