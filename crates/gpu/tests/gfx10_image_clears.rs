#![allow(clippy::expect_used, clippy::panic)]

//! Two of GTA VI's image clears by the whole PS5 path (the AGC submit call, `DISPATCH_DIRECT`
//! of 8 x 8 groups of 8 x 8 threads, the translator, the dispatch's check and the device): forms
//! that had no rule before `wave-images`.
//!
//! - `shaders.rpf@8fb38c9` (hash `dac19806`): `image_store v2, v[0:1], s[0:7] dmask:0x1
//!   dim:2D d16`, a 16-bit zero into red at each thread's place; its T# at `s[0:1]`.
//! - `shaders.rpf@d732a79` (hash `b338298a`): `image_store v[2:3], v[0:1], s[0:7] dmask:0x3
//!   dim:2D`, zeros into red and green, for the threads below a size two floats at `+0x44` of
//!   a V# at the table's start give; its T# at `+0x10`.
//!
//! Each 64 x 64 `16_16_16_16_FLOAT` image (`SW_4KB_S`) is kept on the device, so its guest
//! memory stays as it was. Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use gfx10_support::title as programs;
use title::{FREE, Title};
use words::{packet, shader};

const PROGRAM: u64 = 0x9000;
const TABLE: u64 = FREE;
const CONSTANTS: u64 = FREE + 0x1000;
const IMAGE: u64 = FREE + 0x1_0000;
const SIDE: u32 = 64;
const IMAGE_BYTES: usize = 8 * 4096;
const POISON: u8 = 0xcc;
/// `COMPUTE_SHADER_EN` and `FORCE_START_AT_000`.
const INITIATOR: u32 = 0x9;
const FLOAT_16X4: u32 = 71;
const TYPE_2D: u32 = 9;

/// A 2D T# in swizzle mode 5 (`SW_4KB_S`), red, green, blue and alpha selected.
fn t_sharp(address: u64) -> [u32; 8] {
    let less = SIDE - 1;
    [
        (address >> 8) as u32,
        (address >> 40) as u32 | FLOAT_16X4 << 20 | (less & 3) << 30,
        less >> 2 | less << 14,
        4 | 5 << 3 | 6 << 6 | 7 << 9 | 5 << 20 | TYPE_2D << 28,
        0,
        0,
        0,
        0,
    ]
}

/// A program's code, hash and registers.
type Program = (Vec<u32>, u32, Vec<(u32, u32)>);

/// The program's code, hash and registers, read from the title.
fn program(name: &str) -> Option<Program> {
    let found = programs::programs(&programs::folder()?);
    let named = found.into_iter().find(|named| named.name == name);
    let program = named.unwrap_or_else(|| panic!("no {name}")).program;
    let code = program.code.as_chunks::<4>().0.iter();
    let code = code.map(|word| u32::from_le_bytes(*word)).collect();
    let registers = program.shader.shader.iter();
    let registers = registers.map(|it| (it.index, it.value)).collect();
    Some((code, program.hash, registers))
}

fn dispatch(hash: u32, registers: &[(u32, u32)]) -> Vec<u32> {
    let mut packets = Vec::new();
    for &(index, value) in registers.iter().filter(|(index, _)| *index != 0x22a) {
        packets.push(shader(index, &[value]));
    }
    let program = [(PROGRAM >> 8) as u32, (PROGRAM >> 40) as u32];
    packets.push(shader(0x20c, &program));
    packets.push(shader(0x22a, &[hash]));
    packets.push(shader(0x240, &[TABLE as u32, (TABLE >> 32) as u32]));
    packets.push(packet(0x15, &[8, 8, 1, INITIATOR]));
    packets.concat()
}

fn bytes(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|it| it.to_le_bytes()).collect()
}

/// Runs `name` twice with `table` at `TABLE`, and checks the image's memory is untouched.
fn clears(name: &str, expected: u32, table: &[u32]) {
    let (Some((code, hash, registers)), Some(title)) = (program(name), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, expected);
    title.put(PROGRAM, &words::program(&code, hash));
    title.put(TABLE, &bytes(table));
    let size = f32::from(SIDE as u16).to_bits();
    let mut constants = vec![0; 0x40];
    constants[0x11] = size;
    constants[0x12] = size;
    title.put(CONSTANTS, &bytes(&constants));
    title.put(IMAGE, &vec![POISON; IMAGE_BYTES]);
    for run in 1..=2 {
        let submitted = title.submit(&[dispatch(hash, &registers)]);
        submitted.unwrap_or_else(|error| panic!("{name}, run {run}: {error}"));
        assert_eq!(title.queue.counts().dispatches, run);
    }
    let kept = title.get(IMAGE, IMAGE_BYTES);
    assert!(
        kept.iter().all(|byte| *byte == POISON),
        "{name}: the memory changed"
    );
}

#[test]
fn a_16_bit_store_of_red_alone_runs_on_the_device() {
    clears("shaders.rpf@8fb38c9", 0xdac1_9806, &t_sharp(IMAGE));
}

#[test]
fn a_store_of_red_and_green_below_a_size_runs_on_the_device() {
    // The V# of the constants: 0x100 bytes, raw (range check 3).
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32, 0x100, 3 << 28];
    clears(
        "shaders.rpf@d732a79",
        0xb338_298a,
        &[&constants[..], &t_sharp(IMAGE)].concat(),
    );
}
