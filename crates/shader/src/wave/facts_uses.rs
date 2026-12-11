//! The register words one instruction reads as scalar values and writes, for `facts.rs`'s
//! liveness. A read is over-counted rather than missed (it only makes a mask exchanged that
//! could have stayed per lane); a write is counted only when it surely happens.

use crate::constants::wave::{REG_EXEC_LO, REG_M0, REG_VCC_LO, REG_WORDS};
use crate::model::{Class, Instruction, Operand};

/// An instruction, its mnemonic and whether it is VOP3-encoded.
pub(super) type Shape<'a> = (&'a Instruction, &'a str, bool);

/// The carry-out writers: VOP2 forms write `VCC`, VOP3 forms the register in `sources[3]`.
pub(super) const CARRY_OUT: [&str; 9] = [
    "v_add_i32",
    "v_sub_i32",
    "v_subrev_i32",
    "v_addc_u32",
    "v_subb_u32",
    "v_subbrev_u32",
    "v_div_scale_f32",
    "v_mad_u64_u32",
    "v_mad_i64_i32",
];
/// The carry-in readers: VOP2 forms read `VCC`, VOP3 forms the pair in `sources[2]`.
pub(super) const CARRY_IN: [&str; 3] = ["v_addc_u32", "v_subb_u32", "v_subbrev_u32"];

/// The register word an operand names, if it names one.
pub(super) fn word(operand: Operand) -> Option<u32> {
    Some(match operand {
        Operand::Sgpr(number) => u32::from(number),
        Operand::VccLo | Operand::Vccz => REG_VCC_LO,
        Operand::VccHi => REG_VCC_LO + 1,
        Operand::M0 => REG_M0,
        Operand::ExecLo | Operand::Execz => REG_EXEC_LO,
        Operand::ExecHi => REG_EXEC_LO + 1,
        _ => return None,
    })
}

fn bits(operand: Operand, count: u32) -> u128 {
    let wide = matches!(operand, Operand::Vccz | Operand::Execz);
    let count = if wide { 2 } else { count };
    word(operand).map_or(0, |first| {
        (first..first + count)
            .filter(|it| (*it as usize) < REG_WORDS)
            .fold(0, |all, it| all | 1u128 << it)
    })
}

pub(super) fn is_compare(instruction: &Instruction) -> bool {
    instruction.class == Class::Vop && instruction.opcode < 256
}

/// The first word of each lane-mask pair a vector instruction writes.
pub(super) fn mask_dests((instruction, name, vop3): Shape<'_>) -> Vec<u32> {
    let mut pairs = Vec::new();
    if is_compare(instruction) {
        pairs.extend(word(instruction.destination));
        if name.starts_with("v_cmpx") || name.starts_with("v_cmpsx") {
            pairs.push(REG_EXEC_LO);
        }
    } else if CARRY_OUT.contains(&name) {
        let carry = if vop3 {
            instruction.sources[3]
        } else {
            Operand::VccLo
        };
        pairs.extend(word(carry));
    }
    pairs.dedup();
    pairs
}

/// Words read as scalar values. 64-bit names read pairs, and `s_movrels` reads any SGPR.
pub(super) fn uses((instruction, name, vop3): Shape<'_>) -> u128 {
    let wide = if name.contains("64") { 2 } else { 1 };
    let sources = &instruction.sources;
    match instruction.class {
        Class::Sop2 | Class::Sopc | Class::Sop1 | Class::Sopk => {
            if name.starts_with("s_movrels") {
                return u128::MAX;
            }
            let mut all = sources.iter().fold(0, |all, it| all | bits(*it, wide));
            let reads_destination = name.starts_with("s_cmpk")
                || ["s_addk_i32", "s_mulk_i32", "s_cmovk_i32", "s_setreg_b32"].contains(&name)
                || name.starts_with("s_cmov")
                || name.starts_with("s_bitset");
            if reads_destination {
                all |= bits(instruction.destination, wide);
            }
            if name.contains("saveexec") {
                all |= bits(Operand::Execz, 2);
            }
            all
        }
        Class::Smrd => {
            let base = if name.starts_with("s_buffer") { 4 } else { 2 };
            bits(sources[0], base) | bits(sources[1], 1)
        }
        Class::Sopp => match name {
            "s_cbranch_vccz" | "s_cbranch_vccnz" => bits(Operand::Vccz, 2),
            "s_cbranch_execz" | "s_cbranch_execnz" => bits(Operand::Execz, 2),
            _ => 0,
        },
        Class::Vop => vector_uses(instruction, name, vop3, wide),
        Class::Ds => {
            let exec = ["ds_append", "ds_consume"].contains(&name);
            bits(Operand::M0, 1) | if exec { bits(Operand::Execz, 2) } else { 0 }
        }
        Class::Mubuf | Class::Mtbuf | Class::Mimg => bits(sources[1], 4) | bits(sources[2], 1),
        _ => u128::MAX,
    }
}

fn vector_uses(instruction: &Instruction, name: &str, vop3: bool, wide: u32) -> u128 {
    let sources = &instruction.sources;
    let lane_masks: &[usize] = match name {
        "v_cndmask_b32" if vop3 => &[2],
        _ if CARRY_IN.contains(&name) && vop3 => &[2],
        _ => &[],
    };
    let mut all = 0;
    let read_count = if vop3 { 3 } else { 2 };
    for (index, source) in sources.iter().enumerate().take(read_count) {
        if !lane_masks.contains(&index) {
            all |= bits(*source, wide);
        }
    }
    if name == "v_readfirstlane_b32" {
        all |= bits(Operand::Execz, 2);
    }
    if name.starts_with("v_movrel") || name.starts_with("v_interp") {
        all |= bits(Operand::M0, 1);
    }
    all
}

/// Words surely written.
pub(super) fn defs(shape: Shape<'_>) -> u128 {
    let (instruction, name, _) = shape;
    let wide = if name.ends_with("64") && !name.contains("_i32_") {
        2
    } else {
        1
    };
    let masks = mask_dests(shape)
        .iter()
        .fold(0, |all, first| all | 3u128 << first);
    match instruction.class {
        Class::Sop2 | Class::Sop1 | Class::Sopk => {
            let writes = !name.starts_with("s_cmpk") && !name.starts_with("s_movreld");
            let mut all = if writes {
                bits(instruction.destination, wide)
            } else {
                0
            };
            if name.contains("saveexec") {
                all |= 3u128 << REG_EXEC_LO;
            }
            all
        }
        Class::Smrd => {
            let count = smrd_count(name);
            bits(instruction.destination, count)
        }
        Class::Vop => {
            let lane_reads = ["v_readfirstlane_b32", "v_readlane_b32"].contains(&name);
            match instruction.destination {
                Operand::Vgpr(number) if lane_reads => bits(Operand::Sgpr(number), 1),
                _ => masks,
            }
        }
        _ => 0,
    }
}

/// The dwords an SMRD load writes.
pub(super) fn smrd_count(name: &str) -> u32 {
    match name.rsplit("dwordx").next().and_then(|it| it.parse().ok()) {
        Some(count) if name.contains("dwordx") => count,
        _ => 1,
    }
}
