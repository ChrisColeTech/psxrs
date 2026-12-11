//! The gfx7 wave model (`crate::wave`, docs/waves/M7.md §12): one 64-lane wave runs as two
//! 32-lane subgroups of one workgroup, its scalar state wave-uniform. These are the module's
//! bindings, the page table it reads guest memory through, the status words it reports in,
//! and the workgroup words it exchanges through.

/// The lanes of a gfx7 wave, and of the device subgroup each half runs as.
pub const WAVE_LANES: u32 = 64;
pub const HALF_LANES: u32 = 32;

/// Descriptor set 0 bindings: the dispatch's words, the page table, the status words and the
/// Global Data Share.
pub const PARAMS_BINDING: u32 = 0;
pub const MAP_BINDING: u32 = 1;
pub const STATUS_BINDING: u32 = 2;
pub const GDS_BINDING: u32 = 3;

/// `PARAMS_BINDING`: the user data's 16 words, then per image slot the T# (eight words) and
/// the S# (four) the dispatch bound, which the module checks its registers against.
pub const PARAM_USER_WORDS: u32 = 16;
pub const PARAM_IMAGE_SLOTS: u32 = 32;
pub const PARAM_SLOT_WORDS: u32 = 12;
pub const PARAM_SAMPLER_WORD: u32 = 8;
/// A slot the module stores to has no S#: the first of those words is where its view keeps
/// the program's channels (`store_order::store_order_word`; 0 is in order).
pub const PARAM_STORE_ORDER_WORD: u32 = PARAM_SAMPLER_WORD;
pub const PARAM_WORDS: u32 = PARAM_USER_WORDS + PARAM_IMAGE_SLOTS * PARAM_SLOT_WORDS;
/// Image slot `n`'s sampled image is at binding `IMAGE_FIRST_BINDING + 2n`, its sampler at the
/// next.
pub const IMAGE_FIRST_BINDING: u32 = 4;

/// The page table: a directory word per GiB of the 40-bit guest space (0: no page in it,
/// else its first slot plus one), then two words per 16 KiB page of each GiB that has one:
/// the device address of the page's first byte, low then high, both 0 when it isn't mapped.
pub const PAGE_SHIFT: u32 = 14;
pub const GIB_SHIFT: u32 = 30;
pub const DIRECTORY_ENTRIES: u32 = 1 << (40 - GIB_SHIFT);
pub const PAGES_PER_GIB: u32 = 1 << (GIB_SHIFT - PAGE_SHIFT);
pub const SLOTS: u32 = DIRECTORY_ENTRIES;

/// `STATUS_BINDING` words: the flags ORed in, then the guest address of the first access that
/// set one (low, high); then the log of the 16 KiB guest pages the dispatches wrote, which
/// the host gives the write watch (`os::watch::device_wrote`): how many were logged (past
/// `LOG_PAGES`, some were not: every page counts as written), a set of pages already logged
/// (page + 1 by the page's low bits; a page that loses its place may be logged twice), and
/// the pages, as guest address >> `PAGE_SHIFT`.
pub const STATUS_FLAGS: u32 = 0;
pub const STATUS_ADDRESS: u32 = 1;
pub const STATUS_LOGGED: u32 = 3;
pub const STATUS_SEEN: u32 = 4;
pub const SEEN_WORDS: u32 = 1024;
pub const STATUS_LOG: u32 = STATUS_SEEN + SEEN_WORDS;
pub const LOG_PAGES: u32 = 4096;
pub const STATUS_WORDS: u32 = STATUS_LOG + LOG_PAGES;
/// A lane read or wrote guest memory no mapping holds (the console's GPU would fault).
pub const FLAG_UNMAPPED: u32 = 1;
/// A lane used a buffer V# whose swizzle bit no rule reads.
pub const FLAG_SWIZZLED: u32 = 2;
/// A formatted access named a data or number format no rule reads.
pub const FLAG_FORMAT: u32 = 4;
/// The device ran a subgroup that isn't 32 invocations.
pub const FLAG_SUBGROUP: u32 = 8;
/// An image instruction's T# or S# registers didn't hold the words the dispatch bound.
pub const FLAG_DESCRIPTOR: u32 = 16;

