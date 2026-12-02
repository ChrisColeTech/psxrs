#![allow(clippy::expect_used)]

//! Less-or-equal tests with depths from -1 to 1 and no depth write, as the title draws them, on
//! physical device 1 (`gfx10_depth_clamp` has the other compares and the writes). Opt-in: `PSXRS_VULKAN=1`. Each goes through the real submit, queue,
//! renderer and flip, and every pixel is compared.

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

use depths::{clear, drawn, prepared, slope, test};
use title::SIDE;
use words::context;

const W: [[f32; 2]; 4] = [[1.0, 1.0], [2.0, 2.0], [1.0, 3.0], [5.0, 0.5]];

/// Triangles that cross both planes, with z/w from -2 to 2. Pixel centres are 1/64 from each
/// plane. **With clipping off, the columns outside -1 to 1 would be clamped, and would pass.**
#[test]
fn triangles_that_cross_the_planes_are_cut_at_minus_w_and_w() {
    let Some(title) = prepared() else { return };
    for (stored, last) in [(1.0, 95), (0.5, 79), (0.0, 63)] {
        for w in W {
            for mirrored in [false, true] {
                let (ends, ws) = match mirrored {
                    false => ([-2.0, 2.0], w),
                    true => ([2.0, -2.0], [w[1], w[0]]),
                };
                let found = drawn(&title, stored, slope(ends, ws));
                for (at, found) in found.into_iter().enumerate() {
                    let column = at as u32 % SIDE;
                    let column = if mirrored { SIDE - 1 - column } else { column };
                    let wanted = (32..=last).contains(&column);
                    assert_eq!(found, wanted, "{stored} {ends:?} {ws:?}: pixel {at}");
                }
            }
        }
    }
}

/// Triangles whose depth is all on one side of a plane, or on it, with the next value there
/// is on each side.
#[test]
fn whole_triangles_are_kept_up_to_each_plane_and_not_past_it() {
    let Some(title) = prepared() else { return };
    for (z, wanted) in [
        ((-1f32).next_down(), false),
        (-1.0, true),
        ((-1f32).next_up(), true),
        (-0.5, true),
        (1f32.next_down(), true),
        (1.0, true),
        (1f32.next_up(), false),
    ] {
        let found = drawn(&title, 1.0, slope([z, z], [1.0, 1.0]));
        assert!(found.iter().all(|it| *it == wanted), "{z:?}");
    }
}

/// Where z/w is the same at every corner and w is a power of two, the device's depth is
/// exactly z/w: the same as the stored depth passes, and the next value up doesn't. 0 isn't
/// here: the next value up from it is denormal, and a device may make that 0.
#[test]
fn a_flat_depth_is_exactly_z_over_w() {
    let Some(title) = prepared() else { return };
    for stored in [1e-6, 0.1, 1.0 / 3.0, 0.5, 0.7, 1f32.next_down()] {
        for w in [0.5, 1.0, 4.0] {
            for (z, wanted) in [
                (stored.next_down(), true),
                (stored, true),
                (stored.next_up(), false),
            ] {
                let found = drawn(&title, stored, slope([z, z], [w, w]));
                let all = found.iter().all(|it| *it == wanted);
                assert!(all, "{stored:?} {z:?} {w}");
            }
        }
    }
}

/// Finds the device's depth at some pixels of sloped triangles, as the least stored depth that
/// passes, and prints how far it is from z/w.
#[test]
fn a_sloped_depth_is_close_to_z_over_w() {
    let Some(title) = prepared() else { return };
    for (ends, ws) in [([-1.0, 1.0], W[0]), ([-1.0, 1.0], W[2]), ([0.1, 0.9], W[3])] {
        let mut most = 0.0_f64;
        for column in [65_u32, 80, 97, 126] {
            let at = (SIDE * 77 + column) as usize;
            let share = (f64::from(column) + 0.5) / f64::from(SIDE);
            let [left, right] = ends.map(f64::from);
            let exact = left + (right - left) * share;
            let corners = slope(ends, ws);
            let passes = |bits: u32| drawn(&title, f32::from_bits(bits), corners)[at];
            let near = |offset: f64| ((exact + offset) as f32).to_bits();
            let (mut low, mut high) = (near(-1e-5), near(1e-5));
            assert!(!passes(low) && passes(high), "{ends:?} {ws:?} {column}");
            while high - low > 1 {
                let middle = low.midpoint(high);
                match passes(middle) {
                    true => high = middle,
                    false => low = middle,
                }
            }
            most = most.max((f64::from(f32::from_bits(high)) - exact).abs());
        }
        println!("z/w {ends:?}, w {ws:?}: at most {most:e} from exact");
    }
}

/// After a full clear to 0.5, a draw with depths from 0 to 1 writes 0.25, or a second clear
/// covers the first column alone. Each pixel is tested against what it holds.
#[test]
fn a_test_after_a_depth_write_or_a_partial_clear_uses_the_new_depths() {
    let Some(title) = prepared() else { return };
    // In red, which is what the test draws its green over.
    let mut write = htile::test(0.25);
    write[4] = [context(0, &[0]), context(0x200, &[0x16])].concat();
    write[5] = htile::shade(0.25, htile::RED);
    write.truncate(6);
    let mut partial = htile::clear(&context(0x94, &[0x8000_0000, SIDE << 16 | 1]));
    // Only its depth clear, not the red rectangle before it.
    partial.drain(1..5);
    let whole = vec![context(0x94, &[0x8000_0000, SIDE << 16 | SIDE])];
    for (first, between, columns, new) in [(0.5, write, SIDE, 0.25), (0.25, partial, 1, 0.5)] {
        for z in [-0.5, 0.25, 0.25f32.next_up(), 0.5, 0.5f32.next_up()] {
            textured::positions(&title, slope([z, z], [1.0, 1.0]));
            let packets = [clear(first), between.clone(), whole.clone(), test()].concat();
            assert_eq!(title.submit(&packets), Ok(0), "{first} {z:?}");
            for (at, texel) in title.frame().into_iter().enumerate() {
                let stored = if at as u32 % SIDE < columns {
                    new
                } else {
                    first
                };
                let green = texel == [0, 255, 0, 255];
                assert_eq!(green, z <= stored, "{first} {z:?}: pixel {at}");
            }
        }
    }
}

/// A clear whose rectangle has NaN as its z leaves either its own value or the one before it,
/// never NaN, which no less-or-equal test would pass. The test says which it is.
#[test]
fn a_clear_with_nan_as_its_position_leaves_no_nan_that_is_tested() {
    let Some(title) = prepared() else { return };
    let nan = title::rectangle(-1.0, f32::NAN);
    let cleared = [clear(0.25), htile::clear(&nan)].concat();
    let passes = |z: f32| {
        textured::positions(&title, slope([z, z], [1.0, 1.0]));
        let packets = [cleared.clone(), test()].concat();
        assert_eq!(title.submit(&packets), Ok(0), "{z:?}");
        let green = |texel: &[u8; 4]| *texel == [0, 255, 0, 255];
        let count = title.frame().iter().filter(|texel| green(texel)).count();
        assert!([0, title.frame().len()].contains(&count), "{z:?}: {count}");
        count != 0
    };
    assert!(passes(-0.5) && passes(0.25));
    let left = if passes(0.5) { 0.5f32 } else { 0.25 };
    assert!(passes(left) && !passes(left.next_up()), "{left}");
    println!("it left {left}");
}
