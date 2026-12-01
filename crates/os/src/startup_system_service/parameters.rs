//! `sceSystemServiceParamGetInt(id, value)`: the console's settings. An id that is not answered,
//! a null output or one that cannot be written is PARAMETER, and nothing is written.
//!
//! reference-matched: shadPS4Plus `system/systemservice.h:17-57`, `systemservice.cpp:1907-1942`;
//! AnyPS5-ps4 `libSceSystemService/Export.cpp:38-59,299-321`; rps5e `ps5hle/system_service.rs:
//! 58-74,117-128`; PS4Recomp `pkg/runtime/modules/libSceSystemService/ps4_system_service.c:
//! 11-54`. They have the same ids 1 to 5, and the same values of 2 (day, month, year) and 3
//! (24 hours). Id 400 is the language again (AnyPS5-ps4, rps5e), and 1000 is the button that
//! confirms (the others).
//!
//! **4 and 5** come from the host's time zone, as in the last three (shadPS4Plus always answers
//! 120 and 1): minutes east of UTC without summer time, and whether it is summer time now.
//! Titles add them up as UTC + zone + 60 minutes when summer time is 1 (the programs that
//! AnyPS5-ps4's `docs/dev/debt/libSceSystemService.md:21` cites). That sum is the host's offset
//! now, which Rtc's local clock uses too. While a summer time of another length is in effect,
//! the references differ and what a console answers is not known, so both stop by name.
//!
//! Not answered: 7, the parental level, because the PS4 references answer 0 (off) and rps5e, a
//! PS5's, refuses it; and 100 to 111, 200 to 213 and 300, which only rps5e has values for.

use super::{ENGLISH_US, PARAMETER};
use crate::startup_time_zone::HostZone;
use crate::{Args, RegistryError, Value};

const NAME: &str = "sceSystemServiceParamGetInt";
/// What a title adds for summer time, in minutes.
const SUMMER_MINUTES: i32 = 60;

const LANGUAGE: u64 = 1;
const DATE_FORMAT: u64 = 2;
const TIME_FORMAT: u64 = 3;
const TIME_ZONE: u64 = 4;
const SUMMER_TIME: u64 = 5;
const LANGUAGE_AGAIN: u64 = 400;
/// 0 is Circle and 1 is Cross.
const ENTER_BUTTON: u64 = 1000;

const DAY_MONTH_YEAR: u32 = 1;
const HOURS_24: u32 = 1;
const CROSS: u32 = 1;

pub(super) fn get(args: &dyn Args) -> Result<Value, RegistryError> {
    get_in(args, crate::services::platform::host_zone)
}

fn get_in(
    args: &dyn Args,
    host_zone: impl Fn() -> Result<HostZone, RegistryError>,
) -> Result<Value, RegistryError> {
    let output = args.integer(1).unwrap_or(0);
    if output == 0 {
        return Ok(Value::Integer(PARAMETER));
    }
    // The id is an `int`: the upper half of its register is not part of it.
    let value = match args.integer(0).unwrap_or(0) & 0xffff_ffff {
        LANGUAGE | LANGUAGE_AGAIN => ENGLISH_US,
        DATE_FORMAT => DAY_MONTH_YEAR,
        TIME_FORMAT => HOURS_24,
        id @ (TIME_ZONE | SUMMER_TIME) => {
            let (east, summer) = zone_settings(host_zone()?)?;
            if id == TIME_ZONE { east as u32 } else { summer }
        }
        ENTER_BUTTON => CROSS,
        _ => return Ok(Value::Integer(PARAMETER)),
    };
    Ok(Value::Integer(
        match args.write_memory(output, &value.to_le_bytes()) {
            Ok(()) => 0,
            Err(_) => PARAMETER,
        },
    ))
}

/// The zone's minutes east of UTC without summer time, and whether it is summer time now.
fn zone_settings(zone: HostZone) -> Result<(i32, u32), RegistryError> {
    let east = zone.offset_now() as i32;
    if !zone.daylight_now {
        return Ok((east, 0));
    }
    let shift = zone.standard_bias - zone.daylight_bias;
    if shift != SUMMER_MINUTES {
        let detail = format!("a host zone whose summer time is {shift} minutes");
        return Err(RegistryError::new("Unimplemented", NAME, detail));
    }
    Ok((east - SUMMER_MINUTES, 1))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;

    /// An id and an output: 0x1000 is the only address that can be written.
    struct Asked(u64, u64, RefCell<Vec<u8>>);

    impl Args for Asked {
        fn integer(&self, index: usize) -> Option<u64> {
            [self.0, self.1].get(index).copied()
        }

        fn xmm(&self, _: usize) -> Option<u128> {
            None
        }

        fn stack(&self, _: usize) -> Option<u64> {
            None
        }

        fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
            if address != 0x1000 {
                return Err(RegistryError::new("test", "write", "outside"));
            }
            self.2.borrow_mut().extend_from_slice(input);
            Ok(())
        }
    }

    #[test]
    fn the_zone_and_summer_time_are_four_bytes_each() {
        let berlin = || Ok(zone(-60, -60, true));
        for (id, wanted) in [(4, 60i32), (5, 1), (0x1_0000_0004, 60)] {
            let asked = Asked(id, 0x1000, RefCell::default());
            assert_eq!(get_in(&asked, berlin).expect("get"), Value::Integer(0));
            assert_eq!(asked.2.into_inner(), wanted.to_le_bytes());
            for output in [0, 0x2000] {
                let asked = Asked(id, output, RefCell::default());
                let answer = get_in(&asked, berlin).expect("get");
                assert_eq!(answer, Value::Integer(PARAMETER));
                assert!(asked.2.into_inner().is_empty());
            }
        }
        let west = Asked(4, 0x1000, RefCell::default());
        get_in(&west, || Ok(zone(210, -60, false))).expect("get");
        assert_eq!(west.2.into_inner(), (-210i32).to_le_bytes());
    }

    fn zone(bias: i32, daylight_bias: i32, daylight_now: bool) -> HostZone {
        let month = u16::from(daylight_bias != 0);
        HostZone {
            bias,
            standard_month: month * 11,
            standard_bias: 0,
            daylight_month: month * 3,
            daylight_bias,
            daylight_now,
        }
    }

    #[test]
    fn summer_time_is_a_flag_and_not_part_of_the_zone() {
        for (zone, wanted) in [
            (zone(300, -60, true), (-300, 1)), // New York in July, then in January
            (zone(300, -60, false), (-300, 0)),
            (zone(-60, -60, true), (60, 1)),  // Berlin in July
            (zone(-330, 0, false), (330, 0)), // India
            (zone(0, 0, false), (0, 0)),
            (zone(-630, -30, false), (630, 0)), // Lord Howe in July, its winter
        ] {
            let (east, summer) = zone_settings(zone).expect("settings");
            assert_eq!((east, summer), wanted);
            let local = i64::from(east) + 60 * i64::from(summer);
            assert_eq!(local, zone.offset_now(), "what a title works out");
        }
    }

    #[test]
    fn a_summer_time_that_is_not_an_hour_stops_by_name() {
        let error = zone_settings(zone(-630, -30, true)).expect_err("Lord Howe in January");
        let text = error.to_string();
        assert!(text.contains(NAME) && text.contains("30 minutes"), "{text}");
    }
}
