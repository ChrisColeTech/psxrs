#![allow(clippy::expect_used)]

//! A PS5 command buffer from end to end: built by the title's own calls, submitted through
//! `sceAgcDriverSubmitDcb` to the real gfx10 queue, and flipped on the real VideoOut port. The
//! host records what it is asked to show. The same flip given to the PS4's executor is dropped.

#[allow(dead_code)]
#[path = "../../os/tests/support/mod.rs"]
mod support;
#[allow(dead_code)]
#[path = "../../os/tests/video_out_fixture/mod.rs"]
mod video_out_fixture;

use std::sync::{Arc, Mutex};

use gpu::{Draw, Error, Executor, Flush, Gfx10Queue, Registers, Renderer};
use os::{Args, Backend, Call, GuestAccess, RegistryError, Value};
use support::vec_memory;
use video_out_fixture::{Fixture, fixture_of};

const AGC: &str = "libSceAgc";
const DRIVER: &str = "libSceAgcDriver";
const VIDEO: &str = "libSceVideoOut";
const ATTRIBUTE: u64 = 0x1400;
const BUFFERS: u64 = 0x1460;
const OBJECT: u64 = 0x2000;
const PACKETS: u64 = 0x2100;
const LABEL: u64 = 0x3000;
const DESCRIPTION: u64 = 0x3100;
/// Display buffer 0: one block of 128 x 128 texels.
const DISPLAY: u64 = 0x1_0000;
const BLOCK: u64 = 0x1_0000;

struct Guest(Vec<u64>, Arc<Mutex<Vec<u8>>>);

impl Args for Guest {
    fn integer(&self, index: usize) -> Option<u64> {
        (index < 6).then(|| self.0.get(index).copied())?
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.0.get(index + 6).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.1, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.1, address, bytes)
    }
}

