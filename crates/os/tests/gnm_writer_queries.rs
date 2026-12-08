#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::{Arc, Mutex};

use os::Registry;
use support::{fixture_memory, query, vec_memory};

const REFUSED: u64 = 0xffff_ffff;
/// Where the tests put the command buffer and a shader's register block.
const BUFFER: u64 = 0x1000;
const BLOCK: u64 = 0x1400;

fn registry() -> Registry {
    let mut registry = Registry::default();
    let kernel = os::register_kernel(&mut registry, 0x0001_2000_0000).expect("kernel");
    os::register_gnm_driver(&mut registry, &kernel).expect("gnm");
    registry
}

fn words(memory: &Arc<Mutex<Vec<u8>>>, count: usize) -> Vec<u32> {
    let memory = memory.lock().expect("memory");
    let words = memory.as_chunks::<4>().0.iter().take(count);
    words.map(|word| u32::from_le_bytes(*word)).collect()
}

fn put(memory: &Arc<Mutex<Vec<u8>>>, address: u64, values: &[u32]) {
    for (index, value) in values.iter().enumerate() {
        vec_memory::write(memory, address + index as u64 * 4, &value.to_le_bytes()).expect("put");
    }
}

/// The vertex binding: two shader-register sets, three context registers (as sets, or as NOP
/// updates in the update form), a filler; the modifier replaces the resource word's free bits.
#[test]
fn the_vertex_shader_is_bound_from_its_register_block() {
    let registry = registry();
    let memory = fixture_memory(0x800);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    put(
        &memory,
        BLOCK,
        &[0x1234, 0, 0xffff_ffff, 0x33, 0x44, 0x55, 0x66],
    );
    assert_eq!(gnm("gAhCn6UiU4Y", vec![BUFFER, 0x1c, BLOCK, 0]), REFUSED);
    assert_eq!(gnm("gAhCn6UiU4Y", vec![0, 0x1d, BLOCK, 0]), REFUSED);
    assert_eq!(gnm("gAhCn6UiU4Y", vec![BUFFER, 0x1d, 0, 0]), REFUSED);
    assert_eq!(gnm("gAhCn6UiU4Y", vec![BUFFER, 0x1d, BLOCK, 1]), REFUSED);
    assert!(words(&memory, 0x1d).iter().all(|word| *word == 0));
    assert_eq!(gnm("gAhCn6UiU4Y", vec![BUFFER, 0x1d, BLOCK, 0x3c0]), 0);
    let set = words(&memory, 0x1d);
    assert_eq!(set[..4], [0xc002_7600, 0x48, 0x1234, 0]);
    assert_eq!(set[4..8], [0xc002_7600, 0x4a, 0xfcff_ffff, 0x33]);
    assert_eq!(set[8..11], [0xc001_6900, 0x207, 0x66]);
    assert_eq!(set[11..14], [0xc001_6900, 0x1b1, 0x44]);
    assert_eq!(set[14..17], [0xc001_6900, 0x1c3, 0x55]);
    assert_eq!(set[17..19], [0xc00a_1000, 0], "an eleven-word filler body");
    assert_eq!(gnm("V31V01UiScY", vec![BUFFER, 0x1d, BLOCK, 0x40]), 0);
    let update = words(&memory, 0x1d);
    assert_eq!(update[4..8], [0xc002_7600, 0x4a, 0xfcff_fc7f, 0x33]);
    assert_eq!(update[8..11], [0xc001_1000, 0xc01e_0207, 0x66]);
    assert_eq!(update[14..17], [0xc001_1000, 0xc01e_01c3, 0x55]);
    put(&memory, BLOCK + 4, &[1]);
    assert_eq!(gnm("gAhCn6UiU4Y", vec![BUFFER, 0x1d, BLOCK, 0]), REFUSED);
}

/// The pixel binding: its register block spread over two shader-register sets and six context
/// sets; null registers unbind the shader and reset the two masks.
#[test]
fn the_pixel_shader_is_bound_or_unbound() {
    let registry = registry();
    let memory = fixture_memory(0x800);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    put(&memory, BLOCK, &[0x77, 0, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]);
    assert_eq!(gnm("5uFKckiJYRM", vec![BUFFER, 0x27, BLOCK]), REFUSED);
    assert_eq!(gnm("5uFKckiJYRM", vec![BUFFER, 0x28, BLOCK]), 0);
    let set = words(&memory, 0x28);
    assert_eq!(set[..8], [0xc002_7600, 8, 0x77, 0, 0xc002_7600, 10, 2, 3]);
    assert_eq!(set[8..12], [0xc002_6900, 0x1c4, 4, 5]);
    assert_eq!(set[12..16], [0xc002_6900, 0x1b3, 6, 7]);
    assert_eq!(set[16..19], [0xc001_6900, 0x1b6, 8]);
    assert_eq!(set[25..28], [0xc001_6900, 0x8f, 11]);
    assert_eq!(set[28..30], [0xc00a_1000, 0]);
    assert_eq!(gnm("mLVL7N7BVBg", vec![BUFFER, 0x28, BLOCK]), 0);
    assert_eq!(words(&memory, 12)[8..12], [0xc002_1000, 0xc01e_01c4, 4, 5]);
    assert_eq!(gnm("5uFKckiJYRM", vec![BUFFER, 0x28, 0]), 0);
    let unbound = words(&memory, 12);
    assert_eq!(unbound[..4], [0xc002_7600, 8, 0, 0]);
    assert_eq!(
        unbound[4..10],
        [0xc001_6900, 0x203, 0, 0xc001_6900, 0x8f, 0xf]
    );
    assert_eq!(unbound[10..12], [0xc01c_1000, 0], "a 0x1d-word filler body");
    assert_eq!(gnm("mLVL7N7BVBg", vec![BUFFER, 0x28, 0]), 0);
    assert_eq!(words(&memory, 7)[4..7], [0xc001_1000, 0xc01e_0203, 0]);
}

