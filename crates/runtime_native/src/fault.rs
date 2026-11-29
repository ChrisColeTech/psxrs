use std::collections::BTreeSet;

use relinker::FallbackManifest;

use crate::{ExceptionClass, RuntimeError, classify_manifest_fallback};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FaultKind {
    IllegalInstruction,
    AccessViolation,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FaultReport {
    pub backend: &'static str,
    pub kind: FaultKind,
    pub instruction: u64,
    pub address: Option<u64>,
    pub class: Option<ExceptionClass>,
    pub module: String,
}

impl FaultReport {
    pub fn guest(
        kind: FaultKind,
        instruction: u64,
        address: Option<u64>,
        class: Option<ExceptionClass>,
        module: impl Into<String>,
    ) -> Self {
        Self {
            backend: "native",
            kind,
            instruction,
            address,
            class,
            module: module.into(),
        }
    }
}

pub fn validate_fallbacks(fallbacks: &[FallbackManifest]) -> Result<(), RuntimeError> {
    let mut classes = BTreeSet::new();
    for fallback in fallbacks {
        if fallback.class.is_empty() || !classes.insert(&fallback.class) {
            return Err(RuntimeError::new(
                "fallback",
                &fallback.class,
                "empty or duplicate class",
            ));
        }
        if classify_manifest_fallback(&fallback.veh_class).is_none() {
            return Err(RuntimeError::new(
                "fallback",
                &fallback.class,
                format!("unknown VEH class {}", fallback.veh_class),
            ));
        }
    }
    Ok(())
}
