//! The PS5 programs' compiled modules, kept between draws by their **whole compile input**: the
//! `ShaderBinary` that `shader::compile` is given, with every byte of code, every user word,
//! every table word, every fetch shape and every register field. A module is compiled from its
//! key alone, so nothing that could change the module can be missing from the key, and a kept
//! module is the one a compile would make again.
//!
//! The code bytes are still read from guest memory for every draw, and compared in full with
//! the kept ones. A hash of them only finds an entry; two inputs are the same only when
//! everything in them is (`kept.rs`). A compile that fails keeps nothing, so a refused program
//! is refused again in the same words.

use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, OnceLock};

use shader::{CompiledShader, ShaderBinary};

use crate::constants::KEPT_GFX10_MODULES;
use crate::formats::spirv;
use crate::model::Error;
use crate::services::gfx10_times::{self, Part};
use crate::services::kept::{Kept, Shared};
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

/// One compile's input, with a hash of its code.
#[derive(Clone)]
struct Input {
    hash: u64,
    binary: ShaderBinary,
}

impl Input {
    fn new(binary: ShaderBinary) -> Self {
        let mut hasher = DefaultHasher::new();
        binary.code.hash(&mut hasher);
        Self {
            hash: hasher.finish(),
            binary,
        }
    }
}

/// Equal inputs have equal code, so equal hashes.
impl PartialEq for Input {
    fn eq(&self, other: &Self) -> bool {
        self.hash == other.hash && self.binary == other.binary
    }
}

impl Eq for Input {}

impl Hash for Input {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// Behind a lock, so that a draw's report, which only reads, can use it too. The renderer's own
/// lock is held around every use, so it is never waited for.
pub(crate) struct Modules(Mutex<Kept<Input, Module>>, Mutex<Scratch>);

impl Default for Modules {
    fn default() -> Self {
        Self::new(KEPT_GFX10_MODULES)
    }
}

impl Modules {
    pub fn new(limit: usize) -> Self {
        Self(Mutex::new(Kept::new(limit)), Mutex::default())
    }

    /// The module for exactly this input: kept, or compiled now and kept.
    pub fn compile(&self, binary: &ShaderBinary) -> Result<Arc<Module>, Error> {
        let failed = |error| Error::Shader(format!("a {:?} program: {error}", binary.stage));
        let mut kept = self
            .0
            .lock()
            .map_err(|_| Error::Shader("the kept gfx10 modules' lock is poisoned".to_owned()))?;
        let input = Input::new(binary.clone());
        if let Some(module) = gfx10_times::timed(Part::Lookups, || kept.get(&input)) {
            return Ok(module);
        }
        crate::services::phases::module_translated();
        let compiled = gfx10_times::timed(Part::Compiles, || shader::compile(&input.binary));
        let program = compiled.map_err(failed)?;
        Ok(kept.add(input, Module::new(program)))
    }

    pub(super) fn described<T>(
        &self,
        module: &Module,
        user: &[u32],
        memory: &dyn os::GuestAccess,
        fill: impl FnOnce(&mut Cursor<'_>) -> Result<T, Error>,
    ) -> Result<T, Error> {
        let mut scratch = self
            .1
            .lock()
            .map_err(|_| Error::Shader("the kept gfx10 modules' lock is poisoned".to_owned()))?;
        module.reads.with(&mut scratch, user, memory, fill)
    }
}

#[cfg(test)]
#[path = "tests/modules.rs"]
mod tests;
