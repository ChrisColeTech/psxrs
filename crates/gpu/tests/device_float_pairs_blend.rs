#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): blending into a target of two 32-bit floats on physical device
//! 1, through `gpu::Host`, read back by sampling it. Every bit of every texel is checked. The
//! values are ones whose blends are exact in 32-bit floats; how the console rounds, or blends
//! NaN and infinity, isn't known, so nothing here tests that.

#[path = "support/float_pairs.rs"]
mod pairs;
#[path = "support/texture_scene.rs"]
mod scene;

use gpu::{Host, HostOptions};
use pairs::{Draw, check, flat, halves, submit, texels};
use scene::Memory;

/// Run 46's and 47's blend: source alpha, add, one minus source alpha.
const RUN_47: (u32, u32) = (0xa1e0, 1 << 30 | 0x504);
/// The target's values before each blend.
const OLD: [f32; 2] = [8.0, -4.0];

fn device() -> Option<(Host, Memory)> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    Some((host, Memory::new(0x40_0000)))
}

fn bits(values: [f32; 2]) -> [u32; 2] {
    values.map(f32::to_bits)
}

/// Blends `draw` over `OLD`, with `blend` and the shader mask, and checks every texel.
fn blended(host: &Host, memory: &Memory, draw: Draw, blend: (u32, u32), shader_mask: u32) {
    submit(host, memory, &flat(bits(OLD))).expect("the old values");
    let mut draw = Draw {
        registers: vec![blend],
        ..draw
    };
    draw.masks[1] = shader_mask;
    submit(host, memory, &draw).expect("blended");
}

/// Run 47's blend with the exported alpha: source * a + target * (1 - a). Its source is -6
/// and -20, as halves.
#[test]
fn run_47s_blend_mixes_by_the_exported_alpha() {
    let Some((host, memory)) = device() else {
        return;
    };
    for (alpha, half, wanted) in [
        (0.25, 0x3400, [4.5, -8.0]),
        (0.5, 0x3800, [1.0, -12.0]),
        (1.0, 0x3c00, [-6.0, -20.0]),
    ] {
        let source = halves([0xc600, 0xcd00, 0, half]);
        blended(&host, &memory, source, RUN_47, 0xf);
        let what = format!("alpha {alpha}");
        check(&texels(&host, &memory), &what, |_, _| bits(wanted));
    }
}

/// With alpha masked out, run 46's blend writes the source as it is, whatever the program's
/// alpha (0, or 0.25 in the halves). Additions and subtractions of whole values are blended.
#[test]
fn other_blends_are_exact_where_the_values_are() {
    let Some((host, memory)) = device() else {
        return;
    };
    let control = |color: u32| (0xa1e0, 1 << 30 | color);
    let cases = [
        (
            "masked, 32-bit",
            flat(bits([-6.5, 1.0e6])),
            RUN_47,
            [-6.5, 1.0e6],
        ),
        (
            "masked, halves",
            halves([0x65dc, 0xc100, 0x3400, 0x3400]),
            RUN_47,
            [1500.0, -2.5],
        ),
        (
            "add",
            flat(bits([-6.5, 100.25])),
            control(0x101),
            [1.5, 96.25],
        ),
        // The target minus the source.
        (
            "reverse subtract",
            flat(bits([-6.5, 100.25])),
            control(0x181),
            [14.5, -104.25],
        ),
    ];
    for (what, draw, blend, wanted) in cases {
        blended(&host, &memory, draw, blend, 0x3);
        check(&texels(&host, &memory), what, |_, _| bits(wanted));
    }
}

/// Each refused blend is refused by name, and changes nothing.
#[test]
fn what_isnt_settled_is_refused_and_changes_nothing() {
    let Some((host, memory)) = device() else {
        return;
    };
    let old = bits(OLD);
    submit(&host, &memory, &flat(old)).expect("the old values");
    let control = |color: u32| (0xa1e0, 1 << 30 | color);
    let with = |draw: Draw, blend: (u32, u32), shader_mask: u32| {
        let mut draw = Draw {
            registers: vec![blend],
            ..draw
        };
        draw.masks[1] = shader_mask;
        draw
    };
    let source = halves([0x3c00, 0x3c00, 0, 0x3c00]);
    for (draw, part) in [
        (
            with(source, control(0x601), 0xf),
            "a blend factor (6) of the target's alpha",
        ),
        (
            with(halves([0; 4]), control(0x10a), 0xf),
            "a blend factor (10)",
        ),
        (
            with(halves([0; 4]), control(0x042), 0x3),
            "min or max with factors other than one",
        ),
        // Two channels have no alpha to blend with.
        (
            with(flat(old), RUN_47, 0xf),
            "a blend of the source's alpha and export format 0x2",
        ),
    ] {
        let error = submit(&host, &memory, &draw).expect_err(part);
        let named = error.contains("a target of two 32-bit floats with");
        assert!(named && error.contains(part), "{part}: {error}");
    }
    check(&texels(&host, &memory), "after the refusals", |_, _| old);
}
