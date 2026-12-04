#![allow(clippy::expect_used)]

//! Which PS5 draws share a batch, on physical device 1. Opt-in: `PSXRS_VULKAN=1`. A draw that
//! doesn't clear a surface with HTILE joins the open batch; a clear is alone; a release, a flip
//! and the buffer's end finish what is open first. Tests on HTILE in batches are in
//! `gfx10_htile_batches`. The batches are counted by the process, so this program has one
//! test, which takes them before each case.

#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use htile::{RED, clear, prepared, shade, test};
use title::{LABEL, SIDE, Title, display, flip};
use words::{context, packet, rectangles};

const GREEN: [f32; 4] = [0.0, 1.0, 0.0, 1.0];

/// The batches that ended since the last call, by reason: (reason, batches, draws).
fn batches() -> Vec<(&'static str, u64, u64)> {
    let all = gpu::take_flushes().into_iter();
    all.filter(|(_, batches, _)| *batches > 0).collect()
}

/// No depth, the display buffer, and two rectangles: red, then green over it.
fn two_draws(between: &[u32]) -> Vec<Vec<u32>> {
    vec![
        rectangles(SIDE, SIDE),
        [context(0, &[0]), context(0x200, &[0x0070_07b0])].concat(),
        display(),
        shade(0.0, RED),
        between.to_vec(),
        shade(0.0, GREEN),
    ]
}

fn all_green(title: &Title) {
    let texels = title.frame();
    assert!(
        texels.iter().all(|it| *it == [0, 255, 0, 255]),
        "{:?}",
        texels[0]
    );
}

#[test]
fn draws_share_a_batch_unless_a_rule_or_a_point_ends_it() {
    let Some(title) = prepared() else { return };
    batches();
    // Two plain draws, then a flip: one batch of both, finished before the flip.
    let mut frame = two_draws(&[]);
    frame.push(flip());
    assert_eq!(title.submit(&frame), Ok(0));
    all_green(&title);
    assert_eq!(batches(), [("target shown", 1, 2)]);
    // Without a flip, the buffer's end finishes them.
    assert_eq!(title.submit(&two_draws(&[])), Ok(0));
    assert_eq!(batches(), [("buffer end", 1, 2)]);
    // A release between them finishes the first, and the flip the second.
    let label = LABEL as u32;
    let release = packet(0x49, &[0x514, 0x4000_0000, label, 0, 3, 0, 0]);
    let mut frame = two_draws(&release);
    frame.push(flip());
    assert_eq!(title.submit(&frame), Ok(0));
    all_green(&title);
    assert_eq!(batches(), [("end of pipe", 1, 1), ("target shown", 1, 1)]);
    // The red draw and the counted clear share a batch, which the test on the surface with
    // HTILE finishes before it is checked (P06). The test joins the next batch, which the flip
    // finishes.
    assert_eq!(title.submit(&[clear(&[]), test(0.25)].concat()), Ok(0));
    all_green(&title);
    assert_eq!(batches(), [("target shown", 1, 1), ("alone", 1, 2)]);
    assert_eq!(title.queue.counts().htile_tests, 1);
}
