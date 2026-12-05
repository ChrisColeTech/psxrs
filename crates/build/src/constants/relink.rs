//! `relink` (docs/03): a build's versions, and what is said when a build cannot be relinked.

/// What the host (`lift_run`) and `lift-image.exe` say to each other. Raise it when a message's
/// form or meaning changes: a host then refuses a package whose image speaks another version.
/// `lift/tests/relink_protocol.rs` fails when a message changes. 3 (W-GTA6): `RESERVE`.
pub const PROTOCOL: u32 = 3;
/// What the generated code and the runner expect of each other beyond what `psxrs_cpu.h` and the
/// dispatch table say. Raise it when that changes: older builds then need a full build.
/// 2 (W-LIFT7): every guest call checks that it came back, through `lx_return`, and so does each
/// call the runner makes into the guest (`lx_host_return`); `Cpu` has new fields for both.
/// 3 (W-GTA6): the lifted code's bound is the 8.5 TiB guest span, which the runner reserves.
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
pub const HEADER_CHANGED: &str = "the generated code's header (psxrs_cpu.h) changed since it was \
                                  built, so its kept objects no longer match the host";
pub const HEADER_DAMAGED: &str = "its psxrs_cpu.h is not the one it was built with";
pub const CODE_CHANGED: &str = "what its generated code expects of the runner changed since it \
                                was built";
pub const TABLE_CHANGED: &str = "the dispatch between its generated code and the runner changed \
                                 since it was built";
pub const PARTS_CHANGED: &str = "what its lift-part DLLs call in lift-image.exe changed since it \
                                 was built";
pub const OBJECT_GONE: &str = "an object for this compiler, its flags and this source is missing \
                               (another compiler, other flags, a changed source, or a lost object)";
pub const RUNNER_UNREADABLE: &str = "its runner.c does not give the entry point and the import \
                                     addends, which this build's manifest does not record";

pub const OTHER_PROTOCOL: &str = "the package and this program use different versions of the \
                                  run's protocol; relink it (psxrs-build relink) or build it again";
pub const IMAGE_KEPT: &str = "lift-image.exe: unchanged (it already holds this runner), not linked";
pub const IMAGE_LINKED: &str = "lift-image.exe: linked with this runner from kept objects:";
pub const HOST_REPLACED: &str = "host program:";
pub const NEEDS_OUTDIR: &str = "relink needs --outdir <dir>";
