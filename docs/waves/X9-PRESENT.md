# X9 P07a — presentation ownership and close ordering

## Plan before code

Base `bd08d9e`, branch `wave-playability`, `D:\Projects\psxrs-playability`.
Recovered draft `e071ddb` contains a window fixture, not a production semaphore fix.
This brief supersedes PLAYER's 2026-12-02 G33 allocation; its history is retained.
Exclusive CPU slot only. No GPU/device/window/title execution or game build/relink.
First coherent CPU-gated slice target: 45 minutes; report exact blockers if larger.

1. Replace the single render-finished semaphore with swapchain-image ownership. The current
   synchronous presenter has one actual CPU slot, hence one acquire semaphore. Account for
   failed acquisition/record/submit, partial construction and recreation explicitly.
2. Query and enable swapchain-maintenance1 features/extensions before using present fences.
   Require explicit supported retirement or refuse window presentation by name. A render
   fence/device-idle is not evidence that WSI released its semaphore or swapchain payload.
3. Share a minimal front/host close boundary: stop new presentation, drain/detach while HWND
   is live, then DestroyWindow. Preserve genuine running surface errors, last-frame capture
   and stop-panel behavior. Test close/present ordering and bounded shutdown.
4. Confirm transfer-only retained images unnecessarily create a view; fix 04441 separately,
   retaining sampled/attachment views and correct destruction.

Expected files: GPU platform present/swapchain lifecycle and context extension support;
focused CPU state/cleanup tests; recovered background lifecycle fixture; minimal front host/
Win32 close and build host/panel integration; transfer-only image view change separately.
No P07b combined copies, P05 overlap, pacing/clocks, shaders/caches, HLE ABI or G41 changes.

Acceptance: focused CPU tests, fmt, clippy with warnings denied, workspace tests and Python
script gate with inherited PSXRS/VK opt-ins cleared. Compile a >=1,000-present background,
no-focus fixture covering resize/minimize/close, device default1 with logged PCI and explicit
grant selection. Do not run it. Later proposed device commands must have <=180s bounds,
expected PCI `00000000:04:00.0`, watchdog and owned-process cleanup, no retries.

## Source facts

- Current swapchain reuses one `drawn` semaphore after a render fence and destroys old chains
  after creation; neither establishes presentation retirement. Front WM_CLOSE/Escape/control
  quit directly destroy HWND after only a stop request, racing ongoing surface queries.
- Khronos guide: https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html
  Acquisition plus waiting for that acquisition retires the prior use of that image; submit
  fences alone do not. Unextended device-idle is not a normative WSI destruction proof.
- Normative: https://docs.vulkan.org/refpages/latest/refpages/source/VkSwapchainPresentFenceInfoKHR.html
  (EXT alias equivalent): signaled present fences permit destruction of associated wait
  semaphores; all past presentation fences must signal before destroying the swapchain.
- Facts are independently implemented; no reference implementation code is transcribed.
- Normative enqueue/error rule:
  https://docs.vulkan.org/refpages/latest/refpages/source/vkQueuePresentKHR.html
  Surface-lost/out-of-date still enqueue waits. Host/device OOM leaves referenced objects
  unaffected; these failures cannot be treated as an enqueued present fence.
- Unused acquisition release:
  https://docs.vulkan.org/refpages/latest/refpages/source/vkReleaseSwapchainImagesKHR.html
  Release only after no device use remains. EXT is the equivalent name in ash 0.38.
- Extension dependency/feature contract:
  https://docs.vulkan.org/refpages/latest/refpages/source/VK_EXT_swapchain_maintenance1.html
  Enable surface maintenance1 + get-surface-capabilities2 instance dependencies, swapchain
  + swapchain-maintenance1 device extensions, and queried swapchainMaintenance1 feature.

## Built

### Lead send-back plan before code (base `9ab9c8d`, CPU-only)

