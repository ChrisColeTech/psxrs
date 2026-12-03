# X9-HOST-CONTROLS — first usable Win32 host milestone

## Plan and ownership

Base `568261b`, sole checkout `D:\Projects\psxrs`, branch `wave-host-controls`.
Implement docs/10's bounded H00/H02/H03/H04/H05a and keyboard/focus subset of H06a.
Read nxrs behavior read-only and record materially ported files in PROVENANCE.tsv.

Expected files: front actions/window/help/input/capture/diagnostic services and tests;
config lossless host settings and tests; input keyboard/source aggregation and tests;
build play/graphics adapters; minimal GPU pacing hook; scripts/build/host.ps1 and
CPU fixtures; README, docs/03 and PROVENANCE.tsv. Split concerns at 200/250 lines.

Implementation sequence:
1. Inspect current adapters/reference behavior and establish read-only package identity.
2. Deliver owned help, shared actions, repeat guard, input shield and source release.
3. Persist cap/fullscreen losslessly; wire cancellable host pacing without changing vblank.
4. Separate game/window captures, fix path/collision handling, add visible results and F5.
5. Add host build identity/fixtures, run focused tests then one final CPU gate/release build.
6. Record results, limitations and exact artifacts; commit increments on this branch.

## Verification boundary

Exclusive CPU slot: default parallelism, ordinary target, all opt-ins unset. Run fmt,
workspace all-target clippy with warnings denied, workspace tests, PowerShell host fixtures,
and actual narrow release CLI build. Record timings/load and package image/part hash equality.
No title runs, window/GPU tests, relinks, dist publication/pruning or owner-process queries.
Source title assets are read-only. Python scenarios, docs/05 and docs/10 are outside ownership.

P07a remains a dependency: do not merge its branch or change present retirement/lifecycle.
Visible F1 over live Vulkan, DPI/fullscreen restoration, capture appearance and physical input
need a later explicit lead grant. CPU dispatch tests cannot establish that acceptance.
F6 cheat VM, F7 encoder, expanded diagnostics/settings/input, scenario correctness and other
full-plan features remain future work, with named unavailable feedback where keys exist.

## Built

- H00: narrow host script with explicit target/artifact, embedded revision/dirty metadata and
  process-image SHA256. Optional read-only package inventories validate image/hash/protocol/code
  and compare every file before/after. No compiler/game relink compatibility is inferred.
- H02: shared key/pipe actions; bit-30 repeat suppression; owned DPI-scaled Controls window,
  fullscreen leave/restore, parent shielding and Esc/F1/Backspace/child-X dismissal. Owned
  nonactivating six-second action-result window plus title/status/log feedback. Help never uses
  the terminal GPU stop panel. Help navigation/settings UI remains beyond this milestone.
- H03: actual Condvar host wait after real game flips, outside renderer/presenter locks, default
  60 in the interactive adapter, off=0; cancellation/setting changes wake waiters. Guest vblank
  is untouched. Cap/fullscreen save immediately; unknown ini keys/sections/comments survive.
  Per-package sibling `<package>.host` directories import the legacy parent ini once, preserving
  both the legacy file and settings across full package replacement. Run-only/reload remains open.
- H04 subset: F3/F8 native-resolution retained snapshots with distinct names; explicit PrintWindow
  shot and legacy capture fallback. Absolute run-root resolution once; time/PID/sequence names;
  create-new temporary files and atomic no-overwrite hard-link publication. PNG readback/encoding
  remains synchronous, not next-frame. Owned help/result windows require their own PrintWindow
  capture; the parent `shot` does not composite them.
- H05a subset: F5 writes real process CPU/private bytes, runtime state/log, observed per-thread
  import counts/in-flight count/latest import index/callsite/refusal, GPU availability/flips/GNM
  submissions/accepted presents, physical source state and effective merged input. Import records
  are observational concurrent snapshots, not guest stacks; AGC submit counters/pass dumps remain
  open. F6/F7 return visible named VM/encoder-unavailable results, with no parity claim.
- H06a subset: WASD/IJKL, cancelling opposite directions, X/Space alias independence, separate
  physical/control holds, physical focus release, modal shielding and device-specific disconnect.
  Scripted holds survive focus loss; new modal presses/touches refuse. Existing enqueue-time timed
  release scheduling remains H06 follow-on; this wave does not claim to solve scenario timing.

