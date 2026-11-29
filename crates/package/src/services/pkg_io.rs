//! Small file-access helpers for the package service: positioned reads that name the file, the
//! offset and the field on every failure (docs/00: a failure the user sees says why).

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};

use crate::model::error::{Error, Reason};

/// Reads exactly `buf.len()` bytes at absolute position `pos`.
pub fn read_at(
    handle: &mut File,
    path: &str,
    pos: u64,
    buf: &mut [u8],
    field: &str,
) -> Result<(), Error> {
    handle
        .seek(SeekFrom::Start(pos))
        .map_err(|_| Error::new(path, pos, field, Reason::Truncated))?;
    handle
        .read_exact(buf)
        .map_err(|_| Error::new(path, pos, field, Reason::Truncated))?;
    Ok(())
}

/// Reads `size` bytes at `pos` into a fresh vector.
pub fn read_vec(
    handle: &mut File,
    path: &str,
    pos: u64,
    size: usize,
    field: &str,
) -> Result<Vec<u8>, Error> {
    let mut data = vec![0u8; size];
    read_at(handle, path, pos, &mut data, field)?;
    Ok(data)
}
