//! The canonical Huffman lookup table and the interleaved stream decoder (docs/02 section
//! 2.10): every 11-bit prefix maps to its code length and symbol; the decoder feeds one to
//! four outputs round-robin from windows advancing backwards over the same bytes.

use super::bits::{shl, shr};
use crate::constants::kraken;

/// The decode LUT: every 11-bit prefix maps to its code length and symbol.
pub(crate) struct HuffLut {
    pub(crate) bits2len: [u8; kraken::HUFFMAN_LUT_SIZE + 16],
    pub(crate) bits2sym: [u8; kraken::HUFFMAN_LUT_SIZE + 16],
}

impl HuffLut {
    pub(crate) fn new() -> Self {
        Self {
            bits2len: [0; kraken::HUFFMAN_LUT_SIZE + 16],
            bits2sym: [0; kraken::HUFFMAN_LUT_SIZE + 16],
        }
    }
}

/// Fills the LUT from the canonical prefix table: every code length's slot range maps to one
/// symbol repeated across its step. All 2048 slots must be covered.
pub(crate) fn make_lut(prefix_cur: &[u32; 12], lut: &mut HuffLut, syms: &[u8; 1280]) -> bool {
    let mut slot = 0usize;
    for (length, (prefix, first)) in prefix_cur
        .iter()
        .zip(kraken::CODE_PREFIX_ORG.iter())
        .enumerate()
        .skip(1)
        .take(10)
    {
        let start = *first as usize;
        let count = prefix.wrapping_sub(*first) as usize;
        if count == 0 {
            continue;
        }
        let step = 1usize << (kraken::HUFFMAN_LUT_BITS as usize - length);
        let filled = count << (kraken::HUFFMAN_LUT_BITS as usize - length);
        if slot + filled > kraken::HUFFMAN_LUT_SIZE {
            return false;
        }
        lut.bits2len[slot..slot + filled].fill(length as u8);
        let mut at = slot;
        for symbol in &syms[start..start + count] {
            lut.bits2sym[at..at + step].fill(*symbol);
            at += step;
        }
        slot += filled;
    }
    let filled = (prefix_cur[11] - kraken::CODE_PREFIX_ORG[11]) as usize;
    if filled != 0 {
        if slot + filled > kraken::HUFFMAN_LUT_SIZE {
            return false;
        }
        let start = kraken::CODE_PREFIX_ORG[11] as usize;
        lut.bits2len[slot..slot + filled].fill(kraken::HUFFMAN_LUT_BITS as u8);
        lut.bits2sym[slot..slot + filled].copy_from_slice(&syms[start..start + filled]);
        slot += filled;
    }
    slot == kraken::HUFFMAN_LUT_SIZE
}

/// Reverses an 11-bit prefix so the table can be indexed by bits read MSB-first.
pub(crate) fn reverse11(mut v: u32) -> u32 {
    let mut r = 0;
    for _ in 0..kraken::HUFFMAN_LUT_BITS {
        r = (r << 1) | (v & 1);
        v >>= 1;
    }
    r
}

/// The interleaved decoder: one to four streams feed the output round-robin, each stream a
/// backward-advancing window over the same bytes. Returns `false` on any inconsistency.
#[allow(clippy::too_many_arguments)]
pub(crate) fn decode_core(
    src: &[u8],
    out: &mut [u8],
    out_off: usize,
    out_end: usize,
    src_off: usize,
    src_end0: usize,
    src_mid_org: usize,
    lut: &HuffLut,
) -> bool {
    let mut src_i = src_off;
    let mut src_bits: u32 = 0;
    let mut src_bitpos: i32 = 0;
    let mut src_mid = src_mid_org;
    let mut src_mid_bits: u32 = 0;
    let mut src_mid_bitpos: i32 = 0;
    let mut src_end = src_end0;
    let mut src_end_bits: u32 = 0;
    let mut src_end_bitpos: i32 = 0;
    let mut dst = out_off;
    if src_i > src_mid || src_mid > src_end || src_end > src.len() {
        return false;
    }
    while dst < out_end {
        let bp = i64::from(src_bitpos as u32 & 31);
        if src_mid - src_i <= 1 {
            if src_mid - src_i == 1 {
                src_bits |= shl(u32::from(src[src_i]), bp);
            }
        } else {
            src_bits |= shl(u32::from(src[src_i]) | (u32::from(src[src_i + 1]) << 8), bp);
        }
        let mut index = (src_bits & 0x7FF) as usize;
        let mut n = i32::from(lut.bits2len[index]);
        src_bitpos -= n;
        src_bits = shr(src_bits, i64::from(n));
        out[dst] = lut.bits2sym[index];
        dst += 1;
        src_i += ((7 - src_bitpos) >> 3) as usize;
        src_bitpos &= 7;
        if dst < out_end {
            let ebp = i64::from(src_end_bitpos as u32 & 31);
            let mbp = i64::from(src_mid_bitpos as u32 & 31);
            if src_end - src_mid <= 1 {
                if src_end - src_mid == 1 {
                    src_end_bits |= shl(u32::from(src[src_mid]), ebp);
                    src_mid_bits |= shl(u32::from(src[src_mid]), mbp);
                }
            } else {
                let pair = u32::from(src[src_end - 2]) | (u32::from(src[src_end - 1]) << 8);
                src_end_bits |= shl(((pair >> 8) | (pair << 8)) & 0xFFFF, ebp);
                src_mid_bits |= shl(
                    u32::from(src[src_mid]) | (u32::from(src[src_mid + 1]) << 8),
                    mbp,
                );
            }
            index = (src_end_bits & 0x7FF) as usize;
            n = i32::from(lut.bits2len[index]);
            out[dst] = lut.bits2sym[index];
            dst += 1;
            src_end_bitpos -= n;
            src_end_bits = shr(src_end_bits, i64::from(n));
            src_end = src_end.wrapping_sub(((7 - src_end_bitpos) >> 3) as usize);
            src_end_bitpos &= 7;
            if dst < out_end {
                index = (src_mid_bits & 0x7FF) as usize;
                n = i32::from(lut.bits2len[index]);
                out[dst] = lut.bits2sym[index];
                dst += 1;
                src_mid_bitpos -= n;
                src_mid_bits = shr(src_mid_bits, i64::from(n));
                src_mid += ((7 - src_mid_bitpos) >> 3) as usize;
                src_mid_bitpos &= 7;
            }
        }
        if src_i > src_mid || src_mid > src_end {
            return false;
        }
    }
    src_i == src_mid_org && src_end == src_mid
}
