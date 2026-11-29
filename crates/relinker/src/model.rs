//! Pure records emitted by the native rewrite census.

use std::fmt;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd)]
pub enum PatchClass {
    FsMemory,
    Sse4aBitfield,
    RawSystem,
    CacheFlush,
    AmdOnly,
}

impl PatchClass {
    pub fn name(self) -> &'static str {
        match self {
            Self::FsMemory => "fs-memory",
            Self::Sse4aBitfield => "sse4a-bitfield",
            Self::RawSystem => "raw-system",
            Self::CacheFlush => "cache-flush",
            Self::AmdOnly => "amd-only",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum PatchAction {
    DirectJump,
    BlockCopyRequired,
    ReplaceWithSameLengthNop,
    RuntimeTrapRequired,
    Unsupported,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PatchRecord {
    pub offset: usize,
    pub address: u64,
    pub instruction: String,
    pub class: PatchClass,
    pub action: PatchAction,
    pub original: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PatchError {
    pub offset: usize,
    pub reason: &'static str,
}

impl fmt::Display for PatchError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "x86 stream at offset {:#x}: {}",
            self.offset, self.reason
        )
    }
}

impl std::error::Error for PatchError {}
