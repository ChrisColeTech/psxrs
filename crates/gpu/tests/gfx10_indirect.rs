#![allow(clippy::expect_used)]

//! Draws and dispatches beyond the first frame's, on the queue with no device: the packets as
//! the builders write them (`crates/os/src/ps5_agc/indirect.rs`), indirect arguments read
//! when their draw runs, values with no register to go to, and dispatches stopping by name.

#[path = "support/gfx10_guest.rs"]
mod guest;

use gpu::formats::gfx10::decode;
use gpu::model::gfx10::Command;
use guest::{Title, packet};

const ARGS: u64 = 0x1a00;
const NO_DEVICE: &str = "a gfx10 draw with no device to draw on";
const NO_REGISTERS: u32 = 0x280;

fn base(dispatch: bool) -> Vec<u32> {
    let mut words = packet(0x11, &[1, ARGS as u32, 0]);
    words[0] |= u32::from(dispatch) << 1;
    words
}

fn refused(title: &Title, packets: &[Vec<u32>], named: &str) {
    let error = title.submit(packets).expect_err(named);
    assert!(error.detail.contains(named), "{named}: {error}");
}

fn read(words: &[u32]) -> Result<Command<'_>, String> {
    decode(words, 0).map(|(command, _)| command)
}

#[test]
fn the_packets_are_read() {
    let base = Command::IndirectBase {
        dispatch: true,
        address: ARGS,
    };
    assert_eq!(read(&[0xc002_1102, 1, ARGS as u32, 0]), Ok(base));
    assert!(read(&[0xc002_1102, 1, 0x1a04, 0]).is_err(), "aligned to 8");
    assert_eq!(read(&[0xc000_1300, 30]), Ok(Command::IndexCount(30)));
    let listed = Command::DrawListed {
        address: 0x2_0000_0100,
        count: 3,
        initiator: 0x20,
    };
    assert_eq!(read(&[0xc004_2700, 3, 0x100, 2, 3, 0x20]), Ok(listed));
    assert!(read(&[0xc004_2700, 3, 0x101, 2, 3, 0]).is_err(), "odd");
    assert!(
        read(&[0xc004_2700, 2, 0x100, 2, 3, 0]).is_err(),
        "more than the most"
    );
    let indirect = Command::DrawIndirect {
        indexed: true,
        offset: 0x20,
        registers: 0x1000_008c_008c_008d,
        initiator: 0,
    };
    assert_eq!(
        read(&[0xc003_2500, 0x20, 0x008c_008d, 0x1000_008c, 0]),
        Ok(indirect)
    );
    assert!(
        read(&[0xc003_2400, 0x20, 0, 0, 0]).is_err(),
        "not an auto draw"
    );
    let groups = Command::Dispatch {
        groups: [4, 2, 1],
        initiator: 0xa079,
    };
    assert_eq!(read(&[0xc003_1500, 4, 2, 1, 0xa079]), Ok(groups));
    assert!(
        read(&[0xc003_1500, 4, 2, 1, 0x40]).is_err(),
        "not a compute start"
    );
    let at = Command::DispatchIndirect {
        at: 0x5_0000_0010,
        from_base: false,
        initiator: 0x41,
    };
    assert_eq!(read(&[0xc002_1600, 0x10, 5, 0x41]), Ok(at));
}

/// The arguments are read when the draw runs: a write earlier in the buffer counts. No
/// instances draws nothing; one reaches the device.
#[test]
fn indirect_arguments_are_read_when_the_draw_runs() {
    let title = Title::new();
    title.put(ARGS + 0x10, &[3, 0, 0, 0]);
    let registers = [NO_REGISTERS, NO_REGISTERS];
    let draw = packet(0x24, &[0x10, registers[0], registers[1], 2]);
    title
        .submit(&[base(false), draw.clone()])
        .expect("no instances");
    let one = packet(0x37, &[0x500, ARGS as u32 + 0x14, 0, 1]);
    refused(&title, &[base(false), one, draw], NO_DEVICE);
}

#[test]
fn a_value_with_no_register_stops_by_name() {
    let title = Title::new();
    title.put(ARGS, &[3, 1, 0, 5, 0]);
    let draw = packet(0x25, &[0, NO_REGISTERS, NO_REGISTERS, 0]);
    refused(
        &title,
        &[base(false), draw],
        "base vertex 5 and no register",
    );
    title.put(ARGS, &[3, 1, 0, 0, 7]);
    let draw = packet(0x25, &[0, 0x008d, NO_REGISTERS, 0]);
    refused(
        &title,
        &[base(false), draw],
        "first instance 7 and no register",
    );
    let named = packet(0x25, &[0, 0x008d, 0x8c, 0]);
    refused(&title, &[base(false), named], NO_DEVICE);
}

#[test]
fn a_listed_draw_reaches_the_device() {
    let title = Title::new();
    let listed = packet(0x27, &[3, ARGS as u32, 0, 3, 0]);
    refused(&title, &[packet(0x13, &[3]), listed], NO_DEVICE);
}

/// A program as memory holds it: its code, the debug block and its footer with `HASH`.
fn bind_program(title: &Title, code: &[u32]) -> Vec<Vec<u32>> {
    let mut bytes = code.to_vec();
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    bytes.extend([u32::from_le_bytes(*b"sl00"), 0, 0, 0]);
    let [low, high] = [*b"bare", *b"foot"].map(u32::from_le_bytes);
    bytes.extend([low, high, HASH, 0, 0, code.len() as u32 * 4]);
    bytes.extend([0; 6]);
    title.put(PROGRAM, &bytes);
    let shader = |register: u32, values: &[u32]| packet(0x76, &[&[register], values].concat());
    vec![
        shader(0x20c, &[(PROGRAM >> 8) as u32, 0]),
        shader(0x207, &[64, 1, 1]),
        shader(0x212, &[0x402c_0000, 4 << 1]),
        shader(0x22a, &[HASH]),
        shader(0x240, &[STORED as u32, 0, 0x100, 3 << 28]),
    ]
}

const PROGRAM: u64 = 0x1c00;
const HASH: u32 = 0x1234_5678;
const STORED: u64 = 0x1d00;
const END: u32 = 0xbf81_0000;

/// Without a program bound, a dispatch stops by name; with one that only ends, it compiles,
/// passes its check and changes nothing, so it needs no device. One that stores needs one.
/// `llvm-mc -mcpu=gfx1013` assembled the words.
#[test]
fn dispatches_compile_check_and_need_a_device_to_store() {
    let title = Title::new();
    let direct = packet(0x15, &[4, 2, 1, 0x41]);
    refused(
        &title,
        std::slice::from_ref(&direct),
        "a gfx10 dispatch's program has no program bound",
    );
    let indirect = packet(0x16, &[0x20, 0x41]);
    refused(
        &title,
        &[base(true), indirect.clone()],
        "has no program bound",
    );
    let ends = bind_program(&title, &[END]);
    title
        .submit(&[ends.concat(), direct])
        .expect("nothing to store");
    title.put(ARGS + 0x20, &[2, 1, 1]);
    title
        .submit(&[ends.concat(), base(true), indirect])
        .expect("its groups from memory");
    // v_lshlrev_b32 v1, 2, v0; buffer_store_dword v0, v1, s[0:3], 0 offen: one dword a thread.
    let stores = bind_program(&title, &[0x3402_0082, 0xe070_1000, 0x8000_0001, END]);
    let one_group = packet(0x15, &[1, 1, 1, 0x41]);
    refused(
        &title,
        &[stores.concat(), one_group],
        "has no device to run on",
    );
}
