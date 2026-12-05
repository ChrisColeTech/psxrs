//! Fused shaders: a geometry or hull shader from a front half (the vertex part) and a back half.
//! `sceAgcGetFusedShaderSize_0080(size *, front, back)`: the back's register table's room (8
//! bytes a register, aligned to 4). `sceAgcFuseShaderHalves_0200(fused *, front, back,
//! scratch)`: the back's header, stage made whole (geometry 2, hull 3), registers copied to
//! `scratch` and changed there, no user data. The changes: the front's checksums, the larger
//! register counts (the shared VGPRs counted again), the front's user SGPRs (and for geometry
//! its off-chip LDS bit), and the front's program first (`SPI_SHADER_PGM_LO_ES` / `_LO_LS`).
//!
//! reference-matched: rps5e `agc/shader.rs:251-423` and AnyPS5 `Misc/src/ShaderFusion.cpp`
//! agree on the hull path, sizes, errors and registers. For geometry AnyPS5 also copies both
//! programs into its own memory (its translator reads one); the registers name the same two.
//! Where AnyPS5 stops and rps5e goes on (no scratch, no special registers, a missing register)
//! this stops by name. The checksums are rps5e's (AnyPS5 keeps the back's); nothing reads them.

use super::object::{CODE, SHADER, SPECIALS, USER_DATA, shader_registers, stage, wide, word};
use super::{INVALID_ARGUMENT, Row, refuse, value};
use crate::{Args, RegistryError};

const SIZE_NAME: &str = "sceAgcGetFusedShaderSize_0080";
const NAME: &str = "sceAgcFuseShaderHalves_0200";
const INVALID_HALVES: u64 = 0x8a6c_0008;
const HEADER_BYTES: usize = 0x60;
const STAGE: u64 = 0x5a;
/// `VGT_SHADER_STAGES_EN`'s value in the special registers, and its wave-32 bits.
const STAGES: u64 = 0x0c;
const GEOMETRY_WAVE32: u32 = 1 << 22;
const HULL_WAVE32: u32 = 1 << 21;

pub(super) const FUNCTIONS: [Row; 2] = [
    ("dolOmWH+huQ", SIZE_NAME, 3, size),
    ("fd5Bp5tGTgo", NAME, 4, fuse),
];

/// What a pair of halves makes: geometry or hull, and its registers.
struct Kind {
    geometry: bool,
    checksum: u32,
    resources: [u32; 2],
    program: u32,
}

/// The kind the halves make, or none when they are not a front and its back.
fn kind(args: &dyn Args, front: u64, back: u64) -> Result<Option<Kind>, RegistryError> {
    Ok(match (stage(args, front)?, stage(args, back)?) {
        (4, 6) => Some(Kind {
            geometry: true,
            checksum: 0x80,
            resources: [0x8a, 0x8b],
            program: 0xc8,
        }),
        (5, 7) => Some(Kind {
            geometry: false,
            checksum: 0x100,
            resources: [0x10a, 0x10b],
            program: 0x148,
        }),
        _ => None,
    })
}

/// `(size *, front, back)`.
fn size(args: &dyn Args) -> Result<u64, RegistryError> {
    let (out, front, back) = (value(args, 0), value(args, 1), value(args, 2));
    if out == 0 || front == 0 || back == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    if kind(args, front, back)?.is_none() {
        return Ok(INVALID_HALVES);
    }
    let count = shader_registers(args, back)?.1.len() as u64;
    args.write_memory(out, &(count * 8).to_le_bytes())?;
    args.write_memory(out + 8, &4u32.to_le_bytes())?;
    Ok(0)
}

