#![allow(clippy::expect_used, clippy::unwrap_used)]

//! `sceVideodecCreateDecoder`, `Decode` and `Flush` over a host that answers in decode order
//! (as VideoToolbox does): the title's picture info and frame buffer get the pictures in
//! display order, each with its own access unit's pts and attached value.

use std::collections::HashMap;
use std::sync::atomic::AtomicU32;
use std::sync::{Arc, Mutex};

use super::{State, create, run};
use crate::videodec::tests::writer::{Params, access_unit};
use crate::videodec::{Picture, VideoDecoder, VideoDecoderHost};
use crate::{Args, RegistryError, Value};

const CONFIG: u64 = 0x100;
const RESOURCE: u64 = 0x200;
const CTRL: u64 = 0x300;
const INPUT: u64 = 0x400;
const FRAME: u64 = 0x500;
const OUT: u64 = 0x600;
const AU: u64 = 0x1000;
const PIXELS: u64 = 0x2000;
const PIXELS_SIZE: u64 = 0x1000;

/// The host and its decoders: decode order, the frame filled with the unit's last byte.
struct InOrder;

impl VideoDecoderHost for InOrder {
    fn create(&self, _: i32, _: i32) -> Result<Box<dyn VideoDecoder>, RegistryError> {
        Ok(Box::new(InOrder))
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
}

/// A call's pointer arguments over flat guest memory (address = index).
struct Guest(Arc<Mutex<Vec<u8>>>, Vec<u64>);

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

/// A decoder made the way the title makes one, its structs' sizes set.
fn created() -> (State, Arc<Mutex<Vec<u8>>>) {
    let state = State {
        host: Arc::new(InOrder),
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

fn flushing(memory: &Arc<Mutex<Vec<u8>>>) -> Guest {
    Guest(Arc::clone(memory), vec![CTRL, FRAME, OUT])
}

#[test]
fn flush_takes_the_control_the_frame_buffer_and_the_picture_info() {
    let (state, memory) = created();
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

fn put(memory: &Mutex<Vec<u8>>, address: u64, value: u64) {
    let at = address as usize;
    memory.lock().unwrap()[at..at + 8].copy_from_slice(&value.to_le_bytes());
}

fn get(memory: &Mutex<Vec<u8>>, address: u64) -> u64 {
    let at = address as usize;
    u64::from_le_bytes(memory.lock().unwrap()[at..at + 8].try_into().unwrap())
}

/// What the title reads after a call: `Some((pts, attached, first pixel))` when valid.
fn picture(memory: &Mutex<Vec<u8>>) -> Option<(u64, u64, u8)> {
    let valid = get(memory, OUT + 8) as u32;
    let pixel = memory.lock().unwrap()[PIXELS as usize];
    (valid == 1).then(|| (get(memory, OUT + 32), get(memory, OUT + 40), pixel))
}

#[test]
fn decode_and_flush_hand_the_title_its_pictures_in_display_order() {
    let (state, memory) = created();
    let movie = Params {
        poc_type: 0,
        reorder: Some(2),
        scaling_list: false,
    };
    // I0 P3 B1 B2 P6 B4 B5 in decode order; POC = 2 x display index; pts = display index.
    const UNITS: [(bool, bool, u32, u32); 7] = [
        (true, true, 0, 0),
        (false, true, 1, 6),
        (false, false, 2, 2),
        (false, false, 2, 4),
        (false, true, 2, 12),
        (false, false, 3, 8),
        (false, false, 3, 10),
    ];
    let units = UNITS.into_iter();
    let guest = Guest(Arc::clone(&memory), vec![CTRL, INPUT, FRAME, OUT]);
    let mut seen = Vec::new();
    for (index, (idr, reference, num, count)) in units.enumerate() {
        let mut au = access_unit(movie, idr, reference, num, count);
        au.extend([0, 0, 1, 6, index as u8 + 1]);
        memory.lock().unwrap()[AU as usize..AU as usize + au.len()].copy_from_slice(&au);
        put(&memory, INPUT + 8, AU);
        put(&memory, INPUT + 16, au.len() as u64);
        put(&memory, INPUT + 24, u64::from(count / 2));
        put(&memory, INPUT + 40, 0x7000 + index as u64);
        assert_eq!(run::decode(&state, &guest).unwrap(), Value::Integer(0));
        seen.push(picture(&memory));
    }
    loop {
        let flushed = run::flush(&state, &flushing(&memory)).unwrap();
        assert_eq!(flushed, Value::Integer(0));
        seen.push(picture(&memory));
        if seen.last() == Some(&None) {
            break;
        }
    }
    let pts: Vec<Option<u64>> = seen
        .iter()
        .map(|shown| shown.map(|(pts, _, _)| pts))
        .collect();
    // None for the first two units, display order from the third, the rest at the flush.
    let shown = (0..7).map(Some);
    let expected: Vec<_> = [None, None]
        .into_iter()
        .chain(shown)
        .chain([None])
        .collect();
    assert_eq!(pts, expected);
    // Display index 3 was the second unit decoded: attached 0x7001, its pixels marked 2.
    assert_eq!(seen[5], Some((3, 0x7001, 2)));
    assert_eq!(get(&memory, OUT), 112, "the picture info's size");
}
