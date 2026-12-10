//! The gfx7 compute programs `PSXRS_DIAG_COMPUTE_DUMP` writes: `<hash>.bin` (the code) beside
//! `<hash>.txt` (`group [x, y, z]`, `resources 0x...`, `user 0x... ...`, the first dispatch's).

use std::path::Path;

use shader::{DispatchEntry, Generation, ShaderBinary, ShaderRegisters, ShaderStage};

pub struct Dumped {
    pub name: String,
    pub binary: ShaderBinary,
    pub resources: u32,
}

fn number(text: &str) -> u32 {
    u32::from_str_radix(text.trim_start_matches("0x"), 16).expect("a hex word")
}

/// One dumped program, from its `.bin` path.
pub fn read(path: &Path) -> Dumped {
    let code = std::fs::read(path).expect("bytes");
    let text = std::fs::read_to_string(path.with_extension("txt")).expect("txt");
    let (mut group, mut resources, mut user) = ([64, 1, 1], 0, Vec::new());
    for line in text.lines() {
        match line.split_once(' ') {
            Some(("group", rest)) => {
                let w: Vec<u32> = (rest.trim_matches(['[', ']']).split(", "))
                    .map(|it| it.parse().expect("n"))
                    .collect();
                group = [w[0], w[1], w[2]];
            }
            Some(("resources", rest)) => resources = number(rest),
            Some(("user", rest)) => user = rest.split(' ').map(number).collect(),
            _ => {}
        }
    }
    // A dump keeps all sixteen words; the waves get `USER_SGPR` of them (`renderer/compute.rs`).
    user.truncate((resources >> 1 & 0x1f) as usize);
    let mut registers = ShaderRegisters::compute(user);
    registers.workgroup_size = group;
    registers.dispatch = DispatchEntry::of(Generation::Gfx7, resources).ok();
    let name = path
        .file_stem()
        .expect("stem")
        .to_string_lossy()
        .into_owned();
    let binary = ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code,
        registers,
    };
    Dumped {
        name,
        binary,
        resources,
    }
}

/// Every dumped program in `dir`, by name.
pub fn all(dir: &Path) -> Vec<Dumped> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .filter_map(|it| it.ok().map(|it| it.path()))
        .filter(|it| it.extension().is_some_and(|it| it == "bin"))
        .filter(|it| it.with_extension("txt").is_file())
        .collect();
    paths.sort();
    paths.iter().map(|it| read(it)).collect()
}
