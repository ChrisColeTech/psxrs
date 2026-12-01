#![allow(clippy::expect_used)]

// the shared fixture registers the kernel alone; the audio test builds its own registry
#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{AudioSink, Registry};
use support::{fixture_memory, fixture_registry, query, vec_memory};

fn word(memory: &Arc<Mutex<Vec<u8>>>, address: u64) -> u64 {
    let mut bytes = [0u8; 8];
    vec_memory::read(memory, address, &mut bytes).expect("word");
    u64::from_le_bytes(bytes)
}

/// The ulthread runtime's size rule and its object checks (the thread calls need a backend).
#[test]
fn ult_runtime_sizes_and_states() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x2000);
    let ult = |nid: &str, args: Vec<u64>| query(&registry, "libSceUlt", nid, args, &memory);
    assert_eq!(ult("hZIg1EWGsHM", vec![]), 0);
    assert_eq!(
        ult("grs2pbc2awM", vec![0x40, 3]),
        0x40 * 256 + 3 * 16 * 1024
    );
    assert_eq!(ult("jw9FkZBXo-g", vec![0, 0, 0x40, 3]), 0x8081_0001);
    vec_memory::write(&memory, 0x1000, &[0xff; 16]).expect("fill");
    assert_eq!(ult("jw9FkZBXo-g", vec![0x1000, 0, 0x40, 3]), 0);
    assert_eq!(word(&memory, 0x1000), 0, "the runtime object is cleared");
    assert_eq!(ult("vIuen2qlRmo", vec![0x1004]), 0x8081_0002);
    assert_eq!(ult("vIuen2qlRmo", vec![0]), 0x8081_0001);
    assert_eq!(ult("gCeAI57LGgI", vec![0x1800, 0]), 0x8081_0006);
    assert_eq!(ult("-gxcs521SvA", vec![0x1800]), 0x8081_0006);
    assert_eq!(ult("-gxcs521SvA", vec![0x1000]), 0);
    assert_eq!(ult("-gxcs521SvA", vec![0x1000]), 0x8081_0006);
}

/// A pad port opens after init and reads as a pad that is not connected.
#[test]
fn pad_port_reads_not_connected() {
    let registry = fixture_registry();
    let memory = fixture_memory(0x200);
    let pad = |nid: &str, args: Vec<u64>| query(&registry, "libScePad", nid, args, &memory);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 0, 0, 0]), 0x8092_0005);
    assert_eq!(pad("hv1luiJrqQM", vec![]), 0);
    assert_eq!(pad("xk0AcarP3V4", vec![0xffff_ffff, 0, 0, 0]), 0x8092_0008);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 3, 0, 0]), 0x8092_0007);
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0x8092_0003);
    assert_eq!(pad("xk0AcarP3V4", vec![1, 0, 0, 0]), 1);
    vec_memory::write(&memory, 0x1000, &[0xff; 120]).expect("fill");
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0);
    assert_eq!(
        word(&memory, 0x1000),
        0x8080_8080_0000_0000,
        "no buttons, centred sticks"
    );
    let data = memory.lock().expect("m")[..120].to_vec();
    assert_eq!(data[76], 0, "not connected");
    assert_eq!(data[24..28], 1.0f32.to_le_bytes(), "identity orientation");
    assert_eq!(pad("gjP9-KQzoUk", vec![1, 0x1080]), 0);
    assert_eq!(word(&memory, 0x1080) >> 32, 1920 | 950 << 16);
    assert_eq!(
        memory.lock().expect("m")[0x8c],
        0,
        "information: not connected"
    );
    assert_eq!(pad("clVvL4ZDntw", vec![1, 1]), 0);
    assert_eq!(pad("clVvL4ZDntw", vec![2, 1]), 0x8092_0003);
    assert_eq!(pad("6ncge5+l5Qs", vec![1]), 0);
    assert_eq!(pad("YndgXqQVV7c", vec![1, 0x1000]), 0x8092_0003);
}

struct Recorder(Arc<Mutex<Vec<Vec<i16>>>>);

impl AudioSink for Recorder {
    fn play(&mut self, stereo: &[i16]) -> Result<(), String> {
        self.0.lock().expect("played").push(stereo.to_vec());
        Ok(())
    }
}

/// AudioOut's open checks, then a 256-frame mono buffer played as stereo at the port volume.
#[test]
fn audio_out_checks_and_plays() {
    let mut registry = Registry::default();
    let played = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&played);
    let opener: os::AudioOpener = Arc::new(move |rate| {
        assert_eq!(rate, 48_000);
        Ok(Box::new(Recorder(Arc::clone(&sink))) as Box<dyn AudioSink>)
    });
    os::register_audio_out(&mut registry, opener).expect("audio");
    let memory = fixture_memory(0x400);
    let audio = |nid: &str, args: Vec<u64>| query(&registry, "libSceAudioOut", nid, args, &memory);
    let open = |kind: u64, frames: u64, rate: u64, format: u64| {
        audio("ekNvsT22rsY", vec![0xff, kind, 0, frames, rate, format])
    };
    assert_eq!(open(0, 256, 48_000, 0), 0x8026_000f);
    assert_eq!(audio("JfEPXVxhFqA", vec![]), 0);
    assert_eq!(audio("JfEPXVxhFqA", vec![]), 0x8026_000e);
    assert_eq!(open(9, 256, 48_000, 0), 0x8026_000a);
    assert_eq!(open(0, 256, 44_100, 0), 0x8026_0008);
    assert_eq!(open(0, 300, 48_000, 0), 0x8026_0006);
    assert_eq!(open(0, 256, 48_000, 8), 0x8026_0007);
    assert_eq!(open(0, 256, 48_000, 0), 1);
    assert_eq!(open(0, 256, 48_000, 1), 2);
    for sample in 0..256u64 {
        vec_memory::write(&memory, 0x1000 + sample * 2, &16_384i16.to_le_bytes()).expect("s");
    }
    vec_memory::write(&memory, 0x1300, &16_384i32.to_le_bytes()).expect("volume");
    assert_eq!(audio("b+uAV89IlxE", vec![1, 1, 0x1300]), 0);
    assert_eq!(audio("QOQtbeDqsT4", vec![1, 0x1000]), 256);
    assert_eq!(
        audio("QOQtbeDqsT4", vec![1, 0]),
        0,
        "a null buffer sends nothing"
    );
    assert_eq!(audio("QOQtbeDqsT4", vec![7, 0x1000]), 0x8026_0003);
    let buffers = played.lock().expect("played");
    assert_eq!(buffers.len(), 1);
    assert_eq!(buffers[0].len(), 512);
    assert!(
        buffers[0].iter().all(|sample| *sample == 8191),
        "half scale at -6 dB"
    );
    drop(buffers);
    assert_eq!(audio("s1--uE9mBFw", vec![1]), 0);
    assert_eq!(audio("s1--uE9mBFw", vec![1]), 0x8026_0003);
}
