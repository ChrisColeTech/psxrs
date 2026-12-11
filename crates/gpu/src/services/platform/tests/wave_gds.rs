//! A GDS transfer is recorded on the queue and not waited for: the fill, the copy in and the
//! copy out land in their order once the stream is retired, and a host read of the copy's
//! target is what retires it. What the device can't make is refused with nothing recorded.
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use os::sections::{GuestSection, GuestSections};

use crate::services::executor::{DeviceWrites, GdsWrite};
use crate::services::platform::{Compute, Context, WaveFlight, WaveRunner};

const BUFFER: u64 = 0x1000_0000;
const BYTES: u64 = 2 << 20;
const PAGE: usize = 0x4000;

/// Page-aligned guest memory the device imports.
struct Memory {
    words: Vec<AtomicU32>,
    first: usize,
}

impl Memory {
    fn new() -> Self {
        let count = (BYTES as usize + PAGE) / 4;
        let words: Vec<_> = (0..count).map(|_| AtomicU32::new(0)).collect();
        let start = words.as_ptr() as usize;
        let first = (start.next_multiple_of(PAGE) - start) / 4;
        Self { words, first }
    }

    fn word(&self, at: usize) -> &AtomicU32 {
        &self.words[self.first + at / 4]
    }
}

impl GuestSections for Memory {
    fn generation(&self) -> u64 {
        0
    }

    fn live(&self) -> Vec<GuestSection> {
        vec![GuestSection {
            address: BUFFER,
            size: BYTES,
            offset: 0,
            serial: 0,
        }]
    }

    fn open(&self, _section: &GuestSection) -> Result<u64, String> {
        Ok(self.words[self.first..].as_ptr() as u64)
    }
}

struct Fixture {
    memory: Memory,
    compute: Compute,
    runner: WaveRunner,
}

fn fixture() -> Option<Fixture> {
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("GDS transfer fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return None;
    }
    let memory = Memory::new();
    let context = Arc::new(Context::create_selected().expect("device"));
    let compute = Compute::create(Arc::clone(&context)).expect("compute");
    let flight = Arc::new(WaveFlight::default());
    let mut runner = WaveRunner::create(context, None, flight).expect("wave runner");
    runner.memory.sync(&memory).expect("import");
    Some(Fixture {
        memory,
        compute,
        runner,
    })
}

fn in_flight(runner: &WaveRunner) -> bool {
    let held = runner.flight.lock();
    held.as_ref().is_some_and(|stream| stream.in_flight())
}

#[test]
fn a_fill_a_copy_in_and_a_copy_out_land_in_order_with_no_wait() {
    let Some(mut it) = fixture() else { return };
    let gds = it.compute.gds_buffer().expect("the GDS");
    it.compute
        .gds_write(0x400, &[0xff; 20])
        .expect("host write");
    it.memory.word(16).store(0x1234_5678, Ordering::Relaxed);
    let (offset, word, bytes) = (0x404, 7, 8);
    let fill = GdsWrite::Fill {
        offset,
        word,
        bytes,
    };
    assert!(it.runner.gds(gds, fill).expect("fill"));
    let (source, offset, bytes) = (BUFFER + 16, 0x40c, 4);
    let copy_in = GdsWrite::In {
        source,
        offset,
        bytes,
    };
    assert!(it.runner.gds(gds, copy_in).expect("copy in"));
    let (offset, target, bytes) = (0x400, BUFFER + 64, 20);
    let out = GdsWrite::Out {
        offset,
        target,
        bytes,
    };
    assert!(it.runner.gds(gds, out).expect("copy out"));
    assert!(in_flight(&it.runner), "recorded, not waited for");
    it.runner.send().expect("send");
    // A read elsewhere doesn't wait; a read of the copy's target retires the stream.
    let flight = Arc::clone(&it.runner.flight);
    flight.before_host(BUFFER + 128, 4, false).expect("apart");
    assert!(in_flight(&it.runner), "a read apart from the target");
    flight.before_host(BUFFER + 64, 4, false).expect("read");
    assert!(!in_flight(&it.runner), "the host read waited for the copy");
    let wanted = [u32::MAX, 7, 7, 0x1234_5678, u32::MAX];
    let found: Vec<u32> = (0..5)
        .map(|at| it.memory.word(64 + at * 4).load(Ordering::Relaxed))
        .collect();
    assert_eq!(
        found, wanted,
        "guest memory holds the GDS as the queue left it"
    );
    let mut left = [0u8; 20];
    it.compute.gds_read(0x400, &mut left).expect("host read");
    let wanted: Vec<u8> = wanted.iter().flat_map(|word| word.to_le_bytes()).collect();
    assert_eq!(left.to_vec(), wanted);
}

#[test]
fn a_host_write_of_a_copy_s_source_waits_for_the_copy() {
    let Some(mut it) = fixture() else { return };
    let gds = it.compute.gds_buffer().expect("the GDS");
    it.memory.word(32).store(9, Ordering::Relaxed);
    let (source, offset, bytes) = (BUFFER + 32, 0x10, 4);
    let copy_in = GdsWrite::In {
        source,
        offset,
        bytes,
    };
    assert!(it.runner.gds(gds, copy_in).expect("copy in"));
    let flight = Arc::clone(&it.runner.flight);
    flight.before_host(BUFFER + 32, 4, true).expect("write");
    assert!(!in_flight(&it.runner), "the host write waited for the copy");
    let mut left = [0u8; 4];
    it.compute.gds_read(0x10, &mut left).expect("host read");
    assert_eq!(u32::from_le_bytes(left), 9);
}

#[test]
fn what_the_device_cannot_make_is_refused_with_nothing_recorded() {
    let Some(mut it) = fixture() else { return };
    let gds = it.compute.gds_buffer().expect("the GDS");
    let (word, target, source) = (1, BUFFER + BYTES, BUFFER - 4);
    let refused = [
        GdsWrite::Fill {
            offset: 0x402,
            word,
            bytes: 8,
        },
        GdsWrite::Fill {
            offset: 0x400,
            word,
            bytes: 6,
        },
        GdsWrite::Out {
            offset: 0,
            target,
            bytes: 4,
        },
        GdsWrite::In {
            source,
            offset: 0,
            bytes: 8,
        },
    ];
    for write in refused {
        assert!(!it.runner.gds(gds, write).expect("refusal"), "{write:?}");
    }
    assert!(!in_flight(&it.runner), "nothing was recorded");
}
