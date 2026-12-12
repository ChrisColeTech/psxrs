use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc;
use std::time::Duration;

use super::WaveFlight;
use crate::services::executor::DeviceWrites;
use crate::services::platform::Context;
use crate::services::platform::wave_stream::WaveStream;

#[test]
fn a_flight_with_no_stream_never_waits() {
    let flight = WaveFlight::default();
    flight.before_host(0x1000, 4, false).unwrap();
    flight.before_host(0x1000, 4, true).unwrap();
    flight.send().unwrap();
    assert_eq!(flight.retire().unwrap(), None);
    assert_eq!(flight.queued_word(0x1000), None);
    assert!(!flight.flying.load(Ordering::Acquire));
}

/// With nothing in flight the host's question takes no lock: it is answered while another
/// thread holds the stream's.
#[test]
fn a_host_read_with_nothing_in_flight_does_not_take_the_stream_s_lock() {
    let flight = Arc::new(WaveFlight::default());
    let held = flight.stream.lock().unwrap();
    let (asker, answered) = (Arc::clone(&flight), mpsc::channel());
    std::thread::spawn(move || {
        let read = asker.before_host(0x1000, 4, false).is_ok();
        let write = asker.before_host(0x1000, 4, true).is_ok();
        answered.0.send(read && write).ok();
    });
    let answer = answered.1.recv_timeout(Duration::from_secs(5));
    drop(held);
    assert_eq!(answer, Ok(true), "the question waited for the lock");
}

/// The flag follows the stream: set while a run is recorded or sent, clear once retired.
#[test]
fn the_flight_is_flying_from_a_run_s_first_command_until_it_is_retired() {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("wave flight fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let flight = WaveFlight::default();
    *flight.lock() = Some(WaveStream::create(&context).expect("stream"));
    assert!(
        !flight.flying.load(Ordering::Acquire),
        "a stream with no run"
    );
    let begun = flight
        .lock()
        .as_mut()
        .map(|stream| stream.command().is_ok());
    assert_eq!(begun, Some(true));
    assert!(flight.flying.load(Ordering::Acquire), "a run is recording");
    flight.send().expect("send");
    assert!(flight.flying.load(Ordering::Acquire), "a run is sent");
    // Nothing it may write is known: a read elsewhere leaves it in flight.
    flight.before_host(0x1000, 4, false).expect("read");
    assert!(flight.flying.load(Ordering::Acquire));
    flight.retire().expect("retire");
    assert!(!flight.flying.load(Ordering::Acquire), "retired");
}
