#![allow(clippy::expect_used)]

//! Flips and interrupts with a host that runs the GPU's work on its own thread (docs/12 F1):
//! a flip is presented later, after what was submitted before. A CPU flip completes by the
//! flip rate alone, without waiting for that present (X9-NEP §3); end-of-pipe interrupts
//! arrive through the sink the GnmDriver attached.

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
mod video_out_fixture;

use os::GraphicsEvent;
use video_out_fixture::fixture;

const SUBMIT_FLIP: &str = "U46NwOiJpys";
const IS_FLIP_PENDING: &str = "zgXifHT9ErY";

/// Waits up to 2 s for no flip to be pending.
fn settles(f: &video_out_fixture::Fixture) -> bool {
    for _ in 0..2_000 {
        if f.video(IS_FLIP_PENDING, vec![1]) == 0 {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    false
}

/// A CPU flip completes by the flip rate while its present is still held behind the work
/// before it; the presents then run in order. Before X9-NEP §3 it stayed pending until its
/// present, so the second flip below was refused (queue full with one buffer).
#[test]
fn a_cpu_flip_completes_before_its_present() {
    let f = fixture();
    *f.host.held.lock().expect("held") = Some(Vec::new());
    f.attribute(1280, 1280, 1);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("w3BY+tAEiQY", vec![1, 0, 0x1200, 1, 0x1100]), 0);
    assert_eq!(f.video(SUBMIT_FLIP, vec![1, 0, 1, 7]), 0);
    assert!(f.host.presented.lock().expect("presented").is_empty());
    assert!(settles(&f), "the first flip never completed");
    assert_eq!(f.video(SUBMIT_FLIP, vec![1, 0, 1, 8]), 0);
    assert!(settles(&f), "the second flip never completed");
    assert!(f.host.presented.lock().expect("presented").is_empty());
    f.host.run_held().expect("presented");
    assert_eq!(f.host.presented.lock().expect("presented").len(), 2);
}

/// The GnmDriver gives the host its interrupt sink when it registers, and the sink raises.
#[test]
fn the_driver_attaches_its_interrupts() {
    let f = fixture();
    let sink = f.host.sink.lock().expect("sink").clone();
    let sink = sink.expect("attached");
    sink(GraphicsEvent::EndOfPipe { ident: 0 }).expect("raised");
}
