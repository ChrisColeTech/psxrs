//! A pixel draw on the device that picks a T# per lane from a bindless table in a waterfall
//! loop, as GTA VI's pixel programs do (docs/waves/RDNA.md batch 15): each pixel takes entry
//! `x & 3` of a table of three 1x1 textures, so the fourth column reads past the table, which
//! the console reads as a T# of zeros: 0. The table is kept on the device as a set of one
//! array of four (the null descriptor last); a second draw changes entry 1 to zeros, and only
//! that element is written; a third makes entry 0 the target the second drew and entry 2 its
//! own target, sampled in the feedback-loop layout while drawn into (the validation layer
//! must stay silent). Opt-in: `PSXRS_VULKAN=1` (and `PSXRS_GPU_BUS`). `llvm-mc -mcpu=gfx1013`
//! assembled the words.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

mod constants;
#[path = "support/gfx10_device.rs"]
mod gfx10_device;
#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/perspective.rs"]
mod perspective;
mod services;

use ash::vk::{
    BorderColor, ComponentMapping, Filter, Format, ImageViewType, PrimitiveTopology,
    SamplerAddressMode, SamplerMipmapMode,
};
use gfx10_device::{Device, Draw, enabled, user_words};
use gpu::model;
use gpu::model::descriptors::Texture;
use perspective::PERSPECTIVE;
use services::renderer::request::{
    Bound, SamplerSpec, TableChange, TableEntry, TableKey, TableKind, TableUse, TextureBytes,
    TextureKey, TextureSpec, TextureView,
};
use shader::{CompiledShader, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

const WIDTH: u32 = 16;
const HEIGHT: u32 = 8;
/// The perspective-center weights (v0, v1) and position x (v2).
const INPUTS: u32 = 1 << 1 | 1 << 8;
/// The table's T#s.
const ENTRIES: u32 = 3;

const PIXEL: [u32; 23] = [
    0x7e0a_0f02, // v_cvt_u32_f32 v5, v2
    0x360a_0a83, // v_and_b32 v5, 3, v5
    0x7e14_02f0, // v_mov_b32 v10, 0.5
    0x7e16_02f0, // v_mov_b32 v11, 0.5
    0xbeac_047e, // s_mov_b64 s[44:45], exec
    0x7e44_0505, // v_readfirstlane_b32 s34, v5
    0x7d84_0a22, // v_cmp_eq_u32 vcc, s34, v5
    0xbeaa_246a, // s_and_saveexec_b64 s[42:43], vcc
    0x8f22_8522, // s_lshl_b32 s34, s34, 5
    0xf42c_0500, // s_buffer_load_dwordx8 s[20:27], s[0:3], s34
    0x4400_0000,
    0xbf8c_c07f, // s_waitcnt lgkmcnt(0)
    0xf09c_0f08, // image_sample_lz v[6:9], v[10:11], s[20:27], s[4:7] dmask:0xf dim:2D
    0x0025_060a,
    0x8afe_6a2a, // s_andn2_b64 exec, s[42:43], vcc
    0xbf89_fff5, // s_cbranch_execnz to the v_readfirstlane_b32
    0xbefe_042c, // s_mov_b64 exec, s[44:45]
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0x7e00_0306, // v_mov_b32 v0, v6
    0xf800_1801, // exp mrt0, v0, off, off, off done vm
    0x0000_0000,
    0xbf81_0000, // s_endpgm
    0xbf81_0000, // s_endpgm
];

fn translated(stage: ShaderStage, words: &[u32], registers: ShaderRegisters) -> CompiledShader {
    let binary = ShaderBinary {
        generation: Generation::Gfx10,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    compile(&binary).unwrap_or_else(|error| panic!("{error}"))
}

/// Entry `entry`: one RGBA8 texel whose red is `40 (entry + 1)`.
fn texture(entry: u32) -> TextureSpec {
    let third = 0xfac | 8 << 20 | 9 << 28;
    let words = [0x6000, 10 << 20, 0, third, 63 << 13, 0, 0, 0];
    let surface = Texture::from_words(words).surface().expect("a surface");
    let layout = surface.layout().expect("a layout");
    let mut bytes = vec![0; layout.bytes as usize];
    let start = layout.levels[0].offset as usize;
    bytes[start..start + 4].copy_from_slice(&[(40 * (entry + 1)) as u8, 0, 0, 255]);
    TextureSpec {
        key: TextureKey {
            address: 0x60_0000 + 0x1000 * u64::from(entry),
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
    }
}

#[test]
fn a_t_sharp_picked_per_lane_from_a_bindless_table_in_a_pixel_draw() {
    if !enabled() {
        println!("skipped: set PSXRS_VULKAN=1");
        return;
    }
    let vertex = translated(
        ShaderStage::Vertex,
        &PERSPECTIVE,
        ShaderRegisters::graphics(Vec::new(), 0),
    );
    // The table's raw V# (s[0:3]): 96 bytes, three T#s. The S# (s[4:7]) is bound as made.
    let user_data = [0x70_0000, 0, ENTRIES * 32, 3 << 28, 0, 0, 0, 0];
    let mut registers = ShaderRegisters::graphics(user_data.to_vec(), INPUTS);
    registers.color_formats = 1;
    registers.wave_size = 64;
    (registers.target_layers, registers.per_sample) = (Some(1), Some(false));
    registers.assume_2d_images = true;
    let pixel = translated(ShaderStage::Pixel, &PIXEL, registers);
    let resources = &pixel.resources;
    let [table] = resources.table_images.as_slice() else {
        panic!("{resources:?}");
    };
    let key = TableKey {
        address: 0x70_0000,
        entries: ENTRIES,
        kind: TableKind::Images(table.shape),
    };
    // The first use brings every entry; the second, entry 1 now zeros.
    let first: Vec<_> = (0..ENTRIES)
        .map(|element| TableChange {
            element,
            words: [element + 1, 0, 0, 0, 0, 0, 0, 0],
            entry: TableEntry::New(std::sync::Arc::new(texture(element))),
        })
        .collect();
    let second = vec![TableChange {
        element: 1,
        words: [0; 8],
        entry: TableEntry::Null,
    }];
    let mut device = Device::create();
    println!("{}", device.name);
    let mut uses = [first, second].into_iter();
    for step in 0..3 {
        // The third: entry 0 the target the second drew, entry 2 the draw's own target,
        // which it samples in the feedback-loop layout while drawing into it.
        let own = device.next_target();
        let changes = uses.next().unwrap_or_else(|| {
            let target = |element, address| TableChange {
                element,
                words: [9, element, 0, 0, 0, 0, 0, 0],
                entry: TableEntry::Target(address, target_texture(address)),
            };
            vec![target(0, own - 0x1000), target(2, own)]
        });
        let used = TableUse {
            key,
            step: step as u64,
            stamp: None,
            targets: 0,
            changes,
        };
        let mut bindings = user_words(&pixel, &user_data);
        bindings.push((table.binding, Bound::Table(used)));
        bindings.push((resources.samplers[0].binding, Bound::Sampler(sampler())));
        let texels = device.draw(Draw {
            vertex: &vertex,
            vertex_bindings: Vec::new(),
            pixel: &pixel,
            pixel_bindings: bindings,
            format: Format::R32_SFLOAT,
            size: (WIDTH, HEIGHT),
            topology: PrimitiveTopology::TRIANGLE_LIST,
            vertices: (0, 3),
            indices: &[],
        });
        let zeros = |entry: u32| entry >= ENTRIES || (step >= 1 && entry == 1);
        let mut wrong = 0;
        for (index, bits) in texels.iter().enumerate() {
            let entry = (index as u32 % WIDTH) & 3;
            let wanted = match zeros(entry) {
                // The second draw wrote entry 0's 40 at the texel sampled, (8, 4).
                false if step == 2 => 40.0 / 255.0,
                false => (40 * (entry + 1)) as f32 / 255.0,
                true => 0.0,
            };
            let found = f32::from_bits(*bits);
            // The draw's own target, read while it is written: either value.
            let racing = step == 2 && entry == 2 && (found == 0.0 || found == wanted);
            if (found - wanted).abs() > 1e-6 && !racing {
                wrong += 1;
                println!("pixel {index}: {found}, not {wanted}");
            }
        }
        println!("use {step}: {} pixels, {wrong} wrong", texels.len());
        assert_eq!(wrong, 0);
    }
}

/// A T# that is a 16 x 8 `R32_SFLOAT` target at `address`, as `resource_textures` brings it.
fn target_texture(address: u64) -> Texture {
    Texture {
        address,
        width: WIDTH,
        height: HEIGHT,
        pitch: WIDTH,
        data_format: 4,
        number_format: 7,
        channels: [4, 5, 6, 7],
        base_level: 0,
        last_level: 0,
        levels: 1,
        least_level: 0,
        tile_mode: 0,
        padded: false,
        kind: 9,
        depth: 1,
        base_layer: 0,
        last_layer: 0,
        neo: false,
    }
}

fn sampler() -> SamplerSpec {
    SamplerSpec {
        magnify: Filter::NEAREST,
        minify: Filter::NEAREST,
        mip: SamplerMipmapMode::NEAREST,
        address: [SamplerAddressMode::CLAMP_TO_EDGE; 3],
        levels: [0.0, 0.25],
        bias: 0.0,
        anisotropy: None,
        border: BorderColor::FLOAT_TRANSPARENT_BLACK,
    }
}