1. Mark render ownership unconfirmed before the acquired-image command call; only successful
   completion clears it. Gate retirement on that proof. Unknown completion must fail-stop
   before caller-owned source images or command owners can drop, retaining original diagnostics.
   Add injected CPU state/destructor regressions; no reliance on Commands' discarded idle error.
2. Give requested-close cancellation its own GPU error and map only that variant to
   `os::LIFECYCLE_STOP` at graphics/HLE boundaries. Poisoned locks and running Vulkan failures
   remain faults. Test late HLE calls, the enter/close race, unchanged accepted-present count
   and running-error propagation. Preserve explicit maintenance1 refusal.
3. Focused CPU tests, fmt, warnings-denied clippy, workspace and 81-script milestone;
   no device/window/title run. Target 20–30 minutes, scoped own-branch commit and CPU release.

- **04441, separate commit `fe98465`:** source confirmed `Presenter::hold`/panel allocate
  TRANSFER_SRC|TRANSFER_DST images while `Allocation::create` always made an image view.
  Transfer-only images now retain a null view; sampled/storage/attachment usages keep their
  real views. A sampled-view request on a transfer-only allocation is refused by name. Null
  destruction and parent/view ownership are preserved; no texture-cache redesign.
- **G33:** `present/{signals,sync_device,generation,submission,swapchain}.rs` now own one
  render-finished semaphore and maintenance1 present fence per actual swapchain image. One
  acquire semaphore/fence belongs to the one synchronous CPU slot, not the image index.
  The acquire fence proves completion even when recording/submission is abandoned. A submit
  fence never releases present ownership. Reuse waits the image's previous present fence.
- Recreation retires/destroys the old generation before creating a new one. A generation
  owns all partial allocations before fallible operations. Failed acquisition does not mark
  a fence pending. Acquired-but-unused images remain explicitly held and are released through
  maintenance1 after acquisition and any submitted commands complete. Present OOM retains
  that acquisition; enqueued surface-loss/out-of-date retains the present fence instead.
  Errors poison the chain against reuse, preserve the original error and stop further input
  to it. Out-of-date remains a non-presented frame and requests recreation on the next call.
- **Retirement contract:** presenting contexts explicitly query and enable EXT maintenance1
  and its dependencies. Unsupported extension/feature => named refusal before any surface
  is created. Headless contexts do not require it. No unextended/device-idle WSI fallback.
  Each fence wait is bounded at 5 seconds. Unprovable retirement during destruction emits a
  named fatal diagnostic and terminates the process; no silent leak, unsafe reuse or recovery
  claim. GPU/driver failure is terminal, not a retry path.
- **G40:** `FrontHost::close_ready` and front `platform/closing.rs` unify WM_CLOSE, Escape and
  control-pipe quit. The UI continues dispatching messages (important for Win32 WSI), stops
  issuing panel/capture work, and calls DestroyWindow only after successful detachment.
  A timestamped `presentation detached; destroying window` line precedes destruction.
  Close failure or the 20-second close deadline is a named terminal failure, not success.
- `gpu::Host` uses a tested close gate: reject newcomers, serialize with current presentation,
  retire/detach the surface, retain last-frame storage. Build `Graphics` orders lazy device
  creation against close, including closing before the first graphics call. `RunHost` closes
  and joins its panel worker, then polls/joins an off-UI detach worker. The existing player
  process-exit/job boundary ends the guest and remaining run workers after window closure.
  Actual unexpected surface loss while running still propagates as a Vulkan error.
- Last-frame copies, format bit-copy, letterboxing and stop-panel precedence are preserved.
  Captures can still read retained frame storage after detachment. The source/view fix is
  separate from the semaphore fix; copy/blit submissions remain separate (no P07b).
- Reused the recovered fixture; GPU0 is replaced by default1 plus required explicit expected
  PCI and logged PID/PCI. It attempts 1,152 color frames and requires >=1,000 **accepted**
  frames, 12 sizes, three minimizes/restores, 96 panel presents and three swapchain lifetimes.
  Final quit occurs with the last presenter still alive; checks cover detached surface,
  refusal of new access, retained capture and transfer-only null view. PrintWindow captures
  check color/panel centers. No activation or physical input; internal watchdog150s.

