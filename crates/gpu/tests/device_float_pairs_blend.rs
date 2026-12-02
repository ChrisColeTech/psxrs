#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): blending into a target of two 32-bit floats on physical device
//! 1, through `gpu::Host`, read back by sampling it. Every bit of every texel is checked.

#[path = "support/float_pairs.rs"]
mod pairs;
#[path = "support/texture_scene.rs"]
mod scene;

use gpu::{Host, HostOptions};
use pairs::{Draw, check, flat, halves, submit, texels};
use scene::Memory;

/// Run 46's blend: source alpha, add, one minus source alpha.
const BLEND: (u32, u32) = (0xa1e0, 1 << 30 | 0x504);

fn device() -> Option<(Host, Memory)> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    Some((host, Memory::new(0x40_0000)))
}

fn bits(values: [f32; 2]) -> [u32; 2] {
    values.map(f32::to_bits)
}

/// The shader mask leaves alpha out, so the source alpha is 1 and the blend writes the
/// source as it is. The programs' own alpha is 0, or 0.25 in the halves: had the device
/// blended with it, the target would keep some or all of its old values.
#[test]
fn run_46s_blend_writes_the_source_as_it_is() {
    let Some((host, memory)) = device() else {
        return;
    };
    let old = [3.5, -0.75];
    let cases = [
        ("32-bit", flat(bits([-6.5, 1.0e6])), [-6.5, 1.0e6]),
        // Halves 1500, -2.5, then blue and alpha 0.25.
        (
            "halves",
            halves([0x65dc, 0xc100, 0x3400, 0x3400]),
            [1500.0, -2.5],
        ),
    ];
    for (what, draw, wanted) in cases {
        submit(&host, &memory, &flat(bits(old))).expect("the old values");
        let mut blended = Draw {
            registers: vec![BLEND],
            ..draw
        };
        blended.masks[1] = 0x3;
        submit(&host, &memory, &blended).expect(what);
        check(&texels(&host, &memory), what, |_, _| bits(wanted));
    }
}

/// Any other blend is refused by name, and the refused draw changes nothing.
#[test]
fn any_other_blend_is_refused_and_changes_nothing() {
    let Some((host, memory)) = device() else {
        return;
    };
    let old = bits([3.5, -0.75]);
    submit(&host, &memory, &flat(old)).expect("the old values");
    let with = |registers: Vec<(u32, u32)>, shader_mask: u32| {
        let mut draw = Draw {
            registers,
            ..halves([0x3c00, 0x3c00, 0, 0x3c00])
        };
        draw.masks[1] = shader_mask;
        draw
    };
    let control = |color: u32| (0xa1e0, 1 << 30 | color);
    for (draw, colour) in [
        // The program's alpha is passed on, so run 46's blend reads it.
        (with(vec![BLEND], 0xf), "(4, 0, 5)"),
        (with(vec![control(0x002)], 0x3), "(2, 0, 0)"),
        (with(vec![control(0x101)], 0x3), "(1, 0, 1)"),
        (with(vec![control(0x021)], 0x3), "(1, 1, 0)"),
        (with(vec![control(0x601)], 0x3), "(1, 0, 6)"),
    ] {
        let error = submit(&host, &memory, &draw).expect_err(colour);
        let part = format!("32-bit float blending, which isn't settled: colour {colour}");
        assert!(error.contains(&part), "{colour}: {error}");
    }
    check(&texels(&host, &memory), "after the refusals", |_, _| old);
}
