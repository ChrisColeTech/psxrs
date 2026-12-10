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

/// The import of `bytes` at `pointer` on this device: the one something still holds, else a
/// new one.
pub(in crate::services::platform) fn shared(
    context: &Arc<Context>,
    host: &ash::ext::external_memory_host::Device,
    pointer: usize,
    bytes: u64,
) -> Result<Arc<GuestChunk>, Error> {
    use ash::vk::Handle;
    let mut live = (SHARED.lock()).map_err(|_| Error::Driver("the shared imports' lock".into()))?;
    let key = (context.device.handle().as_raw(), pointer, bytes);
    if let Some(chunk) = live.get(&key).and_then(Weak::upgrade) {
        return Ok(chunk);
    }
    live.retain(|_, held| held.strong_count() > 0);
    let piece = import(context, host, pointer, bytes)?;
    let chunk = Arc::new(GuestChunk {
        context: Arc::clone(context),
        buffer: piece.buffer,
        address: piece.address,
        memory: piece.memory,
        imported: piece.imported,
    });
    live.insert(key, Arc::downgrade(&chunk));
    Ok(chunk)
}

/// Memory was taken away: the imports made so far are found no more (their holders keep
/// them until they let go), so a later ask imports the memory there now.
pub(in crate::services::platform) fn forget_shared() {
    if let Ok(mut live) = SHARED.lock() {
        live.clear();
    }
}

pub(in crate::services::platform) struct GuestImports {
    context: Arc<Context>,
    host: ash::ext::external_memory_host::Device,
    /// The removal count the kept imports were made at.
    removals: u64,
    /// By (import base, bytes).
    spans: BTreeMap<(usize, u64), Arc<GuestChunk>>,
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

    /// The import holding `range`, made once until memory is taken away.
    pub fn chunk(&mut self, range: &GuestRange) -> Result<Arc<GuestChunk>, Error> {
        if range.removals != self.removals {
            forget_shared();
        }
        if range.removals != self.removals || self.spans.len() >= KEPT_IMPORTS {
            // Draws already recorded hold what they bind; the rest go now.
            self.spans.clear();
            self.removals = range.removals;
        }
        let key = (range.base, range.import);
        if let Some(chunk) = self.spans.get(&key) {
            return Ok(Arc::clone(chunk));
        }
        let chunk = shared(&self.context, &self.host, range.base, range.import)?;
        self.spans.insert(key, Arc::clone(&chunk));
        Ok(chunk)
    }
}
