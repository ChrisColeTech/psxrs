//! Reading a date text from its start. A form that only some references read is remembered, and
//! refused once the whole text fits (`date_text.rs` says which ones).

use super::{BAD, Refused};

pub(super) struct Text<'a> {
    bytes: &'a [u8],
    at: usize,
    /// The first loose form that was met.
    loose: Option<&'static str>,
}

impl<'a> Text<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            at: 0,
            loose: None,
        }
    }

    pub fn loose(&mut self, form: &'static str) {
        self.loose.get_or_insert(form);
    }

    /// `parsed`, unless a loose form was met.
    pub fn settled<T>(&self, parsed: T) -> Result<T, Refused> {
        self.loose
            .map_or(Ok(parsed), |form| Err(Refused::Unsettled(form)))
    }

    /// The next byte, or 0 at the end.
    pub fn peek(&self) -> u8 {
        self.bytes.get(self.at).copied().unwrap_or(0)
    }

    pub fn take(&mut self, any: &[u8]) -> Result<u8, Refused> {
        let next = self.peek();
        if next == 0 || !any.contains(&next) {
            return Err(BAD);
        }
        self.at += 1;
        Ok(next)
    }

    /// Takes one of `any`. Each but the first is a loose `form`.
    pub fn usual(&mut self, any: &[u8], form: &'static str) -> Result<(), Refused> {
        if Some(&self.take(any)?) != any.first() {
            self.loose(form);
        }
        Ok(())
    }

    /// How many blanks there are. Only spaces are settled.
    pub fn blanks(&mut self) -> usize {
        let start = self.at;
        while let Ok(blank) = self.take(b" \t") {
            if blank == b'\t' {
                self.loose("a tab");
            }
        }
        self.at - start
    }

    /// Up to `most` digits (four at most): their value and how many there were.
    pub fn digits(&mut self, most: usize) -> (u16, usize) {
        let (mut value, mut count) = (0, 0);
        while count < most && self.peek().is_ascii_digit() {
            value = value * 10 + u16::from(self.peek() - b'0');
            (self.at, count) = (self.at + 1, count + 1);
        }
        (value, count)
    }

    pub fn exactly(&mut self, count: usize) -> Result<u16, Refused> {
        let (value, found) = self.digits(count);
        if found == count { Ok(value) } else { Err(BAD) }
    }

    /// Two digits. One is a loose form.
    pub fn two(&mut self) -> Result<u16, Refused> {
        let (value, found) = self.digits(2);
        match found {
            0 => return Err(BAD),
            1 => self.loose("one digit for two"),
            _ => {}
        }
        Ok(value)
    }

    /// The digits after a point, in microseconds. Those past the sixth count for nothing.
    pub fn fraction(&mut self) -> u32 {
        let (mut value, mut scale) = (0, 100_000);
        while self.peek().is_ascii_digit() {
            value += u32::from(self.peek() - b'0') * scale;
            (self.at, scale) = (self.at + 1, scale / 10);
        }
        value
    }

    /// Takes `word` in any case. Another case is a loose form.
    fn word(&mut self, word: &str) -> bool {
        let end = self.at + word.len();
        let Some(found) = self.bytes.get(self.at..end) else {
            return false;
        };
        if !found.eq_ignore_ascii_case(word.as_bytes()) {
            return false;
        }
        if found != word.as_bytes() {
            self.loose("a name in another case");
        }
        self.at = end;
        true
    }

    /// Takes a whole name or its first three letters: which name, from 1, and whether whole.
    pub fn name(&mut self, names: &[&str]) -> Result<(u16, bool), Refused> {
        for (index, name) in names.iter().enumerate() {
            let whole = self.word(name);
            if whole || self.word(&name[..3]) {
                return Ok((index as u16 + 1, whole && name.len() > 3));
            }
        }
        Err(BAD)
    }

    /// A month, whose whole name is a loose form.
    pub fn month(&mut self, names: &[&str]) -> Result<u16, Refused> {
        let (month, whole) = self.name(names)?;
        if whole {
            self.loose("a whole month name");
        }
        Ok(month)
    }

    /// A signed zone in minutes. One that is a day or more is a loose form.
    pub fn zone(&mut self, sign: u8, hours: u16, minutes: u16) -> i64 {
        if hours > 23 || minutes > 59 {
            self.loose("a time zone past 23:59");
        }
        let total = i64::from(hours) * 60 + i64::from(minutes);
        if sign == b'-' { -total } else { total }
    }

    /// What follows an RFC 2822 time: nothing, or a space and a zone. A space with nothing
    /// after it, a name or a letter, and bad digits are loose forms.
    pub fn rfc2822_zone(&mut self) -> Result<i64, Refused> {
        if self.peek() == 0 {
            return Ok(0);
        }
        if self.take(b" ").is_err() {
            self.loose("text after the time");
            return Ok(0);
        }
        if let Ok(sign) = self.take(b"+-") {
            if let (Ok(hours), Ok(minutes)) = (self.exactly(2), self.exactly(2)) {
                return Ok(self.zone(sign, hours, minutes));
            }
            self.loose("bad digits in the time zone");
            return Ok(0);
        }
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        if ["GMT", "UT", "UTC", "Z"]
            .iter()
            .any(|utc| rest == utc.as_bytes())
        {
            return Ok(0);
        }
        match self.peek() {
            0 => self.loose("a blank time zone"),
            byte if byte.is_ascii_alphabetic() => self.loose("a time zone's name or letter"),
            _ => return Err(BAD),
        }
        Ok(0)
    }
}
