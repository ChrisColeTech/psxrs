//! Limits of the lift compile (docs/07 §2.4 measured them on real chunks).

/// Memory a clang process needs before it reads any source: the measured floor at -O2.
pub const UNIT_BASE_BYTES: u64 = 64 << 20;
/// Peak memory per byte of C source. Measured: 0.64 MB → 115 MB, 1.82 MB → 300 MB, 3.0 MB of
/// resumable code → 534 MB, 14.6 MB → 2.1 GB; 160 covers all of them.
pub const UNIT_BYTES_PER_SOURCE_BYTE: u64 = 160;
/// Memory kept free for the rest of the machine while compilers are admitted.
pub const MEMORY_RESERVE_BYTES: u64 = 8 << 30;
/// How long a worker waits before asking for memory again when its unit does not fit.
pub const ADMISSION_RETRY_MS: u64 = 250;
/// The byte budget of one C chunk and the size from which a function gets a chunk of its own
/// (nxrs-build's `GenOptions` values).
pub const CHUNK_BYTES: usize = 3_000_000;
pub const BIG_FUNCTION_BYTES: usize = 300_000;
/// The function-count cap per chunk; the byte budget normally closes a chunk first.
pub const FUNCTIONS_PER_CHUNK: usize = 3_000;
/// Object bytes that still link as one Windows image (an image cannot pass 2 GiB; objects carry
/// relocations and symbols on top of their code, so this leaves a wide margin).
pub const SINGLE_IMAGE_OBJECT_BYTES: u64 = 1 << 30;
/// Object bytes per part when the output is linked as parts (`lift/toolchain/parts.rs`).
pub const PART_OBJECT_BYTES: u64 = 512 << 20;
/// Functions a part may export: a DLL's export ordinals are 16 bits.
pub const PART_FUNCTIONS: usize = 60_000;
/// The generated file holding the dispatch table: one `switch` with a case per guest function.
pub const DISPATCH_TABLE: &str = "functions.c";
/// After how a failed tool ended, when its error output is empty.
pub const PRINTED_NOTHING: &str = "and it printed no error";
/// How deep clang's configuration files may include others (`@name`) for the compiler's
/// identity; llvm-mingw's go one level.
pub const CONFIGURATION_DEPTH: usize = 4;
/// Beside a package's `psxrs_cpu.h`: the generated code's function declarations, which the
/// header includes last (W-ABI: the header itself is the same for every package).
pub const FUNCTIONS_HEADER: &str = "psxrs_functions.h";
/// The oldest macOS a lifted image loads on (D-M5, docs/13 §0.3): 14.4, what the code needs
/// (`os_sync_wait_on_address`). Without it Apple clang stamps the SDK's version (27.2 here) into
/// `LC_BUILD_VERSION`. The Rust binaries get the same floor from `.cargo/config.toml`.
#[cfg(target_os = "macos")]
pub const MACOS_VERSION_MIN: &str = "-mmacosx-version-min=14.4";
/// The environment form of `--jobs`.
pub const JOBS_ENV: &str = "PSXRS_JOBS";
/// A build with every call and return publishing every status flag, as before flag liveness
/// (`translator` `flag_live.rs`): the exact mode a title's run is compared against.
pub const EXACT_FLAGS_ENV: &str = "PSXRS_LIFT_EXACT_FLAGS";
