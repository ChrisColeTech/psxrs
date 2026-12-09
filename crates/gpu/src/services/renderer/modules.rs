//! Compiled PS4 programs, kept between draws. **A module is compiled from its key alone**
//! (`Key::binary`), so nothing that the key leaves out can be in it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use os::GuestAccess;
use shader::{Control, ExportControl, FetchShader, Generation, ResourcePlan};

pub(super) use super::module_key::Key;
use super::read_plan::{Plan, Scratch};
use super::sources::Sources;
use super::stages::Second;
use crate::constants::{KEPT_MODULES, KEPT_PROGRAMS};
use crate::formats::spirv;
use crate::model::Error;
use crate::services::kept::{Kept, Shared};
use crate::services::programs::{self, GuestProgram};

/// A program as guest memory holds it.
pub(super) struct Program {
    pub found: GuestProgram,
    pub code: Shared<u8>,
}

pub(super) struct Module {
    pub reads: Plan,
    pub image_reads: Plan,
    pub stream_reads: Plan,
    /// The V#s of its untyped format loads, whose word 3 gives each one's format.
    pub untyped_reads: Plan,
    /// Where the draw finds what the module binds. It has no descriptor's own words: they
    /// would be the draw's that it was compiled for.
    pub resources: ResourcePlan,
    /// The Global Data Share's binding, when the program appends to or consumes its counters
    /// (`ds_append`/`ds_consume`): one storage buffer of its own, as a dispatch's.
    pub gds: Option<u32>,
    /// Whether the pixel program exports any render target (`exp` to a target, not `exp null`):
    /// a draw whose program writes no colour has no colour attachment.
    pub writes_color: bool,
    spirv: Shared<u32>,
    /// The location of each input, in the order that `spirv::relink` asks for them.
    pub(super) inputs: Vec<u32>,
}

impl Module {
    fn compile(key: &Key, hash: u64) -> Result<Self, Error> {
        let binary = key.binary();
        crate::services::phases::module_translated();
        let stage = if key.vertex { "vertex" } else { "pixel" };
        let compiled = shader::compile(&binary)
            .map_err(|error| Error::Shader(format!("program {hash:016x} ({stage}): {error}")))?;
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
        Ok(Self {
            reads: Plan::bindings(&resources),
            image_reads: Plan::images(&resources),
            stream_reads: Plan::streams(&resources, &binary.registers.fetch),
            untyped_reads: Plan::new(resources.untyped.iter().map(|it| (it.clone(), 4))),
            resources,
            gds,
            writes_color,
            spirv: compiled.spirv.into(),
            inputs: inputs.into_inner(),
        })
    }

    /// A module that binds `resources` and reads no streams, with no program.
    #[cfg(test)]
    pub fn binding(resources: ResourcePlan) -> Self {
        Self {
            reads: Plan::bindings(&resources),
            image_reads: Plan::images(&resources),
            stream_reads: Plan::default(),
            untyped_reads: Plan::default(),
            resources,
            gds: None,
            writes_color: false,
            spirv: Vec::<u32>::new().into(),
            inputs: Vec::new(),
        }
    }
}

pub(super) struct Modules {
    pub read_scratch: Scratch,
    pub preserves_special_floats: bool,
    programs: Sources<Program>,
    calls: Kept<Shared<u8>, Option<u8>>,
    exports: Kept<Shared<u8>, Vec<ExportControl>>,
    fetches: Sources<FetchShader>,
    compiled: Kept<Key, Module>,
    /// Modules fitted to a pipeline, by module, descriptor set and their inputs' locations.
    linked: Kept<(Shared<u32>, u32, Vec<u32>), Shared<u32>>,
    /// Each first-pass module's last second pass (`stages.rs`): the words it was given and
    /// the module they made. The first module is held, so its address names only it.
    pub seconds: HashMap<usize, (Arc<Module>, Second, Arc<Module>)>,
}

impl Modules {
    pub fn new(preserves_special_floats: bool) -> Self {
        Self {
            read_scratch: Scratch::default(),
            preserves_special_floats,
            programs: Sources::new(KEPT_PROGRAMS),
            calls: Kept::new(KEPT_PROGRAMS),
            exports: Kept::new(KEPT_PROGRAMS),
            fetches: Sources::new(KEPT_PROGRAMS),
            compiled: Kept::new(KEPT_MODULES),
            linked: Kept::new(KEPT_MODULES),
            seconds: HashMap::new(),
        }
    }

    pub fn program(
        &mut self,
        address: u64,
        memory: &dyn GuestAccess,
    ) -> Result<Arc<Program>, Error> {
        self.programs.get(address, memory, |memory| {
            let found = programs::load(address, memory)?;
            let code = found.code.clone().into();
            Ok(Program { found, code })
        })
    }

    /// The user-data pair that a vertex program calls its fetch shader through, if it does.
    pub fn fetch_pair(&mut self, program: &Program) -> Result<Option<u8>, Error> {
        let find = |_: &Shared<u8>| programs::fetch_call(&program.found);
        let pair = self.calls.get_or(program.code.clone(), find)?;
        Ok(*pair)
    }

    /// Every export in a program, in program order.
    pub fn exports(&mut self, program: &Program) -> Result<Arc<Vec<ExportControl>>, Error> {
        self.exports.get_or(program.code.clone(), |code| {
            let decoded = shader::disassemble(Generation::Gfx7, code).map_err(|error| {
                Error::Shader(format!("program {:016x}: {error}", program.found.hash))
            })?;
            let exports = decoded.iter().filter_map(|it| match it.control {
                Control::Export(export) => Some(export),
                _ => None,
            });
            Ok(exports.collect())
        })
    }

    pub fn fetch(
        &mut self,
        address: u64,
        memory: &dyn GuestAccess,
    ) -> Result<Arc<FetchShader>, Error> {
        let load = |memory: &dyn GuestAccess| programs::load_fetch(address, memory);
        self.fetches.get(address, memory, load)
    }

    /// The key's module; `hash` names the program when it doesn't compile.
    pub fn module(&mut self, key: &Key, hash: u64) -> Result<Arc<Module>, Error> {
        if let Some(module) = self.compiled.get(key) {
            return Ok(module);
        }
        Ok(self.compiled.add(key.clone(), Module::compile(key, hash)?))
    }

    /// The module in `set`, with each input at the location that `route` gives it.
    pub fn link(
        &mut self,
        module: &Module,
        set: u32,
        route: &dyn Fn(u32) -> Option<u32>,
    ) -> Result<Shared<u32>, Error> {
        let link = || spirv::relink(&module.spirv, set, route);
        let Some(routes) = module.inputs.iter().map(|it| route(*it)).collect() else {
            // Its error names the input that has no source.
            return link().map(Shared::from);
        };
        let key = (module.spirv.clone(), set, routes);
        let linked = self.linked.get_or(key, |_| link().map(Shared::from))?;
        Ok((*linked).clone())
    }
}

#[cfg(test)]
#[path = "tests/prepare_bindings.rs"]
mod prepare;
#[cfg(test)]
#[path = "tests/modules.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/modules_whole.rs"]
mod whole;
