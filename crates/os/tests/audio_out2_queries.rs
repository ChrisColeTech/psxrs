//! `libSceAudioOut2` through the registry against a host that records what it is given: a
//! user, a context (one stereo stream), a bed port whose PCM and gains a push mixes into
//! that stream, the repeat of a rewritten buffer, and the checks around them (rps5e and
//! AnyPS5, docs/waves/GTA6.md).
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::{AudioHost, AudioSink, Registry, RegistryError};
use support::{fixture_memory, query};

const LIBRARY: &str = "libSceAudioOut2";
const INITIALIZE: &str = "g2tViFIohHE";
const USER_CREATE: &str = "xywYcRB7nbQ";
const USER_DESTROY: &str = "IaZXJ9M79uo";
const RESET_PARAM: &str = "t5YrizufpQc";
const CONTEXT_CREATE: &str = "0x6o1VVAYSY";
const PUSH: &str = "aII9h5nli9U";
const PORT_CREATE: &str = "JK2wamZPzwM";
const PORT_DESTROY: &str = "cd+Rtw+D1x8";
const PORT_ATTRIBUTES: &str = "8XTArSPyWHk";
const PORT_STATE: &str = "gatEUKG+Ea4";
const SPEAKER_INFO: &str = "DImz2Ft9E2g";

const PARAM: u64 = 0x1000;
const USER: u64 = 0x1040;
const CONTEXT: u64 = 0x1048;
const PORT: u64 = 0x1050;
const PORT_PARAM: u64 = 0x1080;
const LIST: u64 = 0x10c0;
const POINTER: u64 = 0x1100;
const GAINS: u64 = 0x1108;
const PCM: u64 = 0x1120;
const RECORD: u64 = 0x1200;
const FRAMES: u32 = 4;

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
    fn open(&self, rate: u32, channels: u16) -> Result<Box<dyn AudioSink>, RegistryError> {
        self.streams.lock().expect("streams").push((rate, channels));
        Ok(Box::new(RecordingSink(Arc::clone(&self.buffers))))
    }
}

struct Fixture {
    registry: Registry,
    recorder: Arc<Recorder>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    fn new() -> Self {
        let recorder = Arc::new(Recorder::default());
        let mut registry = Registry::default();
        os::register_audio_out(&mut registry, Arc::clone(&recorder) as Arc<dyn AudioHost>)
            .expect("register audio out");
        let memory = fixture_memory(0x400);
        Self {
            registry,
            recorder,
            memory,
        }
    }

    fn call(&self, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, LIBRARY, nid, arguments, &self.memory)
    }

    fn put(&self, address: u64, bytes: &[u8]) {
        let at = (address - 0x1000) as usize;
        self.memory.lock().expect("memory")[at..at + bytes.len()].copy_from_slice(bytes);
    }

    fn get(&self, address: u64, length: usize) -> Vec<u8> {
        let at = (address - 0x1000) as usize;
        self.memory.lock().expect("memory")[at..at + length].to_vec()
    }

    fn word(&self, address: u64) -> u64 {
        u64::from_le_bytes(self.get(address, 8).try_into().expect("word"))
    }

    /// A port param: type, data format, 48 kHz, user.
    fn port_param(&self, kind: u16, format: u32, user: u64) {
        let mut param = [0u8; 0x40];
        param[0..2].copy_from_slice(&kind.to_le_bytes());
        param[4..8].copy_from_slice(&format.to_le_bytes());
        param[8..12].copy_from_slice(&48_000u32.to_le_bytes());
        param[0x10..0x18].copy_from_slice(&user.to_le_bytes());
        self.put(PORT_PARAM, &param);
    }

    /// The attribute list: PCM (pointer at POINTER) and gains (two floats at GAINS).
    fn attributes(&self) {
        let mut list = [0u8; 0x30];
        list[8..16].copy_from_slice(&POINTER.to_le_bytes());
        list[16..24].copy_from_slice(&8u64.to_le_bytes());
        list[0x18..0x1c].copy_from_slice(&1u32.to_le_bytes());
        list[0x20..0x28].copy_from_slice(&GAINS.to_le_bytes());
        list[0x28..0x30].copy_from_slice(&8u64.to_le_bytes());
        self.put(LIST, &list);
    }
}

fn floats(values: &[f32]) -> Vec<u8> {
    values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect()
}

