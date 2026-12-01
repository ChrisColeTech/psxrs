//! The title's memory budget where the source's metadata decides it: a source whose metadata
//! is `param.json` gets the console's title memory with the flexible pool `param.json` names
//! (or the default); a source whose metadata is `param.sfo` has no budget here (its process
//! parameters, inside the executable, decide). A `\x7FFIH` package is refused by name until its
//! `param.json` entry is read for this.

use std::path::Path;

use crate::constants::memory;
use crate::formats::kernel_json;
use crate::model::error::{Error, Reason};
use crate::model::game::SourceKind;

/// Flexible and direct memory in bytes; together the title's physical memory.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MemoryBudget {
    pub flexible: u64,
    pub direct: u64,
}

pub fn memory_budget(source: &Path) -> Result<Option<MemoryBudget>, Error> {
    let name = source.display().to_string();
    let game = crate::probe(source)?;
    match game.source.kind {
        SourceKind::Pkg4 => Ok(None),
        SourceKind::Pkg5 => Err(Error::new(
            name,
            0,
            "memory budget",
            Reason::Unsupported("the memory parameters of a PS5 package (param.json entry)"),
        )),
        SourceKind::Folder => {
            let metadata = source.join("sce_sys").join("param.json");
            if !metadata.is_file() {
                return Ok(None);
            }
            let file = metadata.display().to_string();
            let bytes = std::fs::read(&metadata)
                .map_err(|_| Error::new(&file, 0, "file", Reason::NotASource))?;
            budget(&file, &bytes).map(Some)
        }
    }
}

/// The budget a `param.json` gives: its flexible size must leave direct memory.
pub fn budget(file: &str, param_json: &[u8]) -> Result<MemoryBudget, Error> {
    let flexible = kernel_json::flexible_memory_size(file, param_json)?
        .unwrap_or(memory::PS5_DEFAULT_FLEXIBLE_BYTES);
    if flexible >= memory::PS5_TITLE_BYTES {
        return Err(Error::new(
            file,
            0,
            "kernel.flexibleMemorySize",
            Reason::FieldOutOfRange,
        ));
    }
    Ok(MemoryBudget {
        flexible,
        direct: memory::PS5_TITLE_BYTES - flexible,
    })
}
