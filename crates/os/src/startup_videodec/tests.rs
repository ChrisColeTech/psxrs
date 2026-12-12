#![allow(clippy::expect_used, clippy::unwrap_used)]

//! `sceVideodecCreateDecoder`, `Decode` and `Flush` over flat guest memory: a stand-in host
//! here, the order tests in `tests/order.rs`, this machine's decoder in `tests/host.rs`.

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

#[cfg(windows)]
mod host;
mod order;

use super::{State, create, run};
use crate::videodec::{Picture, VideoDecoder, VideoDecoderHost};
use crate::{Args, RegistryError, Value};

const CONFIG: u64 = 0x100;
const RESOURCE: u64 = 0x200;
pub(super) const CTRL: u64 = 0x300;
pub(super) const INPUT: u64 = 0x400;
pub(super) const FRAME: u64 = 0x500;
pub(super) const OUT: u64 = 0x600;
pub(super) const AU: u64 = 0x1000;
pub(super) const PIXELS: u64 = 0x2000;
const PIXELS_SIZE: u64 = 0x1000;

/// The host and its decoders: one picture a unit, the frame filled with the unit's last byte;
/// the flag says whether the host claims display order (Media Foundation) or not
/// (VideoToolbox's decode order).
struct InOrder(bool);

impl VideoDecoderHost for InOrder {
    fn create(&self, _: i32, _: i32) -> Result<Box<dyn VideoDecoder>, RegistryError> {
        Ok(Box::new(InOrder(self.0)))
    }
}

impl VideoDecoder for InOrder {
    fn decode(
        &mut self,
        au: &[u8],
        pts: u64,
        attached: u64,
        frame: &mut [u8],
    ) -> Result<Option<Picture>, RegistryError> {
        frame.fill(*au.last().unwrap());
        let (width, height, pitch, padded_height) = (60, 14, 64, 16);
        Ok(Some(Picture {
            width,
            height,
            pitch,
            padded_height,
            pts,
            attached,
        }))
    }

    fn flush(&mut self, _: &mut [u8]) -> Result<Option<Picture>, RegistryError> {
        Ok(None)
    }

    fn reset(&mut self) {}

    fn display_order(&self) -> bool {
        self.0
    }
}

/// A call's pointer arguments over flat guest memory (address = index).
pub(super) struct Guest(pub(super) Arc<Mutex<Vec<u8>>>, pub(super) Vec<u64>);

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }
    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }
    fn stack(&self, _: usize) -> Option<u64> {
        None
    }
    fn read_memory(&self, address: u64, out: &mut [u8]) -> Result<(), RegistryError> {
        let at = address as usize;
        out.copy_from_slice(&self.0.lock().unwrap()[at..at + out.len()]);
        Ok(())
    }
    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let at = address as usize;
        self.0.lock().unwrap()[at..at + bytes.len()].copy_from_slice(bytes);
        Ok(())
    }
}

fn created(reorders: bool) -> (State, Arc<Mutex<Vec<u8>>>) {
    created_with(Arc::new(InOrder(reorders)))
}

/// A decoder of `host` made the way the title makes one, its structs' sizes set.
pub(super) fn created_with(host: Arc<dyn VideoDecoderHost>) -> (State, Arc<Mutex<Vec<u8>>>) {
    let state = State {
        host,
        decoders: Mutex::new(HashMap::new()),
        next: AtomicU32::new(1),
    };
    let memory = Arc::new(Mutex::new(vec![0u8; 0x4000]));
    for (address, value) in [(CONFIG, 40), (RESOURCE, 56), (CTRL, 24), (INPUT, 48)] {
        put(&memory, address, value);
    }
    put(&memory, FRAME, 24);
    put(&memory, OUT, 112);
    put(&memory, CONFIG + 20, 64 | (16 << 32));
    put(&memory, FRAME + 8, PIXELS);
    put(&memory, FRAME + 16, PIXELS_SIZE);
    let creating = Guest(Arc::clone(&memory), vec![CONFIG, RESOURCE, CTRL]);
    assert_eq!(create(&state, &creating).unwrap(), Value::Integer(0));
    (state, memory)
}

pub(super) fn flushing(memory: &Arc<Mutex<Vec<u8>>>) -> Guest {
    Guest(Arc::clone(memory), vec![CTRL, FRAME, OUT])
}

#[test]
fn flush_takes_the_control_the_frame_buffer_and_the_picture_info() {
    let (state, memory) = created(false);
    assert_eq!(
        run::flush(&state, &flushing(&memory)).unwrap(),
        Value::Integer(0)
    );
    assert_eq!(picture(&memory), None, "nothing held: no picture");
    put(&memory, OUT, 100);
    let refused = run::flush(&state, &flushing(&memory)).unwrap();
    assert_eq!(refused, Value::Integer(super::STRUCT_SIZE));
    let no_info = Guest(Arc::clone(&memory), vec![CTRL, FRAME, 0]);
    let refused = run::flush(&state, &no_info).unwrap();
    assert_eq!(refused, Value::Integer(super::ARGUMENT_POINTER));
}

pub(super) fn put(memory: &Mutex<Vec<u8>>, address: u64, value: u64) {
    let at = address as usize;
    memory.lock().unwrap()[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn get(memory: &Mutex<Vec<u8>>, address: u64) -> u64 {
    let at = address as usize;
    u64::from_le_bytes(memory.lock().unwrap()[at..at + 8].try_into().unwrap())
}

/// What the title reads after a call: `Some((pts, attached, first pixel))` when valid.
pub(super) fn picture(memory: &Mutex<Vec<u8>>) -> Option<(u64, u64, u8)> {
    let valid = get(memory, OUT + 8) as u32;
    let pixel = memory.lock().unwrap()[PIXELS as usize];
    (valid == 1).then(|| (get(memory, OUT + 32), get(memory, OUT + 40), pixel))
}
