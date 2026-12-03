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

## Continuation: visible acceptance plan (base8940438)

Lead grants one normal Tetris window run, existing fresh explicit target executable, GPU1
PCI00000000:04:00.0, at most240s. Immediate `play_gpu.start_check` before spawn; no other GPU
test or automatic retry. Existing scenario Python and lead's dirty docs/05 remain untouched.
New fixture files only: `scripts/host_window_check.py` and concern-split `host_window_*.py`
support/tests. PostMessage to owned HWNDs exercises real key/repeat dispatch; PrintWindow of
owned help/result HWNDs supplies visual evidence. No physical-input or gameplay-FPS claim.

Source inspection: presenter uses compiled PHYSICAL_DEVICE_INDEX=1, PCI-sorted in device_order;
PSXRS_GPU is not read. Supply requested PSXRS_GPU=1 as metadata and verify actual bus from log
and play_gpu; do not represent the environment value as an effective runtime selector.

Record exe/image/manifest identity and settings before/after. Owned PSXRS_RUN_DIR holds outputs;
normal package-host ini is restored through actual host actions if needed. No game navigation,
audio/cheat change or expanded resize/close stress. Check F1/readability/frame advancement,
all dismissals, modal shield, F4, captures/diagnostics/pending responses, F11/Alt+Enter repeats.
Independent bound/fault watcher closes only the spawned process, with PID-bound escalation.
One normal close at completion; report shutdown/G40 separately. Inspect selected PNGs with Read
and retain paths for lead review. A product defect stops GPU work; fix CPU-only and request a
new explicit grant rather than reusing this one.

### Continuation Built

Added only new Python files: `host_window_check.py` (explicit grant/hash-pinned single launch),
`host_window_matrix.py` (PostMessage key/repeat assertions), `host_window_win32.py` (PID-checked
HWND access), `host_window_capture.py` (owned HWND PrintWindow PNG), `host_window_owner.py`
(kill-on-close job for the launched process), `host_window_run.py` (fault/deadline/output/close),
and `host_window_tests.py` (CPU-only fixtures), all under scripts/.

The proposed run uses normal play, unchanged audio, no navigation or cheats; PSXRS_RUN_DIR is
owned output. It records and restores cap/fullscreen through actual actions when safe; runtime
faults close immediately.220s action cutoff/235s hard bound and a kill-on-close job bound cleanup.
No existing Python, Rust, scenario or lead-ledger file was changed in this continuation.

### Continuation Tests

`PYTHONDONTWRITEBYTECODE=1 py -m unittest discover -s scripts -p host_window_tests.py -v`:
**6 passed,0.014s**. Covers Win32 structure sizes and exact repeat/system-key message bits,
foreign-PID refusal before PostMessage, decoded PNG pixels, device/surface/validation fault
recognition, owned-handle termination on timeout, and busy-preflight report with zero spawn/input.
`py scripts/host_window_check.py --help` and own-document `git diff --check` passed.
An added mock-preflight test initially exposed the test's short/long temporary-path spelling;
resolving the fixture root corrected it. No window was involved in those tests.

### Continuation Verified — blocked before launch

