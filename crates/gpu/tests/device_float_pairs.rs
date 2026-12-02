#![allow(clippy::expect_used)]

//! Opt-in (`PSXRS_VULKAN=1`): draws into a target of two 32-bit floats on physical device 1,
//! through `gpu::Host`, read back by sampling it. Every bit of every texel is checked, but a
//! NaN may be any NaN.

#[path = "support/float_pairs.rs"]
mod pairs;
#[path = "support/texture_scene.rs"]
mod scene;

use gpu::{Host, HostOptions};
use pairs::{Draw, INFO, POINT, check, flat, halves, ramps, read, submit, texels, texture};
use scene::{Memory, SCREEN, SIZE, draw_with, own_level};

const DEPTH: u64 = 0x600_0000;

fn device() -> Option<(Host, Memory)> {
    std::env::var_os("PSXRS_VULKAN")?;
    let host = Host::create(HostOptions::default()).expect("host");
    println!("graphics: {}", host.describe().expect("describe"));
    Some((host, Memory::new(0x40_0000)))
}

fn bits(values: [f32; 2]) -> [u32; 2] {
    values.map(f32::to_bits)
}

/// Both exports, each with every kind of value, in columns. The last column draws nothing, so
/// it keeps what the clear wrote. The clear is a normal draw over the whole target.
#[test]
fn each_export_format_writes_its_values() {
    let Some((host, memory)) = device() else {
        return;
    };
    const WIDTH: u32 = 64;
    let clear = bits([1.0, 2.0]);
    let floats = [
        [0.0, -0.0],
        [-1.5, 1.0e30],
        [f32::MAX, f32::MIN],
        [f32::INFINITY, f32::NEG_INFINITY],
        [f32::NAN, 0.1],
        [f32::MIN_POSITIVE, f32::NAN],
    ];
    // 1 and -2, the greatest half and the least, the infinities, NaN and a third, -0.0.
    let packed: [[u16; 2]; 5] = [
        [0x3c00, 0xc000],
        [0x7bff, 0xfbff],
        [0x7c00, 0xfc00],
        [0x7e00, 0x3555],
        [0x8000, 0x0000],
    ];
    let halved = [
        [1.0, -2.0],
        [65504.0, -65504.0],
        [f32::INFINITY, f32::NEG_INFINITY],
        [f32::NAN, 0.333_251_95],
        [-0.0, 0.0],
    ];
    let columns = |draws: Vec<Draw>| {
        submit(&host, &memory, &flat(clear)).expect("the clear");
        for (left, mut draw) in (0..).step_by(WIDTH as usize).zip(draws) {
            draw.area = [left, 0, left + WIDTH, SIZE];
            submit(&host, &memory, &draw).expect("a column");
        }
        texels(&host, &memory)
    };
    let found = columns(floats.map(|values| flat(bits(values))).into());
    check(&found, "32-bit floats", |x, _| {
        floats
            .get((x / WIDTH) as usize)
            .map_or(clear, |it| bits(*it))
    });
    // Blue and alpha are exported too. The target doesn't have them.
    let draws = packed.map(|[red, green]| halves([red, green, 0x4400, 0x4500]));
    check(&columns(draws.into()), "halves", |x, _| {
        halved
            .get((x / WIDTH) as usize)
            .map_or(clear, |it| bits(*it))
    });
}

/// Values that differ at every texel: negative in red, above one in green.
fn ramp(x: u32, y: u32) -> [f32; 2] {
    [(x as f32 + 0.5) * -2.0, (y as f32 + 0.5) * 4.0]
}

/// A texel is where it was drawn, whole and through a smaller texture, whose texels are two
/// pixels wide and high here. A linear filter mixes the neighbours of the point it reads.
#[test]
fn every_texel_is_sampled_from_its_place() {
    let Some((host, memory)) = device() else {
        return;
    };
    submit(&host, &memory, &ramps()).expect("ramps");
    check(&texels(&host, &memory), "whole", |x, y| bits(ramp(x, y)));
    let half = texture(SIZE / 2, SIZE / 2);
    let part = read(&host, &memory, half, POINT);
    check(&part, "a part", |x, y| bits(ramp(x / 2, y / 2)));
    let linear = [0x92, 0, 1 << 20 | 1 << 22, 0];
    let found = read(&host, &memory, half, linear);
    let mut wrong = 0;
    for (y, row) in found.chunks(SIZE as usize).enumerate().skip(1) {
        for (x, pair) in row.iter().enumerate().skip(1) {
            if x + 1 == SIZE as usize || y + 1 == SIZE as usize {
                continue;
            }
            // Pixel x is at x / 2 + 0.25 in texels, where the ramp is -2 times that.
            let wanted = [-(x as f32 + 0.5), (y as f32 + 0.5) * 2.0];
            let found = pair.map(f32::from_bits);
            let near = |at: usize| (found[at] - wanted[at]).abs() <= 0.02;
            wrong += u32::from(!near(0) || !near(1));
        }
    }
    assert_eq!(
        wrong, 0,
        "linear: pixels that aren't a mix of their neighbours"
    );
}

