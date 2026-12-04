#![allow(clippy::expect_used)]

//! Flips and interrupts with a host that runs the GPU's work on its own thread (docs/12 F1):
//! a flip is presented later, after what was submitted before, and counts as pending until
//! then; end-of-pipe interrupts arrive through the sink the GnmDriver attached.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
mod video_out_fixture;

use os::GraphicsEvent;
use video_out_fixture::fixture;

const SUBMIT_FLIP: &str = "U46NwOiJpys";
const IS_FLIP_PENDING: &str = "zgXifHT9ErY";
const QUEUE_FULL: u64 = 0x8029_0012;

/// A flip handed to the host is pending until it is presented, and a full queue counts it:
/// with one buffer registered, a second flip is refused before the first was presented.
#[test]
fn a_flip_not_presented_yet_is_pending() {
    let f = fixture();
    *f.host.held.lock().expect("held") = Some(Vec::new());
    f.attribute(1280, 1280, 1);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("w3BY+tAEiQY", vec![1, 0, 0x1200, 1, 0x1100]), 0);
    assert_eq!(f.video(SUBMIT_FLIP, vec![1, 0, 1, 7]), 0);
    assert!(f.host.presented.lock().expect("presented").is_empty());
    assert_eq!(f.video(IS_FLIP_PENDING, vec![1]), 1);
    assert_eq!(f.video(SUBMIT_FLIP, vec![1, 0, 1, 8]), QUEUE_FULL);
    f.host.run_held().expect("presented");
    assert_eq!(f.host.presented.lock().expect("presented").len(), 1);
    // Presented: the flip is queued and completes now or at a vblank.
    for _ in 0..2_000 {
        if f.video(IS_FLIP_PENDING, vec![1]) == 0 {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the presented flip never completed");
}

/// The GnmDriver gives the host its interrupt sink when it registers, and the sink raises.
#[test]
fn the_driver_attaches_its_interrupts() {
    let f = fixture();
    let sink = f.host.sink.lock().expect("sink").clone();
    let sink = sink.expect("attached");
    sink(GraphicsEvent::EndOfPipe { ident: 0 }).expect("raised");
}
