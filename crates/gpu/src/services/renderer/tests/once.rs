use std::sync::atomic::{AtomicU64, Ordering};

use ash::vk;
use os::{GuestAccess, RegistryError};

use super::{Raw, stream_bytes};
use crate::services::renderer::pool::Pool;
use crate::services::renderer::request::{StreamBytes, VertexStream};

/// Guest memory from address 0 that counts its reads and their bytes.
struct Counting(Vec<u8>, AtomicU64, AtomicU64);

impl GuestAccess for Counting {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let start = address as usize;
        let held = self.0.get(start..start + bytes.len());
        let held = held.ok_or_else(|| RegistryError::new("test", "read", "outside"))?;
        bytes.copy_from_slice(held);
        self.1.fetch_add(1, Ordering::Relaxed);
        self.2.fetch_add(bytes.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test", "write", "not written"))
    }
}

fn stream(bytes: impl Into<StreamBytes>) -> VertexStream {
    VertexStream {
        location: 0,
        format: vk::Format::R32G32B32A32_SFLOAT,
        stride: 16,
        offset: 0,
        per_instance: false,
        bytes: bytes.into(),
    }
}

/// Two streams of one draw with the same range read it once and get the same bytes. A range
/// that only overlaps, and a stream that isn't on the draw's list, are read again, and so is
/// the same range in the next draw.
#[test]
fn a_range_is_read_once_in_a_draw_and_again_in_the_next() {
    let bytes: Vec<u8> = (0..8192u32).map(|it| (it * 13 + 1) as u8).collect();
    let memory = Counting(bytes.clone(), AtomicU64::new(0), AtomicU64::new(0));
    let counts = || {
        let reads = memory.1.load(Ordering::Relaxed);
        (reads, memory.2.load(Ordering::Relaxed))
    };
    let mut pool = Pool::default();
    // One draw: the list of raw ranges and its streams.
    let (mut raw, mut streams): (Vec<Raw>, Vec<VertexStream>) = (Vec::new(), Vec::new());
    let mut next = |raw: &[Raw], streams: &[VertexStream], at: u64, length: u64| {
        let read = stream_bytes((raw, streams), (&memory, &mut pool), at, length);
        read.expect("bytes")
    };
    let first = next(&raw, &streams, 256, 4096);
    assert_eq!(*first, bytes[256..256 + 4096]);
    streams.push(stream(first));
    raw.push((256, 4096, 0));
    let second = next(&raw, &streams, 256, 4096);
    assert_eq!(*second, bytes[256..256 + 4096]);
    assert_eq!(
        counts(),
        (1, 4096),
        "the same range in the same draw: one read"
    );
    let overlapping = next(&raw, &streams, 256, 2048);
    assert_eq!(*overlapping, bytes[256..256 + 2048]);
    assert_eq!(
        counts(),
        (2, 4096 + 2048),
        "a range that only overlaps is read"
    );
    // A stream whose bytes were converted is in `streams` but not on the list.
    streams.push(stream(vec![0; 64]));
    let elsewhere = next(&raw, &streams, 4096, 64);
    assert_eq!(*elsewhere, bytes[4096..4096 + 64]);
    assert_eq!(counts().0, 3);
    // The next draw starts with nothing on its list.
    let again = next(&[], &[], 256, 4096);
    assert_eq!(*again, bytes[256..256 + 4096]);
    assert_eq!(
        counts(),
        (4, 4096 * 2 + 2048 + 64),
        "the next draw reads it again"
    );
}
