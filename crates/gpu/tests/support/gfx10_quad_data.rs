//! The made-up memory of a textured quad for `sprite`, its texture, and the pixels it gives.

use ash::vk::{
    ComponentMapping, Filter, Format, ImageViewType, SamplerAddressMode, SamplerMipmapMode,
};
use gpu::model::descriptors::Texture;
use shader::CompiledShader;

use crate::gfx10_bindings::Memory;
use crate::gfx10_device::Bindings;
use crate::gfx10_support::{half_to_float, half_toward_zero};
use crate::services::renderer::request::{
    Bound, SamplerSpec, TextureBytes, TextureKey, TextureSpec, TextureView,
};

pub const WIDTH: u32 = 16;
pub const HEIGHT: u32 = 10;
/// The quad's pixels: columns 4 to 11 and rows 2 to 7. Each texel covers two by two of them.
const LEFT: u32 = 4;
const TOP: u32 = 2;
const COLUMNS: u32 = 4;
const ROWS: u32 = 3;

pub const CONSTANTS: u64 = 0x1_0000_4000;
const BUFFERS: u64 = 0x2_0000_0000;
const ATTRIBUTES: u64 = 0x3_0000_0000;
/// Neither is a whole number of dwords, and neither is the vertices' stride.
const VERTICES: u64 = 0x4_0000_1002;
const COLORS: u64 = 0x5_0000_0041;
const STRIDE: usize = 18;
/// The vertex where the quad's four corners start, and the record of its colour.
pub const BASE: u32 = 5;
pub const COLOR_RECORD: u32 = 2;
/// The quad's colour, and the other records'.
const TINT: [u8; 4] = [217, 102, 153, 170];
const OTHER_TINT: [u8; 4] = [9, 250, 1, 80];
const CORNERS: [[u32; 2]; 4] = [[0, 0], [1, 0], [0, 1], [1, 1]];
/// The corners as two triangles.
pub const QUAD: [u16; 6] = [0, 1, 2, 2, 1, 3];

fn texel(column: u32, row: u32) -> [u8; 4] {
    [
        (40 + column * 60) as u8,
        (30 + row * 100) as u8,
        (250 - column * 35 - row * 20) as u8,
        (255 - row * 60) as u8,
    ]
}

/// An attribute word: the V#, components less one, format, offset, and the index it takes.
fn attribute(buffer: u32, components: u32, format: u32, offset: u32, instance: u32) -> u32 {
    buffer | (components - 1) << 5 | format << 7 | offset << 14 | instance << 26
}

fn v_sharp(address: u64, stride: usize, records: u32, word: u32) -> [u32; 4] {
    let high = (address >> 32) as u32 | (stride as u32) << 16;
    [address as u32, high, records, word]
}

/// The vertex program's user data: the constants' V#, the V# table, the attribute table, then
/// the first vertex and instance.
pub fn user_data(bases: [u32; 2]) -> Vec<u32> {
    let mut words = v_sharp(CONSTANTS, 16, 4, 0).to_vec();
    for table in [BUFFERS, ATTRIBUTES] {
        words.extend([table as u32, (table >> 32) as u32]);
    }
    words.extend(bases);
    words
}

/// One vertex: its position, then its texture coordinate. Those before the quad's corners
/// would cover the whole target.
fn vertex([x, y]: [u32; 2], quad: bool) -> Vec<u8> {
    let place = |corner: u32, first: u32, count: u32, size: u32| {
        (first + corner * count) as f32 / size as f32
    };
    let position = if quad {
        let (column, row) = (
            place(x, LEFT, 2 * COLUMNS, WIDTH),
            place(y, TOP, 2 * ROWS, HEIGHT),
        );
        [column, row, 0.25]
    } else {
        [x as f32 * 3.0 - 1.0, y as f32 * 3.0 - 1.0, 0.5]
    };
    let coordinates = [x, y].map(|coordinate| coordinate as u16 * u16::MAX);
    let position = position.iter().flat_map(|value| value.to_le_bytes());
    let coordinates = coordinates.iter().flat_map(|value| value.to_le_bytes());
    position.chain(coordinates).collect()
}