/// `(fused *, front, back, scratch)`.
fn fuse(args: &dyn Args) -> Result<u64, RegistryError> {
    let [fused, front, back, scratch] = [0, 1, 2, 3].map(|index| value(args, index));
    if fused == 0 || front == 0 || back == 0 {
        return Ok(INVALID_ARGUMENT);
    }
    let Some(kind) = kind(args, front, back)? else {
        return Ok(INVALID_HALVES);
    };
    let [front_specials, back_specials] = [front, back].map(|half| wide(args, half + SPECIALS));
    let (front_specials, back_specials) = (front_specials?, back_specials?);
    if front_specials == 0 || back_specials == 0 {
        return Err(refuse(NAME, "a shader half has no special registers"));
    }
    let wave32 = if kind.geometry {
        GEOMETRY_WAVE32
    } else {
        HULL_WAVE32
    };
    let stages = word(args, front_specials + STAGES)? ^ word(args, back_specials + STAGES)?;
    if stages & wave32 != 0 {
        return Ok(INVALID_HALVES);
    }
    if scratch == 0 {
        return Err(refuse(NAME, "no memory for the fused registers"));
    }
    let front_code = wide(args, front + CODE)?;
    if front_code == 0 {
        return Err(refuse(
            NAME,
            format!("the front half at {front:#x} was not created"),
        ));
    }
    let (_, front_registers) = shader_registers(args, front)?;
    let (_, mut registers) = shader_registers(args, back)?;
    merge(&kind, &front_registers, &mut registers, front_code)?;
    let mut header = [0; HEADER_BYTES];
    args.read_memory(back, &mut header)?;
    header[STAGE as usize] = if kind.geometry { 2 } else { 3 };
    let words: Vec<u8> = registers
        .iter()
        .flatten()
        .flat_map(|word| word.to_le_bytes())
        .collect();
    args.write_memory(scratch, &words)?;
    args.write_memory(fused, &header)?;
    args.write_memory(fused + SHADER, &scratch.to_le_bytes())?;
    args.write_memory(fused + USER_DATA, &0u64.to_le_bytes())?;
    Ok(0)
}

fn find(registers: &[[u32; 2]], register: u32, occurrence: usize) -> Option<usize> {
    let mut found = registers
        .iter()
        .enumerate()
        .filter(|(_, pair)| pair[0] == register);
    found.nth(occurrence).map(|(at, _)| at)
}

fn larger(into: u32, from: u32, shift: u32, mask: u32) -> u32 {
    let field = (into >> shift & mask).max(from >> shift & mask);
    into & !(mask << shift) | field << shift
}

/// The fused registers, from the back's: `registers` is changed in place.
fn merge(
    kind: &Kind,
    front: &[[u32; 2]],
    registers: &mut [[u32; 2]],
    code: u64,
) -> Result<(), RegistryError> {
    let missing = |what: &str| refuse(NAME, format!("a shader half has no {what} register"));
    for occurrence in 0..2 {
        let found = (
            find(registers, kind.checksum, occurrence),
            find(front, kind.checksum, occurrence),
        );
        match found {
            (Some(into), Some(from)) => registers[into][1] = front[from][1],
            _ if kind.geometry => {}
            _ => return Err(missing("checksum")),
        }
    }
    let [one, two] = kind.resources;
    let (Some(f1), Some(f2), Some(u1), Some(u2)) = (
        find(front, one, 0),
        find(front, two, 0),
        find(registers, one, 0),
        find(registers, two, 0),
    ) else {
        return Err(missing("resource"));
    };
    let (f1, f2) = (front[f1][1], front[f2][1]);
    let (mut r1, mut r2) = (registers[u1][1], registers[u2][1]);
    let vgprs = |rsrc1: u32| ((rsrc1 & 0x3f) + 1) * 4;
    let (front_total, back_total) = (vgprs(f1) + (f2 >> 28) * 8, vgprs(r1) + (r2 >> 28) * 8);
    let most = front_total.max(back_total);
    let shared = match vgprs(f1).max(vgprs(r1)) >= most {
        true => 0,
        false => (most - front_total.min(back_total) + 7) / 64,
    };
    r2 = r2 & 0x0fff_ffff | (shared & 0xf) << 28;
    r1 = larger(r1, f1, 0, 0x3f);
    if kind.geometry {
        r1 = larger(r1, f1, 29, 3);
        r2 = larger(r2, f2, 16, 3);
        r2 = r2 & !0x0004_0000 | f2 & 0x0004_0000;
    } else {
        r1 = larger(r1, f1, 28, 3);
    }
    r2 = r2 & 0xf7ff_ffc1 | f2 & 0x0800_003e;
    registers[u1][1] = r1;
    registers[u2][1] = r2;
    let low = find(registers, kind.program, 0);
    let Some(low) = low.filter(|at| {
        registers
            .get(at + 1)
            .is_some_and(|next| next[0] == kind.program + 1)
    }) else {
        return Err(missing("program address"));
    };
    registers[low][1] = (code >> 8) as u32;
    registers[low + 1][1] = registers[low + 1][1] & 0xffff_ff00 | (code >> 40) as u32 & 0xff;
    Ok(())
}
