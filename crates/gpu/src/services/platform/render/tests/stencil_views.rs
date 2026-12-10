//! The aspect a texture over a drawn target shows: a T# at a depth target's stencil base shows
//! its stencil aspect (docs/16 §5.2), one at the target's own address the depth plane alone.

use ash::vk;

use super::shown_aspect;
use crate::model::descriptors::Texture;

const Z: u64 = 0x8_6b21_8000;
const PLANE: u64 = 0x8_6bb1_8000;

/// A 1920 x 1080 2D T# at `address` of data format `data` and number format 4 (UINT), as
/// First Light's lighting kernel reads the plane (binding 14, docs/16 §5.2).
fn texture(address: u64, data: u32) -> Texture {
    Texture::from_words([
        (address >> 8) as u32,
        (address >> 40) as u32 | data << 20 | 4 << 26,
        1919 | 1079 << 14,
        9 << 28,
        0,
        0,
        0,
        0,
    ])
}

const DEPTH_STENCIL: vk::ImageAspectFlags = vk::ImageAspectFlags::from_raw(
    vk::ImageAspectFlags::DEPTH.as_raw() | vk::ImageAspectFlags::STENCIL.as_raw(),
);

#[test]
fn a_t_sharp_at_the_stencil_base_binds_the_stencil_aspect() {
    assert_eq!(texture(PLANE, 1).address, PLANE);
    let shown = shown_aspect(DEPTH_STENCIL, Z, &texture(PLANE, 1)).expect("the plane");
    assert_eq!(shown, vk::ImageAspectFlags::STENCIL);
    let shown = shown_aspect(DEPTH_STENCIL, Z, &texture(Z, 4)).expect("the depth");
    assert_eq!(
        shown,
        vk::ImageAspectFlags::DEPTH,
        "the depth plane alone, as before"
    );
    let color = vk::ImageAspectFlags::COLOR;
    assert_eq!(
        shown_aspect(color, Z, &texture(Z, 4)).expect("a colour"),
        color
    );
}

#[test]
fn only_a_depth_stencil_target_shows_its_plane() {
    // A target with no stencil plane shows itself whatever the T#'s address says (kept
    // tables and tests bind T#s whose address is not the target's).
    let depth = vk::ImageAspectFlags::DEPTH;
    let shown = shown_aspect(depth, Z, &texture(PLANE, 1)).expect("the depth");
    assert_eq!(shown, depth);
    let color = vk::ImageAspectFlags::COLOR;
    let shown = shown_aspect(color, Z, &texture(0, 10)).expect("a colour");
    assert_eq!(shown, color);
    // A 32-bit T# at the plane would read another layout than a byte a texel.
    assert!(shown_aspect(DEPTH_STENCIL, Z, &texture(PLANE, 4)).is_err());
}

/// A dispatch's program: loads the texel at (0, 0) of the T# in `s[0:7]` as unsigned
/// integers, and stores each channel over 255 through the UNORM T# in `s[8:15]`, so the
/// stored target holds the four bytes the load found.
fn load_and_store() -> Vec<u8> {
    let mut code = vec![
        0x7e08_0280, // v_mov_b32 v4, 0
        0x7e0a_0280, // v_mov_b32 v5, 0
        0xf000_0f00, // image_load v[0:3], v[4:5], s[0:7] dmask:0xf
        0x0000_0004,
        0xbf8c_0f70, // s_waitcnt vmcnt(0)
    ];
    for channel in 0..4u32 {
        // v_cvt_f32_u32 vN, vN; v_mul_f32 vN, 1 / 255, vN
        code.push(0x7e00_0d00 | channel << 17 | channel);
        code.extend([0x1000_00ff | channel << 17 | channel << 9, 0x3b80_8081]);
    }
    // image_store v[0:3], v[4:5], s[8:15] dmask:0xf; s_endpgm
    code.extend([0xf020_0f00, 0x0002_0004, 0xbf81_0000]);
    code.iter().flat_map(|word| word.to_le_bytes()).collect()
}