At2026-12-03 **15:45:32-05:00**, executed the fixture:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/host_window_check.py --grant X9-HOST-CONTROLS-bus04-240s --output build/host-window-20261203-grant1
```

The required immediate `play_gpu.start_check` **refused**. Its actual nvidia-smi/process snapshot
listed both of these on buses02 and04:
- PID31068: `D:\Projects\RecompLauncherEngine-WGPU\target\release\nxrs.exe`, classified by the
  existing checker as a game/emulator/test.
- PID20932: `D:\Projects\RecompLauncherEngine\dist\nxrs\nxrs.exe`, with child PID31220,
  classified by the existing checker as a launcher with children.

This is the existing checker's refusal, not an independent claim about what those windows were
doing. No override, termination, input, further foreign-process investigation or availability
retry followed. **No Tetris process was launched: owned PID/device/children are none.**

Before that check, a15:45:08 invocation refused the inherited VK_SDK_PATH before any GPU query
or launch. That installation-path variable is not a runtime override; the new fixture now permits
it while refusing inherited runtime/layer overrides. This was not a second game/GPU workload.

Actual existing executable identity was checked by hash and its `identity` command:
`D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe`, SHA256
`d8ad1203f80e8977dcbb72a4005844d96af3c9e6b49ed6cf83f162e298792b4f`, build98364e78…,
protocol2/code2. Image/manifest hashes still match the earlier Tetris evidence above.
The package-local host ini was absent both before/after; legacy ini remains1280x720,
fullscreen=false, implicit cap60, unchanged. No save/title execution occurred.

Retained lead-review artifact (opened with Read):
`D:\Projects\psxrs\build\host-window-20261203-grant1\result.json`.
It records the exact refusal, selected executable/hash, environment, unchanged image/manifest/
legacy settings, absent runtime log and empty owned-PID list. No PNG was generated or inspected.

### Continuation Unproven

Every visible matrix item remains unproven: F1 readability/advancing presentation/dismissals,
modal input shielding, F4 actual window/title toggle, F3/F8 game capture/result appearance,
F5 runtime file, F6/F7 result windows, F11/Alt+Enter repeat suppression and restoration.
The fixture has not yet exercised real HWNDs. No physical-keyboard or gameplay-FPS claim.
No runtime existed to close or inspect for G40; its status is unchanged, not passed.

After lead resolves or dispositions the reported conflict and explicitly authorizes another
attempt, use the same command with a **new** output directory such as
`build/host-window-20261203-grant2`. Keep the existing result for review. No automatic retry.

### Continuation Slips

None. Availability refusal was honored before spawn; the lead's docs/05 edit is preserved.

### Continuation Questions

Lead action needed: resolve the cross-card checker refusal (or disposition its classification
with the scenario owner), then authorize the bounded visible attempt. Recommendation: retain
the unchanged checker and existing exact host until that conflict is resolved. No owned GPU
process exists; this verification allocation is released without a title launch.

## Grant4 send-back plan (base69b945e; CPU-only)

Lead's grant4 evidence identifies two product defects: unterminated modal-input error replies,
and a288-DPI help rectangle outside the monitor work area. Fix every server reply at the shared
write/flush boundary, retaining the strict client. Add pure and real named-pipe CPU regressions.
Replace unconstrained help sizing with DPI/nonclient-aware nearest-work-area placement; keep
the readable font and measure/scroll the entire content using wheel, arrows, PageUp/PageDown,
Home/End and scrollbar. Share client painting with WM_PRINTCLIENT/WM_PRINT handling.

Expected owned files: front reply service/pipe, help geometry/layout/paint/scroll services,
constants/wiring and regression tests; host-window fixture containment/navigation assertions,
stdout summaries with complete file evidence, truthful compiled GPU selector; this report.
No existing scenario/client Python or lead docs/05 edits. No window/GPU launch. CPU checks and
one narrow host.ps1 release build with both retained-package inventories; update fixture hash
after actual build. Product visual acceptance still requires a new explicitly granted run.

### Send-back Built

- `services/reply.rs` is the single wire-format boundary used by pipe.handle_request after all
  command/action/parser/timeout/closing routes. It preserves multiline text, adds exactly one
  final LF, and turns empty/whitespace/NUL-invalid responses into a named terminated error.
  Short writes are completed before flush; real FlushFileBuffers failures now propagate/log.
  The strict Python pipe client is unchanged. The40-byte modal denial now has41 wire bytes.
- Help placement uses nearest-monitor rcWork, DPI-aware nonclient metrics plus the separate
  scrollbar metric, and pure bounded positioning. Negative monitor origins are supported.
  `help_geometry`, `help_events`, `help_scroll` split responsibilities below the source limit.
- The complete help document is measured with DrawText using the same18-logical-pixel font
  and wrap width as painting. At288 DPI the font is54 pixels, never shrunk to fit. Native vertical
  scroll range/page/position supports scrollbar thumb, wheel, arrows, PageUp/PageDown, Home/End.
  Resizing/DPI changes remeasure and clamp scroll position. Scroll instructions appear at the top.
- Help and result windows now paint WM_PRINTCLIENT into the supplied client DC; WM_PRINT uses
  DefWindowProc for nonclient drawing and its client-DC translation/delegation. This removes
  dependence on the visible on-screen portion when capturing owned client content.
- Fixture metadata now records actual monitor work areas; help assertions require full outer-
  rectangle containment and exercise scrolling to the bottom and back, including top/bottom
  PrintWindow captures. Full status remains in events.jsonl/result; stdout gets concise summaries.
  The unused PSXRS_GPU override is removed; compiled PCI-sorted index1 and actual bus verification
  are recorded truthfully. Expected host hash is repinned after the actual narrow build.

Changed paths: front Cargo feature Win32_UI_Controls; constants/{actions,control}; model/mod and
new help_layout; services/mod and new reply; platform/{pipe,help,help_window,feedback,mod}, new
help_geometry/help_events/help_scroll; platform/tests/{pipe,help}, services/tests/reply and
front/tests/help_layout. Fixture files host_window_{check,matrix,run,win32,tests}.py plus new
host_window_help.py; PROVENANCE records the split help callback's prior behavioral port.
No GPU, guest lifecycle, scenario, strict-client or docs/05 source was changed.

### Send-back Tests

- `cargo test -p front --lib --tests`:50 passed. New regressions include all action/error payload
  classes, short writes/flush failures, real named-pipe server roundtrips (modal, unavailable,
  multiline status, empty and parser error) through disconnect, DPI96/144/192/288/384 placement
  over small/offset/negative-origin work areas, full pixel-range scroll coverage and clamping.
- CPU-only GDI bitmaps at96/192/288 DPI compare top/middle/bottom viewport pixels against exact
  slices of the entire rendered help document, including a600px-wide288-DPI case. These tests
  create memory DCs/bitmaps, not HWNDs or Vulkan devices; they do not prove visible acceptance.
- `py -m unittest discover -s scripts -p host_window_tests.py -v`, with bytecode disabled:
  **8 passed**. New cases reject grant4's out-of-area rectangle and verify complete status-file
  content while terminal output contains only its summary; existing ownership/cleanup cases pass.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D warnings`: passed,
  final combined gate15.042s. One missing Windows Controls feature/import and one new test-only
  chunks_exact lint were fixed during iteration; no warning/check was suppressed.
