//! A pixel program's scalars follow the wave (`translate/kept_words/wave_follow.rs`), shaped
//! like GTA VI's 0f67c104 (`shaders.rpf@3605d69`, a live stop at ~498 s): a loop whose body
//! writes a scalar in a block some lanes skip, the scalar read after it. A pixel program takes
//! its subgroup for its wave, so a write is guarded by the subgroup's vote and the loop's
//! scalars come from the invocation that turned the most. The IR, evaluated for one lane (a
//! wave the console could have filled with that pixel alone), equals the interpreter in many
//! worlds; with the lane's view (the second try `compile` makes) the read is refused. The same
//! mechanism runs on the device in `gpu gfx10_wave_or` (compute). `llvm-mc -mcpu=gfx1013
//! -mattr=+wavefrontsize64` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::{agree, exporting};
use shader::{SubgroupOp, ValueKind, compile};

/// s4 = 0, s5 = 0; LOOP: `v_cmp_gt_u32 vcc, s4, v2`, `s_and_saveexec_b64 s[6:7], vcc`,
/// `s_cbranch_execz` past `s_add_u32 s5, s5, 1`; EXEC back; s4 += 1; round while s4 < 3;
/// v0 = s5.
const LOOP: [u32; 11] = [
    0xbe84_0380,
    0xbe85_0380,
    0x7d88_0404,
    0xbe86_246a,
    0xbf88_0001,
    0x8005_8105,
    0x88fe_067e,
    0x8004_8104,
    0xbf0a_8304,
    0xbf85_fff8,
    0x7e00_0205,
];

#[test]
fn a_pixel_loop_s_scalar_follows_the_wave() {
    let program = agree(&LOOP);
    let values = &program.compiled.ir.values;
    let votes = values.iter().filter(|it| {
        matches!(
            it.kind,
            ValueKind::Subgroup(SubgroupOp::Any | SubgroupOp::UnsignedMaximum, _)
        )
    });
    assert!(votes.count() >= 2, "a guard and the turns");
}

#[test]
fn with_the_lane_s_view_the_read_is_refused() {
    let mut binary = exporting(&LOOP);
    binary.registers.lane_scalars = true;
    let error = compile(&binary).expect_err("refused").to_string();
    assert!(error.contains("the wave's word may differ"), "{error}");
}
