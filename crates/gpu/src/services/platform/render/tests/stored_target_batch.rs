#![allow(clippy::expect_used)]

//! A draw whose pixel program stores to a render target is recorded with its batch like any
//! draw, not drawn alone (docs/waves/FLWIN-BACK.md): its store lands in the target, the draws
//! after it in the same batch run after it, and nothing is finished until the batch is.
//! Opt-in (`PSXRS_VULKAN=1`); run with the validation layer.

use shader::{Generation, ImageShape, ShaderBinary, ShaderRegisters, ShaderStage};

use super::super::super::requests::{AT, RED, SIDE, device, draw};
use crate::model::descriptors::Texture;
use crate::services::renderer::request::{Bound, DrawRequest, StageRequest, StoredImageSpec};
use crate::services::renderer::textures::{shaped, stored_key};

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
/// A second target, drawn after the store in the same batch.
const OTHER: u64 = AT + 0x10_0000;
/// The pixel stage's descriptor set (`layouts.rs`: the vertex stage's is the first).
const PIXEL_SET: u32 = 1;

/// The 8_8_8_8 UNORM T# of the square target at `AT`.
fn texture() -> Texture {
    Texture::from_words(words())
}

fn words() -> [u32; 8] {
    [
        (AT >> 8) as u32,
        (AT >> 40) as u32 | 10 << 20,
        (SIDE - 1) | (SIDE - 1) << 14,
        0xfac | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ]
}

/// A pixel program that exports nothing and stores green to texel (0, 0) of the T# in
/// s[0:7], as First Light's 480x270 pass stores to its target; its module and the image's
/// binding.
fn program() -> (Vec<u32>, u32) {
    // exp null, done, valid mask
    let mut code = vec![0xf800_1890, 0];
    for (register, value) in (0..).zip(GREEN) {
        // v_mov_b32 v0 to v3, literal
        code.extend([0x7e00_02ff | register << 17, value.to_bits()]);
    }
    // v_mov_b32 v4, 0; v_mov_b32 v5, 0; image_store v[0:3], v[4:5], s[0:7] dmask:0xf unorm
    code.extend([
        0x7e08_0280,
        0x7e0a_0280,
        0xf020_1f00,
        0x0000_0004,
        0xbf81_0000,
    ]);
    let compiled = shader::compile(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Pixel,
        code: code.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics(words().to_vec(), 2),
    })
    .expect("the storing program compiles");
    let image = (compiled.resources.images.iter()).find(|it| it.stored);
    let binding = image.expect("a stored image").binding;
    (in_set(&compiled.spirv, PIXEL_SET), binding)
}

/// The module with every resource in descriptor set `set`, as the renderer links a pixel
/// module (`formats::spirv::relink`, which `tests/services` does not compile): each
/// `OpDecorate` (71) of `DescriptorSet` (34) gets the new number.
fn in_set(spirv: &[u32], set: u32) -> Vec<u32> {
    let mut words = spirv.to_vec();
    let mut at = 5;
    while let Some(&head) = words.get(at) {
        let (count, opcode) = ((head >> 16) as usize, head & 0xffff);
        if opcode == 71 && count == 4 && words.get(at + 2) == Some(&34) {
            words[at + 3] = set;
        }
        at += count.max(1);
    }
    words
}

/// A draw that writes no colour and stores to the target at `AT` (`Bound::StorageImage`,
/// as `bound_texture::stored_image` makes it for a target's address).
fn storing() -> DrawRequest {
    let texture = texture();
    let (key, view) = shaped(&texture, ImageShape::Plane, (false, false)).expect("its key");
    let (stored, _) = stored_key(&texture, ImageShape::Plane, (false, false)).expect("stored");
    let spec = StoredImageSpec {
        key,
        view,
        stored,
        texture,
        bytes: Vec::new(),
        target: true,
    };
    let (spirv, binding) = program();
    let mut request = draw((AT, SIDE), GREEN, SIDE);
    request.colors.clear();
    request.pixel = Some(StageRequest {
        spirv: spirv.into(),
        bound: vec![(binding, Bound::StorageImage(spec))],
        trace: None,
    });
    assert!(
        !request.writes_back(),
        "a store to a target writes nothing back"
    );
    request
}

#[test]
fn a_store_to_a_render_target_is_recorded_with_its_batch_and_lands() {
    let Some(mut device) = device() else { return };
    device
        .draw(&draw((AT, SIDE), RED, SIDE))
        .expect("the red target");
    let ended = device.batch.ended.len();
    device
        .record_overlapped(&storing())
        .expect("the store is recorded");
    let after = draw((OTHER, SIDE), BLUE, SIDE);
    device.record_overlapped(&after).expect("a draw after it");
    assert_eq!(
        device.batch.ended.len(),
        ended,
        "nothing finished: the store is not alone"
    );
    let texels = device
        .read_target(AT, 2, 1)
        .expect("read")
        .expect("the target");
    assert_eq!(
        &texels[..4],
        &[0, 255, 0, 255],
        "the store landed at (0, 0)"
    );
    assert_eq!(
        &texels[4..8],
        &[255, 0, 0, 255],
        "the rest is the red draw's"
    );
    assert_eq!(
        device.batch.ended.last(),
        Some(&2),
        "one batch held both draws"
    );
    let other = device
        .read_target(OTHER, 1, 1)
        .expect("read")
        .expect("the other");
    assert_eq!(&other[..4], &[0, 0, 255, 255]);
}
