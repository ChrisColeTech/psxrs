//! A gfx7 draw module's compile (`modules.rs`), and the module store that keeps it across runs
//! (`services/module_store.rs`). The store's key is the SHA-256 of the whole `ShaderBinary`
//! the key compiles (its `Debug` text, which names every field, so a field added later is in
//! it at once), under the translator version: a module is compiled from that binary alone,
//! so a kept one is the one this build would compile.

use std::cell::RefCell;

use shader::UserReads;

use super::{Key, Module};
use crate::constants::cache::KIND_DRAW_MODULE;
use crate::formats::module_codec::{DrawModule, decode_draw, encode_draw};
use crate::formats::spirv;
use crate::model::Error;
use crate::model::cache_record::key_of;
use crate::services::module_store::ModuleStore;
use crate::services::renderer::read_plan::Plan;

/// Names a draw module in the store.
const KIND_TAG: &[u8] = b"gfx7 draw module";

/// The store's key for `key`'s module.
fn store_key(key: &Key) -> [u8; 32] {
    let mut binary = key.binary();
    // A note about a compile, not an input of it.
    binary.registers.user_reads = UserReads::default();
    key_of(&[KIND_TAG, format!("{binary:?}").as_bytes()])
}

impl Module {
    /// The store's module for the key when it holds one, else compiled and kept there.
    pub(super) fn kept_or_compiled(
        key: &Key,
        hash: u64,
        store: Option<&ModuleStore>,
    ) -> Result<Self, Error> {
        let Some(store) = store else {
            return Ok(Self::of(key, Self::compile(key, hash)?));
        };
        let name = store_key(key);
        if let Some(bytes) = store.fetch(KIND_DRAW_MODULE, name) {
            match decode_draw(&bytes) {
                Ok(module) => {
                    let stage = if key.vertex { "vertex" } else { "pixel" };
                    super::super::shader_dump::dump(hash, stage, &module.spirv);
                    return Ok(Self::of(key, module));
                }
                Err(why) => eprintln!("module store: program {hash:016x} not read: {why}"),
            }
        }
        let module = Self::compile(key, hash)?;
        if let Err(error) = store.keep(KIND_DRAW_MODULE, name, &encode_draw(&module)) {
            eprintln!("module store: program {hash:016x} not kept: {error}");
        }
        Ok(Self::of(key, module))
    }

    pub(in crate::services::renderer) fn compile(
        key: &Key,
        hash: u64,
    ) -> Result<DrawModule, Error> {
        let binary = key.binary();
        let stage = if key.vertex { "vertex" } else { "pixel" };
        let compiled = crate::services::phases::translated(|| shader::compile(&binary))
            .map_err(|error| Error::Shader(format!("program {hash:016x} ({stage}): {error}")))?;
        super::super::shader_dump::dump(hash, stage, &compiled.spirv);
        let uses_gds = compiled
            .ir
            .block
            .iter()
            .any(|operation| matches!(operation, shader::Operation::Shared { gds: true, .. }));
        let gds = compiled.resources.gds_binding(uses_gds);
        let writes_color = compiled.ir.block.iter().any(|operation| {
            matches!(
                operation,
                shader::Operation::Export {
                    target: shader::ExportTarget::RenderTarget(_),
                    ..
                }
            )
        });
        let mut resources = compiled.resources;
        for buffer in &mut resources.buffers {
            buffer.descriptor = None;
        }
        for image in &mut resources.images {
            image.descriptor = None;
        }
        for sampler in &mut resources.samplers {
            sampler.descriptor = None;
        }
        let inputs = RefCell::new(Vec::new());
        spirv::relink(&compiled.spirv, 0, &|input| {
            inputs.borrow_mut().push(input);
            Some(input)
        })?;
        Ok(DrawModule {
            resources,
            gds,
            writes_color,
            spirv: compiled.spirv,
            inputs: inputs.into_inner(),
        })
    }

    /// The module of a compile, compiled now or kept.
    fn of(key: &Key, module: DrawModule) -> Self {
        let DrawModule {
            resources,
            gds,
            writes_color,
            spirv,
            inputs,
        } = module;
        let registers = key.binary().registers;
        let (fetch, fetched) = (registers.fetch, registers.fetched);
        Self {
            reads: Plan::bindings(&resources),
            image_reads: Plan::images(&resources),
            stream_reads: Plan::streams(&resources, &fetch),
            untyped_reads: Plan::new(resources.untyped.iter().map(|it| (it.clone(), 4))),
            resources,
            gds,
            writes_color,
            fetched,
            spirv: spirv.into(),
            inputs,
        }
    }
}
