//! **Diagnostic, never for play.** With `PSXRS_DIAG_COMPUTE_RECORD` naming a folder, chosen
//! dispatches of each gfx7 compute program (`RECORDED_DISPATCHES`: its first, 16th, 256th and
//! 4096th, each replacing the last) are written there as `<hash>.rec`
//! (`formats/compute_record.rs`, docs/waves/W2c.md §3): the dispatch's words and the guest
//! memory it can read, in whole pages: every word `shader::dispatch_reads` follows to a
//! descriptor, each V#'s range and each T#'s surface. The lane path and the wave model then
//! run it offline on the same bytes (`gpu/tests/lane_records.rs`). Nothing is written without
//! the variable. A drawn target is the device's image, not guest memory (docs/16 §5.2): a
//! record holds what guest memory held there.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use os::GuestAccess;
use shader::{DescriptorKind, ShaderBinary, WordPath};

use super::gfx10::dispatch_images::texture_span;
use super::stages::{terminal, words_at};
use crate::constants::compute_record::{
    RECORD_EXTENSION, RECORD_FOLDER, RECORD_PAGE_BYTES, RECORD_RANGE_LIMIT, RECORDED_DISPATCHES,
};
use crate::formats::compute_record::ComputeRecord;
use crate::model::descriptors::{BufferView, Texture};

fn folder() -> Option<&'static PathBuf> {
    static FOLDER: OnceLock<Option<PathBuf>> = OnceLock::new();
    FOLDER
        .get_or_init(|| std::env::var_os(RECORD_FOLDER).map(PathBuf::from))
        .as_ref()
}

/// Counts a dispatch of `hash`: its count when this one is recorded.
pub(super) fn wanted(hash: u64) -> Option<u32> {
    folder()?;
    if !super::compute_record_device::chosen(hash) {
        return None;
    }
    static COUNTS: OnceLock<Mutex<HashMap<u64, u32>>> = OnceLock::new();
    let mut counts = COUNTS.get_or_init(Default::default).lock().ok()?;
    let count = counts.entry(hash).or_insert(0);
    *count += 1;
    let every = super::compute_record_device::every().is_some_and(|it| *count % it == 0);
    (RECORDED_DISPATCHES.contains(count) || every).then_some(*count)
}

/// The guest ranges a dispatch of `binary` can read, as (address, bytes).
fn ranges(binary: &ShaderBinary, resources: u32, memory: &dyn GuestAccess) -> Vec<(u64, u64)> {
    let mut ranges = Vec::new();
    let Ok(reads) = shader::dispatch_reads(binary, resources) else {
        return ranges;
    };
    let user = &binary.registers.user_sgprs;
    for path in reads.iter().filter_map(|read| read.path.as_ref()) {
        // The pointers on the way to it.
        for depth in 1..path.hops.len() {
            let register = path.register;
            let hops = path.hops[..depth].to_vec();
            if let Ok(Some(at)) = terminal(&WordPath { register, hops }, user, memory, 2) {
                ranges.push((at, 8));
            }
        }
    }
    for read in reads {
        let Some(path) = read.path else { continue };
        let count = read.kind.dwords();
        if let Ok(Some(at)) = terminal(&path, user, memory, count) {
            ranges.push((at, 4 * count as u64));
        }
        let Ok(words) = words_at(&path, user, memory, count) else {
            continue;
        };
        let mut eight = [0; 8];
        eight[..count].copy_from_slice(&words[..count]);
        match read.kind {
            DescriptorKind::Buffer => {
                let view = BufferView::from_words([eight[0], eight[1], eight[2], eight[3]]);
                ranges.push((view.address, view.bytes().min(RECORD_RANGE_LIMIT)));
            }
            DescriptorKind::Image { .. } => {
                if let Ok((texture, _, (start, bytes))) = texture_span(Texture::from_words(eight)) {
                    ranges.push((texture.address + start, bytes.min(RECORD_RANGE_LIMIT)));
                }
            }
            DescriptorKind::Sampler => {}
        }
    }
    ranges
}

/// `ranges` as whole pages, joined where they meet.
pub(super) fn pages(mut ranges: Vec<(u64, u64)>) -> Vec<(u64, u64)> {
    let page = RECORD_PAGE_BYTES;
    ranges.retain(|it| it.1 > 0);
    let mut spans: Vec<(u64, u64)> = ranges
        .iter()
        .map(|(at, bytes)| (at / page * page, (at + bytes).div_ceil(page) * page))
        .collect();
    spans.sort_unstable();
    let mut joined: Vec<(u64, u64)> = Vec::new();
    for (start, end) in spans {
        match joined.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => joined.push((start, end)),
        }
    }
    joined
}

/// The pages of `spans` guest memory holds, as blobs: a page that can't be read is left out.
pub(super) fn blobs(spans: &[(u64, u64)], memory: &dyn GuestAccess) -> Vec<(u64, Vec<u8>)> {
    let mut blobs: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut page = vec![0; RECORD_PAGE_BYTES as usize];
    for (start, end) in spans {
        for at in (*start..*end).step_by(RECORD_PAGE_BYTES as usize) {
            if memory.read(at, &mut page).is_err() {
                continue;
            }
            match blobs.last_mut() {
                Some((first, bytes)) if *first + bytes.len() as u64 == at => {
                    bytes.extend_from_slice(&page);
                }
                _ => blobs.push((at, page.clone())),
            }
        }
    }
    blobs
}

/// Writes dispatch `count` of `hash` and the memory it can read. The put-off wave dispatches
/// must have settled.
pub(super) fn record(
    (hash, count): (u64, u32),
    binary: &ShaderBinary,
    (resources, groups): (u32, [u32; 3]),
    memory: &dyn GuestAccess,
    device: Option<&mut crate::services::platform::RenderDevice>,
) {
    let Some(folder) = folder() else { return };
    let spans = pages(ranges(binary, resources, memory));
    let mut record = ComputeRecord {
        group: binary.registers.workgroup_size,
        resources,
        groups,
        dispatch: count,
        user: binary.registers.user_sgprs.clone(),
        code: binary.code.clone(),
        blobs: blobs(&spans, memory),
    };
    if let Some(device) = device {
        let words = (binary, resources);
        super::compute_record_device::patch(&mut record.blobs, words, memory, device);
    }
    let bytes: usize = record.blobs.iter().map(|it| it.1.len()).sum();
    let _ = std::fs::create_dir_all(folder);
    let path = folder.join(format!("{hash:016x}.{RECORD_EXTENSION}"));
    let written = std::fs::write(&path, record.to_bytes());
    let (blobs, result) = (record.blobs.len(), written.map_err(|it| it.to_string()));
    eprintln!("compute record {hash:016x} #{count}: {bytes} bytes in {blobs} blobs: {result:?}");
}
