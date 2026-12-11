//! `sceRtcConvertUtcToLocalTime(*utc, *local)`: the zone's offset east of UTC (minutes) at the
//! instant the tick names is added to it. reference-matched: PS4Recomp `libSceRtc/ps4_rtc.c:212-216`
//! (`local_offset_minutes` is `tm_gmtoff / 60`, east; the offsets come from the host zone at the
//! UTC instant, DST included), the same rule `sceRtcGetCurrentClockLocalTime` uses.

use std::sync::Arc;

use super::{INVALID_POINTER, RESOLUTION, RTC, read_tick, status, write_tick};
use crate::startup_rtc_calendar::UNIX_EPOCH_TICKS;
use crate::{Registry, RegistryError};

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        RTC,
        "M1TvFst-jrM",
        "sceRtcConvertUtcToLocalTime",
        2,
        Arc::new(|args| {
            status((|| {
                let (input, output) = (args.integer(0).unwrap_or(0), args.integer(1).unwrap_or(0));
                if input == 0 || output == 0 {
                    return Ok(Err(INVALID_POINTER));
                }
                let tick = read_tick(args, input)?;
                let seconds = tick.wrapping_sub(UNIX_EPOCH_TICKS) as i64 / RESOLUTION as i64;
                let minutes_east = crate::services::platform::zone_offset_at(seconds)? / 60;
                let local =
                    tick.wrapping_add_signed(minutes_east.wrapping_mul(60 * RESOLUTION as i64));
                write_tick(args, output, local).map(Ok)
            })())
        }),
    )
}
