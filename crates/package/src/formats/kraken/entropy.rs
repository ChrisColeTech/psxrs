//! The entropy-array framing (docs/02 section 2.10): one header byte's codec field selects raw
//! bytes, Huffman entropy, or an entropy codec this build refuses by name. Returns the bytes
//! consumed and the decoded bytes.

use super::huffman;
use super::{R, Status};
use super::{recursive, rle, tans};
use crate::constants::kraken;

/// Decodes one entropy-coded byte array: `(bytes consumed, decoded bytes)`.
pub(crate) fn decode_bytes(src: &[u8], output_cap: usize) -> R<(usize, Vec<u8>)> {
    decode_bytes_depth(src, output_cap, 0)
}

pub(crate) fn decode_bytes_depth(
    src: &[u8],
    output_cap: usize,
    depth: usize,
) -> R<(usize, Vec<u8>)> {
    if depth > kraken::MAX_RECURSION {
        return Err(Status::Malformed);
    }
    if src.len() < 2 {
        return Err(Status::Malformed);
    }
    let codec = (u32::from(src[0]) >> 4) & 7;
    if codec == kraken::ENTROPY_RAW {
        return decode_raw(src, output_cap);
    }
    let (src_size, dst_size, sp) = decode_sizes(src)?;
    if src.len() - sp < src_size || dst_size > output_cap {
        return Err(Status::Malformed);
    }
    let mut out = vec![0u8; dst_size];
    match codec {
        kraken::ENTROPY_HUFFMAN2 | kraken::ENTROPY_HUFFMAN4 => {
            if !huffman::decode_huff(&src[sp..sp + src_size], &mut out, codec >> 1) {
                return Err(Status::Malformed);
            }
        }
        kraken::ENTROPY_TANS => tans::decode(&src[sp..sp + src_size], &mut out)?,
        kraken::ENTROPY_RLE => rle::decode(&src[sp..sp + src_size], &mut out, depth)?,
        kraken::ENTROPY_RECURSIVE => {
            recursive::decode(&src[sp..sp + src_size], &mut out, depth)?;
        }
        other => return Err(Status::UnsupportedEntropy(other)),
    }
    Ok((sp + src_size, out))
}

/// A raw array: its length in the header bytes, then the bytes themselves.
fn decode_raw(src: &[u8], output_cap: usize) -> R<(usize, Vec<u8>)> {
    let (size, sp) = if src[0] >= 0x80 {
        (
            ((usize::from(src[0]) << 8) | usize::from(src[1])) & 0xFFF,
            2,
        )
    } else {
        if src.len() < 3 {
            return Err(Status::Malformed);
        }
        let size = (usize::from(src[0]) << 16) | (usize::from(src[1]) << 8) | usize::from(src[2]);
        if size & !0x3_FFFF != 0 {
            return Err(Status::Malformed);
        }
        (size, 3)
    };
    if size > output_cap || src.len() - sp < size {
        return Err(Status::Malformed);
    }
    Ok((sp + size, src[sp..sp + size].to_vec()))
}

/// The source and output sizes of a compressed entropy array from its header.
fn decode_sizes(src: &[u8]) -> R<(usize, usize, usize)> {
    if src[0] >= 0x80 {
        if src.len() < 3 {
            return Err(Status::Malformed);
        }
        let bits = (u32::from(src[0]) << 16) | (u32::from(src[1]) << 8) | u32::from(src[2]);
        let src_size = (bits & 0x3FF) as usize;
        let dst_size = src_size + ((bits >> 10) & 0x3FF) as usize + 1;
        Ok((src_size, dst_size, 3))
    } else {
        if src.len() < 5 {
            return Err(Status::Malformed);
        }
        let bits = u32::from_be_bytes([src[1], src[2], src[3], src[4]]);
        let src_size = (bits & 0x3_FFFF) as usize;
        let dst_size = ((((bits >> 18) | (u32::from(src[0]) << 14)) & 0x3_FFFF) + 1) as usize;
        if src_size >= dst_size {
            return Err(Status::Malformed);
        }
        Ok((src_size, dst_size, 5))
    }
}
