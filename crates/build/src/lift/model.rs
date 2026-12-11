use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Unsupported {
    pub module: String,
    pub rip: u64,
    pub name: String,
    pub count: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct Manifest {
    pub schema: u32,
    pub backend: String,
    pub title_id: String,
    pub functions: u64,
    pub instructions: u64,
    pub conservative_functions: u64,
    pub conservative_instructions: u64,
    pub excluded_weak_functions: u64,
    pub excluded_weak_instructions: u64,
    pub demand_functions: u64,
    pub demand_instructions: u64,
    pub exclusions: Vec<ExclusionManifest>,
    pub proven_jump_table_targets: u64,
    pub proven_only_functions: u64,
    pub proven_only_instructions: u64,
    pub chunks: u64,
    pub objects: u64,
    pub modules: Vec<ModuleManifest>,
    pub imports: Vec<ImportManifest>,
    pub exports: Vec<relinker::ExportManifest>,
    pub runtime: relinker::RuntimeHooks,
    pub runtime_modules: Vec<relinker::ModuleManifest>,
    pub unsupported: Vec<Unsupported>,
    #[serde(default)]
    pub unlifted_jumps: UnliftedJumps,
    #[serde(default)]
    pub resume: super::resume_points::ResumeCounts,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub output_sha256: String,
    pub output_bytes: u64,
    /// What `relink` needs; none in a build made before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub link: Option<super::relink::LinkRecord>,
    pub hashes: BTreeMap<String, String>,
    pub elapsed_ms: BTreeMap<String, u128>,
    /// The source the package was built from, as given; `lift-run` serves `/app0` from it.
    #[serde(default)]
    pub source: String,
    /// The patch folder layered over `source` (docs/13 §6.3); none when the source has no patch.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub patch: Option<String>,
    /// The CPU level the code was compiled for (`toolchain::CPU_LEVEL`); none in a build made
    /// before levels were recorded (baseline x86-64).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cpu: Option<String>,
}

/// Direct jumps, switch cases and function ends that continue at addresses that are not lifted
/// (`unlifted.rs`): sites and distinct targets, in code, in demand functions that are decoded
/// data, and for the ends in code that are reached only if a call returns.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub struct UnliftedJumps {
    pub sites: u64,
    pub targets: u64,
    pub data_sites: u64,
    pub data_targets: u64,
    pub call_sites: u64,
    pub call_targets: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ExclusionManifest {
    pub reason: String,
    pub functions: u64,
    pub instructions: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ImportManifest {
    pub requester: String,
    pub slot: u64,
    pub nid: String,
    pub library: String,
    pub module: String,
    pub resolution: relinker::ImportResolution,
    pub provider: Option<String>,
    pub symbol_kind: u8,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub struct ModuleManifest {
    pub path: String,
    pub functions: u64,
    pub instructions: u64,
    pub resumable_functions: u64,
    pub demand_functions: u64,
    pub demand_instructions: u64,
    pub imports: u64,
    pub sha256: String,
}

impl From<&loader::model::LiftModule> for ModuleManifest {
    fn from(module: &loader::model::LiftModule) -> Self {
        let instructions = |functions: &[loader::model::LiftFunction]| {
            functions
                .iter()
                .map(|function| function.instructions.len() as u64)
                .sum()
        };
        let resumable = module.functions.iter().filter(|value| value.resumable);
        Self {
            path: module.path.clone(),
            functions: module.functions.len() as u64,
            instructions: instructions(&module.functions),
            resumable_functions: resumable.count() as u64,
            demand_functions: module.dynamic_functions.len() as u64,
            demand_instructions: instructions(&module.dynamic_functions),
            imports: module.imports.len() as u64,
            sha256: module.sha256.clone(),
        }
    }
}

#[derive(Debug)]
pub struct LiftError(pub String);

impl Display for LiftError {
    fn fmt(&self, output: &mut Formatter<'_>) -> std::fmt::Result {
        output.write_str(&self.0)
    }
}

impl std::error::Error for LiftError {}

impl From<std::io::Error> for LiftError {
    fn from(error: std::io::Error) -> Self {
        Self(error.to_string())
    }
}

impl From<loader::Error> for LiftError {
    fn from(error: loader::Error) -> Self {
        Self(error.to_string())
    }
}

/// How the compile runs: at most `jobs` clang processes, and at Below Normal priority or not.
#[derive(Clone, Copy, Debug)]
pub struct Options {
    pub jobs: usize,
    pub below_normal: bool,
}

/// The build's refusal when the translator met instructions it cannot lift.
pub fn unsupported_failure(
    ownership: &loader::model::OwnershipCounts,
    values: &[Unsupported],
) -> LiftError {
    LiftError(format!(
        "strong functions={} instructions={}; excluded weak functions={} instructions={}; {}",
        ownership.strong_functions,
        ownership.strong_instructions,
        ownership.excluded_weak_functions,
        ownership.excluded_weak_instructions,
        unsupported_error(values).0
    ))
}

pub fn unsupported_error(values: &[Unsupported]) -> LiftError {
    let sites: u64 = values.iter().map(|value| value.count).sum();
    let details = values
        .iter()
        .map(|value| {
            format!(
                "{} RIP {:#x} {} count={}",
                value.module, value.rip, value.name, value.count
            )
        })
        .collect::<Vec<_>>()
        .join("; ");
    LiftError(format!(
        "unsupported lift instructions: records={} sites={sites}; {details}",
        values.len()
    ))
}
