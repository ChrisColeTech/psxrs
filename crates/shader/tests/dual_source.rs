//! Dual-source blending: when target 0 blends with a second source, a pixel program's MRT1
//! export is that source, declared at location 0 with index 1 beside MRT0's index 0 (First
//! Light's blend factor 15, `SRC1_COLOR`). Without it MRT1 stays at location 1.

#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{ShaderStage, compile};
use support::S_ENDPGM;

/// `exp mrt0 v1, v2, v3, v4`, then `exp mrt1 v1, v2, v3, v4 done`.
const EXPORTS: [u32; 4] = [0xf800_000f, 0x0403_0201, 0xf800_081f, 0x0403_0201];

/// The (location, index) pairs the module decorates its variables with, in order.
fn places(dual_source: bool) -> (Vec<u32>, Vec<u32>) {
    let mut words = EXPORTS.to_vec();
    words.push(S_ENDPGM);
    let mut binary = support::binary(ShaderStage::Pixel, &words);
    binary.registers.dual_source = dual_source;
    let spirv = compile(&binary).expect("compiles").spirv;
    support::spirv_val(&spirv);
    // OpDecorate (71) <id> Location (30) n, and <id> Index (32) n.
    let decorated = |decoration: u32| {
        let mut found = Vec::new();
        for words in spirv.windows(4) {
            if words[0] == 4 << 16 | 71 && words[2] == decoration {
                found.push(words[3]);
            }
        }
        found
    };
    (decorated(30), decorated(32))
}

#[test]
fn mrt1_is_target_0s_second_source_when_it_blends_with_one() {
    assert_eq!(places(true), (vec![0, 0], vec![0, 1]));
}

#[test]
fn mrt1_is_target_1_otherwise() {
    assert_eq!(places(false), (vec![0, 1], vec![]));
}
