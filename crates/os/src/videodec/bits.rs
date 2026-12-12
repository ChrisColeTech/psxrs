//! An H.264 RBSP bit reader: the emulation-prevention bytes (`00 00 03`) taken out, then
//! fixed-width and Exp-Golomb fields read most significant bit first (H.264 §7.2, §9.1).

/// The NAL unit's payload as RBSP, read from its first byte after the header.
pub(crate) struct Bits {
    bytes: Vec<u8>,
    at: usize,
}

impl Bits {
    /// `payload` is the NAL unit without its one-byte header; at most `limit` bytes are kept
    /// (a header's fields sit at the front).
    pub(crate) fn new(payload: &[u8], limit: usize) -> Self {
        let mut bytes = Vec::with_capacity(payload.len().min(limit));
        let mut zeros = 0;
        for &byte in payload {
            if bytes.len() == limit {
                break;
            }
            if zeros >= 2 && byte == 3 {
                zeros = 0;
                continue;
            }
            zeros = if byte == 0 { zeros + 1 } else { 0 };
            bytes.push(byte);
        }
        Self { bytes, at: 0 }
    }

    /// `n` bits (at most 32), or `None` past the end.
    pub(crate) fn u(&mut self, n: u32) -> Option<u32> {
        let mut value = 0u32;
        for _ in 0..n {
            let byte = *self.bytes.get(self.at / 8)?;
            let bit = (byte >> (7 - self.at % 8)) & 1;
            value = (value << 1) | u32::from(bit);
            self.at += 1;
        }
        Some(value)
    }

    pub(crate) fn flag(&mut self) -> Option<bool> {
        self.u(1).map(|bit| bit == 1)
    }

    /// `ue(v)`: unsigned Exp-Golomb, up to 31 leading zeros.
    pub(crate) fn ue(&mut self) -> Option<u32> {
        let mut zeros = 0;
        while self.u(1)? == 0 {
            zeros += 1;
            if zeros > 31 {
                return None;
            }
        }
        let rest = self.u(zeros)?;
        Some(((1u64 << zeros) - 1 + u64::from(rest)) as u32)
    }

    /// `se(v)`: signed Exp-Golomb.
    pub(crate) fn se(&mut self) -> Option<i32> {
        let code = i64::from(self.ue()?);
        let value = if code & 1 == 1 {
            (code + 1) / 2
        } else {
            -(code / 2)
        };
        Some(value as i32)
    }
}

/// The NAL units of an Annex-B access unit: each one's bytes from its header on, the start
/// codes (`00 00 01`, `00 00 00 01`) removed.
pub(crate) fn nal_units(au: &[u8]) -> Vec<&[u8]> {
    let mut starts = Vec::new();
    let mut index = 0;
    while index + 3 <= au.len() {
        if au[index] == 0 && au[index + 1] == 0 && au[index + 2] == 1 {
            starts.push(index + 3);
            index += 3;
        } else {
            index += 1;
        }
    }
    let mut units = Vec::with_capacity(starts.len());
    for (slot, &start) in starts.iter().enumerate() {
        let mut end = starts.get(slot + 1).map_or(au.len(), |next| next - 3);
        // A four-byte start code's leading zero belongs to no unit (trailing zeros likewise).
        while end > start && au[end - 1] == 0 {
            end -= 1;
        }
        if end > start {
            units.push(&au[start..end]);
        }
    }
    units
}
