//! Unpacking the newLZ packed offsets and lengths (docs/02 section 2.10): read from both ends
//! of the reserved bit region between the command table and (when present) the excess bytes.

use super::bits::{BitReader, shl, shr};

/// Unpacks the packed offsets and lengths into `offs_out` and `len_out`. Returns `false` on
/// any inconsistency: a too-short stream, an out-of-range scaling code, or a run of wide
/// lengths the stream cannot supply.
#[allow(clippy::too_many_arguments)]
pub(crate) fn unpack_offsets(
    src: &[u8],
    bs_begin: usize,
    bs_end: usize,
    excess_flag: bool,
    excess_count: usize,
    packed_offs: &[u8],
    offs_scaling: i32,
    packed_extra: &[u8],
    packed_len: &[u8],
    offs_out: &mut [i32],
    len_out: &mut [i32],
) -> bool {
    let mut a = BitReader::forward(src, bs_begin, bs_end);
    let mut b = BitReader::backward(src, bs_begin, bs_end);
    let u32_len;
    if !excess_flag {
        if b.bits < 0x2000 {
            return false;
        }
        let mut nn = 31 - b.bits.leading_zeros();
        b.bit_pos += nn as i32;
        b.bits = shl(b.bits, i64::from(nn));
        b.refill();
        nn += 1;
        u32_len = shr(b.bits, 32 - i64::from(nn)).wrapping_sub(1) as usize;
        b.bit_pos += nn as i32;
        b.bits = shl(b.bits, i64::from(nn));
        b.refill();
    } else {
        u32_len = packed_len.iter().filter(|&&v| v == 255).count();
    }
    if u32_len > 512 {
        return false;
    }
    unpack_distance_codes(
        packed_offs,
        offs_scaling,
        packed_extra,
        offs_out,
        &mut a,
        &mut b,
    );

    let mut u32s = [0u32; 512];
    if u32_len > 0 {
        let (mut ra, mut rb) = if excess_flag {
            (
                BitReader::forward(src, bs_end, bs_end + excess_count),
                BitReader::backward(src, bs_end, bs_end + excess_count),
            )
        } else {
            (a, b)
        };
        let mut at = 0usize;
        while at + 1 < u32_len {
            if !ra.read_length(&mut u32s[at]) || !rb.read_length(&mut u32s[at + 1]) {
                return false;
            }
            at += 2;
        }
        if at < u32_len && !ra.read_length(&mut u32s[at]) {
            return false;
        }
    }

    let mut used = 0usize;
    for (at, &v0) in packed_len.iter().enumerate() {
        let mut v = u32::from(v0);
        if v == 255 {
            if used >= u32_len {
                return false;
            }
            v = u32s[used].wrapping_add(255);
            used += 1;
        }
        len_out[at] = v.wrapping_add(3) as i32;
    }
    used == u32_len
}

/// The distance codes: raw recent-offset distances at scaling 0, or scaled codes whose extra
/// bits read from both readers and (when the scaling is not 1) an extra correction array.
fn unpack_distance_codes(
    packed_offs: &[u8],
    offs_scaling: i32,
    packed_extra: &[u8],
    offs_out: &mut [i32],
    a: &mut BitReader<'_>,
    b: &mut BitReader<'_>,
) -> Option<()> {
    let mut i = 0usize;
    if offs_scaling == 0 {
        while i < packed_offs.len() {
            offs_out[i] = (a.read_distance(packed_offs[i]) as i32).wrapping_neg();
            i += 1;
            if i >= packed_offs.len() {
                break;
            }
            offs_out[i] = (b.read_distance(packed_offs[i]) as i32).wrapping_neg();
            i += 1;
        }
        return Some(());
    }
    while i < packed_offs.len() {
        let code = u32::from(packed_offs[i]);
        if (code >> 3) > 26 {
            return None;
        }
        let off = ((8 + (code & 7)) << (code >> 3)) | a.read_more_than_24(code >> 3);
        offs_out[i] = 8i32.wrapping_sub(off as i32);
        i += 1;
        if i >= packed_offs.len() {
            break;
        }
        let code2 = u32::from(packed_offs[i]);
        if (code2 >> 3) > 26 {
            return None;
        }
        let off2 = ((8 + (code2 & 7)) << (code2 >> 3)) | b.read_more_than_24(code2 >> 3);
        offs_out[i] = 8i32.wrapping_sub(off2 as i32);
        i += 1;
    }
    if offs_scaling != 1 {
        if packed_extra.len() != packed_offs.len() {
            return None;
        }
        for (offset, &extra) in offs_out.iter_mut().zip(packed_extra) {
            *offset = (extra as i8 as i32).wrapping_sub(offset.wrapping_mul(offs_scaling));
        }
    }
    Some(())
}
