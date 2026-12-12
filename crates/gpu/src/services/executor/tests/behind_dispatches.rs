//! Which packets may go behind a dispatch made later (`behind_dispatches`, ISSREF item 8b).

use super::behind_dispatches;
use crate::constants::opcodes::*;

#[test]
fn direct_draws_and_state_go_behind_a_dispatch_made_later() {
    for opcode in [
        DRAW_INDEX_2,
        DRAW_INDEX_OFFSET_2,
        DRAW_INDEX_AUTO,
        INDEX_BASE,
        NUM_INSTANCES,
    ] {
        assert!(behind_dispatches(opcode, &[]), "{opcode:#x}");
    }
    // An event that writes nothing (a cache flush), not an occlusion dump.
    assert!(behind_dispatches(EVENT_WRITE, &[0x16]));
}

#[test]
fn a_packet_that_reads_or_writes_guest_memory_waits_for_it() {
    let others = [
        DRAW_INDIRECT,
        DRAW_INDEX_INDIRECT,
        WAIT_REGISTER_OR_MEMORY,
        DMA_DATA,
        WRITE_DATA,
        EVENT_WRITE_END_OF_PIPE,
        RELEASE_MEMORY,
        ACQUIRE_MEMORY,
    ];
    for opcode in others {
        assert!(!behind_dispatches(opcode, &[0; 6]), "{opcode:#x}");
    }
}
