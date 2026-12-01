//! The time of day and the time zone: `gettimeofday` (libkernel and libScePosix),
//! `sceKernelGettimeofday` and `sceKernelGettimezone`. The time is the host's real time; the zone
//! is the host's, read the way the Windows C runtime's `_tzset` reads it, because the reference
//! runs exactly that (`_timezone / 60` minutes west, `_daylight` as the DST flag).
//! reference-matched: shadPS4Plus `kernel/time.cpp:394-453,544-545,562-563` (`posix_gettimeofday`
//! on Windows: `GetSystemTimePreciseAsFileTime`, `_tzset`, `_timezone`, `_daylight`; null `tp` or
//! `tz` skipped), `time.h:20-28` (`OrbisKernelTimeval` two s64, `OrbisKernelTimezone` two s32);
//! the UCRT `tzset_from_system_nolock` rules (`_timezone = Bias*60`, plus `StandardBias*60` when the
//! zone has a standard date; `_daylight` when it has a daylight date and a non-zero daylight bias).
//! Names byte-equal in rps5e `merged_exports.tsv`.

mod convert;

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::{Args, Registry, RegistryError, Value};

const SCE_ERROR: u64 = 0x8002_0000;
const FAULT: u64 = 14;
/// errno sits at the thread pointer + 0x30 (`startup_tls.rs`, `__error`).
const ERRNO_OFFSET: u64 = 0x30;

/// The host zone's rules: `GetTimeZoneInformation`'s biases (minutes, UTC = local + bias) and
/// whether the zone has standard and daylight transition dates (a month of 0 means none).
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct HostZone {
    pub(crate) bias: i32,
    pub(crate) standard_month: u16,
    pub(crate) standard_bias: i32,
    pub(crate) daylight_month: u16,
    pub(crate) daylight_bias: i32,
    /// Whether daylight time is in effect now (`TIME_ZONE_ID_DAYLIGHT`).
    pub(crate) daylight_now: bool,
}

impl HostZone {
    /// The local time's offset from UTC now, in minutes east (local = UTC + offset).
    pub(crate) fn offset_now(self) -> i64 {
        let period = if self.daylight_now {
            self.daylight_bias
        } else {
            self.standard_bias
        };
        -(i64::from(self.bias) + i64::from(period))
    }
}

/// `OrbisKernelTimezone`: minutes west of UTC and the DST flag, as `_tzset` derives them.
pub(crate) fn guest_zone(zone: HostZone) -> (i32, i32) {
    let standard = if zone.standard_month != 0 {
        zone.standard_bias
    } else {
        0
    };
    let daylight = zone.daylight_month != 0 && zone.daylight_bias != 0;
    (zone.bias + standard, i32::from(daylight))
}

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    convert::register(registry)?;
    for library in ["libkernel", "libScePosix"] {
        registry.register_with_arity(
            library,
            "n88vx3C5nW8",
            "gettimeofday",
            2,
            Arc::new(
                |args| match time_of_day(args, args.integer(0), args.integer(1))? {
                    Ok(()) => Ok(Value::Integer(0)),
                    Err(errno) => minus_one(args, errno),
                },
            ),
        )?;
    }
    registry.register_with_arity(
        "libkernel",
        "ejekcaNQNq0",
        "sceKernelGettimeofday",
        1,
        Arc::new(|args| sce(time_of_day(args, args.integer(0), None)?)),
    )?;
    registry.register_with_arity(
        "libkernel",
        "kOcnerypnQA",
        "sceKernelGettimezone",
        1,
        Arc::new(|args| sce(time_of_day(args, None, args.integer(0))?)),
    )
}

/// Writes the time to `time` and the zone to `zone`, each when given and non-null; an unwritable
/// pointer is EFAULT.
fn time_of_day(
    args: &dyn Args,
    time: Option<u64>,
    zone: Option<u64>,
) -> Result<Result<(), u64>, RegistryError> {
    if let Some(output) = time.filter(|&address| address != 0) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_err(|_| RegistryError::new("gettimeofday", "tp", "host time predates epoch"))?;
        let mut bytes = [0; 16];
        bytes[..8].copy_from_slice(&now.as_secs().to_le_bytes());
        bytes[8..].copy_from_slice(&u64::from(now.subsec_micros()).to_le_bytes());
        if args.write_memory(output, &bytes).is_err() {
            return Ok(Err(FAULT));
        }
    }
    if let Some(output) = zone.filter(|&address| address != 0) {
        let (minutes_west, daylight) = guest_zone(crate::services::platform::host_zone()?);
        let mut bytes = [0; 8];
        bytes[..4].copy_from_slice(&minutes_west.to_le_bytes());
        bytes[4..].copy_from_slice(&daylight.to_le_bytes());
        if args.write_memory(output, &bytes).is_err() {
            return Ok(Err(FAULT));
        }
    }
    Ok(Ok(()))
}

fn sce(result: Result<(), u64>) -> Result<Value, RegistryError> {
    Ok(Value::Integer(match result {
        Ok(()) => 0,
        Err(errno) => SCE_ERROR | errno,
    }))
}

/// The POSIX failure: -1 with the thread's errno set.
pub(crate) fn minus_one(args: &dyn Args, errno: u64) -> Result<Value, RegistryError> {
    let tcb = args
        .thread_pointer()
        .ok_or_else(|| RegistryError::new("posix", "errno", "thread pointer not initialized"))?;
    args.write_memory(tcb + ERRNO_OFFSET, &(errno as u32).to_le_bytes())?;
    Ok(Value::Integer(u64::MAX))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTC+1 with European summer time: Bias -60, StandardBias 0, DaylightBias -60, both dates set.
    #[test]
    fn a_zone_with_summer_time_sets_the_flag() {
        let zone = HostZone {
            bias: -60,
            standard_month: 10,
            standard_bias: 0,
            daylight_month: 3,
            daylight_bias: -60,
            daylight_now: true,
        };
        assert_eq!(guest_zone(zone), (-60, 1));
        assert_eq!(zone.offset_now(), 120);
        assert_eq!(
            HostZone {
                daylight_now: false,
                ..zone
            }
            .offset_now(),
            60
        );
    }

    /// A standard bias counts only when the zone has a standard date; no daylight date, no flag.
    #[test]
    fn standard_bias_needs_a_standard_date() {
        let mut zone = HostZone {
            bias: 300,
            standard_month: 0,
            standard_bias: 15,
            daylight_month: 0,
            daylight_bias: -60,
            daylight_now: false,
        };
        assert_eq!(guest_zone(zone), (300, 0));
        zone.standard_month = 11;
        assert_eq!(guest_zone(zone), (315, 0));
        zone.daylight_month = 3;
        zone.daylight_bias = 0;
        assert_eq!(guest_zone(zone), (315, 0));
    }
}
