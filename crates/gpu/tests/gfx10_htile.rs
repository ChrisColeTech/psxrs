#![allow(clippy::expect_used)]

//! Depth tests on a surface with HTILE, on physical device 1. Opt-in: `PSXRS_VULKAN=1`. Each
//! goes through the real submit, queue, renderer and flip. Every pixel that is shown is
//! compared, and so is all of the surface's memory, which must never be written. What ends
//! the time in which a test is allowed is in `gfx10_htile_points`.

#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use htile::{AROUND, DEPTH, HTILE, RED, STENCIL, clear, prepared, refused, shade, test};
use title::SIDE;
use words::{context, depth, packet};

#[test]
fn a_test_after_a_full_clear_passes_and_fails_by_depth() {
    for (z, wanted) in [(0.25, [0, 255, 0, 255]), (0.75, [255, 0, 0, 255])] {
        let Some(title) = prepared() else { return };
        let before = title.get(AROUND.0, AROUND.1);
        assert_eq!(title.submit(&[clear(&[]), test(z)].concat()), Ok(0));
        let texels = title.frame();
        let same = texels.iter().all(|it| *it == wanted);
        assert!(same, "{z}: {:?}", texels[0]);
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "never written");
        assert_eq!(title.queue.counts().htile_tests, 1);
    }
}

/// Our own draws' depth counts: a first draw writes 0.25, and only what is nearer passes.
#[test]
fn a_test_uses_the_depth_that_an_earlier_draw_wrote() {
    for (z, wanted) in [(0.125, [0, 255, 0, 255]), (0.375, [255, 0, 0, 255])] {
        let Some(title) = prepared() else { return };
        let before = title.get(AROUND.0, AROUND.1);
        let mut write = test(0.25);
        write[4] = [context(0, &[0]), context(0x200, &[0x16])].concat();
        write[5] = shade(0.25, RED);
        write.truncate(6);
        let all = [clear(&[]), write, test(z)].concat();
        assert_eq!(title.submit(&all), Ok(0));
        let texels = title.frame();
        let same = texels.iter().all(|it| *it == wanted);
        assert!(same, "{z}: {:?}", texels[0]);
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "never written");
        assert_eq!(title.queue.counts().htile_tests, 2, "the write tests too");
    }
}

/// A clear that a scissor or a smaller viewport cuts, by as little as one column, doesn't
/// count. A full clear after it does.
#[test]
fn a_partial_clear_does_not_allow_a_test() {
    let cut = |width: u32| context(0x94, &[0x8000_0000, SIDE << 16 | width]);
    let half = [32.0, 32.0, -64.0, 64.0, 1.0, 0.0].map(f32::to_bits);
    for more in [cut(SIDE - 1), cut(1), context(0x10f, &half)] {
        let Some(title) = prepared() else { return };
        let named = ["HTILE at 0x80000", "no draw has cleared in full"];
        refused(&title, &[clear(&more), test(0.25)].concat(), &named);
        assert_eq!(title.queue.counts().htile_tests, 0, "it wasn't drawn");
        let whole = [clear(&cut(SIDE)), test(0.25)].concat();
        assert_eq!(title.submit(&whole), Ok(0));
    }
}

/// A clear of depth or stencil alone isn't drawn at all.
#[test]
fn a_clear_of_one_plane_stops_by_name() {
    for control in [1, 2] {
        let Some(title) = prepared() else { return };
        let mut packets = clear(&[]);
        packets[7] = [context(0, &[control]), context(0x200, &[0x777])].concat();
        refused(&title, &packets, &["a clear of depth or stencil alone"]);
    }
}

/// A packet that writes to the surface stops before it does, also when it would write what is
/// there already. So the bytes can't be put back unseen.
#[test]
fn a_packet_that_writes_to_any_part_of_the_surface_stops_by_name() {
    for address in [
        DEPTH,
        STENCIL - 4,
        STENCIL,
        HTILE - 4,
        HTILE,
        HTILE + 0x7ff8,
    ] {
        let Some(title) = prepared() else { return };
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        let held = title.get(AROUND.0, AROUND.1);
        let at = (address - AROUND.0) as usize;
        let same = u32::from_le_bytes(held[at..at + 4].try_into().expect("a word"));
        let low = address as u32;
        for value in [same, !same] {
            let write = packet(0x37, &[0x500, low, 0, value]);
            let release = packet(0x49, &[0x514, 0x2000_0000, low, 0, value, 0, 0]);
            for packets in [write, release] {
                let named = "are in the render target at 0x60000";
                refused(&title, &[packets], &[named]);
                assert_eq!(title.get(AROUND.0, AROUND.1), held, "{address:#x}");
            }
        }
    }
}

/// The same depth surface with another HTILE address, or none, is another layout.
#[test]
fn another_htile_for_the_same_surface_stops_by_name() {
    for htile in [0, HTILE + 0x1_0000] {
        let Some(title) = prepared() else { return };
        let mut packets = test(0.25);
        packets[2] = depth(DEPTH, STENCIL, (SIDE, SIDE), htile);
        let all = [clear(&[]), packets].concat();
        refused(&title, &all, &["it was drawn into as"]);
    }
}
