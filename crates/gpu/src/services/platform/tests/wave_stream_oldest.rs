//! When every run the stream owns is in flight, the next dispatch waits for the oldest alone
//! and records into it: the others stay sent, and the stream is retired whole only later.
use std::sync::Arc;

use crate::services::platform::Context;
use crate::services::platform::wave_stream::{RUNS, WaveStream};

#[test]
fn consumed_status_survives_an_empty_retirement_and_another_failure() {
    let mut fault = None;
    let fail = |text: &str| Err::<(), _>(crate::model::Error::Driver(text.into()));
    let first = super::remember(&mut fault, fail("first")).unwrap_err();
    super::remember(&mut fault, Ok(())).unwrap();
    assert!(super::remember(&mut fault, fail("later")).is_err());
    assert_eq!(fault, Some(first.to_string()));
}

#[test]
fn a_fifth_run_takes_back_the_oldest_and_leaves_the_others_in_flight() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("wave stream fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut stream = WaveStream::create(&context).expect("stream");
    for sent in 1..=RUNS as usize {
        stream.command().expect("a run to record into");
        stream.send().expect("send");
        assert_eq!(stream.sent.len(), sent);
    }
    let retired = stream.retired;
    stream.command().expect("the oldest run, taken back");
    assert_eq!(
        stream.sent.len(),
        RUNS as usize - 1,
        "one run was waited for"
    );
    assert_eq!(stream.retired, retired, "the stream was not retired");
    assert!(stream.in_flight());
    stream.retire().expect("retire");
    assert!(stream.sent.is_empty() && !stream.in_flight());
    assert_eq!(stream.retired, retired + 1);
}

/// With one run sent (the others never made), nothing is taken back: a new run is made.
#[test]
fn a_run_is_made_before_any_is_taken_back() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut stream = WaveStream::create(&context).expect("stream");
    stream.command().expect("first");
    stream.send().expect("send");
    stream.command().expect("second");
    assert_eq!((stream.sent.len(), stream.made), (1, 2));
    stream.retire().expect("retire");
}
