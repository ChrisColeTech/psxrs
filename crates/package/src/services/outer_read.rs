//! Reads a resolved outer-PFS file's bytes positionally (docs/02 section 2.10): the block list
//! is walked with runs of consecutive blocks coalesced into one read each.

use std::fs::File;

use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::OuterFileMap;
use crate::services::pkg_io;

/// Reads `buf.len()` bytes at `offset` of an outer file through its block map. `base` is the
/// PFS segment's offset in the package.
pub fn read_outer(
    handle: &mut File,
    path: &str,
    base: u64,
    map: &OuterFileMap,
    offset: u64,
    buf: &mut [u8],
) -> Result<(), Error> {
    if offset.saturating_add(buf.len() as u64) > map.size {
        return Err(Error::new(
            path,
            offset,
            "outer file extent",
            Reason::FieldOutOfRange,
        ));
    }
    let mut done = 0usize;
    while done < buf.len() {
        let pos = offset + done as u64;
        let index = (pos / map.block_size) as usize;
        let within = (pos % map.block_size) as usize;
        let mut run = 1usize;
        while index + run < map.blocks.len()
            && map.blocks[index + run] == map.blocks[index] + run as u64
        {
            run += 1;
        }
        let available = run as u64 * map.block_size - within as u64;
        let take = available.min((buf.len() - done) as u64) as usize;
        let at = base + map.blocks[index] * map.block_size + within as u64;
        pkg_io::read_at(
            handle,
            path,
            at,
            &mut buf[done..done + take],
            "outer file block",
        )?;
        done += take;
    }
    Ok(())
}

/// Reads a whole outer file into a vector; its size was bounds-checked when the map resolved.
pub fn read_outer_all(
    handle: &mut File,
    path: &str,
    base: u64,
    map: &OuterFileMap,
) -> Result<Vec<u8>, Error> {
    let mut buf = vec![0u8; map.size as usize];
    read_outer(handle, path, base, map, 0, &mut buf)?;
    Ok(buf)
}
