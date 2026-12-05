#![allow(clippy::expect_used, clippy::panic)]

//! GTA VI's first dispatch, `shaders.rpf@9e93be9` (hash `373d02fd`), by the whole PS5 path: the
//! AGC submit call, `DISPATCH_DIRECT` of [5, 5, 33] groups, the translator, the dispatch's check
//! and the device. Its T#s are in a table at `s[2:3]`, as the title's are: a 1 x 1
//! `8_8_8_8_UNORM` image it loads, and the 33 x 33 x 33 `16_16_16_16_FLOAT` volume it stores
//! to, both `SW_4KB_S`; then two pointers to blocks of constants (zeros here). The device keeps the volume, so its guest memory stays as it was.
//! Opt-in: `PSXRS_VULKAN=1` and `PSXRS_GFX10_TITLE=<GTA VI's folder>`.

#[path = "../../shader/tests/gfx10_support/mod.rs"]
mod gfx10_support;
#[path = "support/gfx10_title.rs"]
mod title;
#[path = "support/gfx10_words.rs"]
mod words;

use gfx10_support::title as programs;
use title::{FREE, Title};
use words::{packet, shader};

const NAME: &str = "shaders.rpf@9e93be9";
const PROGRAM: u64 = 0x9000;
const TABLE: u64 = FREE;
const IMAGE: u64 = FREE + 0x1000;
const CONSTANTS: u64 = FREE + 0x2000;
const VOLUME: u64 = FREE + 0x1_0000;
const VOLUME_BYTES: usize = 125 * 4096;
const POISON: u8 = 0xcc;
/// `COMPUTE_SHADER_EN` and `FORCE_START_AT_000`.
const INITIATOR: u32 = 0x9;

/// A T# in swizzle mode 5 (`SW_4KB_S`), red, green, blue and alpha selected.
fn t_sharp(address: u64, format: u32, kind: u32, side: u32, depth: u32) -> [u32; 8] {
    let less = side - 1;
    [
        (address >> 8) as u32,
        (address >> 40) as u32 | format << 20 | (less & 3) << 30,
        less >> 2 | less << 14,
        4 | 5 << 3 | 6 << 6 | 7 << 9 | 5 << 20 | kind << 28,
        depth - 1,
        0,
        0,
        0,
    ]
}

type Program = (Vec<u32>, u32, Vec<(u32, u32)>);

fn program() -> Option<Program> {
    let found = programs::programs(&programs::folder()?);
    let named = found.into_iter().find(|named| named.name == NAME);
    let program = named.unwrap_or_else(|| panic!("no {NAME}")).program;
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
    let table = [TABLE as u32, (TABLE >> 32) as u32];
    packets.push(shader(0x240, &[table, table].concat()));
    packets.push(packet(0x15, &[5, 5, 33, INITIATOR]));
    packets.concat()
}

#[test]
fn gta_vis_first_dispatch_stores_its_volume_on_the_device() {
    let (Some((code, hash, registers)), Some(title)) = (program(), Title::new()) else {
        println!("skipped: set PSXRS_VULKAN=1 and PSXRS_GFX10_TITLE");
        return;
    };
    assert_eq!(hash, 0x373d_02fd);
    title.put(PROGRAM, &words::program(&code, hash));
    let image = t_sharp(IMAGE, 56, 9, 1, 1);
    let volume = t_sharp(VOLUME, 71, 10, 33, 33);
    // At +0x40, two pointers to constant blocks, which the program loads words from.
    let constants = [CONSTANTS as u32, (CONSTANTS >> 32) as u32];
    let table = [&image[..], &volume, &constants, &constants].concat();
    let words: Vec<u8> = table.iter().flat_map(|it| it.to_le_bytes()).collect();
    title.put(TABLE, &words);
    title.put(CONSTANTS, &[0; 0x800]);
    title.put(IMAGE, &[0x40, 0x80, 0xc0, 0xff]);
    title.put(VOLUME, &vec![POISON; VOLUME_BYTES]);
    for run in 1..=2 {
        let submitted = title.submit(&[dispatch(hash, &registers)]);
        submitted.unwrap_or_else(|error| panic!("run {run}: {error}"));
        assert_eq!(title.queue.counts().dispatches, run);
    }
    let kept = title.get(VOLUME, VOLUME_BYTES);
    assert!(
        kept.iter().all(|byte| *byte == POISON),
        "the volume's memory changed"
    );
}
