//! The images a pixel program reads only at the fragment's own pixel (`ImageResource::own_pixel`,
//! ISSREF item 6): texel loads at the window position converted to integers, at level 0.
//! Encodings are `llvm-mc -mcpu=bonaire` output.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use rspirv::spirv::Op;
use shader::{ShaderBinary, ShaderStage, compile};
use support::{PERSPECTIVE_CENTER, S_ENDPGM, mimg, v, vop1};

/// VOP1 opcodes in the VOP3 numbering `vop1` takes (384 on).
const V_MOV_B32: u32 = 385;
const V_CVT_U32_F32: u32 = 391;
const V_CVT_I32_F32: u32 = 392;
const IMAGE_LOAD: u32 = 0;
const IMAGE_SAMPLE: u32 = 32;
/// `SPI_PS_INPUT_ENA` position x and y (bits 8 and 9): `v2` and `v3` after the barycentrics.
const POSITION_XY: u32 = 1 << 8 | 1 << 9;
/// `exp mrt0 v0, v1, v2, v3 done vm`.
const EXPORT: [u32; 2] = [0xf800_180f, 0x0302_0100];

/// A pixel program: `prologue` on `v2`/`v3` (the position), then `read` into `v[0:3]` from
/// `v[2:3]`, exported to the first target.
fn pixel(prologue: &[u32], read: [u32; 2]) -> ShaderBinary {
    let mut words = prologue.to_vec();
    words.extend_from_slice(&read);
    words.extend_from_slice(&EXPORT);
    words.push(S_ENDPGM);
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.ps_input_enable = PERSPECTIVE_CENTER | POSITION_XY;
    binary
}

fn own_pixel(binary: &ShaderBinary) -> bool {
    let compiled = compile(binary).expect("compiles");
    let [image] = compiled.resources.images.as_slice() else {
        panic!("one image: {:?}", compiled.resources.images);
    };
    image.own_pixel
}

fn converted(opcode: u32) -> [u32; 2] {
    [vop1(opcode, 2, v(2)), vop1(opcode, 3, v(3))]
}

#[test]
fn a_load_at_the_converted_window_position_reads_the_own_pixel() {
    let load = mimg(IMAGE_LOAD, 0xf, 0, 2);
    assert!(own_pixel(&pixel(&converted(V_CVT_U32_F32), load)));
    assert!(own_pixel(&pixel(&converted(V_CVT_I32_F32), load)));
}

/// Read from attachment 1 (`ShaderRegisters::fetched`): a subpass input with that index, read
/// at the fragment, and no texel fetch; spirv-val accepts it.
#[test]
fn a_fetched_image_is_a_subpass_input_read_at_the_fragment() {
    let mut binary = pixel(&converted(V_CVT_U32_F32), mimg(IMAGE_LOAD, 0xf, 0, 2));
    let plain = compile(&binary).expect("compiles");
    let binding = plain.resources.images[0].binding;
    binary.registers.fetched = vec![(binding, 1)];
    let fetched = compile(&binary).expect("compiles");
    assert!(support::spirv_val(&fetched.spirv), "spirv-val is required");
    let ops = |module: &[u32], op: Op| {
        let mut offset = 5;
        let mut found = Vec::new();
        while offset < module.len() {
            let length = (module[offset] >> 16) as usize;
            if module[offset] as u16 == op as u16 {
                found.push(module[offset..offset + length].to_vec());
            }
            offset += length;
        }
        found
    };
    assert!(ops(&fetched.spirv, Op::ImageFetch).is_empty());
    assert_eq!(ops(&fetched.spirv, Op::ImageRead).len(), 1);
    // OpTypeImage result sampled-type Dim(SubpassData = 6) depth arrayed ms sampled(2) format
    let types = ops(&fetched.spirv, Op::TypeImage);
    assert!(types.iter().any(|it| it[3] == 6 && it[7] == 2), "{types:?}");
    // OpDecorate target InputAttachmentIndex(43) 1
    let decorations = ops(&fetched.spirv, Op::Decorate);
    assert!(decorations.iter().any(|it| it[2] == 43 && it[3] == 1));
    assert_eq!(ops(&plain.spirv, Op::ImageFetch).len(), 1);
}

#[test]
fn other_reads_of_the_image_are_not_the_own_pixel() {
    let load = mimg(IMAGE_LOAD, 0xf, 0, 2);
    // The position itself, not converted: a float bit pattern as coordinates.
    assert!(!own_pixel(&pixel(&[], load)));
    // x and y swapped.
    let swapped = [vop1(V_CVT_U32_F32, 4, v(3)), vop1(V_CVT_U32_F32, 3, v(2))];
    let moved = [swapped[0], swapped[1], vop1(V_MOV_B32, 2, v(4))];
    assert!(!own_pixel(&pixel(&moved, load)));
    // A filtered sample at the same place.
    let sample = mimg(IMAGE_SAMPLE, 0xf, 0, 2);
    assert!(!own_pixel(&pixel(&converted(V_CVT_U32_F32), sample)));
}
