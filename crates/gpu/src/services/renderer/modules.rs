//! Compiled PS4 programs, kept between draws. **A module is compiled from its key alone**
//! (`Key::binary`), so nothing that the key leaves out can be in it.

use std::collections::HashMap;
use std::sync::Arc;

use os::GuestAccess;
use shader::{ExportControl, FetchShader, ResourcePlan};

pub(super) use super::module_key::Key;
use super::read_plan::{Plan, Scratch};
use super::sources::Sources;
use super::stages::Second;
use crate::constants::{KEPT_MODULES, KEPT_PROGRAMS};
use crate::formats::spirv;
use crate::model::Error;
use crate::services::kept::{Kept, KeyMap, Shared};
use crate::services::module_store::ModuleStore;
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
    /// Its images read at the own pixel of a colour attachment, by binding, with the
    /// attachment's index (`ShaderRegisters::fetched`, `stage_fetched.rs`).
    pub fetched: Vec<(u32, u32)>,
    spirv: Shared<u32>,
    /// The location of each input, in the order that `spirv::relink` asks for them.
    pub(super) inputs: Vec<u32>,
}

impl Module {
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
            fetched: Vec::new(),
            spirv: Vec::<u32>::new().into(),
            inputs: Vec::new(),
        }
    }
}

type LinkKey = (Shared<u32>, (u32, bool), Vec<u32>);

pub(super) struct Modules {
    pub read_scratch: Scratch,
    pub preserves_special_floats: bool,
    /// The device rounds each float operation alone (`Context::rounds_each_operation`).
    pub rounds_each_operation: bool,
    /// A pixel program may read its attachment's own pixel (`Context::reads_attachments`).
    pub reads_attachments: bool,
    programs: Sources<Program>,
    calls: Kept<Shared<u8>, Option<u8>>,
    exports: Kept<Shared<u8>, Vec<ExportControl>>,
    fetches: Sources<FetchShader>,
    compiled: Kept<Key, Module>,
    /// Modules fitted to a pipeline, by module, descriptor set, early tests and their inputs'
    /// locations.
    linked: Kept<LinkKey, Shared<u32>>,
    /// Each first-pass module's last second pass (`stages.rs`): the words it was given and
    /// the module they made. The first module is held, so its address names only it.
    pub seconds: HashMap<usize, (Arc<Module>, Second, Arc<Module>)>,
    /// Where modules are kept across runs (`modules_compile.rs`); `None` keeps none.
    pub store: Option<Arc<ModuleStore>>,
    /// One `Shared` for each distinct SPIR-V a module has (`one_spirv`).
    spirvs: KeyMap<Shared<u32>, ()>,
}

/// The `Shared` already held for SPIR-V equal to `spirv`, else `spirv`, now held. Two modules
/// of different keys often compile to the same words; with one `Shared` for both, a link key
/// (`LinkKey`) is found by its pointer instead of comparing every word of the SPIR-V at each
/// draw, which was 4 of 81 command-thread samples at First Light's pier (FLWIN-DRAW D5).
fn one_spirv(spirvs: &mut KeyMap<Shared<u32>, ()>, spirv: Shared<u32>) -> Shared<u32> {
    if let Some((held, ())) = spirvs.get_key_value(&spirv) {
        return held.clone();
    }
    if spirvs.len() >= KEPT_MODULES {
        spirvs.clear();
    }
    spirvs.insert(spirv.clone(), ());
    spirv
}

impl Modules {
    /// The device's float facts every module is told: special floats kept, and each
    /// operation rounded alone.
    pub fn floats(&self) -> (bool, bool) {
        (self.preserves_special_floats, self.rounds_each_operation)
    }

    pub fn new(preserves_special_floats: bool) -> Self {
        Self {
            read_scratch: Scratch::default(),
            preserves_special_floats,
            rounds_each_operation: false,
            reads_attachments: false,
            programs: Sources::new(KEPT_PROGRAMS),
            calls: Kept::new(KEPT_PROGRAMS),
            exports: Kept::new(KEPT_PROGRAMS),
            fetches: Sources::new(KEPT_PROGRAMS),
            compiled: Kept::new(KEPT_MODULES),
            linked: Kept::new(KEPT_MODULES),
            seconds: HashMap::new(),
            store: None,
            spirvs: KeyMap::default(),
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

    /// The key's module; `hash` names the program when it doesn't compile.
    pub fn module(&mut self, key: &Key, hash: u64) -> Result<Arc<Module>, Error> {
        if let Some(module) = self.compiled.get(key) {
            return Ok(module);
        }
        let mut module = Module::kept_or_compiled(key, hash, self.store.as_deref())?;
        module.spirv = one_spirv(&mut self.spirvs, module.spirv);
        Ok(self.compiled.add(key.clone(), module))
    }

    /// The module in `set`, with each input at the location that `route` gives it, and depth
    /// tested before it runs when `early` (`pixel_inputs::early_tests`).
    pub fn link(
        &mut self,
        module: &Module,
        (set, early): (u32, bool),
        route: &dyn Fn(u32) -> Option<u32>,
    ) -> Result<Shared<u32>, Error> {
        let link = || spirv::early_tests(spirv::relink(&module.spirv, set, route)?, early);
        let Some(routes) = module.inputs.iter().map(|it| route(*it)).collect() else {
            // Its error names the input that has no source.
            return link().map(Shared::from);
        };
        let key = (module.spirv.clone(), (set, early), routes);
        let linked = self.linked.get_or(key, |_| link().map(Shared::from))?;
        Ok((*linked).clone())
    }
}

#[path = "modules_compile.rs"]
mod compile;
#[cfg(test)]
#[path = "tests/prepare_bindings.rs"]
mod prepare;
#[path = "modules_programs.rs"]
mod programs_kept;
#[cfg(test)]
#[path = "tests/modules.rs"]
mod tests;
#[cfg(test)]
#[path = "tests/modules_whole.rs"]
mod whole;
