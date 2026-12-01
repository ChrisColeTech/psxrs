/// Every sentence the CLI prints (docs/00: words live in constants; code never spells a sentence inline).
pub const PROGRAM: &str = "psxrs-build";

pub const USAGE: &str = "usage: psxrs-build <verb> [arguments]

verbs:
  info <source>     print console, id, title, version of a package or folder
  list <source>     print every inner file of a package
  census <source>   print the offline executable, ISA, and patch census
  bringup <source>  print the static HLE diff: census counts plus missing vs implemented imports
  info <source> --icon <png>  the same, and write the source's icon0.png to <png>
  build <source> --outdir <dir> [--backend lift|native] [-o <name>] [--jobs N]
        [--priority below|normal] [--machine]
                    build one backend (lift by default); lift compiles at most N units at once
                    (default: the core count, or PSXRS_JOBS) at Below Normal priority; -o names
                    the player <dir>\\<name>.exe (lift only); --machine ends with an @result line
  relink --outdir <dir> [-o <name>] [--priority below|normal] [--machine]
                    make this program the host of a finished lift build (<name>.exe and
                    <name>_data, or the package <dir> without -o) from the objects it kept:
                    no source, nothing translated; says when only a full build is right
  native-relink <source> <output>  build the native PE image package
  lift-run <package> [--silent-audio] [--test-run <folder> [--sound]]
                    run a lifted package headlessly through the shared OS registry
  play <package> [--silent-audio] [--test-run <folder> [--sound]]
                    open the game's window and run its lifted package inside it (what a built
                    player does when started with no arguments); --silent-audio opens no audio
                    device and keeps the timing; --test-run takes input from the control pipe
                    alone, keeps the window behind the others without the focus, writes only
                    in <folder> (new, empty or an earlier test run's), and is silent unless
                    --sound is given
  show <source>     open the developer window with a source's title and icon
  doctor            check this machine for a lift build (ok/FAIL lines; exit 1 when one fails)
  contract          print the verbs the nxrs launcher drives (docs/03; no version number)
";

pub const VERB_NOT_IN_THIS_BUILD: &str =
    "is not in this build yet; it arrives with its slice (docs/01-PLAN.md)";
/// `contract`: what the launcher drives, one verb a line (docs/03).
pub const CONTRACT: &str = "psxrs launcher contract: docs/03-LAUNCHER-CONTRACT.md
info <source> --icon <png>
build <source> --outdir <dir> -o <name> --jobs <n> --machine
relink --outdir <dir> -o <name> --machine
doctor
play: <name>.exe in the build folder, started with no arguments
";
/// The machine result line's tag and its two verdicts (nxrs-build's contract form).
pub const RESULT: &str = "@result";
pub const RESULT_OK: &str = "ok";
pub const RESULT_ERROR: &str = "error";
pub const LABEL_ICON: &str = "icon:";
pub const BACKEND_SHELL: &str = "shell";
pub const BACKEND_LIFT: &str = "lift";
pub const NAME_NEEDS_LIFT: &str = "-o names the player, which only the lift backend builds";
pub const NO_ICON: &str = "the source carries no icon0.png";
/// `doctor`'s check lines (nxrs-build's `ok   ` / `FAIL ` form).
pub const CHECK_OK: &str = "ok  ";
pub const CHECK_FAIL: &str = "FAIL";
pub const CHECK_COMPILER: &str = "compiler (lift builds):";
pub const CHECK_MEMORY: &str = "free memory for compilers:";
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
pub const LABEL_UNIQUE_IMPORTS: &str = "unresolved library:nid pairs:";
pub const LABEL_COVERED_IMPORTS: &str = "covered imports:";
pub const LABEL_MISSING_IMPORTS: &str = "missing imports:";
pub const LABEL_DIFF_LIBRARY: &str = "diff library:";
pub const LABEL_MISSING_NID: &str = "missing nid:";
pub const LABEL_FUNCTIONS: &str = "functions:";
pub const LABEL_INSTRUCTIONS: &str = "instructions:";
pub const LATE: &str = "the title loads this module while it runs, which is not supported yet";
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
pub const LABEL_UNLIFTED: &str = "unlifted jump targets:";
pub const LABEL_UNLIFTED_DATA: &str = "unlifted jump targets of decoded data:";
pub const LABEL_UNLIFTED_CALLS: &str = "unlifted ends reached only if a call returns:";
pub const LABEL_SITES: &str = "sites:";
pub const LABEL_CHUNKS: &str = "chunks:";
pub const LABEL_OBJECTS: &str = "objects:";
pub const LABEL_CACHE_HITS: &str = "cache hits:";
pub const LABEL_CACHE_MISSES: &str = "cache misses:";
pub const LABEL_OUTPUT_HASH: &str = "output sha256:";
pub const LABEL_OUTPUT_BYTES: &str = "output bytes:";
