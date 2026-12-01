//! `libScePad` over a pad the test plays: what the host's input sets is what the guest reads.
//! The expected codes, layouts and orders are the reference's (docs/waves/X8.md).
#![allow(clippy::expect_used)]

mod support;

use std::sync::{Arc, Mutex};

use os::{PadAxes, PadButton, PadInput, PadOutput, Registry};
use support::{fixture_memory, query};

const LIBRARY: &str = "libScePad";
const INIT: &str = "hv1luiJrqQM";
const OPEN: &str = "xk0AcarP3V4";
const GET_HANDLE: &str = "u1GRHp+oWoY";
const CLOSE: &str = "6ncge5+l5Qs";
const READ: &str = "q1cHNfGycLI";
const READ_STATE: &str = "YndgXqQVV7c";
const INFORMATION: &str = "gjP9-KQzoUk";
const SET_VIBRATION: &str = "yFVnOdGxvZY";
const SET_LIGHT_BAR: &str = "RR4novUEENY";
const RESET_LIGHT_BAR: &str = "DscD1i9HX1w";
const SET_MOTION: &str = "clVvL4ZDntw";
const RESET_ORIENTATION: &str = "rIZnR6eSpvk";
const INVALID_ARG: u64 = 0x8092_0001;
const INVALID_HANDLE: u64 = 0x8092_0003;
const BUFFER: u64 = 0x1000;
const DATA: usize = 120;

