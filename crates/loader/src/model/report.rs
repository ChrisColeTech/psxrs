//! Stable machine-readable census values.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Generation {
    Ps4,
    Ps5,
}

impl From<package::Console> for Generation {
    fn from(console: package::Console) -> Self {
        match console {
            package::Console::Ps4 => Self::Ps4,
            package::Console::Ps5 => Self::Ps5,
        }
    }
}

impl std::fmt::Display for Generation {
    fn fmt(&self, output: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Ps4 => write!(output, "PS4"),
            Self::Ps5 => write!(output, "PS5"),
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct PatchCounts {
    pub fs_memory: u64,
    pub sse4a: u64,
    pub raw_system: u64,
    pub cache_flush: u64,
    pub amd_only: u64,
    pub short_sites: u64,
    pub red_zone_leaves: u64,
    pub scalar_sse: u64,
    pub avx: u64,
    pub avx512: u64,
    pub x87_mmx: u64,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
pub struct Counts {
    pub imports: u64,
    pub exports: u64,
    pub unresolved_imports: u64,
    pub functions: u64,
    pub instructions: u64,
    pub decoded_bytes: u64,
    pub unknown_executable_bytes: u64,
    pub direct_edges: u64,
    pub jump_table_candidates: u64,
    pub indirect_calls: u64,
    pub indirect_jumps: u64,
    pub fdes: u64,
    pub lsdas: u64,
    pub setjmp_roots: u64,
    pub resumable_functions: u64,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct ExecutableReport {
    pub path: String,
    pub main: bool,
    pub sha256: String,
    pub counts: Counts,
    pub patches: PatchCounts,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct UnresolvedImports {
    pub requester: String,
    pub library: String,
    pub count: u64,
}

/// One unresolved import identity: the importing executable, the library it wants, and the NID.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct MissingImport {
    pub requester: String,
    pub library: String,
    pub nid: String,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Eq, Serialize)]
pub struct CensusReport {
    pub schema: u32,
    pub console: Generation,
    pub title: String,
    pub title_id: String,
    pub executables: Vec<ExecutableReport>,
    pub unresolved: Vec<UnresolvedImports>,
    pub missing: Vec<MissingImport>,
    pub unknown_library_ids: u64,
    pub totals: Counts,
    pub patches: PatchCounts,
}

impl CensusReport {
    pub fn module_count(&self) -> usize {
        self.executables.iter().filter(|file| !file.main).count()
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }
}