/// The Global Data Share's bytes (shadPS4 `buffer_cache.cpp:26`, `GDS_BUFFER_SIZE`).
pub const GDS_BYTES: u32 = 64 << 10;

/// Workgroup words per wave for one superstep's exchange; two sets, by superstep parity.
pub const EXCHANGE_WORDS: u32 = 4;
/// A wave's published state: its barrier count, and these flags.
pub const STATE_ENDED: u32 = 1 << 31;

/// `COMPUTE_PGM_RSRC2` fields (shadPS4 `regs_shader.h:198-208`).
pub const RSRC2_SCRATCH: u32 = 1;
pub const RSRC2_USER_SHIFT: u32 = 1;
pub const RSRC2_USER_MASK: u32 = 0x1f;
pub const RSRC2_TRAP: u32 = 1 << 6;
pub const RSRC2_GROUP_ID_SHIFT: u32 = 7;
pub const RSRC2_GROUP_SIZE: u32 = 1 << 10;
pub const RSRC2_THREAD_IDS_SHIFT: u32 = 11;
pub const RSRC2_THREAD_IDS_MASK: u32 = 3;
pub const RSRC2_LDS_SHIFT: u32 = 15;
pub const RSRC2_LDS_MASK: u32 = 0x1ff;
/// LDS is allocated in 128-dword blocks (shadPS4 `regs_shader.h:219-222`).
pub const LDS_BLOCK_BYTES: u32 = 128 * 4;

/// The scalar registers a gfx7 wave addresses by number.
pub const SGPRS: u32 = 104;
/// Register numbers of the specials, as operand numbers.
pub const REG_VCC_LO: u32 = 106;
pub const REG_VCC_HI: u32 = 107;
pub const REG_M0: u32 = 124;
pub const REG_EXEC_LO: u32 = 126;
pub const REG_EXEC_HI: u32 = 127;
/// Register words the liveness tracks: SGPRs and the specials by operand number.
pub const REG_WORDS: usize = 128;

/// The exchange word a lane read or a `ds_append` leaves its value in (words 0 and 1 hold a
/// lane mask's halves).
pub const EXCHANGE_VALUE: u32 = 2;
/// The DS encoding's GDS bit (Sea Islands ISA, DS microcode format).
pub const DS_GDS_BIT: u32 = 1 << 17;
/// A gfx7 V#'s base: 40 bits (shadPS4 `video_core/amdgpu/resource.h:18`); word 1's low bits.
pub const BASE_HIGH_MASK: u32 = 0xff;
/// Data formats per nibble (formats 0-7, then 8-15): components, and bytes of one
/// (Sea Islands ISA, table 8.6).
pub const FORMAT_COUNTS: [u32; 2] = [0x0021_2110, 0x0434_2400];
pub const FORMAT_SIZES: [u32; 2] = [0x0024_1210, 0x0442_4100];
/// The packed data formats, one bit each: 6-9 and 15.
pub const FORMAT_PACKED: u32 = 0x83c0;
/// Number formats (Sea Islands ISA, table 8.7).
pub const NUMBER_UNORM: u32 = 0;
pub const NUMBER_SNORM: u32 = 1;
pub const NUMBER_USCALED: u32 = 2;
pub const NUMBER_SSCALED: u32 = 3;
pub const NUMBER_UINT: u32 = 4;
pub const NUMBER_SINT: u32 = 5;
pub const NUMBER_SNORM_NZ: u32 = 6;
/// The mnemonics' beginnings of the instructions that write guest memory by address (buffer,
/// typed buffer and flat stores and atomics); an image store writes its image, which the
/// dispatch writes back by its T#.
pub const MEMORY_WRITES: [&str; 5] = [
    "buffer_store",
    "tbuffer_store",
    "buffer_atomic",
    "flat_store",
    "flat_atomic",
];
