//! Positioned reads over a file stored as fixed-size blocks (the inner PFS's 64 KiB PFSC blocks):
//! a range is served block by block, so a multi-gigabyte file is never read whole. The last
//! fetched block is kept, which makes a run of small sequential reads decode each block once.

use crate::model::error::{Error, Reason};

/// The most recently fetched block of one open file.
#[derive(Debug, Default)]
pub struct BlockCache {
    index: Option<u64>,
    bytes: Vec<u8>,
}

/// The file a range is read from: its name for errors, its size and its block size.
#[derive(Clone, Copy, Debug)]
pub struct Blocked<'a> {
    pub file: &'a str,
    pub field: &'a str,
    pub size: u64,
    pub block_size: u64,
}

/// Fills `out` from byte `offset` of the file and returns the count: `out.len()`, or what is left
/// before the file's end (0 at or past it). `fetch` returns one whole block's bytes by its index;
/// a block shorter than the file's size needs is an error naming the file and the offset.
pub fn read(
    file: Blocked<'_>,
    offset: u64,
    out: &mut [u8],
    cache: &mut BlockCache,
    fetch: &mut dyn FnMut(u64) -> Result<Vec<u8>, Error>,
) -> Result<usize, Error> {
    if file.block_size == 0 {
        return Err(Error::new(
            file.file,
            offset,
            file.field,
            Reason::FieldOutOfRange,
        ));
    }
    let left = file.size.saturating_sub(offset);
    let count = (out.len() as u64).min(left) as usize;
    let mut done = 0usize;
    while done < count {
        let at = offset + done as u64;
        let index = at / file.block_size;
        if cache.index != Some(index) {
            cache.index = None;
            cache.bytes = fetch(index)?;
            cache.index = Some(index);
        }
        let from = (at % file.block_size) as usize;
        let take = (count - done).min(file.block_size as usize - from);
        let block = cache
            .bytes
            .get(from..from + take)
            .ok_or_else(|| Error::new(file.file, at, file.field, Reason::Truncated))?;
        out[done..done + take].copy_from_slice(block);
        done += take;
    }
    Ok(count)
}
