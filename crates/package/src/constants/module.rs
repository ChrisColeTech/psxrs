//! What tells a module from any other file, and how much of a file is read to find out.

/// Enough for a SELF with 125 segment entries; known modules have 8 to 12.
pub const PREFIX_BYTES: usize = 0x1000;
/// A SELF's header, and each entry of the table after it.
pub const SELF_ENTRY_BYTES: usize = 0x20;
/// The ELF header up to and including `e_machine`.
pub const ELF_IDENTITY_BYTES: usize = 0x14;
pub const ELF_CLASS_64: u8 = 2;
pub const ELF_MACHINE_X86_64: u16 = 0x3e;
/// `ET_SCE_DYNAMIC`.
pub const ELF_TYPE_MODULE: u16 = 0xfe18;
/// Folders with modules that are not the title's: `sce_sys` has the console's own files (every
/// title has `about/right.sprx`), and `fakelib` has system libraries that a repack adds.
/// reference-matched: pkg-to-anyps5 `src/main.rs:727-731`. Their bytes cannot tell: a repack's
/// system libraries have the same SELF authority ID as the title's own modules.
pub const SYSTEM_DIRS: [&str; 2] = ["sce_sys/", "fakelib/"];
