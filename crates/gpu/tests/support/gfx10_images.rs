//! GTA VI's compute programs run on the device through the AGC submit call (`gfx10_title.rs`),
//! with T#s and S#s the tests make: the program read from the title, its dispatch, the T#
//! words, and a level's texels read out of guest memory as the T# lays them out.
#![allow(dead_code)]

use gpu::model::gfx10::descriptors::Image;

use crate::gfx10_support::title as programs;
use crate::title::Title;
use crate::words::{packet, shader};

/// Where the program's code goes.
pub const PROGRAM: u64 = 0x9000;
/// `COMPUTE_SHADER_EN` and `FORCE_START_AT_000`.
pub const INITIATOR: u32 = 0x9;
/// The initiator's `CS_W32_EN`: waves of 32.
pub const WAVE32: u32 = 1 << 15;
pub const R32_UINT: u32 = 20;
pub const R32_FLOAT: u32 = 22;
pub const TYPE_1D: u32 = 8;
pub const TYPE_2D: u32 = 9;
pub const TYPE_3D: u32 = 10;
pub const TYPE_1D_ARRAY: u32 = 12;
pub const TYPE_2D_ARRAY: u32 = 13;
/// `SW_4KB_S`.
pub const SW_4KB_S: u32 = 5;
pub const RGBA8_UNORM: u32 = 56;
pub const RGBA16_FLOAT: u32 = 71;
pub const RGBA32_FLOAT: u32 = 77;

/// A T#: red, green, blue and alpha selected.
#[derive(Clone, Copy, Debug)]
pub struct TSharp {
    pub address: u64,
    pub format: u32,
    pub kind: u32,
    /// Width, height, and a volume's depth or an array's layers.
    pub size: [u32; 3],
    pub swizzle: u32,
    /// The first and last level the T# shows.
    pub levels: (u32, u32),
    /// The last level the surface holds (word 5).
    pub max_mip: u32,
}

impl TSharp {
    pub fn new(address: u64, format: u32, kind: u32, size: [u32; 3]) -> Self {
        Self {
            address,
            format,
            kind,
            size,
            swizzle: SW_4KB_S,
            levels: (0, 0),
            max_mip: 0,
        }
    }

    /// With `count` levels, all shown.
    pub fn levels(self, count: u32) -> Self {
        Self {
            levels: (0, count - 1),
            max_mip: count - 1,
            ..self
        }
    }

    /// Showing `level` alone of the same surface.
    pub fn shown(self, level: u32) -> Self {
        Self {
            levels: (level, level),
            ..self
        }
    }

    pub fn words(&self) -> [u32; 8] {
        let [width, height, depth] = self.size.map(|it| it - 1);
        let selects = 4 | 5 << 3 | 6 << 6 | 7 << 9;
        let (base, last) = self.levels;
        [
            (self.address >> 8) as u32,
            (self.address >> 40) as u32 & 0xff | self.format << 20 | (width & 3) << 30,
            width >> 2 | height << 14,
            selects | base << 12 | last << 16 | self.swizzle << 20 | self.kind << 28,
            depth,
            self.max_mip << 4,
            0,
            0,
        ]
    }

    /// The texels of `level`, slice after slice as tight rows, out of the T#'s memory.
    pub fn read(&self, title: &Title, level: usize) -> Vec<u8> {
        let image = Image::from_words(self.words()).expect("the T#");
        let surface = image
            .in_memory()
            .expect("in memory")
            .surface()
            .expect("a surface");
        let layout = surface.layout().expect("its layout");
        let bytes = title.get(self.address, layout.bytes as usize);
        surface
            .read_level(&bytes, &layout.levels[level], 0)
            .expect("the level")
    }

    /// Puts `texels` (tight rows) into `level` of the T#'s memory.
    pub fn write(&self, title: &Title, level: usize, texels: &[u8]) {
        let image = Image::from_words(self.words()).expect("the T#");
        let surface = image
            .in_memory()
            .expect("in memory")
            .surface()
            .expect("a surface");
        let layout = surface.layout().expect("its layout");
        let mut bytes = title.get(self.address, layout.bytes as usize);
        let placed = &layout.levels[level];
        surface
            .write_level(&mut bytes, placed, 0, texels)
            .expect("the level");
        title.put(self.address, &bytes);
    }

    /// The bytes all its levels cover.
    pub fn bytes(&self) -> usize {
        let image = Image::from_words(self.words()).expect("the T#");
        let surface = image
            .in_memory()
            .expect("in memory")
            .surface()
            .expect("a surface");
        surface.layout().expect("its layout").bytes as usize
    }
}

/// A program's code, hash and registers.
pub type Program = (Vec<u32>, u32, Vec<(u32, u32)>);

/// The program's code, hash and registers, read from the title; `None` without the title.
pub fn program(name: &str) -> Option<Program> {
    let found = programs::programs(&programs::folder()?);
    let named = found.into_iter().find(|named| named.name == name);
    let program = named.unwrap_or_else(|| panic!("no {name}")).program;
    let code = program.code.as_chunks::<4>().0.iter();
    let code = code.map(|word| u32::from_le_bytes(*word)).collect();
    let registers = program.shader.shader.iter();
    let registers = registers.map(|it| (it.index, it.value)).collect();
    Some((code, program.hash, registers))
}

/// The program at `PROGRAM`, its user words, then `DISPATCH_DIRECT` of `groups`.
pub fn dispatch(hash: u32, registers: &[(u32, u32)], user: &[u32], groups: [u32; 3]) -> Vec<u32> {
    dispatch_waves(hash, registers, user, groups, INITIATOR)
}

/// As `dispatch`, with this initiator (`WAVE32` for a program of waves of 32).
pub fn dispatch_waves(
    hash: u32,
    registers: &[(u32, u32)],
    user: &[u32],
    groups: [u32; 3],
    initiator: u32,
) -> Vec<u32> {
    let mut packets = Vec::new();
    for &(index, value) in registers.iter().filter(|(index, _)| *index != 0x22a) {
        packets.push(shader(index, &[value]));
    }
    let program = [(PROGRAM >> 8) as u32, (PROGRAM >> 40) as u32];
    packets.push(shader(0x20c, &program));
    packets.push(shader(0x22a, &[hash]));
    packets.push(shader(0x240, user));
    packets.push(packet(0x15, &[groups[0], groups[1], groups[2], initiator]));
    packets.concat()
}

/// A copy of 16 bytes from `from` to `to`: a use of `from`'s memory, after which it holds
/// what a dispatch stored there.
pub fn copy(from: u64, to: u64) -> Vec<u32> {
    packet(
        0x50,
        &[
            0,
            from as u32,
            (from >> 32) as u32,
            to as u32,
            (to >> 32) as u32,
            16,
        ],
    )
}

pub fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|it| it.to_le_bytes()).collect()
}

pub fn floats(bytes: &[u8]) -> Vec<f32> {
    let words = bytes.as_chunks::<4>().0.iter();
    words.map(|it| f32::from_le_bytes(*it)).collect()
}

pub fn half(bytes: [u8; 2]) -> f32 {
    let bits = u16::from_le_bytes(bytes);
    let (sign, exponent, fraction) = (bits >> 15, i32::from(bits >> 10 & 0x1f), bits & 0x3ff);
    let magnitude = match exponent {
        0 => f32::from(fraction) * 2f32.powi(-24),
        31 => f32::NAN,
        _ => (1.0 + f32::from(fraction) / 1024.0) * 2f32.powi(exponent - 15),
    };
    if sign == 1 { -magnitude } else { magnitude }
}
