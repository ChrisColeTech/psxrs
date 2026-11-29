//! The newLZ command table a compressed chunk carries (docs/02 section 2.10): the literal and
//! command entropy arrays, then the packed offsets and lengths, whose bit-level unpacking is
//! `lz_offsets`. The trailing excess bytes (when the header declares them) hold the wide
//! lengths' bits.

use super::entropy::decode_bytes;
use super::lz_offsets::unpack_offsets;
use super::{R, Status};

/// The four entropy arrays one newLZ chunk's table carries.
#[derive(Default)]
pub(crate) struct LzTable {
    pub(crate) lit: Vec<u8>,
    pub(crate) cmd: Vec<u8>,
    pub(crate) offs: Vec<i32>,
    pub(crate) lens: Vec<i32>,
}

/// Reads a chunk's command table, advancing `sp` past it.
pub(crate) fn read_lz_table(src: &[u8], sp: &mut usize, dst_size: usize) -> R<LzTable> {
    let mut src_end = src.len();
    let mut excess_flag = false;
    let mut excess_count = 0usize;
    if *sp < src_end && src[*sp] & 0x80 != 0 {
        let flag = src[*sp];
        if flag & 0xC0 == 0x80 {
            *sp += 1;
            excess_flag = true;
            excess_count = (flag & 0x3F) as usize;
            if excess_count > 0x1F {
                if *sp >= src_end {
                    return Err(Status::Malformed);
                }
                excess_count += src[*sp] as usize * 0x20;
                *sp += 1;
            }
            if src_end < *sp + excess_count {
                return Err(Status::Malformed);
            }
            src_end -= excess_count;
        }
    }
    let region = |at: usize| src.get(at..src_end).ok_or(Status::Malformed);

    let mut table = LzTable::default();
    let (used, lit) = decode_bytes(region(*sp)?, dst_size)?;
    *sp += used;
    table.lit = lit;
    let (used, cmd) = decode_bytes(region(*sp)?, dst_size)?;
    *sp += used;
    table.cmd = cmd;

    if src_end.checked_sub(*sp).is_none_or(|left| left < 3) {
        return Err(Status::Malformed);
    }

    let mut offs_scaling = 0i32;
    let mut packed_extra = Vec::new();
    let packed_offs;
    if src[*sp] & 0x80 != 0 {
        offs_scaling = i32::from(src[*sp]) - 127;
        *sp += 1;
        let (used, offs) = decode_bytes(region(*sp)?, table.cmd.len())?;
        *sp += used;
        packed_offs = offs;
        if offs_scaling != 1 {
            let (used2, extra) = decode_bytes(region(*sp)?, packed_offs.len())?;
            if extra.len() != packed_offs.len() {
                return Err(Status::Malformed);
            }
            *sp += used2;
            packed_extra = extra;
        }
    } else {
        let (used, offs) = decode_bytes(region(*sp)?, table.cmd.len())?;
        *sp += used;
        packed_offs = offs;
    }

    let (used, packed_len) = decode_bytes(region(*sp)?, dst_size >> 2)?;
    *sp += used;

    table.offs = vec![0; packed_offs.len()];
    table.lens = vec![0; packed_len.len()];
    if unpack_offsets(
        src,
        *sp,
        src_end,
        excess_flag,
        excess_count,
        &packed_offs,
        offs_scaling,
        &packed_extra,
        &packed_len,
        &mut table.offs,
        &mut table.lens,
    ) {
        Ok(table)
    } else {
        Err(Status::Malformed)
    }
}