Reference read-only at `57cfca4f8bc67d012d6bb69e3670b7cd9fce053f`: front help/window/keys/capture,
graphics present. Provenance records material help/dispatch/keyboard ports; pacing, output,
diagnostic and build services are independently implemented around psxrs adapters.

## Tests (implementation checkpoint)

- `cargo test -p config -p input -p front --lib --tests`: 63 tests passed after correcting a new
  test's attempt to initialize a private source map. Lossless legacy migration, invalid save,
  alias/stick/source release, real PNG decoding/collision/error, real diagnostic files and actions.
- `cargo test -p gpu --lib pacing`: 3 passed; fake deadlines and real producer wait/uncap,
  cancellation/setting-change notification. This is CPU timing, not a Vulkan/title FPS result.
- `cargo test -p cli --bin psxrs-build diagnostics`: 1 passed; actual in-flight observations and
  refusal preservation. `keyboard_sticks_reach_real_guest`: 1 passed through scePadReadState.
- `cargo test -p cli --test style`: 2 passed, no line-limit exemptions. `cargo fmt --all` applied.
- `pwsh -NoProfile -File scripts/build/tests-host.ps1`: passed after fixing a PowerShell dynamic-
  scope callback-name collision. The first fixture invocation timed out at120s; no product or
  owner process was involved. Corrected fixtures test explicit host vs dist/player identity,
  failed builds, incompatible protocols, package mutation detection and environment restoration.

New APIs did not exist at base, so these tests were not run as baseline tests. Screenshot/key
fixtures establish file/dispatch behavior only; none establishes visible acceptance.

## Verified

Implementation checkpoint: `07e5bb3`. Final CPU gate on2026-12-03:

