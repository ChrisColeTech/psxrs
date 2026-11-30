/// Every sentence the CLI prints (docs/00: words live in constants; code never spells a sentence inline).
pub const PROGRAM: &str = "psxrs-build";

pub const USAGE: &str = "usage: psxrs-build <verb> [arguments]

verbs:
  info <source>     print console, id, title, version of a package or folder
  list <source>     print every inner file of a package
  census <source>   print the offline executable, ISA, and patch census
  bringup <source>  print the static HLE diff: census counts plus missing vs implemented imports
  build <source> --backend lift|native --outdir <dir> [--jobs N] [--priority below|normal]
                    build one headless backend; lift compiles at most N units at once
                    (default: the core count, or PSXRS_JOBS) at Below Normal priority
  native-relink <source> <output>  build the native PE image package
  lift-run <package> run a lifted package headlessly through the shared OS registry
  show <source>     open the developer window with a source's title and icon
  contract          print the launcher contract (written at X10)
";

pub const VERB_NOT_IN_THIS_BUILD: &str =
    "is not in this build yet; it arrives with its slice (docs/01-PLAN.md)";
pub const UNKNOWN_VERB: &str = "unknown verb";
/// The machine progress line's tag (nxrs-build's contract form).
pub const PROGRESS: &str = "@progress";
pub const BAD_JOBS: &str = "--jobs takes a whole number of at least 1";
pub const CONFINE_FAILED: &str = "cannot confine the compilers in a job object";
pub const MEMORY_QUERY_FAILED: &str = "cannot read the free memory";

/// The `info` line labels, printed in this order.
pub const LABEL_CONSOLE: &str = "console:";
pub const LABEL_TITLE_ID: &str = "title id:";
pub const LABEL_TITLE: &str = "title:";
pub const LABEL_VERSION: &str = "version:";
pub const LABEL_CONTENT_ID: &str = "content id:";
pub const LABEL_EXECUTABLES: &str = "executables:";
pub const LABEL_MODULES: &str = "modules:";
pub const LABEL_IMPORTS: &str = "imports:";
pub const LABEL_EXPORTS: &str = "exports:";
pub const LABEL_UNRESOLVED_IMPORTS: &str = "unresolved imports:";
pub const LABEL_UNRESOLVED_LIBRARY: &str = "unresolved library:";
pub const LABEL_UNKNOWN_LIBRARY_IDS: &str = "unknown library ids:";
pub const LABEL_IMPLEMENTED: &str = "implemented functions:";
pub const LABEL_HOST_DATA: &str = "host data objects:";
pub const LABEL_MISSING_IMPORTS: &str = "missing imports:";
pub const LABEL_DIFF_LIBRARY: &str = "diff library:";
pub const LABEL_MISSING_NID: &str = "missing nid:";
pub const LABEL_FUNCTIONS: &str = "functions:";
pub const LABEL_INSTRUCTIONS: &str = "instructions:";
pub const LABEL_BYTES: &str = "decoded bytes:";
pub const LABEL_UNKNOWN_BYTES: &str = "unknown executable bytes:";
pub const LABEL_FS: &str = "fs memory operands:";
pub const LABEL_SSE4A: &str = "SSE4a EXTRQ/INSERTQ:";
pub const LABEL_SYSTEM: &str = "syscall/sysenter/int:";
pub const LABEL_CACHE: &str = "cache flush:";
pub const LABEL_AMD: &str = "AMD-only:";
pub const LABEL_SHORT: &str = "short sites:";
pub const LABEL_RED_ZONE: &str = "red-zone leaves:";
pub const LABEL_SSE: &str = "scalar/SSE:";
pub const LABEL_AVX: &str = "AVX/AVX2:";
pub const LABEL_AVX512: &str = "AVX-512:";
pub const LABEL_X87: &str = "x87/MMX:";
pub const LABEL_INDIRECT_CALLS: &str = "indirect calls:";
pub const LABEL_INDIRECT_JUMPS: &str = "indirect jumps:";
pub const LABEL_JUMP_TABLES: &str = "jump-table candidates:";
pub const LABEL_FILE: &str = "file:";
pub const LABEL_BACKEND: &str = "backend:";
pub const LABEL_OUTPUT: &str = "output:";
pub const LABEL_PATCHES: &str = "patches:";
pub const LABEL_CHUNKS: &str = "chunks:";
pub const LABEL_OBJECTS: &str = "objects:";
pub const LABEL_CACHE_HITS: &str = "cache hits:";
pub const LABEL_CACHE_MISSES: &str = "cache misses:";
pub const LABEL_OUTPUT_HASH: &str = "output sha256:";
pub const LABEL_OUTPUT_BYTES: &str = "output bytes:";
