#![allow(clippy::expect_used, clippy::unwrap_used)]

//! libSceAjm over a scripted host: jobs are kept until the batch starts, then decode in
//! order; the results, the stream block and the PCM land where the title asked.

mod mp3_jobs;
mod opus_jobs;

use std::sync::{Arc, Mutex};

use super::Ajm;
use super::host::{CodecHost, CodecKind, PacketDecoder};
use crate::{Args, RegistryError};

/// Each packet decodes to its fifth byte (an MP3 frame's first after the header), or its
/// first when it is shorter, over 256, for every sample; a fifth byte 0xee is refused.
struct Scripted;

impl PacketDecoder for Scripted {
    fn decode(&mut self, packet: &[u8], samples: usize, out: &mut Vec<f32>) -> Result<(), String> {
        let marker = packet.get(4).or(packet.first()).copied().unwrap_or(0);
        if marker == 0xee {
            return Err("refused".to_owned());
        }
        let channels = 2;
        out.extend(std::iter::repeat_n(
            f32::from(marker) / 256.0,
            samples * channels,
        ));
        Ok(())
    }
}

#[derive(Default)]
struct Host(Mutex<Vec<(CodecKind, u32, u32)>>);

impl CodecHost for Host {
    fn open(
        &self,
        kind: CodecKind,
        channels: u32,
        rate: u32,
    ) -> Result<Box<dyn PacketDecoder>, RegistryError> {
        self.0.lock().unwrap().push((kind, channels, rate));
        Ok(Box::new(Scripted))
    }
}

struct Guest {
    integers: Vec<u64>,
    stack: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, index: usize) -> Option<u64> {
        self.stack.get(index).copied()
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let memory = self.memory.lock().unwrap();
        let at = address as usize;
        let bytes = memory
            .get(at..at + out.len())
            .ok_or_else(|| RegistryError::new("t", "read", ""))?;
        out.copy_from_slice(bytes);
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let mut memory = self.memory.lock().unwrap();
        let at = address as usize;
        let place = memory
            .get_mut(at..at + bytes.len())
            .ok_or_else(|| RegistryError::new("t", "write", ""))?;
        place.copy_from_slice(bytes);
        Ok(())
    }
}

const INFO: u64 = 0x100;
const OUT: u64 = 0x200;
const RESULT: u64 = 0x300;
const BUFFER: u64 = 0x1000;
const INPUT: u64 = 0x4000;
const PCM: u64 = 0x8000;
/// MPEG-1 layer III, 128 kb/s, 48 kHz, stereo: 384 bytes, 1,152 samples.
const MP3_FRAME: [u8; 4] = [0xff, 0xfb, 0x94, 0x64];

struct Fixture {
    ajm: Ajm,
    host: Arc<Host>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    fn new() -> Self {
        let host = Arc::new(Host::default());
        let fixture = Self {
            ajm: Ajm::new(Arc::clone(&host) as Arc<dyn CodecHost>),
            host,
            memory: Arc::new(Mutex::new(vec![0; 0x40000])),
        };
        assert_eq!(fixture.call(Ajm::initialize, &[0, OUT]), 0);
        fixture
    }
    fn call(
        &self,
        call: fn(&Ajm, &dyn Args) -> Result<u64, RegistryError>,
        integers: &[u64],
    ) -> u64 {
        self.try_call(call, integers, &[]).expect("no stop")
    }
    fn try_call(
        &self,
        call: fn(&Ajm, &dyn Args) -> Result<u64, RegistryError>,
        integers: &[u64],
        stack: &[u64],
    ) -> Result<u64, RegistryError> {
        let guest = Guest {
            integers: integers.to_vec(),
            stack: stack.to_vec(),
            memory: Arc::clone(&self.memory),
        };
        call(&self.ajm, &guest)
    }
    fn put(&self, address: u64, bytes: &[u8]) {
        self.memory.lock().unwrap()[address as usize..address as usize + bytes.len()]
            .copy_from_slice(bytes);
    }
    fn word(&self, address: u64) -> u64 {
        let memory = self.memory.lock().unwrap();
        u64::from_le_bytes(
            memory[address as usize..address as usize + 8]
                .try_into()
                .unwrap(),
        )
    }
    fn instance(&self, codec: u64, flags: u64) -> u64 {
        assert_eq!(self.call(Ajm::instance_create, &[1, codec, flags, OUT]), 0);
        self.word(OUT) & 0xffff_ffff
    }
    fn start(&self) -> Result<u64, RegistryError> {
        self.try_call(Ajm::batch_start, &[1, INFO, 0, 0, OUT], &[])
    }
}