### Send-back corrections

- **Exact ownership invariant:** generation render ownership becomes unconfirmed **before**
  the acquired-image `Commands::run` call and clears only on Ok (positive completion proof).
  `Generation::retire` checks it before fence draining, image release or semaphore destruction.
  An error retains that state and immediately emits the original operation/VkResult and
  fail-stops before returning to caller scopes: temporary panel/source images cannot drop.
  `Presenter::drop` checks the same invariant before Rust drops its first field (`Commands`).
  A discarded device-idle error, acquire fence or present fence never clears render ownership.
  Pre-submit errors are conservatively terminal because this API does not distinguish them.
  Corrected Commands' misleading error-completion documentation; its API was not weakened.
- **Explicit cancellation:** `Error::LifecycleStop` maps to `os::LIFECYCLE_STOP` at the GPU/HLE
  boundary. Only this typed cancellation is nonfaulting; no current-closing-state blanket
  conversion exists. CloseGate checks poison separately (including when closing); Graphics'
  lazy-init mutex poison remains a GPU error. A blocked entrant rechecks close after locking.
  Flip counters are not incremented before admission; rendered-flip measurement requires Ok(true).
- AGC draw/effect/finalization paths preserve the typed result instead of stringifying
  cancellation. Lazy HostSource resolution retains its RegistryError before the memory guard;
  the concrete host's gate handles a subsequent race. Real failures outrank cancellation when
  combining execution and finalization outcomes. Buffer-entry code moved to `gfx10/submission.rs`
  to retain line limits. Maintenance1 support refusal and running Vulkan diagnostics remain.

## Tests

All commands run foreground in this worktree, with inherited `PSXRS_*` and `VK_*` removed,
`PYTHONDONTWRITEBYTECODE=1`. No device/window/title opt-in was enabled.

| Command | Result |
|---|---|
| GPU library (workspace milestone) | 253 passed, 1 ignored; device/window bodies return at their opt-in guards |
| CLI unit tests (workspace milestone) | 160 passed |
| `cargo test -p gpu --test present_close` | 2 passed, CPU-only AGC boundary regressions |
| `cargo test -p front --lib` | 19 passed |
| `cargo fmt --all --check` | passed |
| `cargo clippy --workspace --all-targets -- -D warnings` | passed |
| `cargo test --workspace` | passed, including style and new lazy-close CPU case |
| `cargo test -p gpu --lib --no-run` | fixture compiled, no device execution |
| `py -m unittest discover -s scripts -p 'test_*.py'` | 81 passed, 24.300 s on send-back |
| `git diff --check` | passed |

Initial slice's ten CPU cases: four semaphore ownership/cleanup cases (out-of-order acquired image
sequence, no reuse from render completion, each partial-create failure, acquired-without-submit
drain); present error enqueue classification; three close-gate cases (in-flight barrier,
failure propagation/no reopening, retained frame); close-before-lazy-device initialization;
transfer-only versus shader/attachment view policy. The fake synchronization device checks
no semaphore is signaled while an earlier present owns it and every allocated handle is freed.
These APIs did not exist on the old code; no unchanged-code failing run is claimed.

Initial CPU iteration found a MutexGuard dereference error, a 206-line context, test-crate
path-module imports and test-helper dead-code/lint issues. Fixed them, then ran the passing
full gate. Device-name formatting moved unchanged into its own small platform module to
keep source limits. Test-only includes now import the same support modules/constants.

