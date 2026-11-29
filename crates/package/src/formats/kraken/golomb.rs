//! The Golomb-Rice decoders of the new-format Huffman code-length reader (docs/02 section
//! 2.10): the packed "lengths" prefix expands through the generated table, then each entry's
//! `bitcount` bits are spread across the code-length bytes four at a time.

use super::bits::shr;

pub(crate) struct RiceReader {
    pub(crate) p: usize,
    pub(crate) p_end: usize,
    pub(crate) bit_pos: i32,
}

fn at_byte(b: &[u8], i: usize) -> u8 {
    b.get(i).copied().unwrap_or(0)
}

fn le32_at(b: &[u8], off: usize) -> u32 {
    u32::from_le_bytes([
        at_byte(b, off),
        at_byte(b, off + 1),
        at_byte(b, off + 2),
        at_byte(b, off + 3),
    ])
}

fn le64_at(b: &[u8], off: usize) -> u64 {
    let mut bytes = [0u8; 8];
    for (i, slot) in bytes.iter_mut().enumerate() {
        *slot = at_byte(b, off + i);
    }
    u64::from_le_bytes(bytes)
}

fn write_le64(b: &mut [u8], off: usize, v: u64) {
    let bytes = v.to_le_bytes();
    for (i, slot) in b
        .get_mut(off..off + 8)
        .unwrap_or(&mut [])
        .iter_mut()
        .enumerate()
    {
        *slot = bytes[i];
    }
}

fn write_le32(b: &mut [u8], off: usize, v: u32) {
    let bytes = v.to_le_bytes();
    for (i, slot) in b
        .get_mut(off..off + 4)
        .unwrap_or(&mut [])
        .iter_mut()
        .enumerate()
    {
        *slot = bytes[i];
    }
}

/// Decodes the packed lengths prefix into `dst`: each byte yields `rice_len` values, and a zero
/// byte adds eight to the running count instead. The first value of each byte adds the previous
/// byte's carry (or the initial bit position). Returns `false` when the stream ends early.
pub(crate) fn decode_golomb_lengths(
    src: &[u8],
    dst: &mut [u8],
    size: usize,
    reader: &mut RiceReader,
) -> bool {
    let mut p = reader.p;
    let p_end = reader.p_end;
    let mut dst_pos = 0usize;
    if p >= p_end {
        return false;
    }
    let mut count: i32 = -reader.bit_pos;
    let mut v = u32::from(at_byte(src, p));
    if reader.bit_pos > 0 {
        v &= u32::MAX >> reader.bit_pos;
    }
    p += 1;
    loop {
        if v == 0 {
            count += 8;
        } else {
            let x = super::rice::rice_val()[v as usize];
            write_le32(dst, dst_pos, (x & 0x0F0F_0F0F).wrapping_add(count as u32));
            write_le32(dst, dst_pos + 4, (x >> 4) & 0x0F0F_0F0F);
            dst_pos += super::rice::rice_len(v as usize) as usize;
            if dst_pos >= size {
                break;
            }
            count = (x >> 28) as i32;
        }
        if p >= p_end {
            return false;
        }
        v = u32::from(at_byte(src, p));
        p += 1;
    }
    if dst_pos > size {
        for _ in 0..dst_pos - size {
            v &= v.wrapping_sub(1);
        }
    }
    let mut bitpos = 0;
    if v & 1 == 0 {
        p -= 1;
        bitpos = (8 - v.trailing_zeros()) as i32;
    }
    reader.p = p;
    reader.bit_pos = bitpos;
    true
}

/// Spreads `bitcount` bits per entry across the bytes of `dst`, four entries per 64-bit word.
/// Returns `false` when the stream is too short for the whole table.
pub(crate) fn decode_golomb_bits(
    src: &[u8],
    dst: &mut [u8],
    size: usize,
    bitcount: i32,
    reader: &mut RiceReader,
) -> bool {
    if bitcount == 0 {
        return true;
    }
    let mut dst_pos = 0usize;
    let mut p = reader.p;
    let bitpos = reader.bit_pos;
    let bits_required = bitpos.max(0) as usize + bitcount as usize * size;
    let bytes_required = bits_required.div_ceil(8);
    if reader
        .p_end
        .checked_sub(p)
        .is_none_or(|avail| bytes_required > avail)
    {
        return false;
    }
    reader.p = p + (bits_required >> 3);
    reader.bit_pos = (bits_required & 7) as i32;
    let saved = le64_at(dst, size);
    while dst_pos < size {
        let current = le64_at(dst, dst_pos);
        let spread = match bitcount {
            1 => {
                let mut bits =
                    u64::from(shr(le32_at(src, p).swap_bytes(), 24 - i64::from(bitpos)) as u8);
                p += 1;
                bits = (bits | (bits << 28)) & 0x0000_000F_0000_000F;
                bits = (bits | (bits << 14)) & 0x0003_0003_0003_0003;
                bits = (bits | (bits << 7)) & 0x0101_0101_0101_0101;
                current.wrapping_mul(2).wrapping_add(bits.swap_bytes())
            }
            2 => {
                let mut bits =
                    u64::from(shr(le32_at(src, p).swap_bytes(), 16 - i64::from(bitpos)) as u16);
                p += 2;
                bits = (bits | (bits << 24)) & 0x0000_00FF_0000_00FF;
                bits = (bits | (bits << 12)) & 0x000F_000F_000F_000F;
                bits = (bits | (bits << 6)) & 0x0303_0303_0303_0303;
                current.wrapping_mul(4).wrapping_add(bits.swap_bytes())
            }
            _ => {
                let mut bits =
                    u64::from(shr(le32_at(src, p).swap_bytes(), 8 - i64::from(bitpos)) & 0xFF_FFFF);
                p += 3;
                bits = (bits | (bits << 20)) & 0x0000_0FFF_0000_0FFF;
                bits = (bits | (bits << 10)) & 0x003F_003F_003F_003F;
                bits = (bits | (bits << 5)) & 0x0707_0707_0707_0707;
                current.wrapping_mul(8).wrapping_add(bits.swap_bytes())
            }
        };
        write_le64(dst, dst_pos, spread);
        dst_pos += 8;
    }
    write_le64(dst, size, saved);
    true
}