pub fn memory() -> Memory {
    let mut memory = Memory::default();
    // Clip x and y are 2x - 1 and 2y - 1. The columns come one after the other.
    let columns = [
        [2.0, 0.0, 0.0, 0.0],
        [0.0, 2.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [-1.0, -1.0, 0.0, 1.0_f32],
    ];
    let columns = columns.map(|column| column.map(f32::to_bits));
    memory.put_words(CONSTANTS, columns.as_flattened());
    // Buffer 3 is the vertices. Its own format and selects (8_UNORM, all zeros) must be
    // replaced by the attributes'. Buffer 7 is the colours, one per instance, in blue, green,
    // red and alpha order; its attribute word names no format, so these selects must be used.
    let vertices = v_sharp(VERTICES, STRIDE, BASE + 4, 1 << 12);
    let colors = v_sharp(COLORS, 4, 4, 1 << 28 | 56 << 12 | 0xf2e);
    memory.put_words(BUFFERS + 3 * 16, &vertices);
    memory.put_words(BUFFERS + 7 * 16, &colors);
    // Position as 32_32_32_FLOAT, texture coordinate as 16_16_UNORM, colour as 8_8_8_8_UNORM.
    let attributes = [
        attribute(3, 3, 74, 0, 0),
        attribute(3, 2, 23, 12, 0),
        attribute(7, 1, 0, 0, 1),
    ];
    memory.put_words(ATTRIBUTES, &attributes);
    let before = (0..BASE).map(|number| ([number % 2, number / 2 % 2], false));
    let corners = CORNERS.map(|corner| (corner, true));
    for (number, (corner, quad)) in (0..).zip(before.chain(corners)) {
        memory.put(VERTICES + number * STRIDE as u64, &vertex(corner, quad));
    }
    for record in 0..4 {
        let quad = record == COLOR_RECORD;
        let [r, g, b, a] = if quad { TINT } else { OTHER_TINT };
        memory.put(COLORS + 4 * u64::from(record), &[b, g, r, a]);
    }
    memory
}

/// The texture and the sampler where the pixel program reads them.
pub fn pixel_bindings(program: &CompiledShader) -> Bindings {
    // gpu only knows the PS4's texture words today: 8_8_8_8_UNORM, linear and aligned.
    let third = 0xfac | 8 << 20 | 9 << 28;
    let size = (COLUMNS - 1) | (ROWS - 1) << 14;
    let words = [0x6000, 10 << 20, size, third, 63 << 13, 0, 0, 0];
    let surface = Texture::from_words(words).surface().expect("a surface");
    let layout = surface.layout().expect("a layout");
    let mut bytes = vec![0; layout.bytes as usize];
    for (row, column) in (0..ROWS).flat_map(|row| (0..COLUMNS).map(move |column| (row, column))) {
        let place = surface.element_offset(&layout.levels[0], [column, row, 0], 0);
        let start = (layout.levels[0].offset + place) as usize;
        bytes[start..start + 4].copy_from_slice(&texel(column, row));
    }
    let texture = TextureSpec {
        key: TextureKey {
            address: 0x60_0000,
            swizzle: 0,
            surface,
            volume: false,
            line: false,
            format: Format::R8G8B8A8_UNORM,
            biased: None,
        },
        view: TextureView {
            kind: ImageViewType::TYPE_2D,
            channels: ComponentMapping::default(),
            levels: (0, 1),
            layers: (0, 1),
        },
        bytes: TextureBytes::New(bytes),
        stamp: None,
    };
    let sampler = SamplerSpec {
        magnify: Filter::NEAREST,
        minify: Filter::NEAREST,
        mip: SamplerMipmapMode::NEAREST,
        address: [SamplerAddressMode::CLAMP_TO_EDGE; 3],
        levels: [0.0, 0.25],
        bias: 0.0,
        anisotropy: None,
        border: ash::vk::BorderColor::FLOAT_TRANSPARENT_BLACK,
    };
    let resources = &program.resources;
    vec![
        (resources.images[0].binding, Bound::Texture(texture)),
        (resources.samplers[0].binding, Bound::Sampler(sampler)),
    ]
}

/// A channel of the quad: texel times colour, as the 16-bit float the program exports, as the
/// target stores it. No value here is near enough to a half to be rounded either way.
fn channel(texel: u8, tint: u8) -> u8 {
    let unit = |value: u8| f32::from(value) / 255.0;
    let half = half_toward_zero((unit(texel) * unit(tint)).to_bits());
    let scaled = half_to_float(half) * 255.0;
    assert!((scaled.fract() - 0.5).abs() > 0.01, "{texel} * {tint}");
    scaled.round() as u8
}

/// What the target must hold there.
pub fn expected(x: u32, y: u32) -> [u8; 4] {
    let (column, row) = (x.wrapping_sub(LEFT) / 2, y.wrapping_sub(TOP) / 2);
    if column >= COLUMNS || row >= ROWS {
        return [0; 4];
    }
    let texel = texel(column, row);
    std::array::from_fn(|index| channel(texel[index], TINT[index]))
}
