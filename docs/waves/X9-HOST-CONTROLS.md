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

Actual narrow release build and package equality evidence follows below when complete.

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
