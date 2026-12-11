//! A program's fetch-shader call and exports, kept across draws (`modules.rs`), and its
//! fetch shaders.

use std::sync::Arc;

use super::{Modules, Program};
use crate::model::Error;
use crate::services::kept::Shared;
use crate::services::programs;
use shader::{Control, ExportControl, FetchShader, Generation};

impl Modules {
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
        memory: &dyn os::GuestAccess,
    ) -> Result<Arc<FetchShader>, Error> {
        let load = |memory: &dyn os::GuestAccess| programs::load_fetch(address, memory);
        self.fetches.get(address, memory, load)
    }
}
