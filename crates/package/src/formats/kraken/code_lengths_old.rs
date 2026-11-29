//! The "old" adaptive Huffman code-length table reader (docs/02 section 2.10): runs of
//! symbols, zigzag code lengths around a running average, two bits of forced precision.

use super::bits::{BitReader, clz};

/// The symbol count of a table, or −1 for a malformed stream.
pub(crate) fn read_old(
    bits: &mut BitReader<'_>,
    syms: &mut [u8; 1280],
    code_prefix: &mut [u32; 12],
) -> i32 {
    if bits.read_bit_no_refill() != 0 {
        return read_old_adaptive(bits, syms, code_prefix);
    }
    let num_symbols = bits.read_bits_no_refill(8) as i32;
    if num_symbols == 0 {
        return -1;
    }
    if num_symbols == 1 {
        syms[0] = bits.read_bits_no_refill(8) as u8;
        return num_symbols;
    }
    let codelen_bits = bits.read_bits_no_refill(3);
    if codelen_bits > 4 {
        return -1;
    }
    for _ in 0..num_symbols {
        bits.refill();
        let sym = bits.read_bits_no_refill(8);
        let codelen = bits.read_bits_no_refill_zero(codelen_bits) + 1;
        if codelen > 11 {
            return -1;
        }
        let slot = code_prefix[codelen as usize];
        code_prefix[codelen as usize] = slot + 1;
        if slot as usize >= syms.len() {
            return -1;
        }
        syms[slot as usize] = sym as u8;
    }
    num_symbols
}

/// The adaptive branch: zigzag code lengths around a running average, runs of symbols at once.
fn read_old_adaptive(
    bits: &mut BitReader<'_>,
    syms: &mut [u8; 1280],
    code_prefix: &mut [u32; 12],
) -> i32 {
    let mut sym: i32 = 0;
    let mut num_symbols: i32 = 0;
    let mut avg: i32 = 32;
    let forced = bits.read_bits_no_refill(2) as i32;
    let thres: u32 = 1u32 << (31 - (20u32 >> forced));
    let mut skip = bits.read_bit() != 0;
    loop {
        if !skip {
            if bits.bits & 0xFF00_0000 == 0 {
                return -1;
            }
            sym += bits.read_bits_no_refill(2 * (clz(bits.bits) + 1)) as i32 - 1;
            if sym >= 256 {
                break;
            }
        }
        skip = false;
        bits.refill();
        if bits.bits & 0xFF00_0000 == 0 {
            return -1;
        }
        let mut n = bits.read_bits_no_refill(2 * (clz(bits.bits) + 1)) as i32 - 1;
        if sym + n > 256 {
            return -1;
        }
        bits.refill();
        num_symbols += n;
        while n != 0 {
            n -= 1;
            if bits.bits < thres {
                return -1;
            }
            let zeros = clz(bits.bits);
            let v = bits.read_bits_no_refill(zeros + forced as u32 + 1) as i32;
            let vv = v + ((zeros as i32 - 1) << forced);
            let codelen = (-(vv & 1) ^ (vv >> 1)) + ((avg + 2) >> 2);
            if !(1..=11).contains(&codelen) {
                return -1;
            }
            avg = codelen + ((3 * avg + 2) >> 2);
            bits.refill();
            let slot = code_prefix[codelen as usize];
            code_prefix[codelen as usize] = slot + 1;
            if slot as usize >= syms.len() {
                return -1;
            }
            syms[slot as usize] = sym as u8;
            sym += 1;
        }
        if sym == 256 {
            break;
        }
    }
    if sym == 256 && num_symbols >= 2 {
        num_symbols
    } else {
        -1
    }
}
