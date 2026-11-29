//! Read-only package VFS values.

use std::time::Duration;

/// Metadata for one regular file exposed from a package inner image.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VfsStat {
    pub path: String,
    pub size: u64,
}

/// Focused read-stage measurements. Parallel worker durations are summed, while assembly is the
/// single deterministic merge pass.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VfsReadProfile {
    pub workers: usize,
    pub blocks: u64,
    pub physical_reads: u64,
    pub physical_bytes: u64,
    pub physical_read: Duration,
    pub decode: Duration,
    pub assembly: Duration,
}

impl VfsReadProfile {
    pub fn add(&mut self, other: Self) {
        self.workers = self.workers.max(other.workers);
        self.blocks += other.blocks;
        self.physical_reads += other.physical_reads;
        self.physical_bytes += other.physical_bytes;
        self.physical_read += other.physical_read;
        self.decode += other.decode;
        self.assembly += other.assembly;
    }
}
