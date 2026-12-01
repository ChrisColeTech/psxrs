#![allow(clippy::expect_used)]

//! A depth test on a surface with HTILE is allowed only in the buffer that cleared it, before
//! the CPU could act on anything that the GPU did. On physical device 1, opt-in:
//! `PSXRS_VULKAN=1`.

#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use htile::{AROUND, HTILE, clear, prepared, refused, test};
use title::{LABEL, flip};
use words::packet;

const POINT: &str = "could have let the CPU clear it again";

/// `WAIT_UNTIL_SAFE` for buffer 0, as the title has at its start.
fn wait_safe() -> Vec<u32> {
    let mut wait = packet(0x10, &[1, 0, 0]);
    wait[0] |= 6 << 2;
    wait
}

/// Each thing that the CPU could wait for, or that waits for the CPU. Even one that writes
/// nothing, or is already met, ends it.
#[test]
fn each_point_where_the_cpu_could_act_ends_it() {
    let label = LABEL as u32;
    for (name, point) in [
        ("a write", packet(0x37, &[0x500, label, 0, 5])),
        (
            "a release",
            packet(0x49, &[0x514, 0x4000_0000, label, 0, 5, 0, 0]),
        ),
        (
            "a release that writes nothing",
            packet(0x49, &[0x514, 0, label, 0, 9, 0, 0]),
        ),
        ("a met wait", packet(0x3c, &[0x13, label, 0, 0, 0xf, 0])),
        ("a safe wait", wait_safe()),
        ("a flip", flip()),
    ] {
        let Some(title) = prepared() else { return };
        let before = title.get(AROUND.0, AROUND.1);
        let all = [clear(&[]), vec![point.clone()], test(0.25)].concat();
        println!("{name}");
        refused(&title, &all, &["HTILE at 0x80000", POINT]);
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "{name}");
        assert_eq!(title.queue.counts().htile_tests, 0, "{name}");
        // A new full clear after it allows the next test.
        let again = [vec![point], clear(&[]), test(0.25)].concat();
        assert_eq!(title.submit(&again), Ok(0), "{name}, before the clear");
        assert_eq!(title.queue.counts().htile_tests, 1, "{name}");
    }
}

/// Fillers, flushes and cache acquires do nothing outside the GPU. A wait before the clear,
/// where the title has its own, doesn't matter.
#[test]
fn what_does_nothing_outside_the_gpu_does_not_end_it() {
    let Some(title) = prepared() else { return };
    let between = vec![
        vec![0xffff_1000],
        packet(0x46, &[0x410]),
        packet(0x58, &[0; 7]),
    ];
    let all = [vec![wait_safe()], clear(&[]), between, test(0.25)].concat();
    assert_eq!(title.submit(&all), Ok(0));
    assert!(title.frame().iter().all(|it| *it == [0, 255, 0, 255]));
    assert_eq!(title.queue.counts().htile_tests, 1);
}

/// A clear in an earlier buffer is never enough, whatever the CPU did in between. Comparing
/// bytes alone would miss the second case: the CPU writes what the HTILE already holds.
#[test]
fn a_clear_in_an_earlier_buffer_is_not_enough() {
    let nothing: fn(&title::Title) = |_| {};
    let same: fn(&title::Title) = |title| title.put(HTILE, &title.get(HTILE, 0x8000));
    let zeros: fn(&title::Title) = |title| title.put(HTILE, &[0; 0x8000]);
    for (name, cpu) in [("nothing", nothing), ("same", same), ("zeros", zeros)] {
        let Some(title) = prepared() else { return };
        assert_eq!(title.submit(&clear(&[])), Ok(0));
        cpu(&title);
        println!("{name}");
        refused(&title, &test(0.25), &["HTILE at 0x80000", POINT]);
        assert!(title.host.last_frame().is_none(), "{name}");
        assert_eq!(title.queue.counts().htile_tests, 0, "{name}");
    }
}
