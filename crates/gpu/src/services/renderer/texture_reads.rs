//! A PS4 draw's texture read, compared with a kept image's bytes as it is read ("(f)" in
//! `docs/waves/READS.md`). **Every byte is still read and compared on every use**, so a
//! texture that changed always gets its new bytes. What it saves is the copy: an unchanged
//! texture is read in blocks into one buffer, and the draw uses the kept image.
//!
//! Neither this nor one read of the whole range is a snapshot: memory may change while it is
//! read, and nothing here claims more about tearing than today's read did.

use os::GuestAccess;

use super::pool::Pool;
use super::request::{KeptTexture, TextureBytes};
use super::stages::{read_into, within_limit};
use crate::constants::TEXTURE_BLOCK_BYTES;
use crate::model::Error;

/// The texture's `count` bytes at `address`: the kept ones when memory holds every one of
/// them, or new ones. The length is checked before anything is read, and kept bytes of
/// another length are not compared. After an error, the buffers it compared or built with are
/// back in the pool.
pub(super) fn texture_bytes(
    kept: Option<KeptTexture>,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    address: u64,
    count: u64,
) -> Result<TextureBytes, Error> {
    within_limit(address, count)?;
    match kept.filter(|kept| kept.bytes().len() as u64 == count) {
        Some(kept) => match compare(kept.bytes(), (memory, pool), address)? {
            None => Ok(TextureBytes::Kept(kept)),
            Some(bytes) => Ok(TextureBytes::New(bytes)),
        },
        None => read_into(memory, address, count, &mut |length| pool.take(length))
            .map(TextureBytes::New),
    }
}

/// Reads memory at `address` and compares it with `kept`, block by block: `None` when every
/// byte matched, or memory's bytes. **A failed read gives the whole range's error and no
/// part:** the whole range is read again, as one read, and its error (or its bytes, when
/// memory changed in between) is the answer.
pub(super) fn compare(
    kept: &[u8],
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    address: u64,
) -> Result<Option<Vec<u8>>, Error> {
    let mut block = pool.take(kept.len().min(TEXTURE_BLOCK_BYTES));
    let found = match differs(kept, memory, address, &mut block) {
        Ok(None) => Ok(None),
        Ok(Some(start)) => rebuilt(kept, &block, start, (memory, pool), address).map(Some),
        Err(Failed) => Err(Failed),
    };
    pool.keep(block);
    match found {
        Ok(found) => Ok(found),
        Err(Failed) => {
            let count = kept.len() as u64;
            read_into(memory, address, count, &mut |length| pool.take(length)).map(Some)
        }
    }
}

/// A read of part of the range failed.
struct Failed;

/// Where the first block that differs starts, with its bytes as read in `block`.
fn differs(
    kept: &[u8],
    memory: &dyn GuestAccess,
    address: u64,
    block: &mut [u8],
) -> Result<Option<usize>, Failed> {
    let mut start = 0;
    while start < kept.len() {
        let length = (kept.len() - start).min(block.len());
        let read = &mut block[..length];
        let at = address.checked_add(start as u64).ok_or(Failed)?;
        memory.read(at, read).map_err(|_| Failed)?;
        if *read != kept[start..start + length] {
            return Ok(Some(start));
        }
        start += length;
    }
    Ok(None)
}

/// Memory's bytes after the block at `start` differed: the part before it, which matched, the
/// block as it was read, then the rest, read now. **The block that differed is never read
/// again:** the new bytes are exactly what was compared.
fn rebuilt(
    kept: &[u8],
    block: &[u8],
    start: usize,
    (memory, pool): (&dyn GuestAccess, &mut Pool),
    address: u64,
) -> Result<Vec<u8>, Failed> {
    let end = (start + block.len()).min(kept.len());
    let mut bytes = pool.take(kept.len());
    bytes[..start].copy_from_slice(&kept[..start]);
    bytes[start..end].copy_from_slice(&block[..end - start]);
    if end < kept.len() {
        let rest = address.checked_add(end as u64);
        let read = rest.map(|at| memory.read(at, &mut bytes[end..]));
        if !matches!(read, Some(Ok(()))) {
            pool.keep(bytes);
            return Err(Failed);
        }
    }
    Ok(bytes)
}

#[path = "texture_patch.rs"]
pub(super) mod texture_patch;
#[path = "texture_watch.rs"]
pub(super) mod texture_watch;

#[cfg(test)]
#[path = "tests/texture_reads.rs"]
mod tests;
