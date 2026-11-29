//! Bounded parallel inner-image range reads. Workers own independent read-only package handles;
//! decoded blocks are indexed and assembled in logical order for deterministic output.

use std::fs::File;
use std::path::Path;

use crate::constants::kraken;
use crate::formats::inner::InnerImage;
use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::OuterFileMap;
use crate::services::outer_read;

pub(crate) fn read(
    path: &str,
    pfs_offset: u64,
    map: &OuterFileMap,
    image: &InnerImage,
    logical: u64,
    output: &mut [u8],
    requested_workers: usize,
) -> Result<usize, Error> {
    if output.is_empty() {
        return Ok(0);
    }
    let end = logical
        .checked_add(output.len() as u64)
        .filter(|end| *end <= image.mount())
        .ok_or_else(|| Error::new(path, logical, "VFS range", Reason::FieldOutOfRange))?;
    let first = image
        .find_block(logical)
        .ok_or_else(|| Error::new(path, logical, "VFS range block", Reason::FieldOutOfRange))?;
    let last = image
        .find_block(end - 1)
        .ok_or_else(|| Error::new(path, end - 1, "VFS range block", Reason::FieldOutOfRange))?;
    let count = last - first + 1;
    let available = std::thread::available_parallelism().map_or(1, usize::from);
    let workers = requested_workers
        .max(1)
        .min(available)
        .min(kraken::MAX_WORKERS)
        .min(count);
    let per_worker = count.div_ceil(workers);
    let decoded = std::thread::scope(|scope| {
        let mut joins = Vec::new();
        for start in (first..=last).step_by(per_worker) {
            let stop = (start + per_worker).min(last + 1);
            joins.push(scope.spawn(move || decode_span(path, pfs_offset, map, image, start, stop)));
        }
        let mut all = Vec::with_capacity(count);
        for join in joins {
            let batch = join.join().map_err(|_| {
                Error::new(
                    path,
                    logical,
                    "VFS decode worker",
                    Reason::Unsupported("worker terminated"),
                )
            })??;
            all.extend(batch);
        }
        Ok::<_, Error>(all)
    })?;
    for (index, block) in decoded {
        let descriptor = image.blocks()[index];
        let from = logical.max(descriptor.logical);
        let to = end.min(descriptor.logical + u64::from(descriptor.uncomp));
        let source = (from - descriptor.logical) as usize;
        let target = (from - logical) as usize;
        let take = (to - from) as usize;
        output[target..target + take].copy_from_slice(&block[source..source + take]);
    }
    Ok(workers)
}

fn decode_span(
    path: &str,
    pfs_offset: u64,
    map: &OuterFileMap,
    image: &InnerImage,
    start: usize,
    stop: usize,
) -> Result<Vec<(usize, Vec<u8>)>, Error> {
    let mut handle = File::open(Path::new(path))
        .map_err(|_| Error::new(path, 0, "VFS package", Reason::NotASource))?;
    let mut blocks = Vec::with_capacity(stop - start);
    for index in start..stop {
        let decoded = image.decode_block(index, &mut |on_disk, comp| {
            let mut payload = vec![0u8; comp];
            outer_read::read_outer(&mut handle, path, pfs_offset, map, on_disk, &mut payload)?;
            Ok(payload)
        })?;
        blocks.push((index, decoded));
    }
    Ok(blocks)
}

#[cfg(test)]
#[path = "pkg5_parallel_tests.rs"]
mod tests;
