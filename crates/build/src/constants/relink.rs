//! `relink` (docs/03): a build's versions, and what is said when a build cannot be relinked.

/// What the host (`lift_run`) and `lift-image.exe` say to each other. Raise it when a message's
/// form or meaning changes: a host then refuses a package whose image speaks another version.
/// `lift/tests/relink_protocol.rs` fails when a message changes. 3 (W-GTA6): `RESERVE`.
pub const PROTOCOL: u32 = 3;
/// What the generated code and the runner expect of each other beyond what `psxrs_cpu.h` and the
/// dispatch table say. Raise it when that changes: older builds then need a full build.
/// 2 (W-LIFT7): every guest call checks that it came back, through `lx_return`, and so does each
/// call the runner makes into the guest (`lx_host_return`); `Cpu` has new fields for both.
/// 3 (W-ABI): the guest window's base and bound are link-time values, cold helpers are in
/// `psxrs_runtime.c`, and objects are keyed on the header items they use. The last full build:
/// after it, a runtime, runner or out-of-line helper change is a relink.
pub const CODE: u32 = 3;
/// The versions of a build that names none (made before they were recorded).
pub const UNRECORDED: u32 = 1;

pub const HEADER: &str = "psxrs_cpu.h";
pub const RUNNER_SOURCE: &str = "runner.c";
pub const IMAGE: &str = "lift-image.exe";
pub const HEADLESS: &str = "psxrs-lift-run.exe";

pub const CANNOT: &str = "Cannot relink";
pub const FULL: &str = "Build the game in full once (Build, or psxrs-build build <source>)";
pub const IN_USE: &str = "is in use, so nothing was changed: close the game and relink again";
pub const NATIVE: &str = "is a native build: it holds no host program and keeps no objects, so \
                          there is nothing to relink";
pub const FUNCTIONS_GONE: &str = "its psxrs_functions.h (the generated code's declarations) is \
                                  missing";
pub const CODE_CHANGED: &str = "what its generated code expects of the runner changed since it \
                                was built";
pub const TABLE_CHANGED: &str = "the dispatch between its generated code and the runner changed \
                                 since it was built";
pub const PARTS_CHANGED: &str = "what its lift-part DLLs call in lift-image.exe changed since it \
                                 was built";
pub const RUNNER_UNREADABLE: &str = "its runner.c does not give the entry point and the import \
                                     addends, which this build's manifest does not record";

pub const OTHER_PROTOCOL: &str = "the package and this program use different versions of the \
                                  run's protocol; relink it (psxrs-build relink) or build it again";
pub const IMAGE_KEPT: &str = "lift-image.exe: unchanged (it already holds this runner), not linked";
pub const IMAGE_LINKED: &str = "lift-image.exe: linked with this runner from kept objects:";
/// How many of them were compiled again first: they use a header item that changed (W-ABI).
pub const COMPILED: &str = "objects compiled again (a header item they use changed):";
pub const PARTS_LINKED: &str =
    "lift-part DLLs: linked again (the runtime or their objects changed)";
pub const HOST_REPLACED: &str = "host program:";
pub const NEEDS_OUTDIR: &str = "relink needs --outdir <dir>";
