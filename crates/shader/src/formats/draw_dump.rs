//! **Diagnostic, opt-in.** With `PSXRS_DIAG_SHADER_DUMP` naming a folder, every program the
//! translator compiles is written as `<hash>.bin` (its code words) and `<hash>.txt` (its stage,
//! group, resources and user data), so a step can be read as the decoder sees it. The hash is
//! the code's own FNV-1a; two programs with the same words are one file.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;

use crate::model::ShaderBinary;

const DUMP: &str = "PSXRS_DIAG_SHADER_DUMP";

pub(crate) fn write(binary: &ShaderBinary) {
    let Some(folder) = std::env::var_os(DUMP).map(PathBuf::from) else {
        return;
    };
    let mut hasher = DefaultHasher::new();
    binary.code.hash(&mut hasher);
    let hash = hasher.finish();
    let name = format!("{hash:016x}");
    let _ = std::fs::create_dir_all(&folder);
    let _ = std::fs::write(folder.join(format!("{name}.bin")), &binary.code);
    let registers = &binary.registers;
    let text = format!(
        "generation {:?}\nstage {:?}\ngroup {:?}\nuser {:08x?}\nps_input_enable {:#x}\n",
        binary.generation,
        binary.stage,
        registers.workgroup_size,
        registers.user_sgprs,
        registers.ps_input_enable,
    );
    let _ = std::fs::write(folder.join(format!("{name}.txt")), text);
}
