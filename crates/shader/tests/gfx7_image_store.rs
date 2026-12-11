//! gfx7's draw `image_store` (translate/images.rs): the data is the destination's registers and
//! the T# is the second source's descriptor. A gfx7 draw's pixel program may store: its image
//! resource is marked `stored`, so the draw binds it as a storage image and writes it back
//! (`docs/waves/M7.md` §20). A store in any other program is still refused by name.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};
use support::{S_ENDPGM, vop1};

const V_MOV_B32: u32 = 385;
/// `image_store v[6], v[10], s[0], s[0]`: 4 channels from v6, at v10, the T# at s0.
const STORE: [u32; 2] = [0xf020_0f00, 0x0000_060a];

/// A 4 x 4 8_8_8_8 2D T#, stored at user SGPR 0.
fn tsharp() -> [u32; 8] {
    let (width, height) = (3, 3);
    let kind = 9 << 28;
    [0, 10 << 20, width | height << 14, kind, 0, 0, 0, 0]
}

fn program(stage: ShaderStage) -> ShaderBinary {
    let mut words = Vec::new();
    for register in [6, 7, 8, 9, 10, 11] {
        words.extend_from_slice(&[
            vop1(V_MOV_B32, register, support::LITERAL),
            1.0_f32.to_bits(),
        ]);
    }
    words.extend_from_slice(&STORE);
    words.push(S_ENDPGM);
    let mut user = vec![0u32; 12];
    user[0..8].copy_from_slice(&tsharp());
    ShaderBinary {
        generation: Generation::Gfx7,
        stage,
        code: support::bytes(&words),
        registers: ShaderRegisters::graphics(user, 0),
    }
}

#[test]
fn a_draws_image_store_is_a_storage_image() {
    let compiled = compile(&program(ShaderStage::Pixel)).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(compiled.resources.images.len(), 1);
    assert!(compiled.resources.images[0].stored);
    if let Some(Err(message)) = support::validate(&compiled.spirv) {
        panic!("{message}");
    }
}

#[test]
fn a_vertex_programs_image_store_is_still_refused() {
    let error = compile(&program(ShaderStage::Vertex)).expect_err("refused");
    assert!(error.to_string().contains("stores to memory"), "{error}");
}
