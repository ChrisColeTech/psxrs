//! The records `PSXRS_DIAG_COMPUTE_RECORD` wrote (`<hash>.rec`, docs/waves/W2c.md §3): each
//! a dispatch's words and the guest memory it could read, made into the program's binary.

use std::path::Path;

use gpu::formats::compute_record::ComputeRecord;
use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

pub struct Recorded {
    pub name: String,
    pub record: ComputeRecord,
    pub binary: ShaderBinary,
}

/// The program a record ran, with its user words.
pub fn binary(record: &ComputeRecord) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(record.user.clone());
    registers.workgroup_size = record.group;
    registers.dispatch = DispatchEntry::of(Generation::Gfx7, record.resources).ok();
    ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: record.code.clone(),
        registers,
    }
}

/// Every record in `dir` whose name holds `only` (all without it), by name.
pub fn all(dir: &Path, only: Option<&str>) -> Vec<Recorded> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .filter_map(|it| it.ok().map(|it| it.path()))
        .filter(|it| it.extension().is_some_and(|it| it == "rec"))
        .filter(|it| only.is_none_or(|only| it.to_string_lossy().contains(only)))
        .collect();
    paths.sort();
    let read = |path: &std::path::PathBuf| {
        let bytes = std::fs::read(path).expect("record");
        let record = ComputeRecord::from_bytes(&bytes).expect("a record");
        let name = path
            .file_stem()
            .expect("stem")
            .to_string_lossy()
            .into_owned();
        let binary = binary(&record);
        Recorded {
            name,
            record,
            binary,
        }
    };
    paths.iter().map(read).collect()
}
