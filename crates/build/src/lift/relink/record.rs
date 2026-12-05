//! What a build records for `relink`, and the same values read from a build that records none.

use std::path::Path;

use relinker::{ImportPlan, NativeManifest};
use serde::{Deserialize, Serialize};

use crate::constants::relink as words;
use crate::lift::model::{LiftError, Manifest};
use crate::lift::{hash, toolchain};

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LinkRecord {
    /// The versions in `constants::relink` the image was built with.
    pub protocol: u32,
    pub code: u32,
    /// Where the title starts, and the addend of each of the manifest's imports, in order:
    /// `runner.c` is generated from these and the manifest.
    pub entry: u64,
    pub addends: Vec<i64>,
    /// `image_key` of the image.
    pub image: String,
    /// `runtime_key` of the runtime linked into the image and every part (W-ABI); none before.
    #[serde(default)]
    pub runtime: String,
}

impl LinkRecord {
    /// The record of the image linked in `stage`.
    pub fn of(
        stage: &Path,
        manifest: &NativeManifest,
        entry: u64,
        identity: &str,
    ) -> Result<Self, LiftError> {
        let runner = std::fs::read(stage.join(words::RUNNER_SOURCE))?;
        let runtime = std::fs::read(stage.join(crate::lift::runtime::SOURCE))?;
        Ok(Self {
            protocol: words::PROTOCOL,
            code: words::CODE,
            entry,
            addends: manifest.imports.iter().map(|one| one.addend).collect(),
            image: image_key(identity, &runner, &runtime),
            runtime: runtime_key(identity, &runtime),
        })
    }
}

/// What `lift-image.exe` is linked from besides the kept objects: the compiler, its flags, the
/// runner and the runtime. The same key and objects give the same image.
pub fn image_key(identity: &str, runner: &[u8], runtime: &[u8]) -> String {
    let flags = toolchain::FLAGS.join("\0");
    let parts = [
        b"psxrs-lift-image-v2".as_slice(),
        identity.as_bytes(),
        flags.as_bytes(),
        toolchain::IMAGE_FLAGS.as_bytes(),
        runner,
        runtime,
    ];
    hash::bytes(&parts.join(&0u8))
}

/// What each part is linked from besides its kept objects: the compiler, its flags and the
/// runtime (helpers and the guest space's values).
pub fn runtime_key(identity: &str, runtime: &[u8]) -> String {
    let flags = toolchain::FLAGS.join("\0");
    let parts = [
        b"psxrs-lift-runtime-v1".as_slice(),
        identity.as_bytes(),
        flags.as_bytes(),
        runtime,
    ];
    hash::bytes(&parts.join(&0u8))
}

/// The entry point and the addends of a build: recorded, or read from its `runner.c`.
pub fn values(manifest: &Manifest, runner: &str) -> Option<(u64, Vec<i64>)> {
    let (entry, addends) = match &manifest.link {
        Some(record) => (record.entry, record.addends.clone()),
        None => (entry(runner)?, addends(manifest, runner)?),
    };
    (addends.len() == manifest.imports.len()).then_some((entry, addends))
}

fn entry(runner: &str) -> Option<u64> {
    let (_, rest) = runner.split_once("c.gpr[6]=LX_SENTINEL;c.rip=0x")?;
    u64::from_str_radix(rest.split_once("ull;")?.0, 16).ok()
}

/// The rows are `{slot,target,addend,"nid"},`, one for each of the manifest's imports in order.
/// A row for another import or of another form gives nothing.
fn addends(manifest: &Manifest, runner: &str) -> Option<Vec<i64>> {
    let (_, rows) = runner.split_once("static const Import imports[]={")?;
    let mut rows = rows.split_once("{0}};")?.0;
    let mut addends = Vec::with_capacity(manifest.imports.len());
    for import in &manifest.imports {
        rows = rows.strip_prefix(&format!("{{0x{:x}ull,0x", import.slot))?;
        let (target, rest) = rows.split_once("ull,")?;
        u64::from_str_radix(target, 16).ok()?;
        let (addend, rest) = rest.split_once("ll,")?;
        addends.push(addend.parse().ok()?);
        rows = rest.strip_prefix(&format!("\"{}\"}},", import.nid))?;
    }
    rows.is_empty().then_some(addends)
}

/// The manifest `runner.c` is generated from.
pub fn native(manifest: &Manifest, addends: &[i64]) -> NativeManifest {
    let imports = manifest.imports.iter().zip(addends);
    NativeManifest {
        schema: manifest.schema,
        backend: manifest.backend.clone(),
        console: String::new(),
        title: String::new(),
        title_id: manifest.title_id.clone(),
        image_sha256: String::new(),
        modules: manifest.runtime_modules.clone(),
        exports: manifest.exports.clone(),
        imports: imports
            .map(|(import, addend)| ImportPlan {
                requester: import.requester.clone(),
                slot: import.slot,
                nid: import.nid.clone(),
                library: import.library.clone(),
                resolution: import.resolution.clone(),
                provider: import.provider.clone(),
                symbol_kind: import.symbol_kind,
                // the runner does not use it
                relocation_kind: 0,
                addend: *addend,
            })
            .collect(),
        patches: Vec::new(),
        fallbacks: Vec::new(),
        runtime: manifest.runtime.clone(),
    }
}
