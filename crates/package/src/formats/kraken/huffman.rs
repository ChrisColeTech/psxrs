//! Huffman entropy decoding, header side (docs/02 section 2.10): the two header encodings of
//! the code-length table, then the two- and four-way output splits the codecs use. The lookup
//! table and the interleaved stream decoder are `huff_core`.

use super::bits::BitReader;
use super::code_lengths_new;
use super::code_lengths_old;
use super::huff_core::{HuffLut, decode_core, make_lut, reverse11};
use crate::constants::kraken;

/// Decodes one Huffman-coded array into `output`. `type_div` 1 is the two-way split, 2 the
/// four-way one; both carry split offsets after the code-length table.
pub(crate) fn decode_huff(src: &[u8], output: &mut [u8], type_div: u32) -> bool {
    let mut prefix = kraken::CODE_PREFIX_ORG;
    let mut syms = [0u8; 1280];
    let mut bits = BitReader::forward(src, 0, src.len());
    let num_syms = if bits.read_bit_no_refill() == 0 {
        code_lengths_old::read_old(&mut bits, &mut syms, &mut prefix)
    } else if bits.read_bit_no_refill() == 0 {
        code_lengths_new::read_new(&mut bits, &mut syms, &mut prefix)
    } else {
        return false;
    };
    if num_syms < 1 {
        return false;
    }
    let adj = (24 - bits.bit_pos) / 8;
    let mut sp = (bits.p as i64 - i64::from(adj)) as usize;
    if num_syms == 1 {
        output.fill(syms[0]);
        return true;
    }
    let mut lut = HuffLut::new();
    if !make_lut(&prefix, &mut lut, &syms) {
        return false;
    }
    let mut reversed = HuffLut::new();
    for index in 0..kraken::HUFFMAN_LUT_SIZE {
        let at = reverse11(index as u32) as usize;
        reversed.bits2len[index] = lut.bits2len[at];
        reversed.bits2sym[index] = lut.bits2sym[at];
    }
    if type_div == 1 {
        if sp + 3 > src.len() {
            return false;
        }
        let split_mid = usize::from(src[sp]) | (usize::from(src[sp + 1]) << 8);
        sp += 2;
        return decode_core(
            src,
            output,
            0,
            output.len(),
            sp,
            src.len(),
            sp + split_mid,
            &reversed,
        );
    }
    if sp + 6 > src.len() {
        return false;
    }
    let half = (output.len() + 1) >> 1;
    let split_mid =
        usize::from(src[sp]) | (usize::from(src[sp + 1]) << 8) | (usize::from(src[sp + 2]) << 16);
    sp += 3;
    if split_mid > src.len() - sp {
        return false;
    }
    let src_mid = sp + split_mid;
    let split_left = usize::from(src[sp]) | (usize::from(src[sp + 1]) << 8);
    sp += 2;
    if src_mid < sp || src_mid - sp < split_left + 2 || src.len() - src_mid < 3 {
        return false;
    }
    let split_right = usize::from(src[src_mid]) | (usize::from(src[src_mid + 1]) << 8);
    if src.len() - (src_mid + 2) < split_right + 2 {
        return false;
    }
    decode_core(
        src,
        output,
        0,
        half,
        sp,
        src_mid,
        sp + split_left,
        &reversed,
    ) && decode_core(
        src,
        output,
        half,
        output.len(),
        src_mid + 2,
        src.len(),
        src_mid + 2 + split_right,
        &reversed,
    )
}
