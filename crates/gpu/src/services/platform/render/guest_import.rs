//! A draw's storage buffer read from guest memory itself: the range is imported
//! (`VK_EXT_external_memory_host`) instead of copied, because a console V# may cover hundreds
//! of MiB while the shader reads a few dwords, and the console reads the live memory anyway.
//! Imports are cut on a grid (`host_spans::IMPORT_CHUNK`), so the many buffers of a frame
//! share a few of them, and kept from batch to batch until memory is taken away
//! (`HostSpan::removals`). Each draw holds the imports it binds (`DrawObjects::guest_chunks`):
//! when memory goes the kept ones are let go of, and each is freed once the last batch using
//! it has finished, so no import outlives the memory it was made over while the device reads
//! it. Committing memory or changing its protection keeps them: the window's pages stay.
//!
//! An import is shared (`shared`) with the wave model's pieces, which are cut on the same grid:
//! MoltenVK makes every live import resident for every submission, so a cell imported twice
//! would be prepared twice (M7.md §29.1).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, Weak};

use ash::vk;

use crate::model::Error;
use crate::services::platform::context::Context;
use crate::services::platform::guest_import_calls::import;
use crate::services::renderer::request::GuestRange;

/// The most imports kept at once; more start the kept set again. (A byte bound was tried and
/// dropped: at First Light's level load, V#s of hundreds of MiB each emptied the set on every
/// other draw, and the draws in flight held tens of GB of imports between them; M7.md §29.1.)
const KEPT_IMPORTS: usize = 4096;

/// One import: a buffer over a piece of guest memory, its device address, and the memory it
/// was imported as.
pub(in crate::services::platform) struct GuestChunk {
    context: Arc<Context>,
    pub buffer: vk::Buffer,
    pub address: u64,
    memory: vk::DeviceMemory,
    imported: u64,
}

impl Drop for GuestChunk {
    fn drop(&mut self) {
        // SAFETY: made on this device; the last holder is the kept map, the wave model's
        // pieces (freed after its dispatches are waited for) or a draw whose batch has
        // finished, so no submitted work uses it.
        unsafe {
            self.context.device.destroy_buffer(self.buffer, None);
            self.context.device.free_memory(self.memory, None);
        }
        crate::services::host_imports::freed(self.imported);
    }
}

/// The live imports by device, host pointer and bytes.
type Shared = BTreeMap<(u64, usize, u64), Weak<GuestChunk>>;
static SHARED: Mutex<Shared> = Mutex::new(BTreeMap::new());

fn device_of(context: &Context) -> u64 {
    use ash::vk::Handle;
    context.device.handle().as_raw()
}

/// A live import on `device` that holds `bytes` at `pointer`, and the offset of `pointer` in it:
/// the same span, or a larger one over it (a run imported ahead, `guest_prefetch.rs`).
fn covering(
    live: &Shared,
    device: u64,
    pointer: usize,
    bytes: u64,
) -> Option<(Arc<GuestChunk>, u64)> {
    let end = (pointer as u64).checked_add(bytes)?;
    let mut over = live
        .range((device, 0, 0)..=(device, pointer, u64::MAX))
        .rev();
    over.find_map(|((_, at, length), held)| {
        let inside = *at as u64 + length >= end;
        inside
            .then(|| held.upgrade())
            .flatten()
            .map(|it| (it, (pointer - at) as u64))
    })
}

/// The import that holds `bytes` at `pointer` on this device, and the offset of `pointer` in
/// it: one something still holds (the same span, or a run imported ahead over it), else a
/// new one. Nothing is imported twice that a live import already holds.
pub(in crate::services::platform) fn shared(
    context: &Arc<Context>,
    host: &ash::ext::external_memory_host::Device,
    pointer: usize,
    bytes: u64,
) -> Result<(Arc<GuestChunk>, u64), Error> {
    let lock = || (SHARED.lock()).map_err(|_| Error::Driver("the shared imports' lock".into()));
    let device = device_of(context);
    if let Some(found) = covering(&*lock()?, device, pointer, bytes) {
        return Ok(found);
    }
    // Not held while importing: a run imported ahead may take a second. The worker importing
    // ahead waits while this does (`prefetch::FOREGROUND`).
    prefetch::FOREGROUND.fetch_add(1, std::sync::atomic::Ordering::AcqRel);
    let piece = import(context, host, pointer, bytes);
    prefetch::FOREGROUND.fetch_sub(1, std::sync::atomic::Ordering::AcqRel);
    let chunk = Arc::new(GuestChunk::of(context, piece?));
    let mut live = lock()?;
    live.retain(|_, held| held.strong_count() > 0);
    live.insert((device, pointer, bytes), Arc::downgrade(&chunk));
    Ok((chunk, 0))
}

impl GuestChunk {
    fn of(
        context: &Arc<Context>,
        piece: crate::services::platform::guest_import_calls::Piece,
    ) -> Self {
        Self {
            context: Arc::clone(context),
            buffer: piece.buffer,
            address: piece.address,
            memory: piece.memory,
            imported: piece.imported,
        }
    }
}

/// Memory was taken away: the imports made so far are found no more (their holders keep
/// them until they let go), so a later ask imports the memory there now; the runs imported
/// ahead are let go of too.
pub(in crate::services::platform) fn forget_shared() {
    if let Ok(mut live) = SHARED.lock() {
        live.clear();
    }
    prefetch::forget();
}

#[cfg(test)]
#[path = "tests/guest_import_cover.rs"]
mod cover;
#[path = "guest_prefetch.rs"]
pub(in crate::services::platform) mod prefetch;

pub(in crate::services::platform) struct GuestImports {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    /// The removal count the kept imports were made at.
    removals: u64,
    /// By (import base, bytes): the import that holds it, and where `base` is in it.
    spans: BTreeMap<(usize, u64), (Arc<GuestChunk>, u64)>,
}

impl GuestImports {
    pub fn create(context: &Arc<Context>) -> Result<Self, Error> {
        if !context.supported.guest_addresses {
            let reason = "the device can't import guest memory (VK_EXT_external_memory_host)";
            return Err(Error::Driver(reason.into()));
        }
        let host = ash::ext::external_memory_host::Device::new(&context.instance, &context.device);
        Ok(Self {
            context: Arc::clone(context),
            host,
            removals: 0,
            spans: BTreeMap::new(),
        })
    }

    /// The import holding `range`, made once until memory is taken away, and where the
    /// range's `base` is in it (a run imported ahead holds many ranges' cells).
    pub fn chunk(&mut self, range: &GuestRange) -> Result<(Arc<GuestChunk>, u64), Error> {
        if range.removals != self.removals {
            forget_shared();
        }
        if range.removals != self.removals || self.spans.len() >= KEPT_IMPORTS {
            // Draws already recorded hold what they bind; the rest go now.
            self.spans.clear();
            self.removals = range.removals;
        }
        let key = (range.base, range.import);
        if let Some((chunk, at)) = self.spans.get(&key) {
            return Ok((Arc::clone(chunk), *at));
        }
        let found = shared(&self.context, &self.host, range.base, range.import)?;
        self.spans.insert(key, (Arc::clone(&found.0), found.1));
        Ok(found)
    }
}
