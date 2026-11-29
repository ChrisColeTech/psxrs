//! Bounded parallel inner-image range reads. Workers own independent read-only package handles;
//! decoded blocks are indexed and assembled in logical order for deterministic output.

use std::fs::File;
use std::path::Path;
use std::time::{Duration, Instant};

use crate::constants::kraken;
use crate::formats::inner::InnerImage;
use crate::model::VfsReadProfile;
use crate::model::error::{Error, Reason};
use crate::model::pfs_outer::OuterFileMap;
use crate::services::outer_read;

type DecodedBlocks = Vec<(usize, Vec<u8>)>;
type DecodeBatch = (DecodedBlocks, VfsReadProfile);

pub(crate) fn read_profiled(
    path: &str,
    pfs_offset: u64,
    map: &OuterFileMap,
    image: &InnerImage,
    logical: u64,
    output: &mut [u8],
    requested_workers: usize,
) -> Result<VfsReadProfile, Error> {
    if output.is_empty() {
        return Ok(VfsReadProfile::default());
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
        let mut profile = VfsReadProfile::default();
        for join in joins {
            let (batch, measured) = join.join().map_err(|_| {
                Error::new(
                    path,
                    logical,
                    "VFS decode worker",
                    Reason::Unsupported("worker terminated"),
                )
            })??;
            all.extend(batch);
            profile.add(measured);
        }
        Ok::<_, Error>((all, profile))
    })?;
    let (decoded, mut profile) = decoded;
    let assembly = Instant::now();
    for (index, block) in decoded {
        let descriptor = image.blocks()[index];
        let from = logical.max(descriptor.logical);
        let to = end.min(descriptor.logical + u64::from(descriptor.uncomp));
        let source = (from - descriptor.logical) as usize;
        let target = (from - logical) as usize;
        let take = (to - from) as usize;
        output[target..target + take].copy_from_slice(&block[source..source + take]);
    }
    profile.workers = workers;
    profile.assembly = assembly.elapsed();
    Ok(profile)
}

fn decode_span(
    path: &str,
    pfs_offset: u64,
    map: &OuterFileMap,
    image: &InnerImage,
    start: usize,
    stop: usize,
) -> Result<DecodeBatch, Error> {
    let mut handle = File::open(Path::new(path))
        .map_err(|_| Error::new(path, 0, "VFS package", Reason::NotASource))?;
    let mut blocks = Vec::with_capacity(stop - start);
    let mut profile = VfsReadProfile::default();
    for index in start..stop {
        let block_started = Instant::now();
        let mut read_time = Duration::ZERO;
        let decoded = image.decode_block(index, &mut |on_disk, comp| {
            let mut payload = vec![0u8; comp];
            let read_started = Instant::now();
            outer_read::read_outer(&mut handle, path, pfs_offset, map, on_disk, &mut payload)?;
            read_time += read_started.elapsed();
            profile.physical_reads += 1;
            profile.physical_bytes += comp as u64;
            Ok(payload)
        })?;
        profile.blocks += 1;
        profile.physical_read += read_time;
        profile.decode += block_started.elapsed().saturating_sub(read_time);
        blocks.push((index, decoded));
    }
    Ok((blocks, profile))
}

#[cfg(test)]
#[path = "pkg5_parallel_tests.rs"]
mod tests;
