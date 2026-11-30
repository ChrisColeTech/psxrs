//! Backend-neutral code extents consumed by production builders.

use super::{CensusReport, ImportRecord};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiftInstruction {
    pub address: u64,
    pub bytes: Vec<u8>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiftFunction {
    pub start: u64,
    pub end: u64,
    pub resumable: bool,
    pub instructions: Vec<LiftInstruction>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LiftModule {
    pub path: String,
    pub main: bool,
    pub sha256: String,
    pub entry: u64,
    pub functions: Vec<LiftFunction>,
    pub dynamic_functions: Vec<LiftFunction>,
    pub imports: Vec<ImportRecord>,
    /// The module's loaded file bytes laid out at their virtual addresses from `image_base`
    /// (gaps and BSS zero), so jump tables can be read by address.
    pub image_base: u64,
    pub image: std::sync::Arc<[u8]>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiftProgram {
    pub report: CensusReport,
    pub modules: Vec<LiftModule>,
    pub ownership: OwnershipCounts,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OwnershipCounts {
    pub conservative_functions: u64,
    pub conservative_instructions: u64,
    pub strong_functions: u64,
    pub strong_instructions: u64,
    pub excluded_weak_functions: u64,
    pub excluded_weak_instructions: u64,
    pub conservative_only_functions: u64,
    pub conservative_only_instructions: u64,
    pub outside_metadata_instructions: u64,
    pub proven_jump_table_targets: u64,
    pub proven_only_functions: u64,
    pub proven_only_instructions: u64,
}
