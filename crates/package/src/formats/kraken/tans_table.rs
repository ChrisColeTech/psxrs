//! tANS normalized-frequency table reader. The sparse form sends cumulative weights directly;
//! the dense form sends Golomb-Rice parameters and symbol ranges.

use super::bits::{BitReader, shl};
use super::golomb::{RiceReader, decode_golomb_lengths};

#[derive(Default)]
pub(crate) struct Table {
    pub(crate) singles: Vec<u8>,
    pub(crate) weighted: Vec<(u8, u32)>,
}

pub(crate) fn read(bits: &mut BitReader<'_>, l_bits: u32) -> Option<Table> {
    bits.refill();
    if bits.read_bit_no_refill() == 0 {
        return read_sparse(bits, l_bits);
    }
    read_dense(bits, l_bits)
}

fn read_sparse(bits: &mut BitReader<'_>, l_bits: u32) -> Option<Table> {
    let mut seen = [false; 256];
    let count = bits.read_bits_no_refill(3) + 1;
    let width = (31 - l_bits.leading_zeros()) + 1;
    let delta_width = bits.read_bits_no_refill(width);
    if delta_width == 0 || delta_width > l_bits {
        return None;
    }
    let mut table = Table::default();
    let (mut weight, mut total) = (0u32, 0u32);
    for _ in 0..count {
        bits.refill();
        let symbol = bits.read_bits_no_refill(8) as usize;
        if seen[symbol] {
            return None;
        }
        weight = weight.checked_add(bits.read_bits_no_refill(delta_width))?;
        if weight == 0 {
            return None;
        }
        seen[symbol] = true;
        push(&mut table, symbol as u8, weight);
        total = total.checked_add(weight)?;
    }
    bits.refill();
    let symbol = bits.read_bits_no_refill(8) as usize;
    let rest = (1u32 << l_bits).checked_sub(total)?;
    if seen[symbol] || rest < weight || rest <= 1 {
        return None;
    }
    table.weighted.push((symbol as u8, rest));
    table.singles.sort_unstable();
    table.weighted.sort_unstable();
    Some(table)
}

fn read_dense(bits: &mut BitReader<'_>, l_bits: u32) -> Option<Table> {
    let q = bits.read_bits_no_refill(3);
    let count = bits.read_bits_no_refill(8) as usize + 1;
    if count < 2 {
        return None;
    }
    let fluff = bits.read_fluff(count as i32) as usize;
    let total_rice = count.checked_add(fluff)?;
    let mut rice_values = [0u8; 528];
    let adjust = (24 - bits.bit_pos + 7) >> 3;
    let mut rice = RiceReader {
        p: (bits.p as i64 - i64::from(adjust)) as usize,
        p_end: bits.bound,
        bit_pos: (bits.bit_pos - 24) & 7,
    };
    if !decode_golomb_lengths(bits.b, &mut rice_values, total_rice, &mut rice) {
        return None;
    }
    bits.bit_pos = 24;
    bits.p = rice.p;
    bits.bits = 0;
    bits.refill();
    bits.bits = shl(bits.bits, i64::from(rice.bit_pos));
    bits.bit_pos += rice.bit_pos;
    let ranges = ranges(bits, count, fluff, &rice_values[count..])?;
    bits.refill();
    let mut table = Table::default();
    let (mut average, mut sum, mut at) = (6i32, 0u32, 0usize);
    for (first, number) in ranges {
        for symbol in first..first + number {
            bits.refill();
            let extra = q + u32::from(*rice_values.get(at)?);
            at += 1;
            if extra > 15 {
                return None;
            }
            let mut value = bits.read_bits_no_refill_zero(extra) as i32 + (1 << extra) - (1 << q);
            let quarter = average >> 2;
            let mut limit = quarter * 2;
            if value <= limit {
                value = quarter + (-(value & 1) ^ (value >> 1));
            }
            limit = limit.min(value);
            value += 1;
            if value <= 0 {
                return None;
            }
            average += limit - quarter;
            push(&mut table, symbol as u8, value as u32);
            sum = sum.checked_add(value as u32)?;
        }
    }
    (sum == 1 << l_bits).then_some(table)
}

fn push(table: &mut Table, symbol: u8, weight: u32) {
    if weight == 1 {
        table.singles.push(symbol);
    } else {
        table.weighted.push((symbol, weight));
    }
}

fn ranges(
    bits: &mut BitReader<'_>,
    count: usize,
    fluff: usize,
    lengths: &[u8],
) -> Option<Vec<(usize, usize)>> {
    let pairs = fluff >> 1;
    let (mut symbol, mut used, mut at) = (0usize, 0usize, 0usize);
    if fluff & 1 != 0 {
        bits.refill();
        let width = usize::from(*lengths.get(at)?) + 1;
        at += 1;
        if width > 8 {
            return None;
        }
        symbol = bits.read_bits_no_refill(width as u32) as usize + (1 << width) - 1;
    }
    let mut out = Vec::with_capacity(pairs + 1);
    for _ in 0..pairs {
        bits.refill();
        let n = usize::from(*lengths.get(at)?);
        let gap_width = usize::from(*lengths.get(at + 1)?) + 1;
        at += 2;
        if n > 8 || gap_width > 8 {
            return None;
        }
        let number = bits.read_bits_no_refill_zero(n as u32) as usize + (1 << n);
        let gap = bits.read_bits_no_refill(gap_width as u32) as usize + (1 << gap_width) - 1;
        out.push((symbol, number));
        used += number;
        symbol += number + gap;
    }
    if symbol >= 256 || used >= count || symbol + count - used > 256 {
        return None;
    }
    out.push((symbol, count - used));
    Some(out)
}