Send-back focused gates: `cargo test -p gpu --lib render_use -- --nocapture` (4 entries,
including the inert child-test entry); `cargo test -p gpu --lib close_gate` (6);
`cargo test -p cli --bin psxrs-build requested_close` (2); `present_close` integration (2).
New regressions exercise unknown completion refusing retirement/reuse, positive completion,
and two five-second-bounded **CPU-only child processes**: injected run error and destructor
backstop. Both exit nonzero with the named fatal diagnostic and no DROP/REUSE/RELEASE/DESTROY
probe; the run-error case preserves its original Vulkan operation and code. These are fake
handles/owners, not Vulkan execution. The parent waits for both owned children to exit.
Further cases cover the deterministic first-check/lock/close race, actual Faults::record on a
late GraphicsHost call, zero accepted-frame/AGC-flip counts, lock poison, lazy AGC cancellation,
and surface-loss/device-loss errors remaining GPU faults. Expected injected fault diagnostics
in CPU test output are not real runtime observations. Initial test inference/lint issues were
fixed before the passing fmt/clippy/workspace/81-script milestone.

## Verified

CPU compilation/state/concurrency checks only. No Vulkan instance/device, visible window,
title, capture, game build/relink or physical input was executed in this slice. Existing
CPU fixtures exercised both backend support paths; the player close integration is **lift**,
using the console-neutral frontend/GPU host boundary. No throughput improvement is claimed.
The old PLAYER plan is explicitly superseded without erasing its historical results.

Compiled fixture: `target/debug/deps/gpu-3ff4ec4e0116904d.exe`.
The fixture's early-return entry in the default test suite is **not** a live present pass.

## Unproven

G33/G40/04441 device validation, actual maintenance1 support on PCI04, normal title/guest exit,
real close timing, visual captures and performance remain unproven until a device grant.
The new explicit acquire-fence wait and retirement policy have no measured cost yet.
Fatal timeout/device-loss teardown is a fail-stop policy, not graceful recovery.

### Exact proposed grant (not executed)

One foreground **window/device fixture**, expected PCI `00000000:04:00.0`, GPU1, outer tool
bound **180000 ms**; fixture watchdog **150 seconds** exits its own PID with code98 on timeout.
Immediately before any granted launch, inspect PCI04/process availability; no quiet wait.
Clear inherited PSXRS/VK settings, then use the known validation-layer installation:

```powershell
$env:PSXRS_PRESENT_LIFECYCLE = '1'
$env:PSXRS_PRESENT_GPU = '1'
$env:PSXRS_PRESENT_PCI = '00000000:04:00.0'
$env:VK_LAYER_PATH = 'D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS = 'VK_LAYER_KHRONOS_validation'
& .\target\debug\deps\gpu-3ff4ec4e0116904d.exe --exact services::platform::present::lifecycle::repeated_present_resize_and_panel --nocapture --test-threads=1
```

Acceptance: >=1,000 accepted frames, all lifecycle assertions, captures reviewed, zero00067,
zero04441 and zero new VUID/runtime errors; same foreground window and `test_run_used 0`.
Output/captures land under `target/g33/window-<owned PID>/run`. Preserve stdout/stderr and
validation messages. Require a separate grant for any player/title follow-up; no game relink
is requested here. Stop on device loss/reset or missing retirement support; no automatic retry.
After exit check the logged test PID and any owned children are gone. If the outer bound
finds an owned process still live, terminate **only that recorded PID**, then verify exit
before releasing bus04. No detached workload or open-ended stress loop.

## Slips

The 45-minute first-slice aim was exceeded during lifecycle integration and gate fixes.
The implemented full CPU slice is returned rather than an unproved retirement mechanism.
No resource/scope rule slip: all execution was CPU-only, with no main/push/ledger edit.
At **10:30:50**, no owned compiler, Python, player or fixture process remained. CPU slot
released with the committed handoff; no device grant was used.
Send-back: the initial gate missed the two lifecycle defects identified by lead review;
both are corrected above. CPU milestone and final process check completed by **10:54:02**
(start10:37:08), within this send-back's 20–30-minute aim. No owned compiler, Python, player,
fixture or injected-error child remained. CPU slot released with the correction handoff.

## Questions

None blocking CPU handoff. Lead review and the explicitly bounded device grant are the next
acceptance step; P05 overlap remains dependent on verified P07a, not this CPU result alone.

## Granted device fixture — scope before launch

