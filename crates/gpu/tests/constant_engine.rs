#![allow(clippy::expect_used)]

//! The order of the two engines: each draw sees the memory the counters promise it.

#[path = "support/constant_stream.rs"]
mod stream;

use gpu::Executor;
use stream::*;

fn fresh() -> (Memory, Executor) {
    (Memory::new(), Executor::new().expect("executor"))
}

fn indirect(opcode: u32, memory: &Memory, address: u64, words: &[u32]) -> Vec<u32> {
    memory.put(address, words);
    operation(opcode, &[address as u32, 0, words.len() as u32])
}

/// Two draws use one slot with different constants. Each sees its own, and running either
/// whole buffer before the other gives them the wrong ones.
#[test]
fn two_draws_share_a_slot_and_each_sees_its_own_constants() {
    let draws = [draw(), draw()];
    let (memory, mut executor) = fresh();
    let constants = [publish(0xa), wait_for_draws(1), publish(0xb)];
    let seen = pair(&mut executor, &draws, &constants, &memory);
    assert_eq!(seen.expect("runs"), [0xa, 0xb]);

    // The same packets, one whole buffer first: without its wait the constant buffer can run
    // alone, and without a constant buffer the draws wait for nothing.
    let alone = [publish(0xa), publish(0xb)];
    let (memory, mut executor) = fresh();
    pair(&mut executor, &[operation(0x10, &[0])], &alone, &memory).expect("constants alone");
    let seen = pair(&mut executor, &draws, &[], &memory);
    assert_eq!(seen.expect("draws after"), [0xb, 0xb], "constants first");

    let (memory, mut executor) = fresh();
    let seen = pair(&mut executor, &draws, &[], &memory);
    assert_eq!(seen.expect("draws alone"), [0, 0], "draws first");
}

/// Even where no wait holds the constant engine back, a dump lands only when a draw needs it,
/// so it cannot change a draw before it; one that nothing waits for lands after the draws.
#[test]
fn a_dump_lands_no_earlier_than_the_counters_need() {
    let (memory, mut executor) = fresh();
    let constants = [publish(1), publish(2), write(0, &[3]), dump(0, 1, SLOT)];
    let draws = [draw(), draw_only(), draw(), draw_only()];
    let seen = pair(&mut executor, &draws, &constants, &memory);
    assert_eq!(seen.expect("runs"), [1, 1, 2, 2]);
    assert_eq!(memory.word(SLOT), 3, "the rest ran after the draws");
}

/// An increment with no wait before it also needs the constant counter ahead.
#[test]
fn a_draw_increment_lets_the_constant_engine_catch_up() {
    let (memory, mut executor) = fresh();
    let draws = [draw_only(), count_draws(), draw_only()];
    let seen = pair(&mut executor, &draws, &[publish(7)], &memory);
    assert_eq!(seen.expect("runs"), [0, 7]);
}

/// A ring of two slots wraps round: the third set replaces the first only once its draw is
/// done. The engine can be up to two draws ahead.
#[test]
fn a_ring_wraps_only_over_finished_draws() {
    let (memory, mut executor) = fresh();
    let set = |index: u32| {
        let slot = SLOT + u64::from(index % 2) * 4;
        let data = [write(0, &[index + 10]), dump(0, 1, slot)].concat();
        [wait_for_draws(2), data, count_constants()].concat()
    };
    let constants: Vec<_> = (0..5).map(set).collect();
    let draws: Vec<_> = (0..5).map(|_| draw()).collect();
    let seen = pair(&mut executor, &draws, &constants, &memory);
    // Odd draws use the other slot, so this slot still holds the set before theirs.
    assert_eq!(seen.expect("runs"), [10, 10, 12, 12, 14]);
    assert_eq!(memory.word(SLOT + 4), 13);
}

/// The counters go on from one pair to the next, and a pair without a constant buffer, with
/// its own waits and increments, changes nothing.
#[test]
fn pairs_follow_each_other_and_one_without_constants_is_as_before() {
    let (memory, mut executor) = fresh();
    for value in [1, 2, 3] {
        let constants = [wait_for_draws(1), publish(value)];
        let seen = pair(&mut executor, &[draw()], &constants, &memory);
        assert_eq!(seen.expect("a pair"), [value]);
        let seen = pair(&mut executor, &[draw(), draw()], &[], &memory);
        assert_eq!(seen.expect("no constants"), [value, value]);
    }
}

