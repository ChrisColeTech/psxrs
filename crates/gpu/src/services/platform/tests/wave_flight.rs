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

/// A completion that counts how often the submit was waited for.
struct Counted(std::sync::atomic::AtomicUsize);

impl crate::services::completion::Completion for Counted {
    fn wait(&self, _: u64) -> Result<(), crate::model::Error> {
        Ok(())
    }

    fn sent(&self, _: u64) -> Result<(), crate::model::Error> {
        self.0.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

fn counted() -> (Arc<Counted>, crate::services::completion::Done) {
    let owner = Arc::new(Counted(Default::default()));
    let done = crate::services::completion::Done::new(Arc::clone(&owner) as _, 0);
    (owner, done)
}

#[test]
fn a_run_waits_for_the_draws_it_follows_only_when_it_is_submitted_with_work() {
    let (owner, done) = counted();
    let mut after = Some(done);
    super::follow(&mut after, false).unwrap();
    assert!(
        after.is_some(),
        "a run with nothing in it keeps the draws for the next"
    );
    assert_eq!(owner.0.load(Ordering::Relaxed), 0);
    super::follow(&mut after, true).unwrap();
    assert!(after.is_none());
    assert_eq!(
        owner.0.load(Ordering::Relaxed),
        1,
        "submitted after the draws"
    );
    super::follow(&mut after, true).unwrap();
    assert_eq!(owner.0.load(Ordering::Relaxed), 1, "once");
}

#[test]
fn with_no_stream_the_draws_are_waited_for_at_once() {
    let (owner, done) = counted();
    WaveFlight::default().submit_after(done).unwrap();
    assert_eq!(owner.0.load(Ordering::Relaxed), 1);
}
