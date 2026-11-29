//! The "new" Golomb-Rice Huffman code-length table reader (docs/02 section 2.10): the packed
//! lengths prefix expands through the generated table, then the symbols come as ranges of
//! consecutive values.

use super::bits::{BitReader, shl};
use super::golomb::{RiceReader, decode_golomb_bits, decode_golomb_lengths};

/// One code-length range: `count` consecutive symbols starting at `first`.
type Ranges = [(i32, i32); 128];

/// Reads a code-length table the "new" way through the Golomb-Rice decoders.
pub(crate) fn read_new(
    bits: &mut BitReader<'_>,
    syms: &mut [u8; 1280],
    code_prefix: &mut [u32; 12],
) -> i32 {
    let forced_bits = bits.read_bits_no_refill(2) as i32;
    let num_symbols = bits.read_bits_no_refill(8) as i32 + 1;
    let fluff = bits.read_fluff(num_symbols);
    let mut code_len = [0u8; 512 + 16];
    let adj = (24 - bits.bit_pos + 7) >> 3;
    let mut rice = RiceReader {
        p: (bits.p as i64 - i64::from(adj)) as usize,
        p_end: bits.bound,
        bit_pos: (bits.bit_pos - 24) & 7,
    };
    if !decode_golomb_lengths(
        bits.b,
        &mut code_len,
        (num_symbols + fluff) as usize,
        &mut rice,
    ) {
        return -1;
    }
    if !decode_golomb_bits(
        bits.b,
        &mut code_len,
        num_symbols as usize,
        forced_bits,
        &mut rice,
    ) {
        return -1;
    }
    bits.bit_pos = 24;
    bits.p = rice.p;
    bits.bits = 0;
    bits.refill();
    bits.bits = shl(bits.bits, i64::from(rice.bit_pos));
    bits.bit_pos += rice.bit_pos;

    let mut running_sum: u32 = 0x1E;
    for slot in code_len.iter_mut().take(num_symbols as usize) {
        let zigzag = *slot as i32;
        let delta = -(zigzag & 1) ^ (zigzag >> 1);
        let codelen = delta + (running_sum >> 2) as i32 + 1;
        if !(1..=11).contains(&codelen) {
            return -1;
        }
        *slot = codelen as u8;
        running_sum = (running_sum as i32 + delta) as u32;
    }

    let mut ranges: Ranges = [(0, 0); 128];
    let n_ranges = convert_to_ranges(&mut ranges, num_symbols, fluff, &code_len, bits);
    if n_ranges <= 0 {
        return -1;
    }
    let mut cp = 0usize;
    for &(mut sym, mut count) in ranges.iter().take(n_ranges as usize) {
        while count != 0 {
            count -= 1;
            let codelen = code_len[cp] as usize;
            cp += 1;
            let slot = code_prefix[codelen];
            code_prefix[codelen] = slot + 1;
            if slot as usize >= syms.len() {
                return -1;
            }
            syms[slot as usize] = sym as u8;
            sym += 1;
        }
    }
    num_symbols
}

/// Splits the symbols into runs of consecutive values with a gap between runs.
fn convert_to_ranges(
    range: &mut Ranges,
    num_symbols: i32,
    fluff: i32,
    code_len: &[u8],
    bits: &mut BitReader<'_>,
) -> i32 {
    let num_ranges = (fluff >> 1) as usize;
    let mut sym_idx: i32 = 0;
    let mut off = num_symbols as usize;
    if fluff & 1 != 0 {
        bits.refill();
        let v = i32::from(code_len[off]);
        off += 1;
        if v >= 8 {
            return -1;
        }
        let n = (v + 1) as u32;
        sym_idx = (bits.read_bits_no_refill(n) + (1u32 << n) - 1) as i32;
    }
    if num_ranges >= range.len() {
        return -1;
    }
    let mut syms_used = 0;
    for slot in range.iter_mut().take(num_ranges) {
        bits.refill();
        let v = u32::from(code_len[off]);
        if v >= 9 {
            return -1;
        }
        let count = (bits.read_bits_no_refill_zero(v) + (1u32 << v)) as i32;
        let v2 = u32::from(code_len[off + 1]);
        if v2 >= 8 {
            return -1;
        }
        let space = (bits.read_bits_no_refill(v2 + 1) + (1u32 << (v2 + 1)) - 1) as i32;
        *slot = (sym_idx, count);
        syms_used += count;
        sym_idx += count + space;
        off += 2;
    }
    if sym_idx >= 256 || syms_used >= num_symbols || sym_idx + num_symbols - syms_used > 256 {
        return -1;
    }
    range[num_ranges] = (sym_idx, num_symbols - syms_used);
    (num_ranges + 1) as i32
}
