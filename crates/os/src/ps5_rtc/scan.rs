//! The C `scanf` conversions the RTC's text parsers are built from, over a byte cursor.
//! reference-matched: rps5e `ps5hle/src/rtc.rs:823-893` (`%hu` and `%02d` as the console's
//! libc reads them: white space, a sign, saturation before narrowing, the two-character width).

const FRACTION_DIGITS: u32 = 6;

pub(crate) struct Cursor<'a> {
    pub(crate) text: &'a [u8],
    pub(crate) at: usize,
}

impl Cursor<'_> {
    pub(crate) fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    pub(crate) fn take(&mut self, byte: u8) -> bool {
        let found = self.peek() == Some(byte);
        self.at += usize::from(found);
        found
    }

    fn skip_space(&mut self) {
        while matches!(
            self.peek(),
            Some(b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r')
        ) {
            self.at += 1;
        }
    }

    /// An optional sign: whether it was a minus.
    fn minus(&mut self) -> bool {
        let negative = self.take(b'-');
        if !negative {
            self.take(b'+');
        }
        negative
    }

    /// Digits before `limit`; `None` without one, `Some(None)` for a value past 64 bits.
    fn digits(&mut self, limit: usize) -> Option<Option<u64>> {
        let (start, mut value) = (self.at, Some(0u64));
        while self.at < limit {
            let Some(digit @ b'0'..=b'9') = self.peek() else {
                break;
            };
            value = value
                .and_then(|value| value.checked_mul(10))
                .and_then(|value| value.checked_add(u64::from(digit - b'0')));
            self.at += 1;
        }
        (self.at > start).then_some(value)
    }

    /// C's `%hu`: white space, a sign, digits; a negative value wraps, a value past 64 bits
    /// is all ones, and 16 bits are kept.
    pub(crate) fn unsigned_short(&mut self) -> Option<u16> {
        let start = self.at;
        self.skip_space();
        let negative = self.minus();
        let Some(value) = self.digits(usize::MAX) else {
            self.at = start;
            return None;
        };
        Some(match value {
            None => u16::MAX,
            Some(value) if negative => value.wrapping_neg() as u16,
            Some(value) => value as u16,
        })
    }

    /// C's `%02d`: white space, then at most two characters of sign and digits.
    pub(crate) fn two_wide(&mut self) -> Option<i64> {
        let start = self.at;
        self.skip_space();
        let end = self.at.saturating_add(2);
        let negative = self.minus();
        let Some(value) = self.digits(end) else {
            self.at = start;
            return None;
        };
        let value = value.unwrap_or(0) as i64;
        Some(if negative { -value } else { value })
    }

    /// The digits after a `.`, as microseconds: the first six count, fewer are scaled up.
    pub(crate) fn fraction(&mut self) -> u32 {
        let (mut micros, mut count) = (0u32, 0u32);
        while let Some(digit @ b'0'..=b'9') = self.peek() {
            if count < FRACTION_DIGITS {
                micros = micros * 10 + u32::from(digit - b'0');
                count += 1;
            }
            self.at += 1;
        }
        if count == 0 {
            return 0;
        }
        micros * 10u32.pow(FRACTION_DIGITS - count)
    }
}

#[cfg(test)]
mod tests {
    use super::Cursor;

    fn cursor(text: &[u8]) -> Cursor<'_> {
        Cursor { text, at: 0 }
    }

    #[test]
    fn unsigned_short_reads_like_percent_hu() {
        assert_eq!(cursor(b"  +42x").unsigned_short(), Some(42));
        assert_eq!(cursor(b"65537").unsigned_short(), Some(1));
        assert_eq!(cursor(b"-1").unsigned_short(), Some(0xffff));
        assert_eq!(
            cursor(b"99999999999999999999999").unsigned_short(),
            Some(0xffff)
        );
        let mut none = cursor(b" -x");
        assert_eq!(none.unsigned_short(), None);
        assert_eq!(none.at, 0);
    }

    #[test]
    fn two_wide_stops_after_two_characters() {
        let mut wide = cursor(b"0530");
        assert_eq!(wide.two_wide(), Some(5));
        assert_eq!(wide.at, 2);
        let mut signed = cursor(b"-59");
        assert_eq!(signed.two_wide(), Some(-5));
        assert_eq!(signed.at, 2);
        assert_eq!(cursor(b":").two_wide(), None);
    }

    #[test]
    fn a_fraction_is_scaled_to_microseconds() {
        assert_eq!(cursor(b"5").fraction(), 500_000);
        assert_eq!(cursor(b"1234567").fraction(), 123_456);
        assert_eq!(cursor(b"Z").fraction(), 0);
    }
}
