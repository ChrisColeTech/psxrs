//! The 32-bit bit reader of the Kraken stream: a register with the next bits at the top, filled
//! forwards from `p` towards `bound` or backwards from `p` down to `bound`. The newLZ command
//! layer reads offsets and lengths from both ends of the stream through one type.

pub(crate) fn shl(v: u32, n: i64) -> u32 {
    if (0..32).contains(&n) { v << n } else { 0 }
}

pub(crate) fn shr(v: u32, n: i64) -> u32 {
    if (0..32).contains(&n) { v >> n } else { 0 }
}

pub(crate) fn bsr(x: u32) -> u32 {
    if x == 0 { 0 } else { 31 - x.leading_zeros() }
}

pub(crate) fn clz(x: u32) -> u32 {
    if x == 0 { 31 } else { x.leading_zeros() }
}

pub(crate) fn at_byte(b: &[u8], i: usize) -> u8 {
    b.get(i).copied().unwrap_or(0)
}

/// A 32-bit window over `b` with the next bits at the top of `bits`.
#[derive(Clone, Copy)]
pub(crate) struct BitReader<'a> {
    pub(crate) b: &'a [u8],
    pub(crate) p: usize,
    pub(crate) bound: usize,
    pub(crate) bits: u32,
    pub(crate) bit_pos: i32,
    bwd: bool,
}

impl<'a> BitReader<'a> {
    pub(crate) fn forward(b: &'a [u8], start: usize, end: usize) -> Self {
        let mut reader = Self {
            b,
            p: start,
            bound: end,
            bits: 0,
            bit_pos: 24,
            bwd: false,
        };
        reader.refill();
        reader
    }

    pub(crate) fn backward(b: &'a [u8], low: usize, high: usize) -> Self {
        let mut reader = Self {
            b,
            p: high,
            bound: low,
            bits: 0,
            bit_pos: 24,
            bwd: true,
        };
        reader.refill();
        reader
    }

    pub(crate) fn refill(&mut self) {
        if self.bwd {
            while self.bit_pos > 0 {
                self.p = self.p.wrapping_sub(1);
                let byte = if self.p < self.b.len() && self.p >= self.bound {
                    self.b[self.p]
                } else {
                    0
                };
                self.bits |= shl(u32::from(byte), i64::from(self.bit_pos));
                self.bit_pos -= 8;
            }
        } else {
            while self.bit_pos > 0 {
                let byte = at_byte(self.b, self.p);
                self.bits |= shl(u32::from(byte), i64::from(self.bit_pos));
                self.bit_pos -= 8;
                self.p += 1;
            }
        }
    }

    pub(crate) fn read_bit(&mut self) -> u32 {
        self.refill();
        self.read_bit_no_refill()
    }

    pub(crate) fn read_bit_no_refill(&mut self) -> u32 {
        let bit = self.bits >> 31;
        self.bits <<= 1;
        self.bit_pos += 1;
        bit
    }

    pub(crate) fn read_bits_no_refill(&mut self, n: u32) -> u32 {
        let read = shr(self.bits, 32 - i64::from(n));
        self.bits = shl(self.bits, i64::from(n));
        self.bit_pos += n as i32;
        read
    }

    /// Reads `n` bits while skipping the register's top bit.
    pub(crate) fn read_bits_no_refill_zero(&mut self, n: u32) -> u32 {
        let read = shr(self.bits >> 1, 31 - i64::from(n));
        self.bits = shl(self.bits, i64::from(n));
        self.bit_pos += n as i32;
        read
    }

    /// Reads a fluff value: a prefix-free number of bits for `num_symbols` symbols.
    pub(crate) fn read_fluff(&mut self, num_symbols: i32) -> i32 {
        if num_symbols == 256 {
            return 0;
        }
        let x = (257 - num_symbols).min(num_symbols) * 2;
        let y = i64::from(bsr((x - 1) as u32)) + 1;
        let v = shr(self.bits, 32 - y);
        let z = (1u32 << y) - x as u32;
        if (v >> 1) >= z {
            self.bits = shl(self.bits, y);
            self.bit_pos += y as i32;
            (v - z) as i32
        } else {
            self.bits = shl(self.bits, y - 1);
            self.bit_pos += (y - 1) as i32;
            (v >> 1) as i32
        }
    }

    /// Reads a distance code's extra bits (more than 24 when the code demands).
    pub(crate) fn read_more_than_24(&mut self, n: u32) -> u32 {
        let read = if n <= 24 {
            self.read_bits_no_refill_zero(n)
        } else {
            let high = self.read_bits_no_refill(24) << (n - 24);
            self.refill();
            high + self.read_bits_no_refill(n - 24)
        };
        self.refill();
        read
    }

    /// Reads one packed distance: its extra bits from the register, then 12 more when wide.
    pub(crate) fn read_distance(&mut self, code: u8) -> u32 {
        let code = u32::from(code);
        let read = if code < 0xF0 {
            let n = (code >> 4) + 4;
            let window = (self.bits | 1).rotate_left(n);
            self.bit_pos += n as i32;
            let mask = (2u32 << n) - 1;
            self.bits = window & !mask;
            ((window & mask) << 4)
                .wrapping_add(code & 0xF)
                .wrapping_sub(248)
        } else {
            let n = code - 0xF0 + 4;
            let window = (self.bits | 1).rotate_left(n);
            self.bit_pos += n as i32;
            let mask = (2u32 << n) - 1;
            self.bits = window & !mask;
            let mut read = 8322816u32.wrapping_add((window & mask) << 12);
            self.refill();
            read = read.wrapping_add(self.bits >> 20);
            self.bit_pos += 12;
            self.bits <<= 12;
            read
        };
        self.refill();
        read
    }

    /// Reads one extended length value; `false` when the stream holds none.
    pub(crate) fn read_length(&mut self, into: &mut u32) -> bool {
        let mut n = 31 - bsr(self.bits);
        if n > 12 {
            return false;
        }
        self.bit_pos += n as i32;
        self.bits = shl(self.bits, i64::from(n));
        self.refill();
        n += 7;
        self.bit_pos += i64::from(n) as i32;
        *into = shr(self.bits, 32 - i64::from(n)).wrapping_sub(64);
        self.bits = shl(self.bits, i64::from(n));
        self.refill();
        true
    }
}