/// The three draws: exact reservation sizes, the packet, a four-word filler.
#[test]
fn draws_write_one_packet_and_a_filler() {
    let registry = registry();
    let memory = fixture_memory(0x100);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    let indices = 0x2_2000_1000u64;
    assert_eq!(
        gnm("HlTPoZ-oY7Y", vec![BUFFER, 9, 36, indices, 0, 0]),
        REFUSED
    );
    assert_eq!(
        gnm("HlTPoZ-oY7Y", vec![BUFFER, 10, 36, indices + 1, 0, 0]),
        REFUSED
    );
    assert_eq!(gnm("HlTPoZ-oY7Y", vec![BUFFER, 10, 36, 0, 0, 0]), REFUSED);
    assert_eq!(
        gnm("HlTPoZ-oY7Y", vec![BUFFER, 10, 36, indices, 2, 0]),
        REFUSED
    );
    assert!(words(&memory, 10).iter().all(|word| *word == 0));
    assert_eq!(gnm("HlTPoZ-oY7Y", vec![BUFFER, 10, 36, indices, 0, 0]), 0);
    assert_eq!(
        words(&memory, 8),
        [0xc004_2700, 36, 0x2000_1000, 2, 36, 0, 0xc002_1000, 0]
    );
    assert_eq!(gnm("GGsn7jMTxw4", vec![BUFFER, 8, 3, 0]), REFUSED);
    assert_eq!(gnm("GGsn7jMTxw4", vec![BUFFER, 7, 3, 0]), 0);
    assert_eq!(words(&memory, 5), [0xc001_2d00, 3, 2, 0xc002_1000, 0]);
    assert_eq!(gnm("oYM+YzfCm2Y", vec![BUFFER, 10, 6, 12, 0]), REFUSED);
    assert_eq!(gnm("oYM+YzfCm2Y", vec![BUFFER, 9, 6, 12, 1]), 0);
    assert_eq!(
        words(&memory, 7),
        [0xc003_3501, 12, 6, 12, 0, 0xc002_1000, 0]
    );
}

/// Where the packets written from word 0 end: each is a type-3 packet, so a reservation the
/// writer leaves short shows as a stale word the command processor would read as a header.
fn packets_end(words: &[u32]) -> usize {
    let mut at = 0;
    while at < words.len() {
        assert_eq!(
            words[at] >> 30,
            3,
            "word {at} ({:#x}) is a packet",
            words[at]
        );
        at += 2 + ((words[at] >> 16) & 0x3fff) as usize;
    }
    at
}

/// The dispatch, indirect-draw, compute-shader and count-multi writers fill their whole
/// reservation, ending in the SDK's NOP (`WriteNop<N>`: N data words and the header). A word
/// short left a stale word the command processor read as a header (Second Son's draw stream).
#[test]
fn every_writer_fills_its_whole_reservation() {
    let registry = registry();
    let memory = fixture_memory(0x800);
    let gnm = |nid: &str, args: Vec<u64>| query(&registry, "libSceGnmDriver", nid, args, &memory);
    let after = |size: usize| packets_end(&words(&memory, size));
    assert_eq!(gnm("0BzLGljcwBo", vec![BUFFER, 9, 4, 1, 1, 0]), 0);
    assert_eq!(words(&memory, 7), [0xc003_1502, 4, 1, 1, 1, 0xc002_1000, 0]);
    assert_eq!(after(9), 9, "sceGnmDispatchDirect");
    assert_eq!(gnm("Z43vKp5k7r0", vec![BUFFER, 7, 0x40, 0]), 0);
    assert_eq!(after(7), 7, "sceGnmDispatchIndirect");
    assert_eq!(gnm("4v+otIIdjqg", vec![BUFFER, 9, 0, 0, 0, 0, 0]), 0);
    assert_eq!(after(9), 9, "sceGnmDrawIndirect");
    assert_eq!(gnm("f5QQLp9rzGk", vec![BUFFER, 11, 0, 1, 0, 0, 0, 0]), 0);
    assert_eq!(after(11), 11, "sceGnmDrawIndirectMulti");
    let count_multi = vec![BUFFER, 0x10, 0, 1, 0, 0, 0, 0, 0];
    assert_eq!(gnm("cUCo8OvArrw", count_multi), 0);
    assert_eq!(after(0x10), 0x10, "sceGnmDrawIndirectCountMulti");
    put(&memory, BLOCK, &[0x77, 0, 2, 3, 4, 5, 6]);
    assert_eq!(gnm("Kx-h-nWQJ8A", vec![BUFFER, 0x19, BLOCK, 0]), 0);
    assert_eq!(after(0x19), 0x19, "sceGnmSetCsShaderWithModifier");
}
