//! `sceKernelConvertUtcToLocaltime` and `sceKernelConvertLocaltimeToUtc`, which libc's
//! `localtime` and `mktime` use: the host's zone at the converted instant (a summer date gets
//! summer time in winter too). The first writes the local time, {UTC, standard seconds east,
//! daylight seconds} and the daylight seconds; the second {minutes west, 4 (`DST_MET`) in
//! daylight time}, the UTC time and the zone's daylight amount whether or not it applies then.
//! An output that is null is skipped, except the second call's zone, which is EINVAL.
//! reference-matched: rps5e `ps5hle/time.rs:528-618` (every field above and the guess a
//! local time is resolved with); shadPS4Plus `kernel/time.cpp:456-509`, `time.h:42-46`
//! (the arguments, the records and EINVAL; it uses the zone as it is now, and minutes in a
//! field of seconds). The daylight amount comes from the zone's rules (`guest_zone`).

use std::sync::Arc;

use super::{FAULT, HostZone, guest_zone, sce};
use crate::services::platform::{host_zone, zone_offset_at};
use crate::{Args, Registry, RegistryError, Value};

const INVALID: u64 = 22;
const DST_MET: i32 = 4;

/// Seconds: the standard offset east of UTC, the daylight time in effect at one instant, and
/// how much daylight time the zone has.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ZoneAt {
    east: i64,
    daylight: i64,
    amount: i64,
}

type Offset<'a> = &'a dyn Fn(i64) -> Result<i64, RegistryError>;

/// `zone` at the instant `utc`, where `offset` gives the whole offset east.
fn zone_at(utc: i64, zone: HostZone, offset: Offset<'_>) -> Result<ZoneAt, RegistryError> {
    let (minutes_west, has_daylight) = guest_zone(zone);
    let east = -i64::from(minutes_west) * 60;
    let daylight_east = -i64::from(zone.bias + zone.daylight_bias) * 60;
    Ok(ZoneAt {
        east,
        daylight: offset(utc)? - east,
        amount: i64::from(has_daylight) * (daylight_east - east),
    })
}

/// The UTC time of `local` and the zone then: the zone at `local` read as UTC gives a first
/// guess, and the zone at that guess the answer.
fn to_utc(local: i64, zone: HostZone, offset: Offset<'_>) -> Result<(i64, ZoneAt), RegistryError> {
    let guess = zone_at(local, zone, offset)?;
    let at = zone_at(local - guess.east - guess.daylight, zone, offset)?;
    Ok((local - at.east - at.daylight, at))
}

pub(super) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libkernel",
        "-o5uEDpN+oY",
        "sceKernelConvertUtcToLocaltime",
        4,
        Arc::new(utc_to_local),
    )?;
    registry.register_with_arity(
        "libkernel",
        "0NTHN1NKONI",
        "sceKernelConvertLocaltimeToUtc",
        5,
        Arc::new(local_to_utc),
    )
}

/// Writes each output whose address is not null; an unwritable one is EFAULT.
fn write(args: &dyn Args, outputs: &[(usize, &[u8])]) -> Result<Value, RegistryError> {
    for &(argument, bytes) in outputs {
        let address = args.integer(argument).unwrap_or(0);
        if address != 0 && args.write_memory(address, bytes).is_err() {
            return sce(Err(FAULT));
        }
    }
    sce(Ok(()))
}

fn utc_to_local(args: &dyn Args) -> Result<Value, RegistryError> {
    let utc = args.integer(0).unwrap_or(0) as i64;
    let at = zone_at(utc, host_zone()?, &zone_offset_at)?;
    let local = utc + at.east + at.daylight;
    let mut record = [0; 16];
    record[..8].copy_from_slice(&utc.to_le_bytes());
    record[8..12].copy_from_slice(&(at.east as i32).to_le_bytes());
    record[12..].copy_from_slice(&(at.daylight as i32).to_le_bytes());
    let daylight = at.daylight.to_le_bytes();
    write(
        args,
        &[(1, &local.to_le_bytes()), (2, &record), (3, &daylight)],
    )
}

fn local_to_utc(args: &dyn Args) -> Result<Value, RegistryError> {
    let local = args.integer(0).unwrap_or(0) as i64;
    if args.integer(3).unwrap_or(0) == 0 {
        return sce(Err(INVALID));
    }
    let (utc, at) = to_utc(local, host_zone()?, &zone_offset_at)?;
    let flag = if at.daylight == 0 { 0 } else { DST_MET };
    let mut record = [0; 8];
    record[..4].copy_from_slice(&((-at.east / 60) as i32).to_le_bytes());
    record[4..].copy_from_slice(&flag.to_le_bytes());
    let amount = (at.amount as i32).to_le_bytes();
    write(args, &[(3, &record), (2, &utc.to_le_bytes()), (4, &amount)])
}

#[cfg(test)]
mod tests {
    use super::*;

    /// UTC+1, summer time one hour more from second 1,000,000 to 2,000,000.
    const ZONE: HostZone = HostZone {
        bias: -60,
        standard_month: 10,
        standard_bias: 0,
        daylight_month: 3,
        daylight_bias: -60,
        daylight_now: false,
    };

    fn offset(utc: i64) -> Result<i64, RegistryError> {
        let summer = (1_000_000..2_000_000).contains(&utc);
        Ok(if summer { 7200 } else { 3600 })
    }

    /// The instant decides whether daylight time applies, not today; the amount is always known.
    #[test]
    fn the_zone_is_the_one_at_the_instant() {
        let winter = ZoneAt {
            east: 3600,
            daylight: 0,
            amount: 3600,
        };
        let summer = ZoneAt {
            daylight: 3600,
            ..winter
        };
        assert_eq!(zone_at(0, ZONE, &offset), Ok(winter));
        assert_eq!(zone_at(1_500_000, ZONE, &offset), Ok(summer));
        assert_eq!(to_utc(3600, ZONE, &offset), Ok((0, winter)));
        assert_eq!(to_utc(1_507_200, ZONE, &offset), Ok((1_500_000, summer)));
        // the last winter second: its local time read as UTC is in summer, the guess is not
        assert_eq!(to_utc(1_003_599, ZONE, &offset), Ok((999_999, winter)));
    }

    /// A zone without daylight time has none to add.
    #[test]
    fn a_zone_without_daylight_time_has_no_amount() {
        let zone = HostZone {
            daylight_month: 0,
            ..ZONE
        };
        let at = zone_at(0, zone, &offset).map(|at| at.amount);
        assert_eq!(at, Ok(0));
    }
}
