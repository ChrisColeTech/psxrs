#![allow(clippy::expect_used)]

//! Depth tests on a surface with HTILE, on physical device 1. Opt-in: `PSXRS_VULKAN=1`. Each
//! goes through the real submit, queue, renderer and flip. Every pixel that is shown is
//! compared, and so is all of the surface's memory, which must never be written.

#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use title::{FREE, SIDE, Title, display, flip, rectangle, solid};
use words::{clears, context, depth, draw, no_color, packet, rectangles};

const DEPTH: u64 = FREE + 0x2_0000;
const STENCIL: u64 = FREE + 0x3_0000;
const HTILE: u64 = FREE + 0x4_0000;
/// Depth, stencil and HTILE, which follow each other, and 4 KiB on each side.
const AROUND: (u64, usize) = (DEPTH - 0x1000, 0x2_8000 + 0x2000);
const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// The title, with other values than zero in and around the surface's memory.
fn title() -> Option<Title> {
    let title = Title::new()?;
    let bytes: Vec<u8> = (0..AROUND.1).map(|at| (at / 5) as u8 | 1).collect();
    title.put(AROUND.0, &bytes);
    Some(title)
}

fn surface() -> Vec<u32> {
    depth(DEPTH, STENCIL, (SIDE, SIDE), HTILE)
}

/// A rectangle at this depth, in this colour.
fn shade(z: f32, color: [f32; 4]) -> Vec<u32> {
    [rectangle(-1.0, z), solid(color), draw(3)].concat()
}

/// Fills the display buffer with red, with no depth. Then a clear of depth to 0.5.
fn clear(more: &[u32]) -> Vec<Vec<u32>> {
    vec![
        rectangles(SIDE, SIDE),
        context(0, &[0]),
        context(0x200, &[0x0070_07b0]),
        display(),
        shade(0.0, RED),
        surface(),
        clears(0.5, 0),
        context(0x200, &[0x777]),
        [no_color(), rectangle(-1.0, 1.0), more.to_vec(), draw(3)].concat(),
    ]
}

/// A green rectangle over everything, where its depth is less than the surface's, and a flip.
fn test(z: f32) -> Vec<Vec<u32>> {
    let less = [context(0, &[0]), context(0x200, &[0x12])].concat();
    let whole = context(0x94, &[0x8000_0000, SIDE << 16 | SIDE]);
    vec![
        rectangles(SIDE, SIDE),
        whole,
        surface(),
        display(),
        less,
        shade(z, GREEN),
        flip(),
    ]
}

/// Submits a test that must be refused with all of these in the reason, and draws nothing.
fn refused(title: &Title, parts: &[&str]) {
    let error = title.submit(&test(0.25)).expect_err("refused");
    for part in parts {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
    assert!(title.host.last_frame().is_none(), "nothing was flipped");
}

#[test]
fn a_test_after_a_full_clear_passes_and_fails_by_depth() {
    for (z, wanted) in [(0.25, [0, 255, 0, 255]), (0.75, [255, 0, 0, 255])] {
        let Some(title) = title() else { return };
        let before = title.get(AROUND.0, AROUND.1);
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        assert_eq!(title.submit(&test(z)), Ok(0));
        let texels = title.frame();
        assert!(
            texels.iter().all(|it| *it == wanted),
            "{z}: {:?}",
            texels[0]
        );
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "never written");
    }
}

/// Our own draws' depth counts: a first draw writes 0.25, and only what is nearer passes.
#[test]
fn a_test_uses_the_depth_that_an_earlier_draw_wrote() {
    for (z, wanted) in [(0.125, [0, 255, 0, 255]), (0.375, [255, 0, 0, 255])] {
        let Some(title) = title() else { return };
        let before = title.get(AROUND.0, AROUND.1);
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        let mut write = test(0.25);
        write[4] = [context(0, &[0]), context(0x200, &[0x16])].concat();
        write[5] = shade(0.25, RED);
        write.truncate(6);
        assert_eq!(title.submit(&write), Ok(0));
        assert_eq!(title.submit(&test(z)), Ok(0));
        let texels = title.frame();
        assert!(
            texels.iter().all(|it| *it == wanted),
            "{z}: {:?}",
            texels[0]
        );
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "never written");
    }
}

/// A clear that a scissor or a smaller viewport cuts, by as little as one column, doesn't
/// count. A full clear after it does.
#[test]
fn a_partial_clear_does_not_allow_a_test() {
    let cut = |width: u32| context(0x94, &[0x8000_0000, SIDE << 16 | width]);
    let half = [32.0, 32.0, -64.0, 64.0, 1.0, 0.0].map(f32::to_bits);
    for more in [cut(SIDE - 1), cut(1), context(0x10f, &half)] {
        let Some(title) = title() else { return };
        assert_eq!(title.submit(&clear(&more)), Ok(0));
        refused(&title, &["HTILE at 0x80000", "no draw has cleared in full"]);
        let whole = cut(SIDE);
        assert_eq!(title.submit(&clear(&whole)), Ok(0));
        assert_eq!(title.submit(&test(0.25)), Ok(0));
    }
}

/// A clear of depth or stencil alone isn't drawn at all.
#[test]
fn a_clear_of_one_plane_stops_by_name() {
    for control in [1, 2] {
        let Some(title) = title() else { return };
        let mut packets = clear(&[]);
        packets[7] = [context(0, &[control]), context(0x200, &[0x777])].concat();
        let error = title.submit(&packets).expect_err("one plane");
        let named = "a clear of depth or stencil alone";
        assert!(error.detail.contains(named), "{error}");
    }
}

/// A CPU write to any HTILE byte, after the clear, also one that zeros it.
#[test]
fn a_cpu_write_to_the_htile_stops_the_next_test() {
    for (address, byte) in [(HTILE, 0), (HTILE + 0x4321, 0xfe), (HTILE + 0x7fff, 0)] {
        let Some(title) = title() else { return };
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        assert_ne!(title.get(address, 1), [byte]);
        title.put(address, &[byte]);
        let place = format!("the byte at {address:#x}");
        refused(&title, &["wrote after its last full clear", &place]);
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
        let Some(title) = title() else { return };
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        let held = title.get(AROUND.0, AROUND.1);
        let at = (address - AROUND.0) as usize;
        let same = u32::from_le_bytes(held[at..at + 4].try_into().expect("a word"));
        let low = address as u32;
        for value in [same, !same] {
            let write = packet(0x37, &[0x500, low, 0, value]);
            let release = packet(0x49, &[0x514, 0x2000_0000, low, 0, value, 0, 0]);
            for packets in [write, release] {
                let error = title.submit(&[packets]).expect_err("a write");
                let named = "are in the render target at 0x60000";
                assert!(error.detail.contains(named), "{address:#x}: {error}");
                assert_eq!(title.get(AROUND.0, AROUND.1), held, "{address:#x}");
            }
        }
    }
}

/// The same depth surface with another HTILE address, or none, is another layout.
#[test]
fn another_htile_for_the_same_surface_stops_by_name() {
    for htile in [0, HTILE + 0x1_0000] {
        let Some(title) = title() else { return };
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        let mut packets = test(0.25);
        packets[2] = depth(DEPTH, STENCIL, (SIDE, SIDE), htile);
        let error = title.submit(&packets).expect_err("another layout");
        assert!(error.detail.contains("it was drawn into as"), "{error}");
    }
}
