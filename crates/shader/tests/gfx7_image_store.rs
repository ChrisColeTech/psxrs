//! gfx7's draw `image_store` (translate/images.rs): the data is the destination's registers and
//! the T# is the second source's descriptor. A draw that stores is refused by name at the end of
//! `shader::compile` (its stores need a dispatch's check), so reaching that refusal is the
//! translation's own proof.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{Error, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};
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

fn program() -> ShaderBinary {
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
        stage: ShaderStage::Pixel,
        code: support::bytes(&words),
        registers: ShaderRegisters::graphics(user, 0),
    }
}

#[test]
fn an_image_store_translates_and_is_refused_only_for_a_draws_stores() {
    let error = compile(&program()).expect_err("a draw may not store");
    let text = error.to_string();
    assert!(text.contains("stores to memory"), "{text}");
    assert!(matches!(error, Error::Dispatch(_)), "{text}");
}
