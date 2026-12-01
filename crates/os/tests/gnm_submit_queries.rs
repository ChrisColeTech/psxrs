#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

#[allow(dead_code)]
mod video_out_fixture;

use std::sync::Arc;

use os::{Args, CommandBuffer, GraphicsEvent, RegistryError, Value};
use support::{QueryArgs, vec_memory};
use video_out_fixture::{Fixture, PROCESS_PARAMETERS, fixture_of};

const GNM: &str = "libSceGnmDriver";
const SUBMIT: &str = "zwY0YV91TTI";
const SUBMIT_AND_FLIP: &str = "xbxNatawohc";
const INVALID: u64 = 0x80d1_1000;
/// The tables of one submit: draw addresses, draw sizes; and the two buffers.
const ADDRESSES: u64 = 0x1300;
const SIZES: u64 = 0x1320;
const FIRST: u64 = 0x1400;
const LAST: u64 = 0x1800;

struct Stacked(QueryArgs, Vec<u64>);

impl Args for Stacked {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.integer(index)
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.0.read_memory(address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        self.0.write_memory(address, bytes)
    }
}

fn call(
    f: &Fixture,
    nid: &str,
    integers: Vec<u64>,
    stack: Vec<u64>,
) -> Result<Value, RegistryError> {
    let memory = Arc::clone(&f.memory);
    let args = Stacked(QueryArgs { integers, memory }, stack);
    let call = os::Call {
        backend: os::Backend::Lift,
        thread: 1,
        module: GNM,
        nid,
        caller: 0,
        args: &args,
    };
    f.registry.call(call)
}

fn gnm(f: &Fixture, nid: &str, integers: Vec<u64>) -> u64 {
    match call(f, nid, integers, Vec::new()).expect("call") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn put(f: &Fixture, address: u64, words: &[u32]) {
    for (index, word) in words.iter().enumerate() {
        let at = address + index as u64 * 4;
        vec_memory::write(&f.memory, at, &word.to_le_bytes()).expect("put");
    }
}

fn tables(f: &Fixture, sdk: u32) {
    put(f, ADDRESSES, &[FIRST as u32, 0, LAST as u32, 0]);
    put(f, SIZES, &[0x40, 0x400]);
    put(f, PROCESS_PARAMETERS + 0x10, &[sdk]);
}

/// A submit checks its tables, sends the hardware defaults once per frame, hands the buffers
/// to the GPU, and raises the end-of-pipe events the GPU reports on the queues that added them.
#[test]
fn submits_reach_the_gpu_with_the_frame_defaults() {
    let f = fixture_of(0x1000);
    tables(&f, 0x0450_0001);
    assert_eq!(gnm(&f, "b08AgtPlHPg", vec![]), 1);
    assert_eq!(gnm(&f, SUBMIT, vec![1, 0, SIZES, 0, 0]), INVALID);
    assert_eq!(gnm(&f, SUBMIT, vec![1, ADDRESSES, 0, 0, 0]), INVALID);
    put(&f, SIZES, &[0]);
    assert_eq!(gnm(&f, SUBMIT, vec![1, ADDRESSES, SIZES, 0, 0]), INVALID);
    put(&f, SIZES, &[0x40_0000]);
    assert_eq!(gnm(&f, SUBMIT, vec![1, ADDRESSES, SIZES, 0, 0]), INVALID);
    assert!(f.host.submitted.lock().expect("s").is_empty());
    put(&f, SIZES, &[0x40]);
    assert_eq!(gnm(&f, SUBMIT, vec![2, ADDRESSES, SIZES, 0, 0]), 0);
    let none = CommandBuffer {
        address: 0,
        bytes: 0,
    };
    let first = CommandBuffer {
        address: FIRST,
        bytes: 0x40,
    };
    let last = CommandBuffer {
        address: LAST,
        bytes: 0x400,
    };
    assert_eq!(
        *f.host.submitted.lock().expect("s"),
        [vec![(first, none), (last, none)]]
    );
    let defaults = f.host.executed.lock().expect("x").clone();
    assert_eq!(defaults.len(), 1);
    assert_eq!(
        defaults[0][..5],
        [0xc000_1200, 0, 0xc001_7600, 0x216, 0xffff_ffff]
    );
    assert_eq!(defaults[0].len(), 2 + 0x7c);
    assert_eq!(gnm(&f, SUBMIT, vec![1, ADDRESSES, SIZES, 0, 0]), 0);
    assert_eq!(
        f.host.executed.lock().expect("x").len(),
        1,
        "once per frame"
    );
    assert_eq!(gnm(&f, "yvZ73uQUqrk", vec![]), 0);
    assert_eq!(*f.host.frames.lock().expect("f"), 1);
    // an end-of-pipe interrupt reaches the queue that added its id
    vec_memory::write(&f.memory, 0x1388, b"eq\0").expect("name");
    assert_eq!(f.kernel("D0OdFMjp46I", vec![0x1380, 0x1388]), 0);
    let queue = f.word(0x1380);
    assert_eq!(gnm(&f, "b0xyllnVY-I", vec![queue, 0x40, 0x99]), 0);
    *f.host.events.lock().expect("e") = vec![GraphicsEvent::EndOfPipe { ident: 0x40 }];
    assert_eq!(gnm(&f, SUBMIT, vec![1, ADDRESSES, SIZES, 0, 0]), 0);
    assert_eq!(f.host.executed.lock().expect("x").len(), 2, "a new frame");
    vec_memory::write(&f.memory, 0x1390, &0u32.to_le_bytes()).expect("timeout");
    assert_eq!(
        f.kernel("fzyMKs9kim0", vec![queue, 0x1500, 1, 0x1398, 0x1390]),
        0
    );
    assert_eq!(
        (f.word(0x1500), f.word(0x1510), f.word(0x1518)),
        (0x40, 0x40, 0x99)
    );
}

/// Both submit calls hand each draw buffer over with its own constant buffer, in order. A null
/// address is no constant buffer whatever its size, no size table means sizes of zero, and a
/// count of zero submits nothing.
#[test]
fn both_submit_calls_pair_each_draw_buffer_with_its_constants() {
    let f = fixture_of(0x1000);
    tables(&f, 0x0450_0001);
    f.attribute(1280, 1344, 0);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("w3BY+tAEiQY", vec![1, 0, 0x1200, 1, 0x1100]), 0);
    put(&f, LAST + 0x300, &[0xc03e_1000, 0x6875_0777]);
    let (extra, extra_sizes) = (0x1340, 0x1360);
    put(&f, extra, &[0x1c00, 0, 0, 0]);
    put(&f, extra_sizes, &[0x20, 0x40]);
    let with = |sizes: u64| vec![2, ADDRESSES, SIZES, extra, sizes];
    let submitted = |constants: [(u64, u32); 2]| {
        let last = f.host.submitted.lock().expect("s").last().cloned();
        let found = last.expect("a submit").into_iter();
        let found = found.map(|(draw, constant)| (draw.address, constant));
        let wanted = [FIRST, LAST].into_iter().zip(constants);
        let wanted =
            wanted.map(|(draw, (address, bytes))| (draw, CommandBuffer { address, bytes }));
        assert!(found.eq(wanted), "{constants:x?}");
    };
    assert_eq!(gnm(&f, SUBMIT, with(extra_sizes)), 0);
    submitted([(0x1c00, 0x20), (0, 0)]);
    assert_eq!(gnm(&f, SUBMIT, with(0)), 0);
    submitted([(0x1c00, 0), (0, 0)]);
    put(&f, extra, &[0, 0, 0x1d00, 0]);
    let flip = [with(extra_sizes), vec![1]].concat();
    let flipped = call(&f, SUBMIT_AND_FLIP, flip, vec![0, 1, 0x55]);
    assert_eq!(flipped, Ok(Value::Integer(0)));
    submitted([(0, 0), (0x1d00, 0x40)]);
    put(&f, extra_sizes, &[0x40_0000]);
    assert_eq!(gnm(&f, SUBMIT, with(extra_sizes)), INVALID);
    assert_eq!(f.host.submitted.lock().expect("s").len(), 3);
    assert_eq!(gnm(&f, SUBMIT, vec![0, ADDRESSES, SIZES, 0, 0]), 0);
    let empty = f.host.submitted.lock().expect("s").last().cloned();
    assert_eq!(empty, Some(Vec::new()));
}