- `cargo test --workspace`: exit0 in93.035s, **2504 reported passed,10 ignored,0 failed**,372
  summaries. Device/title opt-ins remained unset; guarded early returns are not device execution.
- `pwsh -NoProfile -File scripts/build/tests-host.ps1`: passed. Workspace style gates passed
  without exemptions. No GUI/GPU run or automatic retry occurred in this send-back.

At16:20:54-05:00 the aggregate CPU counter read33%; the owner's concurrent nxrs compiler was
declared in the brief. No quiet-machine wait or other-process manipulation. Default parallelism.

### Send-back Verified / evidence review

Read grant4 result/events/player output and directly inspected
`build/host-window-20261203-grant4/01-help-escape.png`: upper client text is blank/cropped while
lower content is readable. Captured rectangle[217,-358,2233,1485],2016x1843, DPI288 confirms the
placement defect. Actual F1 was posted at18.954s; capture and modal probes at19.219s; the40-byte
unterminated `press Cross` denial then correctly failed the strict client. The failed matrix is
not promoted to acceptance. Lead-owned PID25208/child35432 exited: recorded exit0, forced=false,
19.438s, faults=[], remaining_owned_pids=[]; player.out contains only the bus04 RTX5090 graphics
line. The recorded runtime log contains identity only, with no G40 line; this bounded observation
does not close P07a/G40. Settings, image and manifest were unchanged in that lead run.

Source-fix commit: `061cf4bf8c2f76b31e77ff63355a6edd95851f64`.
One actual narrow release build at16:25:44-05:00:

```powershell
& .\scripts\build\host.ps1 -Packages @('target/packages/tetris-slots','target/packages/neptunia-slots')
```

Exact emitted build command:
`cargo build --release --locked --offline --target-dir D:\Projects\psxrs\target --target x86_64-pc-windows-msvc -p cli --bin psxrs-build`.
Release compile21.87s; build+identity21.976s; complete script with before/after hashing27.300s.
Artifact: `D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe`.
**New SHA256:** `38f4666553cb577f16d201ab25e97c78559715e4581120a8f80c5faa83c20b4b`.
Its executed identity reports061cf4bf…, protocol2/code2, dirty=true. At build time the only
uncommitted file was the lead-owned docs/05 edit; it was neither changed nor staged here.
Compiler remains Rust1.99.0 / MSVC x64 / LLVM23.1.1. Fixture HOST_HASH is pinned to this artifact.

