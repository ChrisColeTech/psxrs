//! The measure functions (`...GetSize`) GTA VI imports: the bytes the matching builder writes,
//! so a title can make room before it builds. Each answers whether or not its builder is
//! implemented here; a builder that isn't fails by name when it is called.
//!
//! reference-matched: rps5e `ps5hle/agc/builders.rs:100-106,195-197,264-266,442-444,599-601,
//! 618-620,674-676,876-878,990-996` (from the console library's packets): stalling the parser
//! 2 words, ACQUIRE_MEM 8, rewind 2, jump (INDIRECT_BUFFER) 4, conditional execution 5,
//! ATOMIC_MEM 9, an end-of-pipe action 8; an event write 2 words, or 4 for the addressed events
//! `0x38`/`0x39`, and always 2 on the compute queue.

use super::Row;
use super::packets::bytes;

/// The events an event write gives an address to.
const ADDRESSED: u32 = 0x38;

pub(super) const FUNCTIONS: [Row; 14] = [
    (
        "+u6dKSLWM2o",
        "sceAgcDcbStallCommandBufferParserGetSize",
        0,
        |_| bytes(2),
    ),
    ("-vnlTPPXPrw", "sceAgcDcbAcquireMemGetSize", 0, |_| bytes(8)),
    ("ewobAQeMo5k", "sceAgcAcbAcquireMemGetSize", 0, |_| bytes(8)),
    ("QIXCsbipds0", "sceAgcDcbRewindGetSize", 0, |_| bytes(2)),
    ("0ZOG0jc9nRg", "sceAgcAcbRewindGetSize", 0, |_| bytes(2)),
    ("VEGu4dixjUg", "sceAgcDcbJumpGetSize", 0, |_| bytes(4)),
    ("b-oySn+G2tE", "sceAgcAcbJumpGetSize", 0, |_| bytes(4)),
    ("ou16V5hh5sg", "sceAgcDcbCondExecGetSize", 0, |_| bytes(5)),
    ("ozKzBP4aki4", "sceAgcAcbCondExecGetSize", 0, |_| bytes(5)),
    ("oz6zQq1JwCE", "sceAgcDcbAtomicMemGetSize", 0, |_| bytes(9)),
    ("da1Sm8-QDoU", "sceAgcAcbAtomicMemGetSize", 0, |_| bytes(9)),
    (
        "hL7C0IRpWZI",
        "sceAgcCbQueueEndOfPipeActionGetSize",
        0,
        |_| bytes(8),
    ),
    ("Y-5vneiBtzk", "sceAgcAcbEventWriteGetSize", 1, |_| bytes(2)),
    ("C4l9fB17t8w", "sceAgcDcbEventWriteGetSize", 1, |args| {
        let event = super::value(args, 0) as u32 & 0xff;
        bytes(if event & !1 == ADDRESSED { 4 } else { 2 })
    }),
];
