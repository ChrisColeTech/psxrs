//! Kraken (Oodle newLZ) decoding for the header-stripped blocks of a PS5 inner image
//! (docs/02 section 2.10). A 256 KiB block is one or two 128 KiB chunks without Oodle block
//! headers; the NAPS record supplies the codec flags and the first chunk's stored length.
//! Entropy this build reads: raw (memcpy) and Huffman two-/four-way. tANS, RLE and recursive
//! entropy are reported as unsupported by name, never guessed (they arrive in W-KRAKEN).

pub(crate) mod bits;
pub mod census;
pub(crate) mod code_lengths_new;
pub(crate) mod code_lengths_old;
pub(crate) mod entropy;
pub(crate) mod golomb;
pub(crate) mod huff_core;
pub(crate) mod huffman;
pub(crate) mod lz;
pub(crate) mod lz_offsets;
pub(crate) mod lz_run;
pub(crate) mod recursive;
pub mod rice;
pub(crate) mod rle;
pub mod tans;
pub(crate) mod tans_lut;
pub(crate) mod tans_table;

use crate::constants::kraken;
use std::fmt;

/// Why a block could not be decoded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Malformed,
    UnsupportedEntropy(u32),
}

impl fmt::Display for Status {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Status::Malformed => write!(f, "malformed Kraken data"),
            Status::UnsupportedEntropy(t) => write!(f, "unsupported Kraken entropy codec {t}"),
        }
    }
}

pub(crate) type R<T> = Result<T, Status>;

/// Decodes one stored block into `dst` (`dst.len()` logical bytes).
pub fn decode_block(payload: &[u8], flags: u32, first_chunk_comp: u32, dst: &mut [u8]) -> R<()> {
    if dst.is_empty() {
        return if payload.is_empty() {
            Ok(())
        } else {
            Err(Status::Malformed)
        };
    }
    let sub_lit = |bit: u32| if flags & bit != 0 { 0 } else { 1 };
    let one_chunk = first_chunk_comp == 0
        || first_chunk_comp as usize >= payload.len()
        || dst.len() <= kraken::CHUNK_MAX;
    if one_chunk {
        return decode_sub_chunk(
            payload,
            dst,
            0,
            dst.len(),
            flags & kraken::CHUNK0_NEW_LZ != 0,
            true,
            sub_lit(kraken::CHUNK0_SUB_LIT),
        );
    }
    let chunk0_dst = dst.len().min(kraken::CHUNK_MAX);
    let chunk1_dst = dst.len() - chunk0_dst;
    let chunk0_comp = first_chunk_comp as usize;
    let chunk1_comp = payload.len() - chunk0_comp;
    if chunk1_dst == 0 && chunk1_comp != 0 {
        return Err(Status::Malformed);
    }
    decode_sub_chunk(
        &payload[..chunk0_comp],
        dst,
        0,
        chunk0_dst,
        flags & kraken::CHUNK0_NEW_LZ != 0,
        true,
        sub_lit(kraken::CHUNK0_SUB_LIT),
    )?;
    if chunk1_dst > 0 {
        decode_sub_chunk(
            &payload[chunk0_comp..],
            dst,
            chunk0_dst,
            chunk1_dst,
            flags & kraken::CHUNK1_NEW_LZ != 0,
            flags & kraken::CHUNK1_RESTART != 0,
            sub_lit(kraken::CHUNK1_SUB_LIT),
        )?;
    }
    Ok(())
}

/// Decodes one chunk: a stored copy when the sizes match, else the newLZ or raw-entropy path.
fn decode_sub_chunk(
    src: &[u8],
    dst: &mut [u8],
    dst_start: usize,
    dst_len: usize,
    lz: bool,
    restart: bool,
    literal_mode: u32,
) -> R<()> {
    if dst_start + dst_len > dst.len() {
        return Err(Status::Malformed);
    }
    if src.len() == dst_len {
        dst[dst_start..dst_start + dst_len].copy_from_slice(src);
        return Ok(());
    }
    if !lz {
        let (used, decoded) = entropy::decode_bytes(src, dst_len)?;
        if used != src.len() || decoded.len() != dst_len {
            return Err(Status::Malformed);
        }
        dst[dst_start..dst_start + dst_len].copy_from_slice(&decoded);
        return Ok(());
    }
    let mut sp = 0usize;
    if restart {
        if src.len() < kraken::SEED_SIZE || dst_len < kraken::SEED_SIZE {
            return Err(Status::Malformed);
        }
        dst[dst_start..dst_start + kraken::SEED_SIZE].copy_from_slice(&src[..kraken::SEED_SIZE]);
        sp = kraken::SEED_SIZE;
    }
    let table = lz::read_lz_table(src, &mut sp, dst_len)?;
    let start = dst_start + if restart { kraken::SEED_SIZE } else { 0 };
    let end = dst_start + dst_len;
    let ok = match literal_mode {
        1 => lz_run::process_type1(&table, dst, start, end),
        0 => lz_run::process_type0(&table, dst, start, end),
        _ => false,
    };
    if ok { Ok(()) } else { Err(Status::Malformed) }
}