fn call(title: &Fixture, module: &str, nid: &str, arguments: &[u64]) -> Result<u64, RegistryError> {
    let args = Guest(arguments.to_vec(), Arc::clone(&title.memory));
    let call = Call {
        backend: Backend::Lift,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    match title.registry.call(call)? {
        Value::Integer(value) => Ok(value),
        Value::Float(_) => unreachable!("integer result"),
    }
}

fn put(title: &Fixture, address: u64, values: &[u64]) {
    let bytes: Vec<u8> = values
        .iter()
        .flat_map(|value| value.to_le_bytes())
        .collect();
    vec_memory::write(&title.memory, address, &bytes).expect("put");
}

/// The AGC library, the submit calls over the real queue, and three registered 128 x 128
/// buffers, all zero.
fn title() -> Fixture {
    let mut title = fixture_of(0x4_0000);
    // The kernel registers the AGC library.
    os::register_agc_submit(
        &mut title.registry,
        &title.video,
        Arc::new(Gfx10Queue::new()),
    )
    .expect("submit");
    assert_eq!(title.video("Up36PTk687E", vec![0xff, 0, 0, 0]), 1);
    let set = [ATTRIBUTE, 0x8000_0000_0000_0000, 0, 128, 128, 0, 0, 0];
    assert_eq!(call(&title, VIDEO, "PjS5uASwcV8", &set), Ok(0));
    for index in 0..3 {
        let address = DISPLAY + index * BLOCK;
        put(&title, BUFFERS + index * 32, &[address, 0, 0, 0]);
    }
    let register = [1, 0, 0, BUFFERS, 3, ATTRIBUTE, 0, 0];
    assert_eq!(call(&title, VIDEO, "rKBUtgRrtbk", &register), Ok(0));
    put(&title, OBJECT + 0x10, &[PACKETS, PACKETS + 0x400]);
    title
}

fn build(title: &Fixture, nid: &str, arguments: &[u64]) {
    let mut all = vec![OBJECT];
    all.extend(arguments);
    assert_ne!(call(title, AGC, nid, &all), Ok(0), "{nid}");
}

/// Submits what has been built, and starts the buffer again.
fn submit(title: &Fixture) -> Result<u64, RegistryError> {
    let words = (title.word(OBJECT + 0x10) - PACKETS) / 4;
    put(title, DESCRIPTION, &[PACKETS, words]);
    put(title, OBJECT + 0x10, &[PACKETS]);
    call(title, DRIVER, "UglJIZjGssM", &[DESCRIPTION])
}

/// The title's frame without its draws: reset, wait, flip of buffer 0, and the release that
/// writes a 64-bit value.
fn frame(title: &Fixture) {
    build(title, "TRO721eVt4g", &[0, 0]);
    build(title, "MWiElSNE8j8", &[1, 0]);
    build(title, "qj7QZpgr9Uw", &[3]);
    build(title, "qj7QZpgr9Uw", &[2]);
    build(title, "YUeqkyT7mEQ", &[1, 0, 1, 7]);
    let release = [0x14, 0x200, 1, 3, LABEL, 2, 2, 0, 0, 0, 0];
    build(title, "wr23dPKyWc0", &release);
}

#[test]
fn a_flip_in_a_buffer_is_shown_and_its_label_is_written() {
    let title = title();
    for shown in 1..=2 {
        frame(&title);
        assert_eq!(submit(&title), Ok(0));
        let presented = title.host.presented.lock().expect("shown").clone();
        assert_eq!(presented.len(), shown);
        let surface = presented[shown - 1].expect("a surface");
        assert_eq!((surface.address, surface.width), (DISPLAY, 128));
        assert!(!surface.tiled, "never read with the PS4's tiling");
        assert_eq!(title.word(LABEL), 2);
        put(&title, LABEL, &[0]);
    }
    assert_eq!(call(&title, AGC, "h9z6+0hEydk", &[]), Ok(0));
}

/// Only a buffer that holds one value may be shown without a detiler, to its extent's end.
#[test]
fn a_flip_of_another_buffer_stops_by_name() {
    let title = title();
    put(&title, DISPLAY + BLOCK - 8, &[0x1234 << 32]);
    frame(&title);
    let error = submit(&title).expect_err("not one value");
    for part in ["flip of buffer 0", "byte 0xfffc is 0x00001234"] {
        assert!(error.detail.contains(part), "{part}: {error}");
    }
    assert!(title.host.presented.lock().expect("shown").is_empty());
    assert_eq!(title.word(LABEL), 0, "nothing after the flip ran");
}

/// What was rendered into a buffer is shown, whatever its memory holds: here one value, which
/// would be shown if nothing had been rendered, and then others that the CPU wrote later,
/// which would be refused. Its memory is never given to the host.
#[test]
fn a_rendered_buffer_is_shown_before_its_memory_is_looked_at() {
    let title = title();
    title.host.rendered.lock().expect("rendered").push(DISPLAY);
    for shown in 1..=2 {
        frame(&title);
        assert_eq!(submit(&title), Ok(0));
        let rendered = title.host.shown_rendered.lock().expect("shown").clone();
        assert_eq!(rendered.len(), shown);
        assert_eq!(rendered[shown - 1].address, DISPLAY);
        assert_eq!(title.word(LABEL), 2, "after the flip");
        put(&title, LABEL, &[0]);
        put(&title, DISPLAY + 0x40, &[0x1234_5678_9abc_def0]);
    }
    assert!(title.host.presented.lock().expect("shown").is_empty());
}

struct NoDraws;

impl Renderer for NoDraws {
    fn draw(&mut self, _: &Registers, _: &Draw, _: &dyn GuestAccess) -> Result<(), Error> {
        unreachable!("there is no draw")
    }

    fn finish(&mut self, _: Flush) -> Result<(), Error> {
        Ok(())
    }
}

struct Words<'a>(&'a Fixture);

impl GuestAccess for Words<'_> {
    fn read(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0.memory, address, bytes)
    }

    fn write(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0.memory, address, bytes)
    }
}

/// The fault this path exists to prevent: the PS4's executor runs the flip packet, answers
/// success, and shows nothing. Through the AGC submit, the same words flip.
#[test]
fn the_ps4_executor_would_have_dropped_the_flip() {
    let title = title();
    build(&title, "YUeqkyT7mEQ", &[1, 0, 1, 7]);
    let mut bytes = [0; 24];
    vec_memory::read(&title.memory, PACKETS, &mut bytes).expect("packet");
    let words = gpu::formats::pm4::words(&bytes).expect("words");
    assert_eq!(words, [0xc004_105c, 1, 0, 1, 7, 0]);
    let shown = || title.host.presented.lock().expect("shown").len();
    let mut ps4 = Executor::new().expect("executor");
    ps4.run(&words, &Words(&title), &mut NoDraws)
        .expect("it answers success");
    assert!(ps4.take_events().is_empty());
    assert_eq!(shown(), 0, "the flip was dropped");
    assert_eq!(submit(&title), Ok(0));
    assert_eq!(shown(), 1);
}
