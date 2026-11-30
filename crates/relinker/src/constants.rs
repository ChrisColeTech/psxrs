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
pub const DEFAULT_MAIN_STACK_SIZE: u64 = 0x20_0000;
pub const THUNK_SEGMENT_FLAGS: u32 = 5;
/// `(imported library, bundled library)` pairs: an import from the first that no module exports
/// binds to the same NID in the second. A game's bundled `libc.prx` is Sony's libc and exports the
/// system `libSceLibcInternal` functions under `libc`; binding to it keeps one heap and one exit
/// list in the process. reference-matched: PS4Recomp `pkg/emitter/asm_emitter.go:936` (one export
/// set registered as both `libc.prx` and `libSceLibcInternal.prx`).
pub const LIBRARY_ALIASES: &[(&str, &str)] = &[("libSceLibcInternal", "libc")];
pub const TRACE_TEXT: &[u8] =
    b"fixed-map\ndirect-call\nindirect-call\ntls-thunk\nnid-import\nred-zone\nclzero\nsse4a\n";
