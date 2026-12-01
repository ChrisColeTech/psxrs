//! `libSceAudioOut` against a sink that records what it is given. The expected codes and
//! orders are the reference's (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{AudioHost, AudioSink, Backend, Call, Registry, RegistryError};
use support::{QueryArgs, fixture_memory, fixture_registry, query};

/// The startup registration carries the five functions the titles import. Nothing is opened
/// on the host until a title opens a port.
#[test]
fn the_startup_registry_has_the_five_imported_functions() {
    let registry = fixture_registry();
    for nid in [INIT, OPEN, OUTPUT, SET_VOLUME, CLOSE] {
        assert!(registry.contains(LIBRARY, nid), "{nid}");
    }
    let memory = fixture_memory(16);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, 0], &memory),
        0x8026_000f
    );
}

const LIBRARY: &str = "libSceAudioOut";
const INIT: &str = "JfEPXVxhFqA";
const OPEN: &str = "ekNvsT22rsY";
const OUTPUT: &str = "QOQtbeDqsT4";
const SET_VOLUME: &str = "b+uAV89IlxE";
const CLOSE: &str = "s1--uE9mBFw";
const S16_STEREO: u64 = 1;
const FLOAT_MONO: u64 = 3;
const BUFFER: u64 = 0x1000;

/// What every opened stream was asked for, and every buffer written, in order.
#[derive(Default)]
struct Recorder {
    streams: Mutex<Vec<(u32, u16)>>,
    buffers: Arc<Mutex<Vec<Vec<i16>>>>,
}

struct RecordingSink(Arc<Mutex<Vec<Vec<i16>>>>);

impl AudioSink for RecordingSink {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        self.0.lock().expect("buffers").push(samples.to_vec());
        Ok(())
    }
}

impl AudioHost for Recorder {
    fn open(&self, sample_rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        self.streams
            .lock()
            .expect("streams")
            .push((sample_rate, channels));
        Ok(Box::new(RecordingSink(Arc::clone(&self.buffers))))
    }
}

fn fixture() -> (Registry, Arc<Recorder>) {
    let recorder = Arc::new(Recorder::default());
    let mut registry = Registry::default();
    os::register_audio_out(&mut registry, Arc::clone(&recorder) as Arc<dyn AudioHost>)
        .expect("register audio out");
    (registry, recorder)
}

fn open(registry: &Registry, kind: u64, frames: u64, rate: u64, param: u64) -> u64 {
    let memory = fixture_memory(16);
    let arguments = vec![0x1000_0000, kind, 0, frames, rate, param];
    query(registry, LIBRARY, OPEN, arguments, &memory)
}

#[test]
fn open_checks_its_arguments_in_the_reference_order() {
    let (registry, recorder) = fixture();
    let memory = fixture_memory(16);
    assert_eq!(open(&registry, 0, 256, 48_000, S16_STEREO), 0x8026_000f);
    assert_eq!(query(&registry, LIBRARY, INIT, vec![], &memory), 0);
    assert_eq!(
        query(&registry, LIBRARY, INIT, vec![], &memory),
        0x8026_000e
    );
    assert_eq!(open(&registry, 5, 256, 48_000, S16_STEREO), 0x8026_000a);
    assert_eq!(open(&registry, 0, 256, 44_100, S16_STEREO), 0x8026_0008);
    assert_eq!(open(&registry, 0, 1000, 48_000, S16_STEREO), 0x8026_0006);
    assert_eq!(open(&registry, 0, 256, 48_000, 8), 0x8026_0007);
    assert_eq!(open(&registry, 0, 256, 48_000, 3 << 16), 0x8026_0007);
    assert!(recorder.streams.lock().expect("streams").is_empty());
    // Handles count from one; the pad speaker and aux types are ports like any other.
    assert_eq!(open(&registry, 0, 256, 48_000, S16_STEREO), 1);
    assert_eq!(open(&registry, 127, 2048, 48_000, FLOAT_MONO), 2);
    let streams = recorder.streams.lock().expect("streams").clone();
    assert_eq!(streams, [(48_000, 2), (48_000, 1)]);
    // Twenty-two ports, then the table is full.
    for handle in 3..=22 {
        assert_eq!(open(&registry, 1, 256, 48_000, S16_STEREO), handle);
    }
    assert_eq!(open(&registry, 1, 256, 48_000, S16_STEREO), 0x8026_0005);
    // An eight-channel format is valid on the console and not carried here: it fails by name.
    let args = QueryArgs {
        integers: vec![0, 0, 0, 256, 48_000, 2],
        memory: fixture_memory(16),
    };
    let error = registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: LIBRARY,
            nid: OPEN,
            caller: 0x4000,
            args: &args,
        })
        .expect_err("eight channels");
    assert!(error.to_string().contains("sceAudioOutOpen"), "{error}");
}

