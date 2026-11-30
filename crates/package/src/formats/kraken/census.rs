//! Read-only entropy census for Kraken blocks. It follows checked array framing but never decodes
//! payloads, allowing unsupported codecs to be counted before their implementations exist.

use super::{R, Status};
use crate::constants::kraken;

const MAX_RECURSION: usize = 8;

/// Counts of entropy arrays by the three-bit codec id in their headers.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct EntropyCensus {
    pub arrays: [u64; 8],
}

impl EntropyCensus {
    pub fn total(&self) -> u64 {
        self.arrays.iter().sum()
    }
}

/// Complete compression and entropy census of a resolved inner image.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PackageCensus {
    pub stored_blocks: u64,
    pub kraken_blocks: u64,
    pub sparse_blocks: u64,
    pub entropy: EntropyCensus,
    pub files: Vec<super::census_files::FileCensus>,
}

/// Inspects every entropy array framed by one package block.
pub fn inspect_block(
    payload: &[u8],
    flags: u32,
    first_chunk_comp: u32,
    output_len: usize,
) -> R<EntropyCensus> {
    let mut census = EntropyCensus::default();
    if payload.is_empty() {
        return Ok(census);
    }
    let split = first_chunk_comp as usize;
    if split == 0 || split >= payload.len() || output_len <= kraken::CHUNK_MAX {
        inspect_chunk(
            payload,
            output_len,
            flags & kraken::CHUNK0_NEW_LZ != 0,
            true,
            &mut census,
        )?;
    } else {
        inspect_chunk(
            &payload[..split],
            kraken::CHUNK_MAX,
            flags & kraken::CHUNK0_NEW_LZ != 0,
            true,
            &mut census,
        )?;
        inspect_chunk(
            &payload[split..],
            output_len - kraken::CHUNK_MAX,
            flags & kraken::CHUNK1_NEW_LZ != 0,
            flags & kraken::CHUNK1_RESTART != 0,
            &mut census,
        )?;
    }
    Ok(census)
}

fn inspect_chunk(
    src: &[u8],
    output_len: usize,
    lz: bool,
    restart: bool,
    census: &mut EntropyCensus,
) -> R<()> {
    if src.len() == output_len {
        return Ok(());
    }
    let mut at = if lz && restart { kraken::SEED_SIZE } else { 0 };
    if at > src.len() {
        return Err(Status::Malformed);
    }
    if !lz {
        let used = inspect_array(&src[at..], census, 0)?;
        return if at + used == src.len() {
            Ok(())
        } else {
            Err(Status::Malformed)
        };
    }
    let mut end = src.len();
    if at < end && src[at] & 0x80 != 0 {
        let flag = src[at];
        if flag & 0xC0 != 0x80 {
            return Err(Status::Malformed);
        }
        at += 1;
        let mut excess = usize::from(flag & 0x3F);
        if excess > 0x1F {
            let byte = *src.get(at).ok_or(Status::Malformed)?;
            at += 1;
            excess += usize::from(byte) * 0x20;
        }
        end = end
            .checked_sub(excess)
            .filter(|value| *value >= at)
            .ok_or(Status::Malformed)?;
    }
    at += inspect_array(src.get(at..end).ok_or(Status::Malformed)?, census, 0)?;
    at += inspect_array(src.get(at..end).ok_or(Status::Malformed)?, census, 0)?;
    let scaling = src.get(at).copied().ok_or(Status::Malformed)?;
    if scaling & 0x80 != 0 {
        at += 1;
    }
    at += inspect_array(src.get(at..end).ok_or(Status::Malformed)?, census, 0)?;
    if scaling & 0x80 != 0 && scaling != 0x80 {
        at += inspect_array(src.get(at..end).ok_or(Status::Malformed)?, census, 0)?;
    }
    let _ = inspect_array(src.get(at..end).ok_or(Status::Malformed)?, census, 0)?;
    Ok(())
}

fn inspect_array(src: &[u8], census: &mut EntropyCensus, depth: usize) -> R<usize> {
    if depth > MAX_RECURSION || src.len() < 2 {
        return Err(Status::Malformed);
    }
    let codec = usize::from((src[0] >> 4) & 7);
    census.arrays[codec] += 1;
    let (header, body) = sizes(src, codec == 0)?;
    let end = header
        .checked_add(body)
        .filter(|value| *value <= src.len())
        .ok_or(Status::Malformed)?;
    if codec == kraken::ENTROPY_RECURSIVE as usize {
        inspect_recursive(&src[header..end], census, depth + 1)?;
    }
    Ok(end)
}

fn sizes(src: &[u8], raw: bool) -> R<(usize, usize)> {
    if raw {
        if src[0] >= 0x80 {
            return Ok((
                2,
                ((usize::from(src[0]) << 8) | usize::from(src[1])) & 0xFFF,
            ));
        }
        let third = *src.get(2).ok_or(Status::Malformed)?;
        return Ok((
            3,
            (usize::from(src[0]) << 16) | (usize::from(src[1]) << 8) | usize::from(third),
        ));
    }
    if src[0] >= 0x80 {
        let third = *src.get(2).ok_or(Status::Malformed)?;
        let bits = (usize::from(src[0]) << 16) | (usize::from(src[1]) << 8) | usize::from(third);
        Ok((3, bits & 0x3FF))
    } else {
        let tail: [u8; 4] = src
            .get(1..5)
            .ok_or(Status::Malformed)?
            .try_into()
            .map_err(|_| Status::Malformed)?;
        Ok((5, (u32::from_be_bytes(tail) & 0x3_FFFF) as usize))
    }
}

fn inspect_recursive(body: &[u8], census: &mut EntropyCensus, depth: usize) -> R<()> {
    let count = usize::from(*body.first().ok_or(Status::Malformed)? & 0x7F);
    if count < 2 || body[0] & 0x80 != 0 {
        return Err(Status::Malformed);
    }
    let mut at = 1;
    for _ in 0..count {
        at += inspect_array(body.get(at..).ok_or(Status::Malformed)?, census, depth)?;
    }
    if at == body.len() {
        Ok(())
    } else {
        Err(Status::Malformed)
    }
}
