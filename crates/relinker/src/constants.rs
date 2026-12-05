//! Native rewrite sizes and architecture limits.

/// Size of an x86-64 near relative jump.
pub const NEAR_JUMP_BYTES: usize = 5;
/// System V x86-64 red-zone size.
pub const RED_ZONE_BYTES: u32 = 128;
/// Maximum x86-64 instruction length.
pub const MAX_INSTRUCTION_BYTES: usize = 15;
pub const IMAGE_BASE: u64 = 0x0000_0001_4000_0000;
pub const MODULE_ALIGNMENT: u64 = 0x10_0000;
pub const SECTION_ALIGNMENT: u32 = 0x1000;
pub const FILE_ALIGNMENT: u32 = 0x200;
pub const PE_HEADER_OFFSET: usize = 0x80;
pub const ENTRY_CODE: &[u8] = &[0x31, 0xC0, 0xC3];
pub const MANIFEST_SCHEMA: u32 = 1;
/// PS4: the 256 GiB window the lift runner has always given, which is also the bound.
pub const GUEST_PS4: crate::GuestSpace = crate::GuestSpace {
    window: 0x40_0000_0000,
    span: 0x40_0000_0000,
};
/// PS5: the user range runs to `0xfb_ffff_ffff` (a 1 TiB window), and titles that use AMM keep
/// memory in a 512 GiB window at 8 TiB, so the span is 8.5 TiB. reference-matched: rps5e
/// `ps5hle/memory.rs:56-66` (docs/waves/GTA6.md, item 2).
pub const GUEST_PS5: crate::GuestSpace = crate::GuestSpace {
    window: 0x100_0000_0000,
    span: 0x880_0000_0000,
};
pub const DEFAULT_MAIN_STACK_SIZE: u64 = 0x20_0000;
pub const THUNK_SEGMENT_FLAGS: u32 = 5;
/// `(imported library, bundled library)` pairs: an import from the first that no module exports
/// binds to the same NID in the second. A game's bundled `libc.prx` is Sony's libc and exports the
/// system `libSceLibcInternal` functions under `libc`; binding to it keeps one heap and one exit
/// list in the process. reference-matched: PS4Recomp `pkg/emitter/asm_emitter.go:936` (one export
/// set registered as both `libc.prx` and `libSceLibcInternal.prx`).
pub const LIBRARY_ALIASES: &[(&str, &str)] = &[("libSceLibcInternal", "libc")];
/// The size tags of the arrays of start and stop functions, and what each array is called, with
/// the consoles' own tags for the same arrays (AnyPS5 `GuestImageReader.cpp:403-409`).
pub const LATE_ARRAYS: &[(i64, &str)] = &[
    (27, "init array"),
    (28, "fini array"),
    (33, "preinit array"),
    (0x6000_001b, "init array"),
    (0x6000_001c, "fini array"),
    (0x6000_0021, "preinit array"),
];
/// How much is written to bind an import of a late module.
pub const LATE_SLOT_BYTES: u64 = 8;
/// Where the slots of late modules' data point until the load: the end of the gap between the
/// lift runner's thread stacks and its map area (`LX_MAP`). The lift host maps nothing here, so
/// each use faults, and the fault's address says which symbol it was: they are `STEP` apart.
/// A symbol may be no larger than a step, and none is nearer than `MARGIN` to either end. (A
/// title's index can be any number, so one that is far out of its array can still leave.)
pub const LATE_UNBOUND: std::ops::Range<u64> = 0x7_f000_0000..0x8_0000_0000;
pub const LATE_UNBOUND_STEP: u64 = 0x1_0000;
pub const LATE_UNBOUND_MARGIN: u64 = 0x400_0000;
pub const STB_WEAK: u8 = 2;
pub const TRACE_TEXT: &[u8] =
    b"fixed-map\ndirect-call\nindirect-call\ntls-thunk\nnid-import\nred-zone\nclzero\nsse4a\n";
