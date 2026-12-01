//! Counts what shader programs found in arbitrary files use: instructions by opcode and the
//! features a translator has to cover. Nothing here depends on a title or a file layout.

use std::collections::{BTreeMap, BTreeSet};

use crate::constants::{
    EXPORT_DEPTH, EXPORT_PARAMETER_FIRST, EXPORT_POSITION_FIRST, EXPORT_POSITION_LAST,
    EXPORT_RENDER_TARGET_LAST,
};
use crate::formats::{self, branch_target};
use crate::model::{Class, Control, Error, Generation, Instruction, Operand};

/// SOP1 `s_swappc_b64`: the call into a fetch shader.
const S_SWAPPC_B64: u16 = 33;
/// The first VOP opcode that is not a compare.
const VOP_COMPARE_END: u16 = 256;

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Census {
    /// Binary-info records seen, duplicates included.
    pub records: u64,
    /// Records whose code was not directly before them.
    pub unlocated: u64,
    /// Distinct programs (by hash, CRC and length) that decoded to their `s_endpgm`.
    pub programs: u64,
    /// Distinct programs the decoder stopped in, with the first error of each kind.
    pub undecoded: u64,
    pub decode_errors: BTreeMap<String, u64>,
    pub instructions: u64,
    /// Bytes inside a record's code length that follow the program's `s_endpgm`.
    pub tail_bytes: u64,
    pub opcodes: BTreeMap<(Class, u16), u64>,
    /// Feature name to the number of distinct programs that use it.
    pub features: BTreeMap<&'static str, u64>,
    /// The record's type field to the number of distinct programs.
    pub kinds: BTreeMap<u8, u64>,
    /// The type field against what the program exports, which shows what each type value is.
    pub kind_roles: BTreeMap<(u8, &'static str), u64>,
    seen: BTreeSet<(u64, u32, usize)>,
}

fn features(instructions: &[Instruction]) -> BTreeSet<&'static str> {
    let mut found = BTreeSet::new();
    for instruction in instructions {
        if let Some(target) = branch_target(instruction) {
            found.insert("branch");
            if target <= instruction.offset {
                found.insert("backward branch (loop)");
            }
        }
        let masks = [
            Operand::VccLo,
            Operand::VccHi,
            Operand::ExecLo,
            Operand::ExecHi,
        ];
        let reads_mask = instruction.sources.iter().any(|s| masks.contains(s));
        match (instruction.class, instruction.control) {
            (Class::Sop1, _) if instruction.opcode == S_SWAPPC_B64 => {
                found.insert("fetch-shader call (s_swappc_b64)");
            }
            // The prologue at offset 0 writes VCC only to carry its literal.
            (Class::Sop1 | Class::Sop2, _)
                if instruction.offset != 0
                    && (reads_mask || masks.contains(&instruction.destination)) =>
            {
                found.insert("scalar op on VCC or EXEC");
            }
            (Class::Smrd, _) => {
                found.insert("scalar memory load (s_load_dword*)");
            }
            (Class::Vop, control) => {
                if instruction.opcode < VOP_COMPARE_END {
                    found.insert("vector compare");
                }
                if let Control::Modifiers {
                    absolute,
                    negate,
                    clamp,
                    output,
                } = control
                {
                    if absolute != 0 || negate != 0 {
                        found.insert("VOP3 abs/neg");
                    }
                    if clamp {
                        found.insert("VOP3 clamp");
                    }
                    if output != 0 {
                        found.insert("VOP3 output modifier");
                    }
                    if instruction.sources.contains(&Operand::Special(255)) {
                        found.insert("VOP3 with operand 255");
                    }
                }
            }
            (Class::Vintrp, _) => {
                found.insert("interpolation");
            }
            (Class::Mimg, _) => {
                found.insert("image op");
            }
            (Class::Mubuf, _) => {
                found.insert("untyped buffer op");
            }
            (Class::Mtbuf, _) => {
                found.insert("typed buffer op");
            }
            (Class::Ds, _) => {
                found.insert("data share op");
            }
            (Class::Exp, Control::Export(export)) => {
                found.insert(match export.target {
                    0..=EXPORT_RENDER_TARGET_LAST => "export: render target",
                    EXPORT_DEPTH => "export: depth",
                    EXPORT_POSITION_FIRST => "export: position",
                    t if t <= EXPORT_POSITION_LAST && t > EXPORT_POSITION_FIRST => {
                        "export: position 1-3"
                    }
                    t if t >= EXPORT_PARAMETER_FIRST => "export: parameter",
                    _ => "export: other target",
                });
                if export.compressed {
                    found.insert("export: compressed");
                }
            }
            _ => {}
        }
    }
    found
}

impl Census {
    /// Adds every program found in one file's bytes.
    pub fn add(&mut self, generation: Generation, bytes: &[u8]) {
        for program in formats::find_programs(bytes) {
            self.records += 1;
            let Some(start) = program.code_offset else {
                self.unlocated += 1;
                continue;
            };
            if !self
                .seen
                .insert((program.hash, program.crc32, program.code_bytes))
            {
                continue;
            }
            let code = &bytes[start..start + program.code_bytes];
            match formats::decode_extent(generation, code) {
                Ok((instructions, end)) => {
                    self.programs += 1;
                    self.instructions += instructions.len() as u64;
                    self.tail_bytes += (code.len() - end) as u64;
                    *self.kinds.entry(program.kind).or_default() += 1;
                    for instruction in &instructions {
                        let key = (instruction.class, instruction.opcode);
                        *self.opcodes.entry(key).or_default() += 1;
                    }
                    let found = features(&instructions);
                    let role = if found.contains("export: position") {
                        "exports a position"
                    } else if found.iter().any(|f| f.starts_with("export: ")) {
                        "exports only colour or depth"
                    } else {
                        "exports nothing"
                    };
                    *self.kind_roles.entry((program.kind, role)).or_default() += 1;
                    for feature in found {
                        *self.features.entry(feature).or_default() += 1;
                    }
                }
                Err(error) => {
                    self.undecoded += 1;
                    let kind = match error {
                        Error::Decode { field, .. } => field.to_owned(),
                        other => other.to_string(),
                    };
                    *self.decode_errors.entry(kind).or_default() += 1;
                }
            }
        }
    }
}