Lead granted exactly one foreground fixture on GPU1/PCI04 at `2655cca`, outer180s/internal150s.
Use corrected workspace binary `gpu-90464d36c63830ed.exe` (10:51:09 build, after final10:50:38
source/test edits), not the earlier documented `3ff4...` binary. No build or extra run.
10:59:01 preflight: PCI04 0 MiB/0%, no player/compiler/Python; GPU0 desktop load17%/2274 MiB.
Stop on any new VUID/assertion/unsupported maintenance1/device loss/timeout; no fix-and-rerun.

### Result — failed fixture; grant exhausted

- Clean code HEAD `2655cca`; workspace compile began10:50:59, executable finished10:51:09.
  SHA256 `1cc20fad25dbbf67715424e0ecc54862dfb71c117185ccf305ec8eca089eabad`.
  Cargo fingerprint `gpu-90464d36c63830ed/test-lib-gpu.json` identifies the final workspace build.
- Cleared inherited PSXRS/VK variables, then used the five settings above unchanged. Exact child:
  `target/debug/deps/gpu-90464d36c63830ed.exe --exact services::platform::present::lifecycle::repeated_present_resize_and_panel --nocapture --test-threads=1`.
  Foreground owner `p07a_fixture_once.py` (approved temp folder) logs PID, forwards output,
  terminates its own child on first VUID/assertion/fatal error, and waits; no detached workload.
- Owned PID **25596**, actual **GPU1 PCI00000000:04:00.0**, RTX5090. Context creation succeeded:
  required EXT maintenance1 extension/dependencies and feature=true negotiation passed in source;
  no separate capability dump. Validation requested through the granted layer environment.
- **1.047 seconds, exit1 after owner termination on first assertion**, not watchdog/deadline.
  `lifecycle.rs:42:37`, control client `read_to_string(...).expect("reply")`:
  `reply: Os { code: 233, kind: Uncategorized, message: "No process is on the other end of the pipe." }`
  The first capture command was logged at0.57s and its PNG saved at0.62s. The server writes/flushes
  and disconnects each reply (`front/platform/pipe.rs:130–135`); exact reply bytes were not retained.
  This is a fixture capture-reply read failure; no GPU/Vulkan failure was reported. No fix/retry.
- Raw output preserved at `target/g33/window-25596/fixture-output.txt`; frontend logs, metrics
  header and original PNG remain under `target/g33/window-25596/run/`.
  Manually opened `captures/0-0-frame.png`: solid red central square with black side letterboxing,
  consistent with the synthetic source. Automatic PNG assertion was not reached.
- Source reached the first capture after96 successful present_surface calls; accepted-frame
  total was never printed, so **>=1000 is unproven**. Remaining resize/minimize/panel/retained-frame/
  normal-close checks, final foreground equality and `test_run_used 0` assertion were not reached.
  Test-run/no-focus/silent setup is logged; metrics contain no samples. No validation/VUID
  messages (including00067/04441) occurred in this short prefix; this does not clear those issues.
- **11:01:47 cleanup:** owned PID and children/Python exited, PCI04 **0 MiB/0%**, no bus04 process.
  Grant released; zero Display/nvlddmkm system events since preflight. Immediate launch
  preflight was also PCI04 empty (GPU0 desktop13%/1880MiB).
- Next: separate CPU-only correction/coverage of the fixture's one-line reply/disconnect
  handling, then a newly granted single fixture. TITLE checks remain conditional on its pass
  and an approved matching host: one Neptunia observation360s (outer600s), then separately one
  Tetris controlled240s (outer480s), checking detach-before-destroy logs, real faults and owned
  guest/worker exit. No performance/G41 claim, title execution or host/game build in this grant.

### Fixture reply correction — CPU plan before code
Existing Rust/Python clients discard read errors without checking completeness; not reused.
Add fixture-local bounded reading: EOF/109/233 only after a complete command-valid reply;
reject empty/partial/error/unexpected I/O replies. Preserve PNG assertions; CPU tests only.
