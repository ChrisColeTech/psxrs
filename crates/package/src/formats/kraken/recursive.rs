//! Recursive entropy arrays: a bounded list of independently framed arrays concatenated into one
//! exact-sized output. The interleaved multi-array variant is rejected until fully specified.

use super::entropy;
use super::{R, Status};
use crate::constants::kraken;

pub(crate) fn decode(body: &[u8], output: &mut [u8], depth: usize) -> R<()> {
    if depth >= kraken::MAX_RECURSION || body.len() < 6 {
        return Err(Status::Malformed);
    }
    if body[0] & 0x80 != 0 {
        if body[0] & 0x3F == 0 {
            let (used, decoded) = entropy::decode_bytes_depth(&body[1..], output.len(), depth + 1)?;
            if used + 1 != body.len() || decoded.len() != output.len() {
                return Err(Status::Malformed);
            }
            output.copy_from_slice(&decoded);
            return Ok(());
        }
        return Err(Status::UnsupportedEntropy(kraken::ENTROPY_RECURSIVE));
    }
    let count = usize::from(body[0] & 0x7F);
    if count < 2 {
        return Err(Status::Malformed);
    }
    let (mut source, mut target) = (1usize, 0usize);
    for _ in 0..count {
        let (used, decoded) = entropy::decode_bytes_depth(
            body.get(source..).ok_or(Status::Malformed)?,
            output.len() - target,
            depth + 1,
        )?;
        let end = target
            .checked_add(decoded.len())
            .filter(|end| *end <= output.len())
            .ok_or(Status::Malformed)?;
        output[target..end].copy_from_slice(&decoded);
        source += used;
        target = end;
    }
    if source != body.len() || target != output.len() {
        return Err(Status::Malformed);
    }
    Ok(())
}