Every file in both retained packages hashed identically before/after: Tetris318, Neptunia402.
Their images/manifests/packaged runners retain the SHA256 values listed in the earlier build
table. Fresh inventory digests are likewise unchanged:
- Tetris: `2516fa175a2e97f1eb66216284e4cc3358a26bc1832ddb01448e13aeba430add`.
- Neptunia: `cb41db5a1c616bc8f7f3334f1be7776596a828e6f5985c049133881efef6972a`.
No game relink, title run, device/window test, dist publication/prune, or other-process action.

### Send-back Unproven, Slips, Questions

Unproven: revised work-area placement, native scrollbar interaction and WM_PRINT delivery on a
real window, plus the remaining F-key matrix. No new visual/product acceptance or gameplay-FPS
claim. Next step is a separately granted bounded fixture run after fresh host hash publication.
Slips: none. Questions: none blocking the CPU fixes; lead schedules the next GPU/window grant.

Next bounded recipe, **not executed here**, only after renewed lead authorization:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/host_window_check.py --grant X9-HOST-CONTROLS-bus04-240s --output build/host-window-20261203-grant5
```

This uses the new pinned host, normal play, compiled device index1, immediate cross-card check,
owned output and the existing220/235s bounds. It now rejects off-work-area help and captures
both first and last help pages while testing wheel/arrow/page/Home/End navigation. Full status
evidence remains in owned files; console summaries avoid the earlier flood. Existing grant4
PNG/result/events/player logs remain available for lead review. No new acceptance PNG exists.

## Grant5 send-back plan (base5cdacab; CPU-only)

Lead's grant5 progresses through help dismissal/modal/presentation, cap, captures, diagnostics
and pending-feature responses, then fails fullscreen-help restoration status. Inspect actual
sizing/focus ordering; unify initial/restore/toggle entry publication and truthful failure state.
Make modal close reconcile actual focus after native activation, without a later blind physical-
source reset. Keep focus callbacks from recursively borrowing the active mutable window state.
Add CPU regressions through the actual state routes, not reply-string assertions; enhance the
bounded fixture to record geometry/focus on restoration. No unrelated lifecycle/present changes.

Only focused front tests, fmt/clippy/style and one host.ps1 build with both package inventories;
update fixture hash and record partial grant5 evidence. No GUI/GPU run, no workspace2504 repeat.
Preserve the lead's docs/05 edit and other agents' Python work. Final visible rerun belongs to lead.

### Grant5 Built / causal correction

The fullscreen defect is definite: initial_fullscreen wrote the restore token but omitted
set_fullscreen, leaving status0 after help's temporary windowed transition. Initial preference,
help restoration and toggle-entry now use one enter_with transition. Success publishes config
and status true; an existing restore token is retained without re-entering. Failure publishes
false, resets resizing, preserves the named error and logs it. Native entry now checks style/
position API failures and attempts rollback rather than reporting a failed SetWindowPos as success.
Help restoration failures also reach the existing visible action-feedback path.

The focus mismatch has a sufficient ordering cause independent of speculative compiler behavior:
EnableWindow can restore focus synchronously, then the old closed() unconditionally called
shield(false,false). SetFocus on an already focused parent need not send WM_SETFOCUS again.
Close now clears modal/physical input **before** enabling, then reconciles actual thread focus
and foreground ownership after the native calls. Status, source focus and host callback update
together. Repeated identical focus observations are idempotent and cannot release newly held keys.

WM_SETFOCUS/KILLFOCUS now post scalar reconciliation messages before dereferencing State, avoiding
recursive mutable State access from EnableWindow/SetFocus. The queued loss still releases physical
holds; reconciliation uses current native focus rather than stale event order. Quiet-run focus-use
accounting remains intact. This is a bounded focus-path correction, not a general WndProc/lifecycle
refactor or a claim that every preexisting native reentrancy/lifetime issue is resolved.

Fixture restoration records parent rectangles before/after, native GUI-thread focus plus foreground,
and input_focused versus focused status before asserting. It will distinguish an actual geometry
failure from a status-only failure and catch focus/source divergence. No game-navigation input is
added. Owned paths: front constants/actions, platform/{sizing,fullscreen,help_window,input_events,
message_loop,actions}, new platform/tests/window_state; host_window_{matrix,win32,tests,check}.py
and this report. The strict pipe/scenario files, renderer and lead ledger remain untouched.

### Grant5 Tests

- `cargo test -p front --lib --tests`: **53 passed**. Three new tests construct the actual
  message-loop State/Session with no window, pipe listener or physical monitor. They exercise
  initial/restore entry, original-token retention, injected failure plus a real invalid-HWND
  failure, modal close/focus reconciliation, and real keyboard-to-FrontHost button/axis delivery.
  Assertions inspect restore ownership, config/status/source state and delivered pad values;
  there are no mirrored status-string acceptance tests. Duplicate focus cannot clear W/Cross,
  and denied activation remains unfocused and cannot deliver keyboard input.
- `cargo fmt --all --check`; `cargo clippy -p front --all-targets -- -D warnings`; and
  `cargo test -p cli --test style`: passed (style2; final combined gate9.495s). A test-only
  SAFETY comment was moved immediately above its unsafe field initializer to satisfy clippy.
- `PYTHONDONTWRITEBYTECODE=1 py -m unittest discover -s scripts -p host_window_tests.py -v`:
  **9 passed**, including GUI-thread/foreground focus agreement. No native window was created.
- No full workspace suite repeat. At16:39:20-05:00 aggregate CPU load9%; no quiet-machine wait
  or other-process manipulation. Fresh host build/package equality evidence follows after commit.

### Grant5 partial verification reviewed

Read grant5 result/events/player output and directly opened `01-help-escape.png` and
`05-cap-feedback.png`: complete readable help and cap-result text at DPI288. Programmatic events
record all four help dismissals, modal input shielding/presentation advance, F4 repeat/persistence,
F3/F8 actual PNG production, F5 diagnostics and named F6/F7 unavailability before the failure.
`help-content-fits` was reported, so this run did not need to exercise scrolling.

Lead run PID5948/child35008 on bus04 failed fullscreen-help restoration status around13.36s;
before reported fullscreen1, after0 while frames advanced69→106. Source focus was false while
status focused1. Grant5 did not record the parent rectangle at that failed point, so actual
restored geometry is not retroactively inferred from source or status. New fixture records it.
Recorded cleanup: exit0, forced=false,13.625s, faults=[], remaining_owned_pids=[]; effective
cap60/fullscreenfalse restored, legacy settings/image/manifest unchanged. Runtime log contains
identity only; player output is only the RTX5090 bus04 line. No G40 line was observed, but the
failed matrix is not full acceptance and P07a/G40 remains open. These are lead-run observations;
no GUI/GPU run was performed by this CPU send-back.

### Grant5 Unproven / Slips / Questions

Revised fullscreen geometry/status and focus restoration await lead's final bounded window run.
No physical-input or gameplay-FPS claim. Slips: none. Questions: none blocking these corrections.

### Grant5 fresh build / next lead run

Source fix: `5079172b765d8069a4821cc69e59f389c15c8ee6`. At16:43:08-05:00 executed once:

```powershell
& .\scripts\build\host.ps1 -Packages @('target/packages/tetris-slots','target/packages/neptunia-slots')
```

Exact emitted Cargo command remains:
`cargo build --release --locked --offline --target-dir D:\Projects\psxrs\target --target x86_64-pc-windows-msvc -p cli --bin psxrs-build`.
Release compile7.43s, build+identity7.532s, entire script with hashing11.578s.
Artifact `D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe`:
**SHA256 `abb1c7447706b5b2bbb6a20ee2c37104a5b43b605f2e6460f8ea9c52ca644288`**.
Executed identity reports5079172b…, protocol2/code2, dirty=true (only the preserved lead-ledger
edit was uncommitted at build time). Rust1.99.0 / MSVC x64 / LLVM23.1.1. Fixture hash updated.

All318 Tetris and402 Neptunia package files remain byte-hash equal before/after; images,
manifests and packaged runners match the earlier recorded values. Inventory SHA256:
- Tetris `2516fa175a2e97f1eb66216284e4cc3358a26bc1832ddb01448e13aeba430add`.
- Neptunia `cb41db5a1c616bc8f7f3334f1be7776596a828e6f5985c049133881efef6972a`.
No game relink, publication, GUI/GPU run or workspace-test repeat. CPU work complete.

Next bounded **lead-granted** run, not executed here:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/host_window_check.py --grant X9-HOST-CONTROLS-bus04-240s --output build/host-window-20261203-grant6
```

The fixture now logs pre/post parent geometry and native focus before restoration assertions,
requires config/status/input-focus agreement, and verifies actual geometry returns. Existing
cross-card/bus/hash checks and220/235s cleanup bounds remain. Grant5's partial evidence remains
under `build/host-window-20261203-grant5`; no new acceptance images exist for this source fix.
