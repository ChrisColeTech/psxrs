//! What guest memory's write watch says about a range since an earlier look at it
//! (docs/waves/READS.md, W-READS' option (g)). Only the lifted runner's memory can answer; any
//! other `GuestAccess` answers that it doesn't know, and the caller reads in full.

/// When a range was looked at: the number of the report made then, and the layout (the count
/// of `MAP`, `UNMAP` and `PROTECT` requests started; a value no later look gives while one was
/// under way). Bytes read after a look are what memory held at that look or later.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stamp {
    pub epoch: u64,
    pub layout: u64,
}

/// The answer to one look: its stamp (none when memory can't say), and whether no page of
/// the range was written, and no mapping changed, since the stamp it was given.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Watched {
    pub stamp: Option<Stamp>,
    pub unchanged: bool,
}

impl Watched {
    /// Memory that can't say: no stamp, and never unchanged.
    pub fn unknown() -> Self {
        Self::default()
    }
}

/// What can have changed a range whose pages the write watch has all armed (read-only, so a
/// CPU write faults): the count of its pages' disarms and device writes, and the layout. Two
/// equal values, the first taken while every page was armed, mean no byte of the range was
/// written between them (`GuestAccess::armed_writes`, `docs/waves/BIND-FL.md`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Armed {
    pub writes: u64,
    pub layout: u64,
}

/// What a write watch can't see for itself: the device's own writes of guest memory, made
/// through memory it imported (no CPU write faults), and its imports. The macOS run's tracker
/// (protection-based, docs/13 §3.3) registers one; with none, telling it does nothing.
pub trait DeviceMemory: Send + Sync {
    /// The device has finished writing these guest byte ranges (address, length): a look
    /// after this call must not answer "unchanged" for them since a look before it.
    fn wrote(&self, ranges: &[(u64, u64)]);
    /// Runs `import`, which imports `bytes` of this process's memory at `pointer` for the
    /// device: none of those pages is read-only by the tracker, and none is made so, while it
    /// runs.
    fn importing(&self, pointer: usize, bytes: u64, import: &mut dyn FnMut());
}

static DEVICE_MEMORY: std::sync::OnceLock<Box<dyn DeviceMemory>> = std::sync::OnceLock::new();

/// Registers the run's tracker, once; false when one already was.
pub fn register_device_memory(memory: Box<dyn DeviceMemory>) -> bool {
    DEVICE_MEMORY.set(memory).is_ok()
}

/// Tells the registered tracker the device wrote `ranges` (see `DeviceMemory::wrote`).
pub fn device_wrote(ranges: &[(u64, u64)]) {
    if let (Some(memory), false) = (DEVICE_MEMORY.get(), ranges.is_empty()) {
        memory.wrote(ranges);
    }
}

/// Runs `import` of `bytes` at `pointer` as the registered tracker allows
/// (`DeviceMemory::importing`), or alone with none; its result (always given: one a tracker
/// didn't run is run here).
pub fn device_importing<T>(pointer: usize, bytes: u64, import: impl FnOnce() -> T) -> Option<T> {
    let (mut import, mut done) = (Some(import), None);
    if let Some(memory) = DEVICE_MEMORY.get() {
        memory.importing(pointer, bytes, &mut || {
            done = import.take().map(|import| import())
        });
    }
    done.or_else(|| import.map(|import| import()))
}
