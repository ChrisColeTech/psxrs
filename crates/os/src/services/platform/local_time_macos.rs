//! The host zone's local time at a given instant, and the host zone's rules (macOS:
//! `localtime_r`). The zone is measured, not looked up in a table: `offset_at` is the DST-aware
//! seconds-east at one instant, and `host_zone` samples a full annual cycle to separate the
//! standard offset from the daylight shift, the same two facts the reference's `_tzset` read as
//! `_timezone` and `_daylight`.

use crate::RegistryError;
use crate::startup_time_zone::HostZone;

/// A half year, the span between two probes; three probes over `now - span .. now + span` cover
/// a full annual cycle, so at least one probe is standard and one daylight for any hemisphere.
const HALF_YEAR: libc::time_t = 183 * 86_400;

/// The host zone's rules at one instant: seconds east of UTC and whether daylight time is on.
fn at(utc: libc::time_t) -> Result<(i64, bool), RegistryError> {
    // SAFETY: `libc::tm` is plain data; all zero is a valid initial value.
    let mut local: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: `local` is writable and `utc` a `time_t`; `localtime_r` writes the local time.
    let written = unsafe { libc::localtime_r(&utc, &mut local) };
    if written.is_null() {
        return Err(RegistryError::new(
            "host time zone",
            "localtime_r",
            std::io::Error::last_os_error().to_string(),
        ));
    }
    Ok((local.tm_gmtoff as i64, local.tm_isdst > 0))
}

/// Seconds the host's zone is east of UTC at `utc` (seconds from 1970), daylight time included.
pub(crate) fn offset_at(utc: i64) -> Result<i64, RegistryError> {
    at(utc as libc::time_t).map(|(offset, _)| offset)
}

/// The host zone's rules: `bias` is the standard offset west of UTC in minutes (`UTC = local +
/// bias`), `daylight_bias` the extra bias the daylight period adds (zero where the host has no
/// daylight time), and `daylight_now` whether daylight time is on now. No transition month is
/// invented, because the guest only reads a present/absent boolean (`startup_time_zone.rs`).
pub(crate) fn host_zone() -> Result<HostZone, RegistryError> {
    // SAFETY: no argument; returns the current Unix time.
    let now = unsafe { libc::time(std::ptr::null_mut()) };
    let (now_east, daylight_now) = at(now)?;
    let (before_east, _) = at(now.saturating_sub(HALF_YEAR))?;
    let (after_east, _) = at(now.saturating_add(HALF_YEAR))?;
    // Daylight moves the clock forward, so the smallest east offset is the standard one and the
    // spread to the largest is the daylight shift (zero with no daylight time).
    let standard = now_east.min(before_east).min(after_east);
    let shift = now_east.max(before_east).max(after_east) - standard;
    Ok(HostZone {
        bias: -(standard / 60) as i32,
        standard_month: 0,
        standard_bias: 0,
        daylight_month: u16::from(shift != 0),
        daylight_bias: -(shift / 60) as i32,
        daylight_now,
    })
}

#[cfg(test)]
mod tests {
    /// The instant offset stays within one day of UTC — a real answer, not a stub zero.
    #[test]
    fn offset_is_within_a_day_of_utc() {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("now is after 1970")
            .as_secs() as i64;
        let offset = super::offset_at(now).expect("local time resolves");
        assert!(offset > -86_400 && offset < 86_400);
    }

    /// `host_zone`'s current offset matches `localtime_r`'s, and the standard bias is sane.
    #[test]
    fn host_zone_matches_localtime_r() {
        let zone = super::host_zone().expect("host zone");
        // The live offset east, straight from `localtime_r`, in minutes.
        // SAFETY: no argument; returns the current Unix time.
        let now = unsafe { libc::time(std::ptr::null_mut()) };
        let (east, _) = super::at(now).expect("localtime_r");
        assert_eq!(zone.offset_now(), east / 60);
        // A real zone is within a day of UTC in either direction.
        assert!(zone.bias.abs() < 24 * 60);
    }
}
