#![allow(clippy::expect_used)]

//! `sceVideoOutRegisterBuffers2`: what a title registers, what is refused, and that a PS5
//! buffer is never shown as a PS4 one while a PS4 buffer is shown as before.

#[allow(dead_code)]
mod support;
#[allow(dead_code)]
mod video_out_fixture;

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, RegistryError, Value};
use support::vec_memory;
use video_out_fixture::{Fixture, fixture};

const OPEN: &str = "Up36PTk687E";
const REGISTER_PS4: &str = "w3BY+tAEiQY";
const REGISTER_PS5: &str = "rKBUtgRrtbk";
const UNREGISTER: &str = "N5KDtkIjjJ4";
const FLIP: &str = "U46NwOiJpys";
/// Where the test puts a PS5 attribute and buffer list, apart from the fixture's PS4 ones.
const ATTRIBUTE: u64 = 0x1000;
const BUFFERS: u64 = 0x1060;
const FORMAT: u64 = 0x8000_0000_0000_0000;

struct StackArgs([u64; 6], [u64; 2], Arc<Mutex<Vec<u8>>>);

impl Args for StackArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.0.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.2, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.2, address, bytes)
    }
}

fn call(
    fixture: &Fixture,
    nid: &str,
    integers: [u64; 6],
    stack: [u64; 2],
) -> Result<u64, RegistryError> {
    let args = StackArgs(integers, stack, Arc::clone(&fixture.memory));
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libSceVideoOut",
        nid,
        caller: 0x4000,
        args: &args,
    };
    match fixture.registry.call(call)? {
        Value::Integer(value) => Ok(value),
        Value::Float(_) => unreachable!("integer result"),
    }
}

fn put(fixture: &Fixture, address: u64, value: u64) {
    vec_memory::write(&fixture.memory, address, &value.to_le_bytes()).expect("put");
}

