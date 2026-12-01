//! The RTC's tick and date-time: a tick counts microseconds from 0001-01-01 00:00:00 in the
//! proleptic Gregorian calendar; `SceRtcDateTime` is six u16 fields (year, month, day, hour,
//! minute, second) and a u32 microsecond. Day counts use the civil-from-days / days-from-civil
//! arithmetic over 400-year eras (H. Hinnant, "chrono-Compatible Low-Level Date Algorithms").
//! reference-matched: shadPS4Plus `rtc/rtc.h:27-43` (layout, `UNIX_EPOCH_TICKS` =
//! 0xdcbffeff2bc000), `rtc.cpp:16-60` (`sceRtcCheckValid`'s field order and errors),
//! `rtc_error.h` (codes).

pub(crate) const MICROS_PER_DAY: u64 = 86_400_000_000;
pub(crate) const UNIX_EPOCH_TICKS: u64 = 0x00dc_bffe_ff2b_c000;
/// Days from 0001-01-01 to 1970-01-01.
const UNIX_EPOCH_DAYS: i64 = 719_162;

const INVALID_YEAR: u64 = 0x80b5_0008;
const INVALID_MONTH: u64 = 0x80b5_0009;
const INVALID_DAY: u64 = 0x80b5_000a;
const INVALID_HOUR: u64 = 0x80b5_000b;
const INVALID_MINUTE: u64 = 0x80b5_000c;
pub(crate) const INVALID_SECOND: u64 = 0x80b5_000d;
const INVALID_MICROSECOND: u64 = 0x80b5_000e;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct DateTime {
    pub(crate) year: u16,
    pub(crate) month: u16,
    pub(crate) day: u16,
    pub(crate) hour: u16,
    pub(crate) minute: u16,
    pub(crate) second: u16,
    pub(crate) microsecond: u32,
}

impl DateTime {
    pub(crate) fn from_bytes(bytes: &[u8; 16]) -> Self {
        let half = |index: usize| u16::from_le_bytes([bytes[index * 2], bytes[index * 2 + 1]]);
        Self {
            year: half(0),
            month: half(1),
            day: half(2),
            hour: half(3),
            minute: half(4),
            second: half(5),
            microsecond: u32::from_le_bytes([bytes[12], bytes[13], bytes[14], bytes[15]]),
        }
    }

    pub(crate) fn to_bytes(self) -> [u8; 16] {
        let mut bytes = [0; 16];
        let fields = [
            self.year,
            self.month,
            self.day,
            self.hour,
            self.minute,
            self.second,
        ];
        for (index, field) in fields.into_iter().enumerate() {
            bytes[index * 2..index * 2 + 2].copy_from_slice(&field.to_le_bytes());
        }
        bytes[12..].copy_from_slice(&self.microsecond.to_le_bytes());
        bytes
    }

    /// `sceRtcCheckValid`: the first invalid field's error, in field order.
    pub(crate) fn check(self) -> Result<(), u64> {
        if self.year == 0 || self.year > 9999 {
            return Err(INVALID_YEAR);
        }
        if self.month == 0 || self.month > 12 {
            return Err(INVALID_MONTH);
        }
        if self.day == 0 || self.day > days_in_month(self.year, self.month) {
            return Err(INVALID_DAY);
        }
        if self.hour >= 24 {
            return Err(INVALID_HOUR);
        }
        if self.minute >= 60 {
            return Err(INVALID_MINUTE);
        }
        if self.second >= 60 {
            return Err(INVALID_SECOND);
        }
        if self.microsecond >= 1_000_000 {
            return Err(INVALID_MICROSECOND);
        }
        Ok(())
    }

    /// The tick of a checked date-time.
    pub(crate) fn tick(self) -> u64 {
        let days = days_from_civil(i64::from(self.year), self.month, self.day) + UNIX_EPOCH_DAYS;
        let micros = (u64::from(self.hour) * 3600 + u64::from(self.minute) * 60) * 1_000_000
            + u64::from(self.second) * 1_000_000
            + u64::from(self.microsecond);
        days as u64 * MICROS_PER_DAY + micros
    }

    pub(crate) fn from_tick(tick: u64) -> Self {
        let days = (tick / MICROS_PER_DAY) as i64 - UNIX_EPOCH_DAYS;
        let micros = tick % MICROS_PER_DAY;
        let (year, month, day) = civil_from_days(days);
        let seconds = micros / 1_000_000;
        Self {
            year: year as u16,
            month,
            day,
            hour: (seconds / 3600) as u16,
            minute: (seconds / 60 % 60) as u16,
            second: (seconds % 60) as u16,
            microsecond: (micros % 1_000_000) as u32,
        }
    }
}

fn leap(year: u16) -> bool {
    year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400))
}

fn days_in_month(year: u16, month: u16) -> u16 {
    match month {
        2 if leap(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days from 1970-01-01 to the given civil date.
fn days_from_civil(year: i64, month: u16, day: u16) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day_of_year =
        (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + i64::from(day) - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The civil date of a day count from 1970-01-01.
fn civil_from_days(days: i64) -> (i64, u16, u16) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted = (5 * day_of_year + 2) / 153;
    let day = (day_of_year - (153 * shifted + 2) / 5 + 1) as u16;
    let month = if shifted < 10 {
        shifted + 3
    } else {
        shifted - 9
    } as u16;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn date(year: u16, month: u16, day: u16) -> DateTime {
        let mut bytes = [0; 16];
        for (index, field) in [year, month, day].into_iter().enumerate() {
            bytes[index * 2..index * 2 + 2].copy_from_slice(&field.to_le_bytes());
        }
        DateTime::from_bytes(&bytes)
    }

    #[test]
    fn the_unix_epoch_and_round_trips() {
        assert_eq!(date(1970, 1, 1).tick(), UNIX_EPOCH_TICKS);
        assert_eq!(date(1, 1, 1).tick(), 0);
        let mut leap_day = date(2024, 2, 29);
        (leap_day.hour, leap_day.second, leap_day.microsecond) = (23, 58, 999_999);
        assert_eq!(DateTime::from_tick(leap_day.tick()), leap_day);
        assert_eq!(DateTime::from_bytes(&leap_day.to_bytes()), leap_day);
    }

    #[test]
    fn check_names_the_first_bad_field() {
        let mut value = date(2023, 2, 29);
        assert_eq!(value.check(), Err(INVALID_DAY));
        value.day = 28;
        value.second = 60;
        assert_eq!(value.check(), Err(INVALID_SECOND));
        value.month = 13;
        assert_eq!(value.check(), Err(INVALID_MONTH));
    }
}
