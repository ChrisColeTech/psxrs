use std::collections::BTreeMap;
use std::fmt::{Display, Formatter};

use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
pub struct Unsupported {
    pub module: String,
    pub rip: u64,
    pub name: String,
    pub count: u64,
}

#[derive(Clone, Debug, Serialize)]
pub struct Manifest {
    pub schema: u32,
    pub backend: &'static str,
    pub title_id: String,
    pub functions: u64,
    pub instructions: u64,
    pub chunks: u64,
    pub objects: u64,
    pub modules: Vec<ModuleManifest>,
    pub unsupported: Vec<Unsupported>,
    pub cache_hits: u64,
    pub cache_misses: u64,
    pub output_sha256: String,
    pub output_bytes: u64,
    pub hashes: BTreeMap<String, String>,
    pub elapsed_ms: BTreeMap<String, u128>,
}

#[derive(Clone, Debug, Serialize)]
pub struct ModuleManifest {
    pub path: String,
    pub functions: u64,
    pub instructions: u64,
    pub resumable_functions: u64,
    pub imports: u64,
    pub sha256: String,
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