/// A SIDE-square 2D T# at `address` of this data and number format, channels in order.
fn square(address: u64, (data, number): (u32, u32), side: u32) -> [u32; 8] {
    [
        (address >> 8) as u32,
        (address >> 40) as u32 | data << 20 | number << 26,
        (side - 1) | (side - 1) << 14,
        0xfac | 9 << 28,
        (side - 1) << 13,
        0,
        0,
        0,
    ]
}

/// Opt-in (`PSXRS_VULKAN=1`): a draw clears a depth target's stencil to 59 (First Light's
/// head draws' reference); a dispatch then loads a T# at the plane's address through the
/// stencil view, as the lighting kernel does (`a2fcc356` binding 14), and stores what it read.
/// The stencil byte arrives as the texel's first channel: Vulkan's stencil aspect, which
/// MoltenVK shows through a Metal stencil view. Run with the validation layer.
#[test]
fn a_dispatch_reads_the_drawn_stencil_through_the_plane() {
    use super::super::requests::{AT, SIDE, device, draw};
    use crate::services::platform::{Compute, DispatchImage, DispatchRun};
    use crate::services::renderer::request::{DepthSpec, StoredKey, TargetSpec, TextureView};
    use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, TexelNumber};
    let (depth, plane) = (0x10_0000, 0x20_0000);
    let plane_words = square(plane, (1, 4), SIDE);
    let user = [plane_words, square(AT, (10, 0), SIDE)].concat();
    let compile = |numbers: Vec<(u32, TexelNumber)>| {
        let mut registers = ShaderRegisters::compute(user.clone());
        registers.texel_numbers = numbers;
        shader::compile_dispatch(&ShaderBinary {
            generation: Generation::Gfx7,
            stage: ShaderStage::Compute,
            code: load_and_store(),
            registers,
        })
        .expect("a module")
    };
    let images = compile(Vec::new()).resources().images.clone();
    let [read, stored] = [0, 1].map(|at| images[at].binding);
    let module = compile(vec![(read, TexelNumber::Unsigned)]);
    // One thread's fixed texel: nothing for a dispatch's check to bound, so its words run as
    // they are.
    let spirv = module.words_to_validate();
    let Some(mut device) = device() else { return };
    let mut first = draw((AT, SIDE), [0.0; 4], SIDE);
    first.depth = Some(DepthSpec {
        clear: Some(0.5),
        stencil_clear: Some(59),
        stencil_plane: Some(plane),
        ..DepthSpec::new(TargetSpec {
            address: depth,
            width: SIDE,
            height: SIDE,
            format: vk::Format::D32_SFLOAT_S8_UINT,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        })
    });
    device.draw(&first).expect("the stencil drawn");
    let image = |binding, (address, format), words: [u32; 8], stored| DispatchImage {
        binding,
        element: 0,
        key: StoredKey {
            address,
            format,
            extent: vk::Extent3D {
                width: SIDE,
                height: SIDE,
                depth: 1,
            },
            volume: false,
            line: false,
            levels: 1,
            layers: 1,
        },
        view: TextureView {
            kind: vk::ImageViewType::TYPE_2D,
            channels: vk::ComponentMapping::default(),
            levels: (0, 1),
            layers: (0, 1),
        },
        stored,
        read: false,
        atomic: false,
        target: Some(Texture::from_words(words)),
        texels: None,
    };
    // The plane's T# binds the depth target, keyed at the target's address
    // (`compute_wave_images::bound`).
    let images = [
        image(read, (depth, vk::Format::R8_UINT), plane_words, false),
        image(
            stored,
            (AT, vk::Format::R8G8B8A8_UNORM),
            user[8..].try_into().unwrap_or_default(),
            true,
        ),
    ];
    let mut compute = Compute::create(device.context.clone()).expect("compute");
    let run = DispatchRun {
        spirv,
        bindings: &[],
        memories: &[],
        groups: [1, 1, 1],
        samplers: &[],
        arrays: &[],
    };
    device
        .dispatch(&mut compute, run, &images)
        .expect("the dispatch");
    let found = device.read_target(AT, SIDE, SIDE).expect("read");
    let texels = found.expect("a target");
    let first = texels.as_chunks::<4>().0[0];
    assert_eq!(first[0], 59, "the stencil byte in x, not zero: {first:?}");
}
