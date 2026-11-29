//! The Golomb-Rice value table of the new-format Huffman code-length reader, generated from the
//! bitstream rule the format encodes (verified value-by-value against the format's known table
//! in scratch before use; docs/02 section 2.10): a byte yields one value per set bit — the
//! leading-zero count of its first 1-bit, then the zero-gaps between consecutive 1-bits — and
//! carries its trailing-zero count into the next byte's first value. Values pack into byte
//! slots 0..3 (low nibbles) and 4..6 (high nibbles); the carry takes the top nibble.

/// Builds the table for one byte's bit pattern: the first value is the leading-zero count of
/// the byte's highest set bit, the rest are the zero gaps between consecutive set bits, and
/// the carry is the trailing-zero count below the lowest set bit. The zero byte is a format
/// fact too (carry 8), though the decoder special-cases it before the table is consulted.
const fn rice_byte(v: u8) -> u32 {
    if v == 0 {
        return 8 << 28;
    }
    let mut nibbles = [0i32; 8];
    let mut previous = -1i32;
    let mut slot = 0usize;
    let mut bit = 7;
    while bit >= 0 {
        if v & (1 << bit) != 0 {
            let zeros = if previous < 0 {
                7 - bit
            } else {
                previous - bit - 1
            };
            nibbles[slot] = zeros;
            slot += 1;
            previous = bit;
        }
        bit -= 1;
    }
    let carry = if previous < 0 { 0 } else { previous };
    let mut packed = 0u32;
    let mut index = 0usize;
    let last = if slot < 7 { slot } else { 7 };
    while index < last {
        packed |= (nibbles[index] as u32) << (8 * (index % 4) + 4 * (index / 4));
        index += 1;
    }
    packed | ((carry as u32) << 28)
}

/// Builds all 256 entries plus the per-byte value count (the population count).
const fn build() -> ([u32; 256], [u8; 256]) {
    let mut values = [0u32; 256];
    let mut lengths = [0u8; 256];
    let mut v = 0usize;
    while v < 256 {
        values[v] = rice_byte(v as u8);
        lengths[v] = (v as u32).count_ones() as u8;
        v += 1;
    }
    (values, lengths)
}

static TABLE: ([u32; 256], [u8; 256]) = build();

/// The generated value table: byte → packed nibble values plus the carry nibble.
pub fn rice_val() -> [u32; 256] {
    TABLE.0
}

/// How many values a byte yields: its population count.
pub fn rice_len(v: usize) -> u8 {
    TABLE.1[v]
}