/// Both streams switch inside indirect buffers and go on where they were.
#[test]
fn indirect_buffers_switch_and_return() {
    let (memory, mut executor) = fresh();
    let deeper = indirect(0x33, &memory, 0x1400, &publish(2));
    let inner = [publish(1), deeper, publish(3)].concat();
    let constants = [
        indirect(0x33, &memory, 0x1500, &inner),
        operation(0x33, &[0x1500, 0, 0]),
        // The address space in the top byte does not matter.
        operation(0x33, &[0x1400, 0, 7 << 24 | publish(2).len() as u32]),
    ];
    let pairs = [draw(), draw()].concat();
    let draws = [indirect(0x3f, &memory, 0x1600, &pairs), draw(), draw()];
    let seen = pair(&mut executor, &draws, &constants, &memory);
    assert_eq!(seen.expect("runs"), [1, 2, 3, 2]);

    let (memory, mut executor) = fresh();
    let own = operation(0x33, &[0x1400, 0, 4]);
    memory.put(0x1400, &own);
    let text = stop(&mut executor, &[draw()], &[own], &memory);
    assert!(
        text.contains("constant indirect buffers nest too deep"),
        "{text}"
    );
}

/// Streams that can never go on stop by name, with their places and counters.
#[test]
fn streams_that_cannot_go_on_stop_by_name() {
    let (memory, mut executor) = fresh();
    let constants = [wait_for_draws(0), publish(1)];
    let text = stop(&mut executor, &[draw()], &constants, &memory);
    let wanted = "PM4 packet at word 0: neither stream can go on: the constant command buffer \
                  at 0x9000 waits at word 0 for a difference below 0, and the draw stream waits \
                  (constant 0, draw 0)";
    assert_eq!(text, wanted);

    let (memory, mut executor) = fresh();
    let constants = [publish(1), wait_for_draws(1), publish(2)];
    let text = stop(&mut executor, &[draw_only()], &constants, &memory);
    assert!(text.contains("waits at word 10 for"), "{text}");
    assert!(text.contains("has ended (constant 1, draw 0)"), "{text}");

    for late in [draw(), count_draws()] {
        let (memory, mut executor) = fresh();
        let text = stop(&mut executor, &[draw(), late], &[publish(1)], &memory);
        assert!(text.starts_with("PM4 packet at word 7: "), "{text}");
        let reason = "the constant command buffer has ended (constant 1, draw 1)";
        assert!(text.contains(reason), "{text}");
    }
}

/// Counters an earlier pair left unequal stop the next constant buffer: the references
/// disagree on what they start at.
#[test]
fn unequal_counters_stop_the_next_constant_buffer() {
    let (memory, mut executor) = fresh();
    let seen = pair(&mut executor, &[draw_only()], &[publish(1)], &memory);
    assert_eq!(seen.expect("runs"), [0]);
    let text = stop(&mut executor, &[draw()], &[publish(2)], &memory);
    assert!(text.contains("(constant 1, draw 0)"), "{text}");
    let left = executor.take_remaining(&memory).join("\n");
    assert!(left.contains("draw stream, level 0, word 0: WaitOnCeCounter"));
    assert!(left.contains("at 0x9000, word 0: WriteConstRam"), "{left}");
}

/// A stop lists every packet neither stream ran, once, inside indirect buffers too, and
/// listing them runs nothing.
#[test]
fn a_stop_lists_what_both_streams_had_left() {
    let (memory, mut executor) = fresh();
    let later = indirect(0x33, &memory, 0x1400, &operation(0x89, &[0, 0]));
    let inner = [draw(), operation(0x15, &[1, 1, 1, 1]), draw_only()].concat();
    let draws = [indirect(0x3f, &memory, 0x1600, &inner), draw()];
    let constants = [publish(1), dump(0, 1, SLOT + 8), later, vec![1 << 30]];
    let text = stop(&mut executor, &draws, &constants, &memory);
    assert!(
        text.contains("word 7: not supported yet: a compute dispatch"),
        "{text}"
    );
    let before = memory.0.lock().expect("memory").clone();
    let left = executor.take_remaining(&memory);
    let wanted = [
        "draw stream, level 1, word 7: DispatchDirect (0x15), 5 words",
        "draw stream, level 1, word 12: DrawIndexAuto (0x2d), 3 words",
        "draw stream, level 0, word 4: WaitOnCeCounter (0x86), 2 words",
        "draw stream, level 0, word 6: DrawIndexAuto (0x2d), 3 words",
        "draw stream, level 0, word 9: IncrementDeCounter (0x85), 2 words",
        "constant stream, level 0 at 0x9000, word 10: DumpConstRam (0x83), 5 words",
        "constant stream, level 0 at 0x9000, word 15: IndirectBufferConst (0x33), 4 words",
        "constant stream, level 0 at 0x9000, word 15 > word 0: SetCeDeCounters (0x89), 3 words",
        "constant stream, level 0 at 0x9000, counted from word 10: PM4 packet at word 9: header \
         0x40000000 is a type 1 packet",
    ];
    assert_eq!(left, wanted);
    assert_eq!(*memory.0.lock().expect("memory"), before);
    assert!(executor.take_remaining(&memory).is_empty(), "listed once");
}
