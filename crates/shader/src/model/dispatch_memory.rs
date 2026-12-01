//! What one dispatch uses, and what else uses memory at the same time, as whoever runs it
//! knows them. Every value must be what the dispatch really uses: a check of made-up ones
//! shows nothing.

use super::Error;
use crate::constants::{DWORD_ADDRESS_MASK, DWORD_BYTES};

const DWORD: u64 = DWORD_BYTES as u64;

/// Bytes of guest memory.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct MemoryRange {
    pub address: u64,
    pub bytes: u64,
}

impl MemoryRange {
    /// Whether two ranges share a dword. A module reads and writes whole dwords, so two
    /// accesses can race over bytes that only one of them needs. A range that passes the
    /// last address overlaps everything.
    pub fn overlaps(self, other: Self) -> bool {
        if self.bytes == 0 || other.bytes == 0 {
            return false;
        }
        let dwords = |range: Self| {
            let end = range.address.checked_add(range.bytes)?;
            let start = range.address & DWORD_ADDRESS_MASK;
            Some((start, end.checked_next_multiple_of(DWORD)?))
        };
        match (dwords(self), dwords(other)) {
            (Some((start, end)), Some((other_start, other_end))) => {
                start < other_end && other_start < end
            }
            _ => true,
        }
    }
}

impl std::fmt::Display for MemoryRange {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            formatter,
            "0x{:x} bytes at 0x{:x}",
            self.bytes, self.address
        )
    }
}

/// The guest memory behind one of a module's buffer or image bindings. A buffer's must start
/// at its V#'s address. An image's is all the memory it takes, every mip and layer included.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct BoundMemory {
    pub binding: u32,
    pub range: MemoryRange,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct OtherAccess {
    pub range: MemoryRange,
    pub writes: bool,
}

/// The memory that one kind of other work uses.
#[derive(Debug, Eq, PartialEq)]
pub enum Work {
    /// **All of it.** An empty list says there is none.
    Known(Vec<OtherAccess>),
    /// Some range, size or queue isn't known. The dispatch is refused.
    Unknown,
}

/// The work that no barrier or wait separates from the dispatch, whether it comes before or
/// after it. There is no default: each kind must be stated, and one that can't be is
/// `Unknown`, never an empty list.
#[derive(Debug, Eq, PartialEq)]
pub struct OtherWork {
    /// Draws and dispatches on the same queue, in this submit or another: their targets,
    /// depth, textures, buffers, indices, and the tables and words they read.
    pub same_queue: Work,
    /// Everything on every other queue, compute queues and the display's reads included.
    pub other_queues: Work,
    /// What the GPU writes or reads outside draws and dispatches: DMA, labels and timestamps,
    /// counters, copies, and the upload or write-back of cached memory.
    pub gpu_copies: Work,
    /// The game's threads, and the system libraries' work for them.
    pub cpu: Work,
}

impl OtherWork {
    pub(super) fn accesses(&self) -> Result<Vec<OtherAccess>, Error> {
        let kinds = [
            ("the same queue", &self.same_queue),
            ("other queues", &self.other_queues),
            ("GPU copies and labels", &self.gpu_copies),
            ("the CPU", &self.cpu),
        ];
        let mut all = Vec::new();
        for (name, work) in kinds {
            match work {
                Work::Known(accesses) => all.extend(accesses),
                Work::Unknown => {
                    let text = format!("what {name} may use at the same time isn't known");
                    return Err(Error::Dispatch(text));
                }
            }
        }
        Ok(all)
    }
}

/// How large a dispatch is (`USE_THREAD_DIMENSIONS` says which of the two it gives).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DispatchSize {
    Groups([u32; 3]),
    /// For a module whose entry state has `ends_inside_group`. The groups are rounded up.
    Threads([u32; 3]),
}

#[derive(Clone, Copy, Debug)]
pub struct DispatchMemory<'a> {
    /// The first group's numbers. They must be 0 when the size is in threads: what that does
    /// on a console hasn't been checked.
    pub first_group: [u32; 3],
    pub size: DispatchSize,
    pub user_data: &'a [u32],
    pub bindings: &'a [BoundMemory],
    pub others: &'a OtherWork,
}

impl DispatchMemory<'_> {
    pub(super) fn bound(&self, binding: u32) -> Result<MemoryRange, Error> {
        let mut found = self
            .bindings
            .iter()
            .filter(|bound| bound.binding == binding);
        match (found.next(), found.next()) {
            (Some(bound), None) => Ok(bound.range),
            (None, _) => Err(Error::Dispatch(format!("binding {binding} has no memory"))),
            _ => Err(Error::Dispatch(format!("binding {binding} is given twice"))),
        }
    }
}
