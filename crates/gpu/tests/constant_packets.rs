#![allow(clippy::expect_used)]

//! The constant engine's data packets: what each does at its limits, and how each stops.

#[path = "support/constant_stream.rs"]
mod stream;

use gpu::Executor;
use stream::*;

const OUT: u64 = 0x2000;

fn run(executor: &mut Executor, constants: &[Vec<u32>], memory: &Memory) {
    let draws = [operation(0x10, &[0])];
    pair(executor, &draws, constants, memory).expect("the pair runs");
}

/// Writes and dumps reach the first and last words of the RAM, parts of what was written, and
/// nothing beside them; unwritten RAM is zero.
#[test]
fn writes_and_dumps_move_exactly_their_words() {
    let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
    memory.put(OUT, &[0xeeee_eeee; 8]);
    let constants = [
        write(0, &[1, 2, 3]),
        write(RAM - 8, &[8, 9]),
        write(4, &[7]),
        dump(4, 2, OUT + 4),
        dump(RAM - 4, 1, OUT + 16),
        dump(RAM - 12, 1, OUT + 20),
        dump(0, 0, OUT + 24),
        // Nothing at the very end is inside the RAM, and writes nothing.
        write(RAM, &[]),
        // A filler, and a NOP with words of its own.
        vec![2 << 30],
        operation(0x10, &[0xffff_ffff, 0x81 << 8]),
    ];
    run(&mut executor, &constants, &memory);
    let found: Vec<u32> = (0..7).map(|index| memory.word(OUT + index * 4)).collect();
    let untouched = 0xeeee_eeee;
    assert_eq!(found, [untouched, 7, 3, untouched, 9, 0, untouched]);
}

/// A dump of the whole RAM, after loads into its first and last 32 bytes.
#[test]
fn loads_fill_whole_units_up_to_the_end_of_the_ram() {
    let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
    let source: Vec<u32> = (100..116).collect();
    memory.put(0x1800, &source);
    let constants = [
        load(0x1800, 8, RAM - 32),
        load(0x1820, 8, 0),
        load(0x1800, 0, 32),
        dump(0, RAM / 4, OUT),
    ];
    run(&mut executor, &constants, &memory);
    let out = |offset: u32| memory.word(OUT + u64::from(offset));
    assert_eq!((out(0), out(28), out(32)), (108, 115, 0));
    assert_eq!((out(RAM - 36), out(RAM - 32), out(RAM - 4)), (0, 100, 107));
}

/// The RAM keeps its words between pairs, and through a pair that has no constant buffer.
#[test]
fn the_ram_outlives_its_submit() {
    let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
    run(&mut executor, &[write(64, &[0x55])], &memory);
    run(&mut executor, &[], &memory);
    run(&mut executor, &[operation(0x10, &[0])], &memory);
    run(&mut executor, &[dump(64, 1, OUT)], &memory);
    assert_eq!(memory.word(OUT), 0x55);
}

/// A type-0 header is a one-word packet (GNM's streams carry it between states, `formats/pm4.rs`):
/// it writes nothing and the walk goes on to the next packet, unshifted. A non-zero header is
/// the same, whatever count field it has.
#[test]
fn a_zero_header_writes_nothing_and_the_walk_goes_on() {
    let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
    let constants = [vec![0, 0, 0x2300_0000], write(0, &[0x77]), dump(0, 1, OUT)];
    run(&mut executor, &constants, &memory);
    assert_eq!(memory.word(OUT), 0x77);
}

/// Every refusal names the buffer, the packet's word and the reason.
#[test]
fn bad_fields_and_undocumented_packets_stop_by_name() {
    let mut predicated = write(0, &[1]);
    predicated[0] |= 1;
    let mut compute = write(0, &[1]);
    compute[0] |= 2;
    let cases = [
        (write(2, &[1]), "offset 0x2 is not a multiple of 4"),
        (write(0x1_0000, &[1]), "offset word 0x10000 has reserved"),
        (write(RAM - 4, &[1, 2]), "8 bytes at 0xbffc leave"),
        (write(RAM, &[1]), "4 bytes at 0xc000 leave"),
        (dump(6, 1, OUT), "offset 0x6 is not a multiple of 4"),
        (dump(0, 0x8000, OUT), "count word 0x8000 has reserved"),
        (dump(RAM - 4, 2, OUT), "8 bytes at 0xbffc leave"),
        (dump(0, 1, OUT + 2), "address 0x2002 is not a multiple of 4"),
        (dump(0, 1, 0x50_0000), "0x500000"),
        (operation(0x83, &[0, 1, 0x2000]), "has 3 words, not 4"),
        (load(0x1810, 8, 0), "address 0x1810 is not a multiple of 32"),
        (load(0x1800, 4, 0), "count 0x4 is not a multiple of 8"),
        (load(0x1800, 8, 16), "offset 0x10 is not a multiple of 32"),
        (load(0x1800, 16, RAM - 32), "64 bytes at 0xbfe0 leave"),
        (load(0x1800, 0x8000, 0), "count word 0x8000 has reserved"),
        (operation(0x84, &[0, 0]), "has 2 words, not 1"),
        (operation(0x88, &[1, 0]), "has 2 words, not 1"),
        (operation(0x33, &[0x1802, 0, 1]), "address 0x1802 is not"),
        (operation(0x33, &[0x1800, 0x1_0000, 1]), "upper address"),
        (operation(0x33, &[0x1800, 0, 1 << 20 | 1]), "chained"),
        (predicated, "WriteConstRam (0x81, predicated)"),
        (compute, "WriteConstRam (0x81, compute)"),
        (vec![1 << 30], "is a type 1 packet"),
        (vec![0xc002_8100, 0], "the packet needs 3 words, 1 follow"),
        // Southern Islands only, and packets of the draw stream.
        (operation(0x82, &[0, 1]), "WriteConstRamOffset (0x82)"),
        (operation(0x87, &[0, 1]), "WaitOnDeCounter (0x87)"),
        (operation(0x89, &[0, 0]), "SetCeDeCounters (0x89)"),
        (operation(0x8a, &[0]), "WaitOnAvailBuffer (0x8a)"),
        (operation(0x85, &[0]), "IncrementDeCounter (0x85)"),
        (operation(0x86, &[0]), "WaitOnCeCounter (0x86)"),
        (operation(0x3f, &[0x1800, 0, 1]), "IndirectBuffer (0x3f)"),
        (operation(0x37, &[0x500, 0x1800, 0, 1]), "WriteData (0x37)"),
        (operation(0xee, &[0]), "an unknown operation (0xee)"),
    ];
    for (packet, reason) in cases {
        let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
        let constants = [operation(0x10, &[0, 0]), packet];
        let text = stop(&mut executor, &[draw_only()], &constants, &memory);
        let place = "constant command buffer at 0x9000: PM4 packet at word 3: ";
        assert!(text.starts_with(place), "{text}");
        assert!(text.contains(reason), "{text} does not say {reason}");
    }
}

/// A load that cannot read its memory leaves the RAM as it was.
#[test]
fn a_failed_load_changes_nothing() {
    let (memory, mut executor) = (Memory::new(), Executor::new().expect("executor"));
    let nop = [operation(0x10, &[0])];
    let constants = [write(0, &[5]), load(0x50_0000, 8, 0)];
    let text = stop(&mut executor, &nop, &constants, &memory);
    assert!(text.contains("0x500000"), "{text}");
    run(&mut executor, &[dump(0, 1, OUT)], &memory);
    assert_eq!(memory.word(OUT), 5);
}
