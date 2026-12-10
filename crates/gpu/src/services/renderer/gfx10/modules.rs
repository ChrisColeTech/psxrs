//! The PS5 programs' compiled modules, kept between draws by their **whole compile input**: the
//! `ShaderBinary` that `shader::compile` is given, with every byte of code, every table word,
//! every fetch shape and every register field, and the user words the compile read
//! (`shader::UserReads`: the words it took values of; any other user word is only a number the
//! module reads at run time, as a pointer, so draws that differ in those share the module,
//! which p5 showed 78 % of a loading screen's draws to do). A compile is a function of what it
//! reads, so nothing that could change the module can be missing from the key, and a kept
//! module is the one a compile would make again.
//!
//! The code bytes are still read from guest memory for every draw, and compared in full with
//! the kept ones. A hash of them only finds an entry; two inputs are the same only when
//! everything in them is (`kept.rs`). A compile that fails keeps nothing, so a refused program
//! is refused again in the same words.

use std::sync::{Arc, Mutex, OnceLock};

use shader::{CompiledShader, FetchPlan, ShaderBinary};

use super::variants::{self, ByInput, Found};
use crate::constants::KEPT_GFX10_MODULES;
use crate::formats::spirv;
use crate::model::Error;
use crate::services::gfx10_times::{self, Part};
use crate::services::kept::Shared;
use crate::services::renderer::read_plan::{Cursor, Plan, Scratch};

#[derive(Debug)]
pub(crate) struct Module {
    program: CompiledShader,
    pub(in crate::services::renderer) reads: Plan,
    /// The words relinked into set 0 with its own input locations, made at its first use.
    set_zero: OnceLock<Shared<u32>>,
}

impl Module {
    pub(super) fn new(program: CompiledShader) -> Self {
        let reads = Plan::bindings(&program.resources);
        Self {
            program,
            reads,
            set_zero: OnceLock::new(),
        }
    }

    /// The module in descriptor set 0 with its own input locations: what a vertex stage
    /// binds. It depends on the module alone, so it is made once and its draws share it.
    pub(super) fn in_set_zero(&self) -> Result<Shared<u32>, Error> {
        if let Some(kept) = self.set_zero.get() {
            return Ok(kept.clone());
        }
        let linked = spirv::relink(&self.program.spirv, 0, &Some)?.into();
        Ok(self.set_zero.get_or_init(|| linked).clone())
    }
}

impl std::ops::Deref for Module {
    type Target = CompiledShader;
    fn deref(&self) -> &Self::Target {
        &self.program
    }
}

/// Behind a lock, so that a draw's report, which only reads, can use it too. The renderer's own
/// lock is held around every use, so it is never waited for.
pub(crate) struct Modules {
    modules: Mutex<ByInput<Arc<Module>>>,
    scratch: Mutex<Scratch>,
    /// Each program's formatted loads (`shader::fetch_plan`: a function of the program), by the
    /// same inputs.
    plans: Mutex<ByInput<Arc<FetchPlan>>>,
    /// The device rounds each float operation alone (`Context::rounds_each_operation`).
    pub rounds_each_operation: bool,
}

impl Default for Modules {
    fn default() -> Self {
        Self::new(KEPT_GFX10_MODULES)
    }
}

impl Modules {
    pub fn new(limit: usize) -> Self {
        Self {
            modules: Mutex::new(ByInput::new(limit)),
            scratch: Mutex::default(),
            plans: Mutex::new(ByInput::new(limit)),
            rounds_each_operation: false,
        }
    }

    /// The module for exactly this input: kept, or compiled now and kept.
    pub fn compile(&self, binary: &ShaderBinary) -> Result<Arc<Module>, Error> {
        let failed = |error| Error::Shader(not_compiled(binary, &error));
        let mut kept = (self.modules.lock()).map_err(|_| poisoned())?;
        let missed = match gfx10_times::timed(Part::Lookups, || kept.find(binary)) {
            Found::Hit(module) => return Ok(module),
            Found::Miss(missed) => missed,
        };
        crate::services::phases::module_translated();
        // What this compile reads is noted in its own binary, not the caller's.
        let compiling = variants::fresh(binary);
        let compiled = gfx10_times::timed(Part::Compiles, || shader::compile(&compiling));
        let module = Arc::new(Module::new(compiled.map_err(failed)?));
        let words = (
            &binary.registers.user_sgprs[..],
            compiling.registers.user_reads.mask(),
        );
        kept.keep(missed, words, Arc::clone(&module));
        Ok(module)
    }

    /// The loads of a vertex program, decoded once for each program that differs in more than
    /// the user words it never read (`shader::fetch_plan`).
    pub fn fetch_plan(&self, binary: &ShaderBinary) -> Result<Arc<FetchPlan>, shader::Error> {
        let Ok(mut kept) = self.plans.lock() else {
            return shader::fetch_plan(binary).map(Arc::new);
        };
        let missed = match kept.find(binary) {
            Found::Hit(plan) => return Ok(plan),
            Found::Miss(missed) => missed,
        };
        let planning = variants::fresh(binary);
        let plan = Arc::new(shader::fetch_plan(&planning)?);
        let words = (
            &binary.registers.user_sgprs[..],
            planning.registers.user_reads.mask(),
        );
        kept.keep(missed, words, Arc::clone(&plan));
        Ok(plan)
    }

    pub(super) fn described<T>(
        &self,
        module: &Module,
        user: &[u32],
        memory: &dyn os::GuestAccess,
        fill: impl FnOnce(&mut Cursor<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut scratch = self.scratch.lock().map_err(|_| poisoned())?;
        module.reads.with(&mut scratch, user, memory, fill)
    }
}

/// A draw's program that doesn't compile, for the shader track: the reason and the draw's user
/// words (its address and hash are named by the command that stops).
fn not_compiled(binary: &ShaderBinary, error: &impl std::fmt::Display) -> String {
    let words = &binary.registers.user_sgprs;
    format!(
        "a {:?} program: {error} (user words {words:08x?})",
        binary.stage
    )
}

fn poisoned() -> Error {
    Error::Shader("the kept gfx10 modules' lock is poisoned".to_owned())
}

#[cfg(test)]
#[path = "tests/modules.rs"]
mod tests;