/// An open port, and the attribute and three buffers Tetris Forever registers.
fn title() -> Fixture {
    let fixture = fixture();
    assert_eq!(fixture.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    let set = [ATTRIBUTE, FORMAT, 0, 1920, 1080, 0];
    let filled = call(&fixture, "PjS5uASwcV8", set, [0x8_0000_0000, 0]);
    assert_eq!(filled, Ok(0));
    for index in 0..3 {
        let address = 0x8_2000_0000 + index * 0x80_0000;
        for (word, value) in [address, 0, 0, 0].iter().enumerate() {
            let at = BUFFERS + index * 32 + word as u64 * 8;
            put(&fixture, at, *value);
        }
    }
    fixture
}

/// The title's call; the upper half of the category's stack slot is stale there too.
fn register(fixture: &Fixture) -> Result<u64, RegistryError> {
    let integers = [1, 0, 0, BUFFERS, 3, ATTRIBUTE];
    call(fixture, REGISTER_PS5, integers, [0x8_0000_0000, 0])
}

#[test]
fn the_titles_buffers_are_registered() {
    let fixture = title();
    assert_eq!(register(&fixture), Ok(0));
    let surfaces = fixture.host.registered.lock().expect("surfaces").clone();
    assert_eq!(surfaces.len(), 3);
    for (index, surface) in (0..).zip(&surfaces) {
        assert_eq!(surface.address, 0x8_2000_0000 + index * 0x80_0000);
        assert_eq!((surface.width, surface.height), (1920, 1080));
        assert_eq!((surface.pitch, surface.tiled), (1920, true));
        assert_eq!(surface.pixel_format, 0x8000_0000);
    }
    assert_eq!(register(&fixture), Ok(0x8029_0010), "the slots are taken");
    let more = [1, 0, 3, BUFFERS, 1, ATTRIBUTE];
    assert_eq!(call(&fixture, REGISTER_PS5, more, [0, 0]), Ok(0x8029_0009));
    // GTA VI's buffers: R, G, B, A bytes, the PS4's `A8B8G8R8_SRGB`.
    let fixture = title();
    put(&fixture, ATTRIBUTE + 0x20, 0x8000_0000_2200_0000);
    assert_eq!(register(&fixture), Ok(0));
    let surfaces = fixture.host.registered.lock().expect("surfaces").clone();
    assert!(
        surfaces
            .iter()
            .all(|surface| surface.pixel_format == 0x8000_2200)
    );
}

#[test]
fn bad_arguments_have_their_codes() {
    let fixture = title();
    let cases = [
        ([2, 0, 0, BUFFERS, 3, ATTRIBUTE], 0x8029_000b),
        ([1, 0, 0, 0, 3, ATTRIBUTE], 0x8029_0002),
        ([1, 0, 0, BUFFERS, 3, 0], 0x8029_001a),
        ([1, 0, 16, BUFFERS, 1, ATTRIBUTE], 0x8029_0001),
        ([1, 0, 14, BUFFERS, 3, ATTRIBUTE], 0x8029_0001),
        ([1, 0, 0, BUFFERS, 0, ATTRIBUTE], 0x8029_0001),
    ];
    for (integers, code) in cases {
        let answer = call(&fixture, REGISTER_PS5, integers, [0, 0]);
        assert_eq!(answer, Ok(code), "{integers:x?}");
    }
}

/// Each change to what the title registers is refused by name, and nothing is registered.
#[test]
fn what_the_title_does_not_use_is_refused_by_name() {
    let changes = [
        (ATTRIBUTE + 0x20, 0x8100_0000_2200_0000, "pixel format"),
        (ATTRIBUTE, 1 << 32, "tiling mode 1"),
        (ATTRIBUTE + 0x18, 8, "buffer option"),
        (ATTRIBUTE + 0x28, 1, "attribute word at 0x28"),
        (ATTRIBUTE + 0x30, 1, "attribute word at 0x30"),
        (BUFFERS + 8, 0x1000, "buffer 0"),
        (BUFFERS + 32, 0x8_2000_1000, "buffer 1"),
    ];
    for (address, value, named) in changes {
        let fixture = title();
        put(&fixture, address, value);
        let error = register(&fixture).expect_err(named);
        assert!(error.detail.contains(named), "{error}");
        assert!(fixture.host.registered.lock().expect("surfaces").is_empty());
    }
    for (set, stack) in [(1, [0, 0]), (0, [1, 0]), (0, [0, 1])] {
        let fixture = title();
        let integers = [1, set, 0, BUFFERS, 3, ATTRIBUTE];
        let error = call(&fixture, REGISTER_PS5, integers, stack).expect_err("refused");
        assert!(error.detail.contains("category"), "{error}");
        assert!(fixture.host.registered.lock().expect("surfaces").is_empty());
    }
}

/// A PS5 buffer is shown only once its memory has been read, which this fixture does not have
/// (`gpu/tests/gfx10_submit.rs` has one that can be shown, and one that stops by name).
#[test]
fn a_ps5_flip_needs_its_memory_and_a_later_ps4_group_flips() {
    let fixture = title();
    let flip = |index| call(&fixture, FLIP, [1, index, 1, 0, 0, 0], [0, 0]);
    let presented = || fixture.host.presented.lock().expect("shown").len();
    assert_eq!(register(&fixture), Ok(0));
    let error = flip(0).expect_err("a PS5 buffer");
    assert!(error.detail.contains("0x820000000"), "{error}");
    assert_eq!(presented(), 0, "the host was not asked to show it");
    assert_eq!(flip(0xffff_ffff), Ok(0), "a blank frame needs no buffer");
    assert_eq!(presented(), 1);
    // The same set, now with PS4 buffers: nothing of the PS5 group is left.
    assert_eq!(fixture.video(UNREGISTER, vec![1, 0]), 0);
    assert_eq!(flip(0), Ok(0x8029_000a), "no buffer");
    fixture.attribute(1280, 1280, 0);
    let ps4 = vec![1, 0, 0x1200, 2, 0x1100];
    assert_eq!(fixture.video(REGISTER_PS4, ps4), 0, "set 0 again");
    assert_eq!(flip(1), Ok(0));
    assert_eq!(presented(), 2);
}

#[test]
fn a_ps4_group_flips_as_before() {
    let fixture = fixture();
    assert_eq!(fixture.video(OPEN, vec![0xff, 0, 0, 0]), 1);
    fixture.attribute(1280, 1280, 0);
    assert_eq!(
        fixture.video(REGISTER_PS4, vec![1, 0, 0x1200, 2, 0x1100]),
        0
    );
    assert_eq!(fixture.video(FLIP, vec![1, 0, 1, 7]), 0);
    let shown = fixture.host.presented.lock().expect("shown").clone();
    let addresses: Vec<_> = shown.iter().flatten().map(|it| it.address).collect();
    assert_eq!(addresses, [0x10_0000]);
}