| Command | Result / elapsed |
|---|---|
| `cargo fmt --all --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed; final fmt+clippy14.346s |
| `cargo test --workspace` | exit0,87.673s;2497 reported passed,10 ignored,0 failed across371 summaries |

The workspace count includes opt-in tests that return without doing their device/title work;
it is not2497 exercised device/title cases. Two new test-only clippy issues were corrected
(default-field reassignment and an owned comparison); no check was disabled. All inherited
PSXRS/NX/Cargo/Rust opt-in variables were absent. At14:52:35-05:00, the system-only total CPU
counter read3%,24 logical CPUs; concurrent owner player load was declared in the brief. No owner
PID or GPU query was made. No quiet-machine waiting or performance benchmark was performed.

### Actual narrow release host build

Executed once at14:56:14-05:00 from clean `98364e78f379cb9c81292ef6acdd901b399ad56c`:

```powershell
& .\scripts\build\host.ps1 -Packages @('target/packages/tetris-slots','target/packages/neptunia-slots')
# The exact Cargo invocation emitted by that script:
cargo build --release --locked --offline --target-dir D:\Projects\psxrs\target --target x86_64-pc-windows-msvc -p cli --bin psxrs-build
```

Successful optimized release compile38.49s; compile plus executable identity38.603s; whole script
including both before/after package inventories43.988s. Default Cargo parallelism,24 logical CPUs.
Rust1.99.0 (`b940084d7eb6a299eb4bfeb8e34901bc051e7ac4`), MSVC x64 host, LLVM23.1.1.

Artifact: `D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe`.
SHA256: `d8ad1203f80e8977dcbb72a4005844d96af3c9e6b49ed6cf83f162e298792b4f`.
Executing its `identity` command separately returned exit0 and that exact path/hash,
source revision98364e78…, dirty=false, protocol2/code2. Subsequent changes are this report only.

Read-only before/after equality covered **every package file**, including generated sources,
objects, modules, headers, runners and manifests. Both packages are monolithic: no lift-part DLL
is present. The PowerShell split-package fixture separately verifies part-file mutation refusal.

| Package | Files | Image SHA256 | Manifest SHA256 |
|---|---:|---|---|
| `tetris-slots`, PPSA25646 |318|`986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c`|`ffcf5d17e9be9faa93f86c1769c329829f43ae5ff5adb9ed7ae1e5f284f4b4cd`|
| `neptunia-slots`, CUSA29604 |402|`09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5`|`2ba511e77c1783beeb5e9f5428cc3dfc61c484f4b32efe19385d22a8aca6295e`|

Sorted relative-path/content-SHA256 inventory digests (identical before/after):
- Tetris: `2516fa175a2e97f1eb66216284e4cc3358a26bc1832ddb01448e13aeba430add`.
- Neptunia: `cb41db5a1c616bc8f7f3334f1be7776596a828e6f5985c049133881efef6972a`.
- Both kept `psxrs-lift-run.exe` hashes:
  `bb3fdb434134149667c9162ccff68c3092163c9062321bf0699b40d4dff59624`.
- Published dist host independently still hashes
  `2bb72bc5e5466f5bb772a9f43f345b96346574f7f99a807792efb5676d153ef3`.

No source-title run, game relink, compiler-identity relink check, dist publication or prune occurred.
Package protocol/code2 match the freshly executed host identity. That is direct-host compatibility
evidence, not an executed title or proof of every future relink precondition. Packaged player/runner
copies intentionally retain their prior hashes; direct play uses the selected new host.

### Changed-file inventory

Exact72-file list: `git diff --name-only 568261b..98364e7` (later report-only commit adds no path).
Grouped paths, including module wiring:

- `crates/build/src/cli/{identity,lift_run,mod,play}.rs`;
  `cli/lift_run/{diagnostics,graphics}.rs`, `graphics/diagnostics.rs`, `lift_protocol/serve.rs`;
  `cli/play/run.rs`, `run/host.rs`; `cli/tests/pad_route.rs`;
  `crates/build/src/constants/{identity,mod,play}.rs`.
- `crates/config/src/{constants,ini,lib,store}.rs`, `tests/ini_tests.rs`.
- `crates/front/src/lib.rs`, `constants/{actions,control,keys,mod}.rs`,
  `model/{actions,control,host,mod,status}.rs`;
  `services/{capture,control,diagnostics,metrics,mod,output,session}.rs`;
  `services/platform/{actions,commands,feedback,help,help_window,input_events,message_loop,mod}.rs`,
  `services/platform/{presses,screenshot,title,window}.rs`;
  `services/tests/{actions,output}.rs`, `crates/front/tests/host_actions.rs`.
- `crates/gpu/src/{constants,lib}.rs`, `services/{diagnostics,host,mod,pacing}.rs`,
  `services/gfx10/device.rs`, `services/tests/pacing.rs`.
- `crates/input/src/{lib,model}.rs`, `constants/mod.rs`, `formats/keyboard.rs`,
  `model/source_state.rs`, `crates/input/tests/source_state.rs`.
- `scripts/build/{host,host_tools,tests-host}.ps1`; README, PROVENANCE.tsv,
  docs/03-LAUNCHER-CONTRACT.md and this wave document.

All wave commits carry exactly the supplied session trailer once. No other branch was changed.

## Unproven / later visible-grant recipe

After lead assigns a normal window/GPU slot and releases the occupied owner workload:

```powershell
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe identity
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe play .\target\packages\tetris-slots
```

Record owned PID/exe hash/device bus and cap/settings paths. Under that grant, inspect PrintWindow
of the owned `PsxrsControls` HWND at100%/300% DPI over continuously advancing game presents;
dismiss by Esc/F1/Backspace/child-X; repeat F1/F11/Alt+Enter; verify restored placement and no guest
input. Inspect `PsxrsActionResult` for F3/F8/F5 success/failure and F6/F7 unavailable text, including
fullscreen. Inspect retained game PNG vs parent window PNG and F5 text. Verify F4 saved preference
and real wait using a producer faster than60; slower title frames cannot prove the cap. Close only
the granted owned PID. No new visible opt-in fixture or title run was executed in this wave.

P07a/H01 remains unmerged: immediate HWND destruction/pipe shutdown and present retirement are
unchanged. Reconcile `front/platform/{commands,message_loop}.rs` and the split RunHost adapter
(`play/run/host.rs`) when integrating that work; GPU pacing additions touch host/gfx10 adapters,
not swapchain retirement. Expanded resize/close stress waits for P07a. No60fps claim.

All remaining full-plan functionality stays in docs/10, including next-frame/asynchronous capture,
editable help settings, settings overrides/reload, full diagnostic controls, mouse/touch/scheduler,
additional controllers, recording, cheats, framegen, trustworthy scenarios and native interaction.

## Slips

None. The fixture timeout and compile-test correction above are verification failures corrected
in owned source, not waived gates.

## Questions

None blocking the bounded implementation. Lead retains P07a integration and visual-grant scheduling.
