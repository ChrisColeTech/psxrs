#![allow(clippy::expect_used)]

//! Draws with depths from -1 to 1 that the console clamps to 0 to 1, on physical device 1.
//! Opt-in: `PSXRS_VULKAN=1`. Each goes through the real submit, queue, renderer and flip. Every
//! pixel's colour and stored depth are compared with what was worked out by hand. The stored
//! depth is found with a second draw, which passes only where it is exactly the expected one.

#[path = "support/gfx10_depths.rs"]
mod depths;
#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_textured.rs"]
mod textured;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use depths::{clear, prepared, slope, test};
use htile::{DEPTH, HTILE, RED, STENCIL, shade};
use textured::{indexed, state, texture};
use title::{SIDE, Title, display, flip};
use words::{config, context, depth, rectangles};

const GREEN: [u8; 4] = [0, 255, 0, 255];
const BLUE: [f32; 4] = [0.0, 0.0, 1.0, 1.0];
/// One white texel, which the mask's draws sample.
const TEXEL: u64 = 0x7000;

/// What the compare function with this number answers for a new depth and the stored one.
fn passes(compare: u32, new: f32, stored: f32) -> bool {
    match compare {
        0 => false,
        1 => new < stored,
        2 => new == stored,
        3 => new <= stored,
        4 => new > stored,
        5 => new != stored,
        6 => new >= stored,
        _ => true,
    }
}

/// Blue where the surface holds exactly this depth, with no depth write.
fn probe(stored: f32) -> Vec<Vec<u32>> {
    vec![
        config(0x24a, 0),
        rectangles(SIDE, SIDE),
        [context(0, &[0]), context(0x200, &[0x22])].concat(),
        depth(DEPTH, STENCIL, (SIDE, SIDE), HTILE),
        display(),
        shade(stored, BLUE),
        flip(),
    ]
}

/// Submits the packets, and checks that every pixel is this colour.
fn check(title: &Title, packets: &[Vec<u32>], wanted: [u8; 4], what: &str) {
    assert_eq!(title.submit(packets), Ok(0), "{what}");
    let frame = title.frame();
    let wrong = frame.iter().position(|texel| *texel != wanted);
    assert_eq!(wrong, None, "{what}: {:?}", wrong.map(|at| frame[at]));
}

/// Every compare, with and without a depth write, below 0, from 0 to 1 and past both planes.
/// The depth that is compared and stored is the clamped one. Clipping removes the rest.
#[test]
fn the_clamped_depth_is_the_one_that_is_compared_and_stored() {
    let Some(title) = prepared() else { return };
    for z in [-1.5, -1.0, -0.5, 0.0, 0.25, 0.5, 0.75, 1.0, 1.5] {
        textured::positions(&title, slope([z, z], [1.0, 1.0]));
        for (stored, compare, write) in [0.0, 0.5, 1.0]
            .into_iter()
            .flat_map(|stored| (0..8).map(move |compare| (stored, compare)))
            .flat_map(|(stored, compare)| [false, true].map(|write| (stored, compare, write)))
        {
            let clipped = !(-1.0..=1.0).contains(&z);
            let clamped = z.clamp(0.0, 1.0);
            let passed = !clipped && passes(compare, clamped, stored);
            let after = if passed && write { clamped } else { stored };
            let what = format!("z {z}, stored {stored}, compare {compare}, write {write}");
            let mut drawn = test();
            let control = 0x0070_0782 | compare << 4 | u32::from(write) << 2;
            drawn[2] = context(0x200, &[control]);
            let red = RED.map(|it| (it * 255.0) as u8);
            let colour = if passed { GREEN } else { red };
            let all = [clear(stored), drawn.clone()].concat();
            check(&title, &all, colour, &what);
            drawn.truncate(7);
            let all = [clear(stored), drawn, probe(after)].concat();
            check(
                &title,
                &all,
                [0, 0, 255, 255],
                &format!("{what}: left {after}"),
            );
        }
    }
}

/// The title's mask, with the same program, matrix and z in all its draws: depth written
/// always and without colour, then greater or equal with blending, then less or equal. Only
/// where the first drew (the left part) does the second pass. Only colours are compared.
/// **This doesn't show the clamp:** depths that are all the same compare the same without it.
#[test]
fn a_mask_lets_a_later_draw_at_the_same_depth_pass_only_where_it_wrote() {
    for z in [0.0, -0.75, 0.3, 1.0 / 3.0] {
        for left in [1, 77, SIDE - 1] {
            let Some(title) = prepared() else { return };
            title.put(TEXEL, &[255; 256]);
            textured::positions(&title, slope([z, z], [1.0, 1.0]));
            let program = state(texture(TEXEL, (1, 1), 0xfac, 0));
            let part = |width: u32| context(0x94, &[0x8000_0000, SIDE << 16 | width]);
            let start = |control, mask, blend| {
                let state = [
                    context(0x200, &[control]),
                    context(0x8e, &[mask, 0xf]),
                    context(0x1e0, &[blend]),
                ];
                state.concat()
            };
            let mut first = test();
            // Each draw's own state comes after the shared state.
            first[5] = program.clone();
            first.truncate(6);
            let mask = [start(0x0070_07f6, 0, 0x2504_0504), part(left), indexed()].concat();
            let masked = [start(0x0070_07e2, 0xf, 0x6504_0504), part(SIDE), indexed()].concat();
            let sequence = [clear(1.0), first, vec![mask, masked]].concat();
            let frame = |more: Vec<Vec<u32>>| {
                let all = [sequence.clone(), more, vec![flip()]].concat();
                assert_eq!(title.submit(&all), Ok(0), "{z} {left}");
                title.frame()
            };
            for (at, texel) in frame(Vec::new()).iter().enumerate() {
                let inside = at as u32 % SIDE < left;
                let wanted = if inside { [255; 4] } else { [255, 0, 0, 255] };
                assert_eq!(*texel, wanted, "z {z}, {left} columns: pixel {at}");
            }
            // The depth it wrote, or the clear's: both pass less or equal at this z.
            let last = [start(0x0070_07b2, 0xf, 0x6504_0504), indexed()].concat();
            let all_white = frame(vec![last]).iter().all(|texel| *texel == [255; 4]);
            assert!(
                all_white,
                "z {z}, {left} columns: less or equal passes everywhere"
            );
        }
    }
}
