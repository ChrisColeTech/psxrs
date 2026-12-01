//! Format values and analysis limits.

pub const ELF_MAGIC: &[u8; 4] = b"\x7fELF";
pub const ELF_HEADER_SIZE: usize = 64;
pub const PROGRAM_HEADER_SIZE: usize = 56;
pub const DYNAMIC_ENTRY_SIZE: usize = 16;
pub const SYMBOL_SIZE: usize = 24;
pub const REL_SIZE: usize = 16;
pub const RELA_SIZE: usize = 24;
pub const MACHINE_X86_64: u16 = 62;
pub const ET_SCE_EXEC: u16 = 0xfe00;
pub const ET_SCE_DYNEXEC: u16 = 0xfe10;
pub const ET_SCE_DYNAMIC: u16 = 0xfe18;

pub const PT_LOAD: u32 = 1;
pub const PT_DYNAMIC: u32 = 2;
pub const PT_TLS: u32 = 7;
pub const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
pub const PT_SCE_DYNLIBDATA: u32 = 0x6100_0000;
pub const PT_SCE_PROC_PARAM: u32 = 0x6100_0001;
/// Read-only-after-relocation data the console maps like `PT_LOAD` (shadPS4Plus
/// `core/loader/elf.h:278`, `core/module.cpp:33,148-149`).
pub const PT_SCE_RELRO: u32 = 0x6100_0010;
pub const PF_X: u32 = 1;

pub const DT_NULL: i64 = 0;
pub const DT_NEEDED: i64 = 1;
pub const DT_HASH: i64 = 4;
pub const DT_STRTAB: i64 = 5;
pub const DT_SYMTAB: i64 = 6;
pub const DT_RELA: i64 = 7;
pub const DT_RELASZ: i64 = 8;
pub const DT_RELAENT: i64 = 9;
pub const DT_STRSZ: i64 = 10;
pub const DT_SYMENT: i64 = 11;
pub const DT_INIT: i64 = 12;
pub const DT_FINI: i64 = 13;
pub const DT_REL: i64 = 17;
pub const DT_RELSZ: i64 = 18;
pub const DT_RELENT: i64 = 19;
pub const DT_JMPREL: i64 = 23;
pub const DT_INIT_ARRAY: i64 = 25;
pub const DT_INIT_ARRAYSZ: i64 = 27;
pub const DT_GNU_HASH: i64 = 0x6fff_fef5;
pub const DT_PLTRELSZ: i64 = 2;

pub const DT_SCE_NEEDED_MODULE: i64 = 0x6100_000f;
pub const DT_SCE_MODULE_INFO: i64 = 0x6100_000d;
pub const DT_SCE_EXPORT_LIB: i64 = 0x6100_0013;
pub const DT_SCE_IMPORT_LIB: i64 = 0x6100_0015;
pub const DT_SCE_HASH: i64 = 0x6100_0025;
pub const DT_SCE_JMPREL: i64 = 0x6100_0029;
pub const DT_SCE_PLTRELSZ: i64 = 0x6100_002d;
pub const DT_SCE_RELA: i64 = 0x6100_002f;
pub const DT_SCE_RELASZ: i64 = 0x6100_0031;
pub const DT_SCE_RELAENT: i64 = 0x6100_0033;
pub const DT_SCE_STRTAB: i64 = 0x6100_0035;
pub const DT_SCE_STRSZ: i64 = 0x6100_0037;
pub const DT_SCE_SYMTAB: i64 = 0x6100_0039;
pub const DT_SCE_SYMENT: i64 = 0x6100_003b;
pub const DT_SCE_HASHSZ: i64 = 0x6100_003d;
pub const DT_SCE_SYMTABSZ: i64 = 0x6100_003f;
pub const DT_SCE_MODULE_INFO_1: i64 = 0x6100_0043;
pub const DT_SCE_NEEDED_MODULE_1: i64 = 0x6100_0045;
pub const DT_SCE_EXPORT_LIB_1: i64 = 0x6100_0047;
pub const DT_SCE_IMPORT_LIB_1: i64 = 0x6100_0049;

pub const STT_FUNC: u8 = 2;
pub const SHN_UNDEF: u16 = 0;
pub const NEAR_JUMP_BYTES: usize = 5;
pub const MAX_PROGRAM_HEADERS: usize = 4096;
pub const MAX_DYNAMIC_ENTRIES: usize = 1 << 20;
pub const MAX_SYMBOLS: usize = 1 << 24;
pub const MAX_FUNCTIONS: usize = 1 << 22;
pub const MAX_INSTRUCTIONS: u64 = 1 << 32;
pub const MAX_JUMP_TABLE_ENTRIES: usize = 4096;
/// Instructions of a block kept to prove a jump table: the bounding `cmp`, the table `lea`, the
/// load and the `add` can sit a dozen instructions before the `jmp` (Estival libc 0x571e7).
pub const JUMP_TABLE_HISTORY: usize = 16;
/// Decoded instructions searched below a table jump for the `lea` of a base register that was
/// loaded in another block.
pub const JUMP_TABLE_BASE_SEARCH: usize = 256;
/// Instructions between a table's load and its jump that are searched on a line of code with
/// one way in (GTA VI `0x145e670a4`: 99 instructions of vector code between the two).
pub const JUMP_TABLE_SETUP: usize = 128;
/// How many paths into one table load are looked at.
pub const JUMP_TABLE_PATHS: usize = 32;
pub const MAX_EH_RECORDS: usize = 1 << 22;
pub const MAX_LSDA_ACTIONS: usize = 1 << 20;

pub const UNKNOWN_LIBRARY_ID: &str = "unknown-library-id:";
pub const UNKNOWN_MODULE_ID: &str = "unknown-module-id:";

pub const DW_EH_PE_OMIT: u8 = 0xff;
pub const DW_EH_PE_PCREL: u8 = 0x10;
pub const DW_EH_PE_DATAREL: u8 = 0x30;
pub const DW_EH_PE_INDIRECT: u8 = 0x80;
