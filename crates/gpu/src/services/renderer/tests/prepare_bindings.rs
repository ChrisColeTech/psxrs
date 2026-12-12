#![allow(clippy::expect_used)]
use super::Module;
use crate::services::renderer::{
    bound, pool::Pool, read_plan::Plan, request::Bound, stages::Stage,
};
use os::{GuestAccess, RegistryError};
use shader::{ResourcePlan, SamplerResource, ValueId, WordPath};
use std::sync::{Arc, Mutex};

struct Memory {
    bytes: Vec<u8>,
    reads: Mutex<Vec<(u64, usize)>>,
}
impl GuestAccess for Memory {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads
            .lock()
            .expect("reads")
            .push((address, bytes.len()));
        let source = self
            .bytes
            .get(address as usize..address as usize + bytes.len())
            .ok_or_else(|| RegistryError::new("test", "memory", format!("{address:#x}")))?;
        bytes.copy_from_slice(source);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!()
    }
}

#[test]
fn prepare_integrated_ps4_bindings_reduce_64_reads_to_one_and_follow_new_root() {
    let mut resources = ResourcePlan::default();
    for i in 0..64u32 {
        resources.samplers.push(SamplerResource {
            value: ValueId(i),
            location: WordPath::user_data(0).behind(i * 4),
            descriptor: None,
            descriptor_set: 0,
            binding: i,
        });
    }
    let mut bytes = vec![0u8; 0x3000];
    for base in [0x1000, 0x2000] {
        for i in 0..64 {
            let mode = ((i + usize::from(base == 0x2000)) % 3) as u32;
            bytes[base + i * 16..base + i * 16 + 4].copy_from_slice(&mode.to_le_bytes());
        }
    }
    let memory = Memory {
        bytes,
        reads: Mutex::default(),
    };
    let module = Arc::new(Module {
        reads: Plan::bindings(&resources),
        image_reads: Plan::images(&resources),
        stream_reads: Plan::default(),
        untyped_reads: Plan::default(),
        resources,
        gds: None,
        writes_color: false,
        fetched: Vec::new(),
        spirv: Vec::<u32>::new().into(),
        inputs: Vec::new(),
    });
    let mut stage = Stage {
        module,
        hash: 0,
        user_data: vec![0x1000, 0],
        fetch: None,
    };
    let mut pool = Pool::default();
    for base in [0x1000, 0x2000, 0x1000] {
        stage.user_data[0] = base;
        memory.reads.lock().expect("reads").clear();
        let old: Vec<_> = stage
            .module
            .resources
            .samplers
            .iter()
            .map(|r| {
                crate::services::renderer::stages::words_at(
                    &r.location,
                    &stage.user_data,
                    &memory,
                    4,
                )
                .expect("old exact read")
            })
            .collect();
        assert_eq!(memory.reads.lock().expect("reads").len(), 64);
        memory.reads.lock().expect("reads").clear();
        let host = crate::services::platform::HostSpans::new();
        let actual = bound::bound(
            &stage,
            &memory,
            (&|_| None, &|_| None, &host, None),
            &mut pool,
        )
        .expect("real bindings");
        assert_eq!(
            *memory.reads.lock().expect("reads"),
            [(u64::from(base), 1024)],
            "integrated terminal reduction"
        );
        assert_eq!(actual.len(), 64);
        for ((binding, bound), words) in actual.iter().zip(old) {
            let Bound::Sampler(found) = bound else {
                panic!("sampler")
            };
            let expected = crate::services::renderer::samplers::sampler(
                &crate::model::descriptors::Sampler::from_words(
                    words.try_into().expect("four words"),
                ),
            )
            .expect("old decode");
            assert_eq!(found.address, expected.address, "binding {binding}");
            assert_eq!(
                (found.magnify, found.minify, found.mip),
                (expected.magnify, expected.minify, expected.mip)
            );
            assert_eq!(
                (found.levels, found.bias, found.anisotropy),
                (expected.levels, expected.bias, expected.anisotropy)
            );
        }
    }
}

/// Guest memory the test writes between two draws, as the guest's CPU does.
struct Changing(Mutex<Vec<u8>>);
impl GuestAccess for Changing {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let held = self.0.lock().expect("memory");
        let at = address as usize;
        bytes.copy_from_slice(&held[at..at + bytes.len()]);
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!()
    }
}

/// FLWIN C2 (docs/waves/FLWIN.md R2.5): a small read-only buffer is copied as its draw is
/// built. Two draws of one submission read the same constant buffer, and the guest writes it
/// between them: each draw holds the bytes as they were when it was built, and the second's
/// copy is not the first's again.
#[test]
fn a_copied_buffer_is_each_draws_own_snapshot_across_a_guest_write() {
    let mut resources = ResourcePlan::default();
    resources.buffers.push(shader::BufferResource {
        value: ValueId(0),
        location: WordPath::user_data(0),
        stored: false,
        descriptor: None,
        descriptor_set: 0,
        binding: 3,
    });
    let module = Arc::new(Module {
        reads: Plan::bindings(&resources),
        image_reads: Plan::images(&resources),
        stream_reads: Plan::default(),
        untyped_reads: Plan::default(),
        resources,
        gds: None,
        writes_color: false,
        fetched: Vec::new(),
        spirv: Vec::<u32>::new().into(),
        inputs: Vec::new(),
    });
    // A V# of 64 bytes at 0x1000 (no stride: `records` bytes).
    let stage = Stage {
        module,
        hash: 0,
        user_data: vec![0x1000, 0, 64, 0],
        fetch: None,
    };
    let memory = Changing(Mutex::new(vec![0x11; 0x2000]));
    let host = crate::services::platform::HostSpans::new().copying(true);
    assert!(
        host.copies(64),
        "a 64-byte buffer is copied on a card with its own memory"
    );
    let mut pool = Pool::default();
    let mut built = Vec::new();
    for fill in [0x11u8, 0x22] {
        memory.0.lock().expect("memory")[0x1000..0x1040].fill(fill);
        // Each draw begins as `request_draw` begins it.
        pool.draw_begins();
        let device: bound::Device = (&|_| None, &|_| None, &host, None);
        let bound = bound::bound(&stage, &memory, device, &mut pool).expect("bindings");
        let [(3, Bound::Storage(bytes))] = bound.as_slice() else {
            panic!("the buffer is copied: {:?}", bound.len())
        };
        built.push(bytes.to_vec());
    }
    assert_eq!(
        built[0],
        vec![0x11; 64],
        "the first draw keeps the bytes before the write"
    );
    assert_eq!(
        built[1],
        vec![0x22; 64],
        "the second draw sees the guest's write"
    );
}

#[test]
fn only_a_card_with_its_own_memory_copies_and_only_small_buffers() {
    use crate::constants::overlap::COPIED_BUFFER_MOST;
    let spans = |local| crate::services::platform::HostSpans::new().copying(local);
    assert!(spans(true).copies(COPIED_BUFFER_MOST));
    assert!(!spans(true).copies(COPIED_BUFFER_MOST + 1));
    assert!(
        !spans(false).copies(64),
        "a device sharing the host's memory binds in place"
    );
    assert!(!crate::services::platform::HostSpans::new().copies(64));
}
