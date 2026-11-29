//! The newLZ command processors (docs/02 section 2.10): each command byte carries a literal-run
//! length, a match length and a recent-offset slot; type 0 adds delta (sub-literal) decoding.

use super::lz::LzTable;

/// Processes a type-1 chunk: plain literals, then matches through the recent-offset window.
pub(crate) fn process_type1(t: &LzTable, dst: &mut [u8], start: usize, dst_end: usize) -> bool {
    let (mut cmd_i, mut len_i, mut lit_i, mut offs_i) = (0usize, 0usize, 0usize, 0usize);
    let mut dst_pos = start;
    let mut recent: [i32; 7] = [0, 0, 0, -8, -8, -8, 0];
    while cmd_i < t.cmd.len() {
        let code = u32::from(t.cmd[cmd_i]);
        cmd_i += 1;
        let mut litlen = (code & 3) as usize;
        let offs_index = (code >> 6) as usize;
        let matchlen = (code >> 2) & 0xF;
        if litlen == 3 {
            let Some(&length) = t.lens.get(len_i) else {
                return false;
            };
            litlen = length as usize;
            len_i += 1;
        }
        recent[6] = t.offs.get(offs_i).copied().unwrap_or(0);
        if litlen != 0 {
            if lit_i + litlen > t.lit.len() || dst_pos + litlen > dst_end {
                return false;
            }
            dst[dst_pos..dst_pos + litlen].copy_from_slice(&t.lit[lit_i..lit_i + litlen]);
            dst_pos += litlen;
            lit_i += litlen;
        }
        let offset = recent[offs_index + 3];
        recent[offs_index + 3] = recent[offs_index + 2];
        recent[offs_index + 2] = recent[offs_index + 1];
        recent[offs_index + 1] = recent[offs_index];
        recent[3] = offset;
        offs_i += ((offs_index + 1) & 4) >> 2;
        let from = dst_pos as i64 + i64::from(offset);
        if from < 0 || from as usize >= dst_pos {
            return false;
        }
        let Some(actual) = match_length(matchlen, t, &mut len_i) else {
            return false;
        };
        if dst_pos + actual > dst_end || from as usize + actual > dst.len() {
            return false;
        }
        copy_match(dst, from as usize, dst_pos, actual);
        dst_pos += actual;
    }
    if offs_i != t.offs.len() || len_i != t.lens.len() {
        return false;
    }
    let final_len = dst_end - dst_pos;
    if final_len != t.lit.len() - lit_i {
        return false;
    }
    dst[dst_pos..dst_end].copy_from_slice(&t.lit[lit_i..]);
    true
}

/// Processes a type-0 chunk: literals add the byte at their recent offset before storing.
pub(crate) fn process_type0(t: &LzTable, dst: &mut [u8], start: usize, dst_end: usize) -> bool {
    let (mut cmd_i, mut len_i, mut lit_i, mut offs_i) = (0usize, 0usize, 0usize, 0usize);
    let mut dst_pos = start;
    let mut recent: [i32; 7] = [0, 0, 0, -8, -8, -8, 0];
    let mut last_offset: i32 = -8;
    while cmd_i < t.cmd.len() {
        let code = u32::from(t.cmd[cmd_i]);
        cmd_i += 1;
        let mut litlen = (code & 3) as usize;
        let offs_index = (code >> 6) as usize;
        let matchlen = (code >> 2) & 0xF;
        if litlen == 3 {
            let Some(&length) = t.lens.get(len_i) else {
                return false;
            };
            litlen = length as usize;
            len_i += 1;
        }
        recent[6] = t.offs.get(offs_i).copied().unwrap_or(0);
        if litlen != 0 {
            if lit_i + litlen > t.lit.len() || dst_pos + litlen > dst_end {
                return false;
            }
            delta_literals(dst, dst_pos, &t.lit[lit_i..lit_i + litlen], last_offset);
            dst_pos += litlen;
            lit_i += litlen;
        }
        let offset = recent[offs_index + 3];
        recent[offs_index + 3] = recent[offs_index + 2];
        recent[offs_index + 2] = recent[offs_index + 1];
        recent[offs_index + 1] = recent[offs_index];
        recent[3] = offset;
        last_offset = offset;
        offs_i += ((offs_index + 1) & 4) >> 2;
        let Some(actual) = match_length(matchlen, t, &mut len_i) else {
            return false;
        };
        if dst_pos + actual > dst_end {
            return false;
        }
        let from = dst_pos as i64 + i64::from(offset);
        if from < 0 || from as usize >= dst_pos {
            return false;
        }
        copy_match(dst, from as usize, dst_pos, actual);
        dst_pos += actual;
    }
    if offs_i != t.offs.len() || len_i != t.lens.len() {
        return false;
    }
    let rest = &t.lit[lit_i..];
    if dst_pos + rest.len() != dst_end {
        return false;
    }
    delta_literals(dst, dst_pos, rest, last_offset);
    true
}

/// A command's match length: 2 to 14 inline, 15 extends through the packed lengths.
fn match_length(matchlen: u32, t: &LzTable, len_i: &mut usize) -> Option<usize> {
    if matchlen != 15 {
        Some((matchlen + 2) as usize)
    } else {
        let length = *t.lens.get(*len_i)?;
        *len_i += 1;
        Some(14 + length as usize)
    }
}

/// Byte-by-byte so overlapping matches repeat their pattern.
fn copy_match(dst: &mut [u8], from: usize, to: usize, len: usize) {
    for c in 0..len {
        dst[to + c] = dst[from + c];
    }
}

/// Adds the byte at the last match's offset to every literal before storing it.
fn delta_literals(dst: &mut [u8], at: usize, lit: &[u8], last_offset: i32) {
    for (c, &byte) in lit.iter().enumerate() {
        let back = (at + c) as i64 + i64::from(last_offset);
        let previous = if back >= 0 && (back as usize) < dst.len() {
            dst[back as usize]
        } else {
            0
        };
        dst[at + c] = byte.wrapping_add(previous);
    }
}
