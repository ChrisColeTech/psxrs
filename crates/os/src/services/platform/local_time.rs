//! The host zone's local time at a given instant, and its rules.

use windows_sys::Win32::Foundation::{FILETIME, SYSTEMTIME};
use windows_sys::Win32::System::Time::{
    FileTimeToSystemTime, GetTimeZoneInformation, SystemTimeToFileTime,
    SystemTimeToTzSpecificLocalTime, TIME_ZONE_ID_INVALID, TIME_ZONE_INFORMATION,
};

use crate::RegistryError;
use crate::startup_time_zone::HostZone;

/// A `FILETIME` counts 100 ns from 1601; this is 1970 on that clock.
const UNIX_EPOCH_SECONDS: i64 = 11_644_473_600;
const TICKS: i64 = 10_000_000;

/// Seconds the host's zone is east of UTC at `utc` (seconds from 1970), daylight time included.
pub(crate) fn offset_at(utc: i64) -> Result<i64, RegistryError> {
    let refused = |step: &str| {
        let reason = std::io::Error::last_os_error();
        RegistryError::new("host time zone", step, format!("{utc}: {reason}"))
    };
    let ticks = utc
        .checked_add(UNIX_EPOCH_SECONDS)
        .and_then(|seconds| seconds.checked_mul(TICKS))
        .and_then(|ticks| u64::try_from(ticks).ok())
        .ok_or_else(|| {
            RegistryError::new("host time zone", "time", format!("{utc} is before 1601"))
        })?;
    let time = FILETIME {
        dwLowDateTime: ticks as u32,
        dwHighDateTime: (ticks >> 32) as u32,
    };
    let (mut universal, mut local) = (SYSTEMTIME::default(), SYSTEMTIME::default());
    let mut result = FILETIME::default();
    // SAFETY: `time` and `universal` are valid for the call's duration.
    if unsafe { FileTimeToSystemTime(&time, &mut universal) } == 0 {
        return Err(refused("FileTimeToSystemTime"));
    }
    // SAFETY: a null zone is the host's current one; both times are valid for the call.
    if unsafe { SystemTimeToTzSpecificLocalTime(std::ptr::null(), &universal, &mut local) } == 0 {
        return Err(refused("SystemTimeToTzSpecificLocalTime"));
    }
    // SAFETY: `local` and `result` are valid for the call's duration.
    if unsafe { SystemTimeToFileTime(&local, &mut result) } == 0 {
        return Err(refused("SystemTimeToFileTime"));
    }
    let shown = u64::from(result.dwHighDateTime) << 32 | u64::from(result.dwLowDateTime);
    Ok((shown / TICKS as u64) as i64 - UNIX_EPOCH_SECONDS - utc)
}

/// The host's zone rules as `GetTimeZoneInformation` reports them: the fields the C runtime's
/// `_tzset` reads.
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    /// `winnt.h` `TIME_ZONE_ID_DAYLIGHT`: daylight time is in effect.
    const TIME_ZONE_ID_DAYLIGHT: u32 = 2;
    // SAFETY: TIME_ZONE_INFORMATION is plain data (integers and arrays); all zero is valid.
    let mut info: TIME_ZONE_INFORMATION = unsafe { std::mem::zeroed() };
    // SAFETY: `info` is a valid, writable TIME_ZONE_INFORMATION for the call's duration.
    let period = unsafe { GetTimeZoneInformation(&mut info) };
    if period == TIME_ZONE_ID_INVALID {
        return Err(RegistryError::new(
            "gettimeofday",
            "GetTimeZoneInformation",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok(HostZone {
        bias: info.Bias,
        standard_month: info.StandardDate.wMonth,
        standard_bias: info.StandardBias,
        daylight_month: info.DaylightDate.wMonth,
        daylight_bias: info.DaylightBias,
        daylight_now: period == TIME_ZONE_ID_DAYLIGHT,
    })
}