/// The defaults of an SDK the table does not hold stop the submit by name.
#[test]
fn an_untabled_sdk_stops_the_submit_by_name() {
    let f = fixture_of(0x1000);
    tables(&f, 0x0350_0000);
    let error = call(&f, SUBMIT, vec![1, ADDRESSES, SIZES, 0, 0], Vec::new()).expect_err("stop");
    assert!(error.to_string().contains("SDK 0x3500000"), "{error}");
    assert!(f.host.submitted.lock().expect("s").is_empty());
}

/// Submit-and-flip rewrites the flip request at the end of the last buffer, executes the
/// buffers, then flips: the GPU sees the patched words and one present.
#[test]
fn submit_and_flip_patches_the_request_and_flips() {
    let f = fixture_of(0x1000);
    tables(&f, 0x0450_0001);
    f.attribute(1280, 1344, 0);
    assert_eq!(f.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    assert_eq!(f.video("w3BY+tAEiQY", vec![1, 0, 0x1200, 1, 0x1100]), 0);
    assert_eq!(f.video("OcQybQejHEY", vec![1, 0x1380]), 16);
    let labels = f.word(0x1380);
    let request = LAST + 0x400 - 0x100;
    put(&f, request, &[0xc03e_1000, 0x6875_0777]);
    let flip = |handle: u64, index: u64| {
        let integers = vec![2, ADDRESSES, SIZES, 0, 0, handle];
        call(&f, SUBMIT_AND_FLIP, integers, vec![index, 1, 0x55])
    };
    assert_eq!(flip(2, 0), Ok(Value::Integer(0x8029_000b)));
    assert_eq!(flip(1, 3), Ok(Value::Integer(0x8029_000a)));
    assert!(f.host.submitted.lock().expect("s").is_empty());
    put(&f, request, &[0xc03e_1000, 0x1234_5678]);
    let error = flip(1, 0).expect_err("an unknown request kind");
    assert!(error.to_string().contains("0x12345678"), "{error}");
    put(&f, request, &[0xc03e_1000, 0x6875_0777]);
    assert_eq!(flip(1, 0), Ok(Value::Integer(0)));
    assert_eq!(f.word(request), 0xc003_3700 | 0x500 << 32);
    assert_eq!(f.word(request + 8), labels, "the first buffer's label");
    assert_eq!(f.word(request + 16), 1 | 0xc039_1000 << 32);
    assert_eq!(f.word(request + 24) as u32, 0x6875_0776);
    assert_eq!(f.host.submitted.lock().expect("s").len(), 1);
    assert_eq!(f.host.presented.lock().expect("p").len(), 1);
}
