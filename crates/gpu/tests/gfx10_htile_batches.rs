#![allow(clippy::expect_used)]

//! Depth tests on a surface with HTILE in batches, on physical device 1. Opt-in:
//! `PSXRS_VULKAN=1`. A test is checked when it is recorded and joins the open batch; a clear
//! joins it counted and waits, and the first test after it finishes that batch (`alone`, with
//! the draws before the clear) before it is checked (P06); every point where the CPU could act still
//! finishes the batch, and a test after it is refused; a guest write to HTILE between two tests
//! of one batch refuses the second, and the first is still drawn. Each condition of the study
//! (`docs/waves/TETRIS.md`, W-HTILE) has a case here. The batches are counted by the process,
//! so this program has one test, which takes them before each case.

#[path = "support/gfx10_htile.rs"]
mod htile;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use htile::{AROUND, HTILE, RED, clear, prepared, refused, shade, test};
use title::{LABEL, Title, flip};
use words::{context, packet};

const GREEN: [u8; 4] = [0, 255, 0, 255];
const SHOWN_RED: [u8; 4] = [255, 0, 0, 255];
const POINT: &str = "could have let the CPU clear it again";

/// The batches that ended since the last call, by reason: (reason, batches, draws).
fn batches() -> Vec<(&'static str, u64, u64)> {
    let all = gpu::take_flushes().into_iter();
    all.filter(|(_, batches, _)| *batches > 0).collect()
}

/// A test that passes everywhere after a clear to 0.5 and writes 0.25 in red, with no flip.
fn writes_red() -> Vec<Vec<u32>> {
    let mut write = test(0.25);
    write[4] = [context(0, &[0]), context(0x200, &[0x16])].concat();
    write[5] = shade(0.25, RED);
    write.truncate(6);
    write
}

fn shown(title: &Title, wanted: [u8; 4], name: &str) {
    let texels = title.frame();
    assert!(
        texels.iter().all(|it| *it == wanted),
        "{name}: {:?}",
        texels[0]
    );
}

/// `WAIT_UNTIL_SAFE` for buffer 0.
fn wait_safe() -> Vec<u32> {
    let mut wait = packet(0x10, &[1, 0, 0]);
    wait[0] |= 6 << 2;
    wait
}

#[test]
fn tests_share_a_batch_and_each_condition_still_ends_one() {
    let Some(_) = prepared() else { return };
    batches();
    // Two tests after a clear share one batch. The second reads the depth that the first
    // wrote in the same batch: nearer than 0.25 passes, farther doesn't, as drawn alone.
    for (z, wanted) in [(0.125, GREEN), (0.375, SHOWN_RED)] {
        let title = prepared().expect("the device");
        let before = title.get(AROUND.0, AROUND.1);
        assert_eq!(
            title.submit(&[clear(&[]), writes_red(), test(z)].concat()),
            Ok(0)
        );
        shown(&title, wanted, "two tests");
        assert_eq!(batches(), [("target shown", 1, 2), ("alone", 1, 2)], "{z}");
        assert_eq!(title.queue.counts().htile_tests, 2);
        assert_eq!(title.get(AROUND.0, AROUND.1), before, "never written");
    }
    // Alternating clears and tests keep their waits: each test after a clear ends the batch
    // that holds it (the first test, the red draw and the second clear end together), and
    // the last test sees 0.5.
    let title = prepared().expect("the device");
    let all = [clear(&[]), writes_red(), clear(&[]), test(0.375)].concat();
    assert_eq!(title.submit(&all), Ok(0));
    shown(&title, GREEN, "a clear between");
    assert_eq!(batches(), [("target shown", 1, 1), ("alone", 2, 5)]);
    // Each point between two tests ends the batch before it acts, and the test after it is
    // refused. A write ends nothing, and the buffer's end, after the stop, finishes the first.
    let label = LABEL as u32;
    for (name, point, reason) in [
        ("a write", packet(0x37, &[0x500, label, 0, 5]), "buffer end"),
        (
            "a release",
            packet(0x49, &[0x514, 0x4000_0000, label, 0, 5, 0, 0]),
            "end of pipe",
        ),
        (
            "a met wait",
            packet(0x3c, &[0x13, label, 0, 0, 0xf, 0]),
            "wait",
        ),
        ("a safe wait", wait_safe(), "wait"),
        ("a flip", flip(), "target shown"),
    ] {
        let title = prepared().expect("the device");
        let all = [clear(&[]), writes_red(), vec![point], test(0.125)].concat();
        println!("{name}");
        refused(&title, &all, &["HTILE at 0x80000", POINT]);
        assert_eq!(batches(), [(reason, 1, 1), ("alone", 1, 2)], "{name}");
        assert_eq!(title.queue.counts().htile_tests, 1, "{name}");
        assert_eq!(title.submit(&[flip()]), Ok(0), "{name}");
        shown(&title, SHOWN_RED, name);
    }
    // A guest write to HTILE after the first test's check, while it is only recorded: the
    // second test's own check finds it, and the first test is still drawn.
    let title = prepared().expect("the device");
    let changed = vec![title.get(HTILE, 1)[0] ^ 0xff];
    // Two reads for the clear (queued, settled) and one at the first test come before it.
    title.write_after_reads(HTILE, 3, changed);
    let all = [clear(&[]), writes_red(), test(0.125)].concat();
    refused(
        &title,
        &all,
        &["HTILE at 0x80000", "which something wrote after"],
    );
    assert_eq!(batches(), [("buffer end", 1, 1), ("alone", 1, 2)]);
    assert_eq!(title.queue.counts().htile_tests, 1);
    assert_eq!(title.submit(&[flip()]), Ok(0));
    shown(&title, SHOWN_RED, "a guest write");
}
