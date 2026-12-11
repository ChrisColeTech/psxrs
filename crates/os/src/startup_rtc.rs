//! libSceRtc ticks: the current tick (UTC, from the host's real time), the network tick (the same
//! clock: no network time source), the local date-time now (UTC plus the host zone's current
//! offset), conversions between a date-time and a tick, adding seconds, minutes, hours and days
//! to a tick, and the tick resolution (1 MHz).
//! reference-matched: shadPS4Plus `rtc/rtc.cpp:429-453` (local time from the zone),
//! `rtc.cpp:473-523` (current and network ticks from CLOCK_REALTIME + `UNIX_EPOCH_TICKS`, the null
//! answers: DATETIME_UNINITIALIZED for GetCurrentTick and ClockLocalTime, INVALID_POINTER for the
//! rest), `rtc.cpp:600-639,933-990` (GetTick checks the date-time first; SetTick; resolution
//! 1000000), `rtc.cpp` `sceRtcTickAdd*` (null INVALID_POINTER), `rtc_error.h`.

mod date_text;
mod text_calls;
mod zone;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::startup_rtc_calendar::{DateTime, UNIX_EPOCH_TICKS};
use crate::{Args, Registry, RegistryError, Value};

pub(super) const RTC: &str = "libSceRtc";
const UNINITIALIZED: u64 = 0x7ffe_f9fe;
pub(super) const INVALID_POINTER: u64 = 0x80b5_0002;
pub(super) const RESOLUTION: u64 = 1_000_000;

pub(super) type Reply = Result<Result<(), u64>, RegistryError>;

fn now_tick() -> Result<u64, RegistryError> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| RegistryError::new("libSceRtc", "tick", "host time predates epoch"))?;
    Ok(UNIX_EPOCH_TICKS + now.as_micros() as u64)
}

pub(super) fn status(reply: Reply) -> Result<Value, RegistryError> {
    Ok(Value::Integer(match reply? {
        Ok(()) => 0,
        Err(code) => code,
    }))
}

pub(super) fn write_tick(args: &dyn Args, output: u64, tick: u64) -> Result<(), RegistryError> {
    args.write_memory(output, &tick.to_le_bytes())
}

pub(super) fn read_tick(args: &dyn Args, input: u64) -> Result<u64, RegistryError> {
    let mut bytes = [0; 8];
    args.read_memory(input, &mut bytes)?;
    Ok(u64::from_le_bytes(bytes))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    let current: [(&str, &str, u64); 2] = [
        ("18B2NS1y9UU", "sceRtcGetCurrentTick", UNINITIALIZED),
        (
            "zO9UL3qIINQ",
            "sceRtcGetCurrentNetworkTick",
            INVALID_POINTER,
        ),
    ];
    for (nid, name, null) in current {
        registry.register_with_arity(
            RTC,
            nid,
            name,
            1,
            Arc::new(move |args| {
                status((|| {
                    let output = args.integer(0).unwrap_or(0);
                    if output == 0 {
                        return Ok(Err(null));
                    }
                    write_tick(args, output, now_tick()?).map(Ok)
                })())
            }),
        )?;
    }
    registry.register_with_arity(
        RTC,
        "ZPD1YOKI+Kw",
        "sceRtcGetCurrentClockLocalTime",
        1,
        Arc::new(|args| {
            status((|| {
                let output = args.integer(0).unwrap_or(0);
                if output == 0 {
                    return Ok(Err(UNINITIALIZED));
                }
                let offset = crate::services::platform::host_zone()?.offset_now();
                let tick = now_tick()?.wrapping_add_signed(offset * 60 * RESOLUTION as i64);
                let value = DateTime::from_tick(tick).to_bytes();
                args.write_memory(output, &value).map(Ok)
            })())
        }),
    )?;
    text_calls::register(registry)?;
    register_conversions(registry)?;
    zone::register(registry)?;
    register_additions(registry)
}

fn register_conversions(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        RTC,
        "8w-H19ip48I",
        "sceRtcGetTick",
        2,
        Arc::new(|args| {
            status((|| {
                let (input, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if input == 0 || output == 0 {
                    return Ok(Err(INVALID_POINTER));
                }
                let mut bytes = [0; 16];
                args.read_memory(input, &mut bytes)?;
                let value = DateTime::from_bytes(&bytes);
                if let Err(code) = value.check() {
                    return Ok(Err(code));
                }
                write_tick(args, output, value.tick()).map(Ok)
            })())
        }),
    )?;
    registry.register_with_arity(
        RTC,
        "ueega6v3GUw",
        "sceRtcSetTick",
        2,
        Arc::new(|args| {
            status((|| {
                let (output, input) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if input == 0 || output == 0 {
                    return Ok(Err(INVALID_POINTER));
                }
                let value = DateTime::from_tick(read_tick(args, input)?);
                args.write_memory(output, &value.to_bytes()).map(Ok)
            })())
        }),
    )?;
    registry.register_with_arity(
        RTC,
        "jMNwqYr4R-k",
        "sceRtcGetTickResolution",
        0,
        Arc::new(|_| Ok(Value::Integer(RESOLUTION))),
    )
}

fn register_additions(registry: &mut Registry) -> Result<(), RegistryError> {
    // (NID, name, unit, whether the count is an int32_t rather than an int64_t).
    let additions: [(&str, &str, u64, bool); 4] = [
        ("07O525HgICs", "sceRtcTickAddSeconds", RESOLUTION, false),
        (
            "mn-tf4QiFzk",
            "sceRtcTickAddMinutes",
            60 * RESOLUTION,
            false,
        ),
        ("MDc5cd8HfCA", "sceRtcTickAddHours", 3600 * RESOLUTION, true),
        (
            "NR1J0N7L2xY",
            "sceRtcTickAddDays",
            86_400 * RESOLUTION,
            true,
        ),
    ];
    for (nid, name, unit, narrow) in additions {
        registry.register_with_arity(
            RTC,
            nid,
            name,
            3,
            Arc::new(move |args| {
                status((|| {
                    let (output, input) =
                        (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                    if input == 0 || output == 0 {
                        return Ok(Err(INVALID_POINTER));
                    }
                    let raw = args.integer(2).unwrap_or(0);
                    let count = if narrow {
                        i64::from(raw as u32 as i32)
                    } else {
                        raw as i64
                    };
                    let tick = read_tick(args, input)?
                        .wrapping_add_signed(count.wrapping_mul(unit as i64));
                    write_tick(args, output, tick).map(Ok)
                })())
            }),
        )?;
    }
    Ok(())
}