#[test]
fn output_plays_the_guest_buffer_with_each_channel_volume() {
    let (registry, recorder) = fixture();
    let memory = fixture_memory(4096);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        0x8026_000f
    );
    query(&registry, LIBRARY, INIT, vec![], &memory);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        0x8026_0003
    );
    assert_eq!(open(&registry, 0, 256, 48_000, S16_STEREO), 1);
    {
        let mut bytes = memory.lock().expect("memory");
        for frame in 0..256 {
            bytes[frame * 4..frame * 4 + 2].copy_from_slice(&1000_i16.to_le_bytes());
            bytes[frame * 4 + 2..frame * 4 + 4].copy_from_slice(&(-2000_i16).to_le_bytes());
        }
        // The volume array sits after the buffer: left at half of unity.
        bytes[2048..2052].copy_from_slice(&16_384_i32.to_le_bytes());
    }
    // Frames times channels.
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        512
    );
    let volume = vec![1, 0b01, BUFFER + 2048];
    assert_eq!(query(&registry, LIBRARY, SET_VOLUME, volume, &memory), 0);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        512
    );
    // A null buffer plays nothing; an unmapped one is the pointer error.
    assert_eq!(query(&registry, LIBRARY, OUTPUT, vec![1, 0], &memory), 0);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, 0x90_0000], &memory),
        0x8026_0004
    );
    let buffers = recorder.buffers.lock().expect("buffers").clone();
    assert_eq!(buffers.len(), 2);
    assert_eq!(buffers[0][..4], [1000, -2000, 1000, -2000]);
    assert_eq!(buffers[1][..4], [500, -2000, 500, -2000]);
    assert_eq!(buffers[1].len(), 512);
    // After a close the handle names nothing.
    assert_eq!(query(&registry, LIBRARY, CLOSE, vec![1], &memory), 0);
    assert_eq!(
        query(&registry, LIBRARY, CLOSE, vec![1], &memory),
        0x8026_0003
    );
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        0x8026_0003
    );
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![0, BUFFER], &memory),
        0x8026_0003
    );
}

/// `sceAudioOutOutputs`: a list of (handle, buffer) entries played in order.
#[test]
fn outputs_plays_every_entry_and_stops_at_the_first_failure() {
    const OUTPUTS: &str = "w3PdaSTSwGE";
    let (registry, recorder) = fixture();
    let memory = fixture_memory(4096);
    query(&registry, LIBRARY, INIT, vec![], &memory);
    assert_eq!(open(&registry, 0, 256, 48_000, S16_STEREO), 1);
    assert_eq!(open(&registry, 1, 256, 48_000, 0), 2);
    let list = BUFFER + 3072;
    {
        let mut bytes = memory.lock().expect("memory");
        bytes[..2].copy_from_slice(&7_i16.to_le_bytes());
        let entries = [(1u64, BUFFER), (2, BUFFER), (9, BUFFER), (1, BUFFER)];
        for (index, (handle, buffer)) in entries.into_iter().enumerate() {
            let at = 3072 + index * 16;
            bytes[at..at + 8].copy_from_slice(&handle.to_le_bytes());
            bytes[at + 8..at + 16].copy_from_slice(&buffer.to_le_bytes());
        }
    }
    // two entries: the stereo port, then the mono one, whose count is returned
    assert_eq!(
        query(&registry, LIBRARY, OUTPUTS, vec![list, 2], &memory),
        256
    );
    let lengths = |recorder: &Recorder| -> Vec<usize> {
        let buffers = recorder.buffers.lock().expect("buffers");
        buffers.iter().map(Vec::len).collect()
    };
    assert_eq!(lengths(&recorder), [512, 256]);
    assert_eq!(recorder.buffers.lock().expect("buffers")[1][0], 7);
    // the third entry names no port: its code comes back and the fourth is not played
    let code = query(&registry, LIBRARY, OUTPUTS, vec![list, 4], &memory);
    assert_eq!(code, 0x8026_0003);
    assert_eq!(lengths(&recorder).len(), 4);
    assert_eq!(
        query(&registry, LIBRARY, OUTPUTS, vec![0, 1], &memory),
        0x8026_0004
    );
}

#[test]
fn float_buffers_become_sixteen_bit_samples() {
    let (registry, recorder) = fixture();
    let memory = fixture_memory(4096);
    query(&registry, LIBRARY, INIT, vec![], &memory);
    assert_eq!(open(&registry, 0, 256, 48_000, FLOAT_MONO), 1);
    {
        let mut bytes = memory.lock().expect("memory");
        for (frame, value) in [0.5_f32, -1.0, 2.0, 0.0].into_iter().enumerate() {
            bytes[frame * 4..frame * 4 + 4].copy_from_slice(&value.to_le_bytes());
        }
    }
    assert_eq!(
        query(&registry, LIBRARY, OUTPUT, vec![1, BUFFER], &memory),
        256
    );
    let buffers = recorder.buffers.lock().expect("buffers").clone();
    // Full scale is 32767; a float past 1.0 clips there.
    assert_eq!(buffers[0][..4], [16_383, -32_767, 32_767, 0]);
}
