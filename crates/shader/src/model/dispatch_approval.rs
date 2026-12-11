//! The approval of one dispatch, and everything that dispatch binds.
//!
//! **What the types ensure.** Only a check that passes makes a `CheckedDispatch`. It can't be
//! cloned or built by hand, and `run` uses it up, so one check gives one run. The inputs are
//! lent only to that run's closure, which can't keep the loan. The words, descriptors and
//! memory are the ones that were checked: they were read once, and nobody has to read them
//! again. The approval also borrows the `OtherWork` it was checked against, so the caller's
//! record of that work can't change until the approval is used or dropped.
//!
//! **What they can't ensure,** so the caller must:
//!
//! - bind exactly these inputs, run them once, and record no second dispatch in the closure.
//!   Plain data can always be copied out, and Rust can't see what Vulkan commands do;
//! - give ranges, sizes and other work that are true, and complete;
//! - record the dispatch before any new work that isn't in `OtherWork`, and separate work
//!   that comes later from it, or include it. The guest's own threads aren't borrowed;
//! - keep each binding on the memory that was checked until the dispatch has finished.

use super::dispatch_tables::TableImages;
use super::{BoundMemory, FetchedBuffer, OtherWork, ResourcePlan};

/// What a dispatch binds and runs. Only a check makes one.
#[derive(Debug)]
#[non_exhaustive]
pub struct DispatchInputs<'a> {
    pub spirv: &'a [u32],
    pub resources: &'a ResourcePlan,
    pub first_group: [u32; 3],
    /// How many groups to run, rounded up when the size was in threads.
    pub groups: [u32; 3],
    pub user_data: Vec<u32>,
    /// The whole word block, with its thread limits, to copy once and share between all
    /// threads (`DispatchEntry`). It is empty when the module has none.
    pub words: Vec<u32>,
    /// The memory of every buffer and image, by binding.
    pub memory: Vec<BoundMemory>,
    /// The descriptors, by binding. A short T# leaves its upper four words zero.
    pub buffers: Vec<(u32, [u32; 4])>,
    pub images: Vec<(u32, [u32; 8])>,
    pub samplers: Vec<(u32, [u32; 4])>,
    /// Each bindless table's T#s, by binding (`dispatch_tables.rs`): bound as one array,
    /// then the null image. Its memory in `memory` is all of its images'.
    pub table_images: TableImages,
    /// Each formatted load's buffer, by binding: bind a copy of the bytes its memory in
    /// `memory` names, read before the dispatch runs (`dispatch_fetched.rs`). Its three words
    /// are in `words` already.
    pub fetched: Vec<(u32, FetchedBuffer)>,
    /// Two threads may store to one place: the console leaves their order open too, and the
    /// device leaves whichever it runs last (an assumption: the title does not depend on
    /// which). The caller logs it once per program.
    pub unordered_stores: bool,
}

/// One checked dispatch, good for one run.
#[derive(Debug)]
#[must_use = "it approves one run and nothing else"]
pub struct CheckedDispatch<'a> {
    inputs: DispatchInputs<'a>,
    others: &'a OtherWork,
    raw: bool,
}

impl<'a> CheckedDispatch<'a> {
    pub(super) fn new(inputs: DispatchInputs<'a>, others: &'a OtherWork, raw: bool) -> Self {
        Self {
            inputs,
            others,
            raw,
        }
    }

    /// The other work this dispatch was checked against.
    pub fn others(&self) -> &OtherWork {
        self.others
    }

    /// Whether the check kept a load the device's robust buffer access bounds: a raw,
    /// runtime-indexed load (`StorePlace::Raw`) or a whole-dword load whose address may step
    /// past its binding. Either reads 0 past a binding as the console does; the caller may run
    /// it only where `Supported::robust_buffers` holds, and refuses by name otherwise.
    pub fn needs_robust(&self) -> bool {
        self.raw
    }

    /// Lends the inputs to `record`, which must bind them and run the dispatch once.
    pub fn run<T>(self, record: impl FnOnce(&DispatchInputs<'_>) -> T) -> T {
        record(&self.inputs)
    }
}