#[test]
fn a_bed_port_plays_its_pcm_with_its_gains_through_the_context_stream() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture.call(SPEAKER_INFO, vec![RECORD, 0]),
        0x8026_8006,
        "not initialized"
    );
    assert_eq!(fixture.call(INITIALIZE, vec![]), 0);
    assert_eq!(fixture.call(INITIALIZE, vec![]), 0x8026_8004, "already");
    assert_eq!(
        fixture.call(USER_CREATE, vec![u64::from(u32::MAX), USER]),
        0x8026_8010
    );
    assert_eq!(fixture.call(USER_CREATE, vec![1, USER]), 0);
    let user = fixture.word(USER);
    assert_eq!(fixture.call(RESET_PARAM, vec![PARAM]), 0);
    let param = fixture.get(PARAM, 0x18);
    let defaults: Vec<u32> = param
        .chunks(4)
        .map(|word| u32::from_le_bytes(word.try_into().expect("u32")))
        .collect();
    assert_eq!(defaults, vec![256, 256, 0, 4, 512, 1]);
    fixture.put(PARAM + 0x10, &FRAMES.to_le_bytes());
    assert_eq!(fixture.call(CONTEXT_CREATE, vec![PARAM, 0, 0, CONTEXT]), 0);
    let context = fixture.word(CONTEXT);
    assert_eq!(
        *fixture.recorder.streams.lock().expect("streams"),
        vec![(48_000, 2)]
    );

    fixture.port_param(0, 0x0600, user);
    assert_eq!(
        fixture.call(PORT_CREATE, vec![context, PORT_PARAM, PORT]),
        0x8026_800e
    );
    assert_eq!(
        fixture.word(PORT),
        u64::MAX,
        "a refused MAIN format stores -1"
    );
    fixture.port_param(0, 0x0200, 99);
    assert_eq!(
        fixture.call(PORT_CREATE, vec![context, PORT_PARAM, PORT]),
        0x8026_8001
    );
    fixture.port_param(0, 0x0200, user);
    assert_eq!(
        fixture.call(PORT_CREATE, vec![context, PORT_PARAM, PORT]),
        0
    );
    let port = fixture.word(PORT);

    fixture.put(POINTER, &PCM.to_le_bytes());
    fixture.put(GAINS, &floats(&[1.0, 0.5]));
    let grain = [0.5, 0.5, -0.25, 1.0, 0.0, 0.0, 1.0, -1.0];
    fixture.put(PCM, &floats(&grain));
    fixture.attributes();
    assert_eq!(fixture.call(PORT_ATTRIBUTES, vec![port, LIST, 2]), 0);
    assert_eq!(fixture.call(PUSH, vec![context, 1]), 0);
    fixture.put(PCM, &floats(&[0.0; 8]));
    assert_eq!(
        fixture.call(PUSH, vec![context, 1]),
        0,
        "no new PCM: the same buffer again"
    );
    let buffers = fixture.recorder.buffers.lock().expect("buffers").clone();
    let first = vec![16_383, 8_191, -8_191, 16_383, 0, 0, 32_767, -16_383];
    assert_eq!(
        buffers,
        vec![first.clone(), first],
        "copied when it was set"
    );

    assert_eq!(fixture.call(PORT_STATE, vec![port, RECORD]), 0);
    assert_eq!(fixture.get(RECORD, 6), vec![1, 0, 2, 0, 0xff, 0xff]);
    assert_eq!(
        fixture.call(USER_DESTROY, vec![user]),
        0x8026_8007,
        "a port uses it"
    );
    assert_eq!(fixture.call(PORT_DESTROY, vec![port]), 0);
    assert_eq!(fixture.call(PORT_DESTROY, vec![port]), 0x8026_8009);
    assert_eq!(fixture.call(USER_DESTROY, vec![user]), 0);
    assert_eq!(fixture.call(USER_DESTROY, vec![user]), 0x8026_8001);
}

#[test]
fn the_speaker_info_is_a_stereo_tv() {
    let fixture = Fixture::new();
    assert_eq!(fixture.call(INITIALIZE, vec![]), 0);
    assert_eq!(fixture.call(SPEAKER_INFO, vec![0, 0]), 0x8026_800c);
    assert_eq!(fixture.call(SPEAKER_INFO, vec![RECORD, 2]), 0x8026_8001);
    assert_eq!(fixture.call(SPEAKER_INFO, vec![RECORD, 1]), 0);
    let info = fixture.get(RECORD, 0x18);
    assert_eq!(info[0], 0, "a TV");
    assert_eq!(info[4..8], [3, 0, 0, 0], "front left and right");
    assert_eq!(
        info[0x10..0x18],
        [30, 0, 0, 0, 0xe2, 0xff, 0, 0],
        "+30 and -30 degrees"
    );
}
