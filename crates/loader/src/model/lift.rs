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
    pub imports: Vec<ImportRecord>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiftProgram {
    pub report: CensusReport,
    pub modules: Vec<LiftModule>,
}
