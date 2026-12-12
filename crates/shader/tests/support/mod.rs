#![allow(dead_code)]

pub mod compute_dumps;
pub mod cut_programs;
pub mod dispatch;
pub mod dumps;
pub mod lane_programs;
pub mod program_cache;
pub mod wave_binary64;
pub mod wave_images;
pub mod wave_programs;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage};

/// The slice-2 vertex shader (docs/waves/X7.md), bytes as `llvm-mc -mcpu=bonaire` encodes it.
pub const COPY_VERTEX: [u32; 16] = [
    0x3602_0081, // v_and_b32 v1, 1, v0
    0x2c04_0081, // v_lshrrev_b32 v2, 1, v0
    0x7e02_0d01, // v_cvt_f32_u32 v1, v1
    0x7e04_0d02, // v_cvt_f32_u32 v2, v2
    0x1002_02f4, // v_mul_f32 v1, 2.0, v1
    0x1004_04f4, // v_mul_f32 v2, 2.0, v2
    0xd282_0003, // v_mad_f32 v3, v1, 2.0, -1.0
    0x03cd_e901,
    0xd282_0004, // v_mad_f32 v4, v2, 2.0, -1.0
    0x03cd_e902,
    0x7e0a_0280, // v_mov_b32 v5, 0
    0x7e0c_02f2, // v_mov_b32 v6, 1.0
    0xf800_08cf, // exp pos0 v3, v4, v5, v6 done
    0x0605_0403,
    0xf800_020f, // exp param0 v1, v2, v5, v6
    0x0605_0201,
];

/// The slice-2 pixel shader: T# in user SGPRs 0-7, S# in 8-11.
pub const COPY_PIXEL: [u32; 10] = [
    0xbefc_030c, // s_mov_b32 m0, s12
    0xc808_0000, // v_interp_p1_f32 v2, v0, attr0.x
    0xc809_0001, // v_interp_p2_f32 v2, v1, attr0.x
    0xc80c_0100, // v_interp_p1_f32 v3, v0, attr0.y
    0xc80d_0101, // v_interp_p2_f32 v3, v1, attr0.y
    0xf080_0f00, // image_sample v[0:3], v[2:3], s[0:7], s[8:11] dmask:0xf
    0x0040_0002,
    0xf800_180f, // exp mrt0 v0, v1, v2, v3 done vm
    0x0302_0100,
    0xbf81_0000, // s_endpgm
];

pub const S_ENDPGM: u32 = 0xbf81_0000;
/// `SPI_PS_INPUT_ENA` with only the perspective-center barycentrics.
pub const PERSPECTIVE_CENTER: u32 = 1 << 1;
/// Twelve user-data words: a 2D T# (type 9 in word 3) and an S#.
pub const COPY_USER_DATA: [u32; 12] = [0, 0, 0, 0x9000_0000, 0, 0, 0, 0, 0, 0, 0, 0];

pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_le_bytes()).collect()
}

pub fn binary(stage: ShaderStage, words: &[u32]) -> ShaderBinary {
    ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: bytes(words),
        registers: ShaderRegisters::graphics(COPY_USER_DATA.to_vec(), PERSPECTIVE_CENTER),
    }
}

pub fn copy_vertex() -> ShaderBinary {
    let mut words = COPY_VERTEX.to_vec();
    words.push(S_ENDPGM);
    binary(ShaderStage::Vertex, &words)
}

pub fn copy_pixel() -> ShaderBinary {
    binary(ShaderStage::Pixel, &COPY_PIXEL)
}

/// Source operand numbers.
pub const fn v(register: u32) -> u32 {
    256 + register
}
pub const LITERAL: u32 = 255;

pub fn vop2(opcode: u32, destination: u32, source0: u32, source1: u32) -> u32 {
    (opcode - 256) << 25 | destination << 17 | source1 << 9 | source0
}

pub fn vop1(opcode: u32, destination: u32, source: u32) -> u32 {
    0x7e00_0000 | destination << 17 | (opcode - 384) << 9 | source
}

pub fn vop3(opcode: u32, destination: u32, sources: [u32; 3], flags: [u32; 2]) -> [u32; 2] {
    let [absolute, negate] = flags;
    [
        0xd000_0000 | opcode << 17 | absolute << 8 | destination,
        negate << 29 | sources[2] << 18 | sources[1] << 9 | sources[0],
    ]
}

