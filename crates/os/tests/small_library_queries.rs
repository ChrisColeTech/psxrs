//! GTA VI's single calls into small libraries: libc's heap reports, libSceFont's close and bidi
//! level, `sceHttpUriEscape`, and the pad speaker's mix level on an audio port.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{AudioHost, AudioSink, Backend, Call, Registry, RegistryError};
use support::{QueryArgs, fixture_memory, fixture_registry, query, vec_memory};

fn put(memory: &Arc<Mutex<Vec<u8>>>, address: u64, bytes: &[u8]) {
    vec_memory::write(memory, address, bytes).expect("put");
}

fn get(memory: &Arc<Mutex<Vec<u8>>>, address: u64, length: usize) -> Vec<u8> {
    let mut bytes = vec![0; length];
    vec_memory::read(memory, address, &mut bytes).expect("get");
    bytes
}

fn refused(registry: &Registry, library: &str, nid: &str, integers: Vec<u64>) -> RegistryError {
    let memory = fixture_memory(0x10);
    let args = QueryArgs { integers, memory };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: library,
        nid,
        caller: 0x4000,
        args: &args,
    };
    registry.call(call).expect_err("refused")
}

#[test]
fn heap_reports_and_fonts() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x800));
    let call = |library, nid, integers| query(&registry, library, nid, integers, &memory);
    let libc = "libSceLibcInternalExt";
    put(&memory, 0x1000, b"game heap\0");
    assert_eq!(call(libc, "EHsF2i9FXPM", vec![0x1000]), 0);
    assert_eq!(call(libc, "EHsF2i9FXPM", vec![0]), 0);
    put(&memory, 0x1000 + 0x3b0, b"mspace\0");
    put(&memory, 0x1000 + 0x3f4, &3u32.to_le_bytes());
    assert_eq!(call(libc, "al3JzFI9MQ0", vec![0x1000, 0x1100, 1]), 0);
    let error = refused(&registry, libc, "al3JzFI9MQ0", vec![0, 0, 1]);
    assert!(error.to_string().contains("null"), "{error}");

    assert_eq!(call("libSceFont", "vzHs3C8lWJk", vec![0x1000]), 0x8046_0005);
    put(&memory, 0x1000 + 0x38, &0x0300_0000u64.to_le_bytes());
    assert_eq!(call("libSceFont", "6DFUkCwQLa8", vec![0x1000, 0x1600]), 0);
    assert_eq!(get(&memory, 0x1600, 4), 3u32.to_le_bytes());
    assert_eq!(
        call("libSceFont", "6DFUkCwQLa8", vec![0, 0x1600]),
        0x8046_0002
    );
}

#[test]
fn a_uri_is_escaped() {
    let (registry, memory) = (fixture_registry(), fixture_memory(0x200));
    let call = |integers| query(&registry, "libSceHttp", "YuOW3dDAKYc", integers, &memory);
    put(&memory, 0x1000, b"a b/~\xff\0");
    assert_eq!(call(vec![0, 0x1100, 0, 0x1000]), 0);
    assert_eq!(get(&memory, 0x1100, 8), 13u64.to_le_bytes(), "the size");
    assert_eq!(call(vec![0x1180, 0, 12, 0x1000]), 0x8043_1022, "too small");
    assert_eq!(call(vec![0x1180, 0, 13, 0x1000]), 0);
    assert_eq!(get(&memory, 0x1180, 13), b"a%20b%2F~%FF\0".to_vec());
    assert_eq!(call(vec![0, 0, 0, 0x1000]), 0x8043_11fe);
    assert_eq!(call(vec![0x1180, 0, 13, 0]), 0x8043_11fe);
}

struct Sink(Arc<Mutex<Vec<Vec<i16>>>>);

impl AudioSink for Sink {
    fn write(&mut self, samples: &[i16]) -> Result<(), RegistryError> {
        self.0.lock().expect("buffers").push(samples.to_vec());
        Ok(())
    }
}

#[derive(Default)]
struct Host(Arc<Mutex<Vec<Vec<i16>>>>);

impl AudioHost for Host {
    fn open(&self, _: u32, _: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        Ok(Box::new(Sink(Arc::clone(&self.0))))
    }
}

#[test]
fn a_pad_speaker_plays_at_its_mix_level() {
    let host = Arc::new(Host::default());
    let mut registry = Registry::default();
    os::register_audio_out(&mut registry, Arc::clone(&host) as Arc<dyn AudioHost>)
        .expect("audio out");
    let memory = fixture_memory(0x400);
    let call = |nid, integers| query(&registry, "libSceAudioOut", nid, integers, &memory);
    let mix = "wVwPU50pS1c";
    assert_eq!(call(mix, vec![1, 0x4000]), 0x8026_000f, "not initialized");
    assert_eq!(call("JfEPXVxhFqA", vec![]), 0);
    let open = |kind| call("ekNvsT22rsY", vec![0x1000_0000, kind, 0, 256, 48_000, 0]);
    let (main, pad) = (open(0), open(4));
    assert_eq!(
        call(mix, vec![main, 0x4000]),
        0x8026_000a,
        "not a pad speaker"
    );
    assert_eq!(call(mix, vec![pad, 0x8001]), 0x8026_0014);
    assert_eq!(call(mix, vec![pad, 0x4000]), 0);
    put(&memory, 0x1000, &[0x00, 0x10].repeat(256));
    assert_eq!(call("QOQtbeDqsT4", vec![pad, 0x1000]), 256);
    let played = host
        .0
        .lock()
        .expect("buffers")
        .last()
        .cloned()
        .expect("a buffer");
    assert!(
        played.iter().all(|sample| *sample == 0x800),
        "{:x?}",
        &played[..4]
    );
}