struct Fixture {
    registry: Registry,
    input: Arc<PadInput>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Fixture {
    fn new() -> Self {
        let input = Arc::new(PadInput::default());
        let mut registry = Registry::default();
        os::register_pad(&mut registry, Arc::clone(&input)).expect("register pad");
        Self {
            registry,
            input,
            memory: fixture_memory(DATA * 64),
        }
    }

    fn call(&self, nid: &str, arguments: Vec<u64>) -> u64 {
        query(&self.registry, LIBRARY, nid, arguments, &self.memory)
    }

    fn opened() -> Self {
        let fixture = Self::new();
        assert_eq!(fixture.call(INIT, vec![]), 0);
        assert_eq!(fixture.call(OPEN, vec![1, 0, 0, 0]), 1);
        fixture
    }

    fn bytes(&self, offset: usize, length: usize) -> Vec<u8> {
        self.memory.lock().expect("memory")[offset..offset + length].to_vec()
    }

    fn poke(&self, bytes: &[u8]) {
        self.memory.lock().expect("memory")[..bytes.len()].copy_from_slice(bytes);
    }
}

/// The pad is registered by the host that owns the input, with its pad; the startup set does
/// not carry a second one.
#[test]
fn the_startup_registry_leaves_the_pad_to_the_host() {
    assert!(!support::fixture_registry().contains(LIBRARY, INIT));
}

#[test]
fn open_checks_initialisation_user_and_port_type_in_order() {
    let fixture = Fixture::new();
    assert_eq!(fixture.call(OPEN, vec![1, 0, 0, 0]), 0x8092_0005);
    assert_eq!(fixture.call(GET_HANDLE, vec![1, 0, 0]), 0x8092_0005);
    assert_eq!(fixture.call(INIT, vec![]), 0);
    assert_eq!(fixture.call(GET_HANDLE, vec![1, 0, 0]), 0x8092_0008);
    assert_eq!(fixture.call(OPEN, vec![0xffff_ffff, 0, 0, 0]), 0x8092_0008);
    assert_eq!(fixture.call(OPEN, vec![1, 2, 0, 0]), 0x8092_0007);
    assert_eq!(fixture.call(READ_STATE, vec![1, BUFFER]), INVALID_HANDLE);
    assert_eq!(fixture.call(OPEN, vec![1, 16, 0, 0]), 1);
    assert_eq!(fixture.call(GET_HANDLE, vec![1, 0, 0]), 1);
    assert_eq!(fixture.call(CLOSE, vec![2]), INVALID_HANDLE);
    assert_eq!(fixture.call(CLOSE, vec![1]), 0);
    assert_eq!(fixture.call(READ_STATE, vec![1, BUFFER]), INVALID_HANDLE);
}

#[test]
fn what_the_host_sets_is_what_read_state_writes() {
    let fixture = Fixture::opened();
    assert_eq!(fixture.call(READ_STATE, vec![1, 0]), INVALID_ARG);
    assert_eq!(fixture.call(READ_STATE, vec![1, BUFFER]), 0);
    let idle = fixture.bytes(0, DATA);
    assert_eq!(&idle[..4], &[0; 4], "no buttons");
    assert_eq!(&idle[4..8], &[0x80; 4], "sticks at rest");
    assert_eq!(&idle[24..28], &1.0f32.to_le_bytes(), "identity orientation");
    assert_eq!(idle[76], 0, "nothing connected yet");

    fixture.input.set_connected(true);
    fixture.input.set_button(PadButton::Cross, true);
    fixture.input.set_button(PadButton::L2, true);
    fixture.input.set_axes(PadAxes {
        left: (0, 255),
        right: (10, 20),
        l2: 0,
        r2: 77,
    });
    fixture.input.set_touch(Some((960, 475)));
    assert_eq!(fixture.call(READ_STATE, vec![1, BUFFER]), 0);
    let held = fixture.bytes(0, DATA);
    assert_eq!(
        u32::from_le_bytes(held[..4].try_into().expect("u32")),
        0x4100
    );
    assert_eq!(&held[4..8], &[0, 255, 10, 20]);
    assert_eq!(&held[8..10], &[255, 77], "a digital L2 reads fully pulled");
    assert_eq!(held[52], 1, "one finger");
    assert_eq!(&held[60..65], &[0xc0, 0x03, 0xdb, 0x01, 1], "x, y, id");
    assert_eq!(held[76], 1);
    assert_eq!(held[104], 1, "connected count");
    assert!(u64::from_le_bytes(held[80..88].try_into().expect("u64")) > 0);

    fixture.input.set_button(PadButton::Cross, false);
    fixture.input.set_touch(None);
    assert_eq!(fixture.call(READ_STATE, vec![1, BUFFER]), 0);
    let released = fixture.bytes(0, DATA);
    assert_eq!(released[1], 0x01, "only L2 left");
    assert_eq!(released[52], 0);
}

#[test]
fn read_returns_the_samples_since_the_last_read_oldest_first() {
    let fixture = Fixture::opened();
    assert_eq!(fixture.call(READ, vec![1, BUFFER, 0]), INVALID_ARG);
    assert_eq!(fixture.call(READ, vec![1, BUFFER, 65]), INVALID_ARG);
    fixture.input.set_button(PadButton::Up, true);
    fixture.input.set_button(PadButton::Up, false);
    fixture.input.set_button(PadButton::Circle, true);
    assert_eq!(fixture.call(READ, vec![1, BUFFER, 64]), 3);
    let words: Vec<u32> = (0..3)
        .map(|index| u32::from_le_bytes(fixture.bytes(index * DATA, 4).try_into().expect("u32")))
        .collect();
    assert_eq!(words, [0x10, 0, 0x2000]);
    // nothing new: the pad as it is
    assert_eq!(fixture.call(READ, vec![1, BUFFER, 64]), 1);
    assert_eq!(fixture.bytes(0, 4), 0x2000u32.to_le_bytes());
    // more changes than asked for: the newest are kept
    for _ in 0..3 {
        fixture.input.set_button(PadButton::Square, true);
        fixture.input.set_button(PadButton::Square, false);
    }
    assert_eq!(fixture.call(READ, vec![1, BUFFER, 2]), 2);
    assert_eq!(fixture.bytes(DATA, 4), 0x2000u32.to_le_bytes());
}

#[test]
fn the_controller_information_is_the_standard_pad() {
    let fixture = Fixture::opened();
    fixture.input.set_connected(true);
    assert_eq!(fixture.call(INFORMATION, vec![1, BUFFER]), 0);
    let block = fixture.bytes(0, 28);
    assert_eq!(&block[..4], &1.0f32.to_le_bytes());
    assert_eq!(&block[4..8], &[0x80, 0x07, 0xb6, 0x03], "1920 x 950");
    assert_eq!(&block[8..13], &[1, 1, 0, 1, 1]);
    assert_eq!(&block[16..28], &[0; 12], "standard class");
    assert_eq!(fixture.call(INFORMATION, vec![3, BUFFER]), INVALID_HANDLE);
}

#[test]
fn the_motors_and_light_bar_reach_the_host() {
    let fixture = Fixture::opened();
    fixture.poke(&[200, 40]);
    assert_eq!(fixture.call(SET_VIBRATION, vec![1, 0]), INVALID_ARG);
    assert_eq!(fixture.call(SET_VIBRATION, vec![1, BUFFER]), 0);
    fixture.poke(&[1, 2, 3, 0]);
    assert_eq!(fixture.call(SET_LIGHT_BAR, vec![1, BUFFER]), 0x8092_0006);
    fixture.poke(&[0, 64, 255, 0]);
    assert_eq!(fixture.call(SET_LIGHT_BAR, vec![1, BUFFER]), 0);
    let set = PadOutput {
        large_motor: 200,
        small_motor: 40,
        light_bar: Some([0, 64, 255]),
    };
    assert_eq!(fixture.input.output(), set);
    assert_eq!(fixture.call(RESET_LIGHT_BAR, vec![1]), 0);
    assert_eq!(fixture.input.output().light_bar, None);
    assert_eq!(fixture.call(SET_MOTION, vec![1, 1]), 0);
    assert_eq!(fixture.call(SET_MOTION, vec![7, 1]), INVALID_HANDLE);
    assert_eq!(fixture.call(RESET_ORIENTATION, vec![1]), 0);
    assert_eq!(fixture.call(RESET_ORIENTATION, vec![0]), INVALID_HANDLE);
}