/// Scalar operand numbers.
pub const VCC: u32 = 106;
pub const EXEC: u32 = 126;
/// The inline integer constant `value` (0..=64).
pub const fn int(value: u32) -> u32 {
    128 + value
}

pub fn sop2(opcode: u32, destination: u32, source0: u32, source1: u32) -> u32 {
    0x8000_0000 | opcode << 23 | destination << 16 | source1 << 8 | source0
}

pub fn sop1(opcode: u32, destination: u32, source: u32) -> u32 {
    0xbe80_0000 | destination << 16 | opcode << 8 | source
}

pub fn sopc(opcode: u32, source0: u32, source1: u32) -> u32 {
    0xbf00_0000 | opcode << 16 | source1 << 8 | source0
}

pub fn sopk(opcode: u32, destination: u32, immediate: u16) -> u32 {
    0xb000_0000 | opcode << 23 | destination << 16 | u32::from(immediate)
}

/// A SOPP instruction; for a branch the immediate is the dword distance past the next one.
pub fn sopp(opcode: u32, immediate: u16) -> u32 {
    0xbf80_0000 | opcode << 16 | u32::from(immediate)
}

/// A short-form compare into VCC: `source0 <op> v[source1]`.
pub fn vopc(opcode: u32, source0: u32, source1: u32) -> u32 {
    0x7c00_0000 | opcode << 17 | source1 << 9 | source0
}

/// `s_load_dword*` / `s_buffer_load_dword*` with an immediate dword offset; `base` is the
/// first SGPR of the pointer or V#.
pub fn smrd(opcode: u32, destination: u32, base: u32, dword: u32) -> u32 {
    0xc000_0000 | opcode << 22 | destination << 15 | (base / 2) << 9 | 1 << 8 | dword
}

/// MIMG flag bits of the first dword.
pub const MIMG_UNORM: u32 = 1 << 12;
pub const MIMG_DA: u32 = 1 << 14;

/// A MIMG instruction with its data in `v0` on, its address from `v[address]` on, the T# in
/// `s[0:7]` and the S# in `s[8:11]`.
pub fn mimg(opcode: u32, data_mask: u32, flags: u32, address: u32) -> [u32; 2] {
    [
        0xf000_0000 | opcode << 18 | flags | data_mask << 8,
        2 << 21 | address,
    ]
}

/// `exp param0 vN, vN, vN, vN` with only channel x enabled.
pub fn export_x(register: u32) -> [u32; 2] {
    [0xf800_0201, register * 0x0101_0101]
}

fn validator() -> Option<PathBuf> {
    if let Some(path) = std::env::var_os("PSXRS_SPIRV_VAL") {
        return Some(path.into());
    }
    let projects = Path::new(env!("CARGO_MANIFEST_DIR")).ancestors().nth(3)?;
    let nxrs = projects.join("RecompLauncherEngine/build/tools/vksdk-x/Bin/spirv-val.exe");
    nxrs.is_file().then_some(nxrs)
}

static MODULES: AtomicU32 = AtomicU32::new(0);

/// Runs `spirv-val --target-env vulkan1.3` on a module: `None` when no validator is installed,
/// otherwise its verdict with the validator's message on failure.
pub fn validate(words: &[u32]) -> Option<Result<(), String>> {
    let validator = validator()?;
    let serial = MODULES.fetch_add(1, Ordering::Relaxed);
    let name = format!("psxrs-x7-{}-{serial}.spv", std::process::id());
    let path = std::env::temp_dir().join(name);
    std::fs::write(&path, bytes(words)).expect("write module");
    let output = Command::new(validator)
        .args(["--target-env", "vulkan1.3"])
        .arg(&path)
        .output()
        .expect("run spirv-val");
    let _ = std::fs::remove_file(&path);
    Some(if output.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&output.stderr).into_owned())
    })
}

/// Asserts a module validates. Returns false when no validator is installed, so a caller can
/// tell "validated" from "skipped".
pub fn spirv_val(words: &[u32]) -> bool {
    match validate(words) {
        None => false,
        Some(Ok(())) => true,
        Some(Err(message)) => panic!("spirv-val failed: {message}"),
    }
}