/// Each channel alone, by the mask and by the program's export, and neither.
#[test]
fn a_channel_that_is_not_written_keeps_its_value() {
    let Some((host, memory)) = device() else {
        return;
    };
    let (old, new) = ([1.5, -2.5], [-7.0, 9.0]);
    // exp mrt0 with red or green alone: the enabled channels, the rest of the program as is.
    let alone = |enable: u32| {
        let mut draw = flat(bits(new));
        draw.pixel[2] = 0xf800_1800 | enable;
        (draw.masks, draw.format) = ([enable, enable], 2);
        draw
    };
    let masked = |mask: u32| Draw {
        masks: [mask, 0x3],
        ..flat(bits(new))
    };
    let half = |mask: u32| Draw {
        masks: [mask, 0xf],
        ..halves([0xc700, 0x4880, 0, 0])
    };
    let cases = [
        ("the mask's red", masked(0xd), [new[0], old[1]]),
        ("the mask's green", masked(0x2), [old[0], new[1]]),
        ("the mask's neither", masked(0xc), old),
        ("the export's red", alone(1), [new[0], old[1]]),
        ("the export's green", alone(2), [old[0], new[1]]),
        ("the halves' red", half(1), [new[0], old[1]]),
        ("the halves' green", half(2), [old[0], new[1]]),
        ("the halves' both", half(3), new),
    ];
    for (what, draw, wanted) in cases {
        submit(&host, &memory, &flat(bits(old))).expect("the old values");
        submit(&host, &memory, &draw).expect(what);
        check(&texels(&host, &memory), what, |_, _| bits(wanted));
    }
}

/// Colour and a 32-bit float depth surface in the same draws, as the casters have them (depth
/// info `0x80000003`). The first draw writes every texel of both, with depth 0.
#[test]
fn colour_and_depth_are_written_together() {
    let Some((host, memory)) = device() else {
        return;
    };
    let (always, greater) = (7 << 4, 4 << 4);
    let size = (SIZE / 8 - 1) | (SIZE / 8 - 1) << 11;
    let cast = |values: [f32; 2], z: u32, compare: u32, right: u32| Draw {
        z,
        area: [0, 0, right, SIZE],
        registers: vec![
            (0xa010, 0x8000_0003),
            (0xa014, (DEPTH >> 8) as u32),
            (0xa016, size),
            // Test and write depth.
            (0xa200, 2 | 4 | compare),
        ],
        ..flat(bits(values))
    };
    let (zero, one, middle) = (0x7e0a_0280, 0x7e0a_02f2, 0x7e0a_02f0);
    let (start, first) = ([7.0, -8.0], [-1.0, 2.0]);
    let (second, third) = ([3.0, -4.0], [50.0, 60.0]);
    // Writes neither channel, so nothing it asks of colour matters, but still writes depth.
    let mut hidden = cast(third, one, always, SIZE);
    hidden.area[0] = SIZE / 4 * 3;
    hidden.masks[0] = 0xc;
    let asked = [(0xa1e0, 1 << 30), (0xa31c, INFO | 1 << 13), (0xa1c5, 9)];
    hidden.registers.extend(asked);
    let draws = [
        cast(start, zero, always, SIZE),
        cast(first, one, always, SIZE / 2),
        hidden,
        // 0.5 passes only between the two, and is written there.
        cast(second, middle, greater, SIZE),
        // So it passes nowhere now.
        cast(third, middle, greater, SIZE),
    ];
    for draw in &draws {
        submit(&host, &memory, draw).expect("a caster");
    }
    let found = texels(&host, &memory);
    check(&found, "colour and depth", |x, _| match x * 4 / SIZE {
        0 | 1 => bits(first),
        2 => bits(second),
        _ => bits(start),
    });
}

/// A refused draw changes nothing, bypassed blending draws as without it, and a texture that
/// isn't the target's own texels is refused in a later draw than one that is.
#[test]
fn what_is_not_settled_is_refused_by_name() {
    let Some((host, memory)) = device() else {
        return;
    };
    let (old, new) = (bits([1.5, -2.5]), bits([-7.0, 9.0]));
    let with = |registers: &[(u32, u32)]| Draw {
        registers: registers.to_vec(),
        ..flat(new)
    };
    submit(&host, &memory, &flat(old)).expect("the old values");
    // Source + target times the target's alpha, which it doesn't have.
    let blend = (0xa1e0, 1 << 30 | 1 | 6 << 8);
    for (draw, part) in [
        (with(&[blend]), "a blend factor (6) of the target's alpha"),
        (with(&[(0xa31c, INFO | 1 << 13)]), "fast clear"),
        (with(&[(0xa1c5, 9)]), "export format 0x9"),
    ] {
        let error = submit(&host, &memory, &draw).expect_err(part);
        let named = error.contains("a target of two 32-bit floats with");
        assert!(named && error.contains(part), "{part}: {error}");
    }
    check(&texels(&host, &memory), "after the refusals", |_, _| old);
    let bypassed = with(&[blend, (0xa31c, INFO | 1 << 16)]);
    submit(&host, &memory, &bypassed).expect("bypassed");
    check(&texels(&host, &memory), "bypassed", |_, _| new);
    // The same address again, as four halves and in another tile mode.
    for (word, bits) in [(1, 7 << 20), (3, 4 << 20)] {
        let mut other = texture(SIZE, SIZE);
        other[word] ^= bits;
        let draw = || draw_with(&host, &memory, SCREEN, (other, POINT), &own_level());
        let refused = std::panic::catch_unwind(std::panic::AssertUnwindSafe(draw));
        let error = refused.expect_err("refused");
        let error = error.downcast_ref::<String>().expect("its text");
        assert!(error.contains("over it at 0x4000000"), "{error}");
    }
}
