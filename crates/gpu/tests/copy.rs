//! Slice 2 on the GPU: the hand-written GCN copy pair, through our decoder, IR and SPIR-V
//! backend, draws a texture to a target on Vulkan physical device 1. Opt-in: `PSXRS_VULKAN=1`.

use std::time::Instant;

use gpu::{CopyRequest, Error, execute_copy};
use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

/// docs/waves/X7.md "Slice 2 shaders", as `llvm-mc -arch=amdgcn -mcpu=bonaire` encodes them.
const VERTEX: [u32; 17] = [
    0x3602_0081,
    0x2c04_0081,
    0x7e02_0d01,
    0x7e04_0d02,
    0x1002_02f4,
    0x1004_04f4,
    0xd282_0003,
    0x03cd_e901,
    0xd282_0004,
    0x03cd_e902,
    0x7e0a_0280,
    0x7e0c_02f2,
    0xf800_08cf,
    0x0605_0403,
    0xf800_020f,
    0x0605_0201,
    0xbf81_0000,
];
const PIXEL: [u32; 10] = [
    0xbefc_030c,
    0xc808_0000,
    0xc809_0001,
    0xc80c_0100,
    0xc80d_0101,
    0xf080_0f00,
    0x0040_0002,
    0xf800_180f,
    0x0302_0100,
    0xbf81_0000,
];
/// A 2D T# (type 9 in word 3) in user SGPRs 0-7 and an S# in 8-11.
const USER_DATA: [u32; 12] = [0, 0, 0, 0x9000_0000, 0, 0, 0, 0, 0, 0, 0, 0];
const PERSPECTIVE_CENTER: u32 = 1 << 1;
const SIZE: u32 = 8;

fn binary(stage: ShaderStage, words: &[u32]) -> ShaderBinary {
    ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::graphics(USER_DATA.to_vec(), PERSPECTIVE_CENTER),
    }
}

/// 64 texels, no two alike, no channel constant across the image.
fn texels() -> Vec<u8> {
    (0..SIZE * SIZE)
        .flat_map(|index| {
            let (x, y) = (index % SIZE, index / SIZE);
            [
                (x * 36) as u8,
                (y * 36) as u8,
                (255 - index * 4) as u8,
                (128 + index) as u8,
            ]
        })
        .collect()
}

#[test]
fn request_with_the_wrong_texel_count_is_refused_before_any_device_exists() {
    let request = CopyRequest {
        vertex: &[],
        pixel: &[],
        image_binding: 0,
        sampler_binding: 1,
        width: SIZE,
        height: SIZE,
        texels: &[0; 12],
    };
    let error = execute_copy(request).expect_err("12 bytes is not an 8 x 8 RGBA8 texture");
    assert!(matches!(error, Error::Request(_)), "{error}");
    assert!(error.to_string().contains("needs 256 bytes, 12 were given"));
}

#[test]
fn copy_pair_reproduces_the_texture_on_physical_device_one_when_enabled()
-> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("PSXRS_VULKAN").as_deref() != Ok("1") {
        return Ok(());
    }
    let vertex = compile(&binary(ShaderStage::Vertex, &VERTEX))?;
    let pixel = compile(&binary(ShaderStage::Pixel, &PIXEL))?;
    let texels = texels();
    let started = Instant::now();
    let report = execute_copy(CopyRequest {
        vertex: &vertex.spirv,
        pixel: &pixel.spirv,
        image_binding: pixel.resources.images[0].binding,
        sampler_binding: pixel.resources.samplers[0].binding,
        width: SIZE,
        height: SIZE,
        texels: &texels,
    })?;
    // The index is the PSXRS_GPU_BUS card's, whichever that is (device_selection.rs).
    let differing = report
        .pixels
        .chunks(4)
        .zip(texels.chunks(4))
        .filter(|(drawn, source)| drawn != source)
        .count();
    println!(
        "device={} driver={} draw_ms={:.3} total_ms={:.3} texels={} differing={differing}",
        report.device_name,
        report.driver_version,
        report.draw_time.as_secs_f64() * 1000.0,
        started.elapsed().as_secs_f64() * 1000.0,
        texels.len() / 4,
    );
    assert_eq!(
        report.pixels, texels,
        "the target must equal the texture byte for byte"
    );
    Ok(())
}
