# FLWIN-BASE — First Light gameplay, Windows lift, 2026-12-12

Windows lead, `gameplay-60fps` at `78774cb75`, single checkout `D:\Projects\psxrs`.
Establish the current default on the controllable pier before changing performance settings.
Use FLWIN-REF round 5's `firstlight-play` route, check the shots for movement and scene
changes, and report only gameplay frames, with draw count, CPU load and pacing. Do not
attribute a change between light and heavy views to a speedup. Target: 16.67 ms per frame.
Only this report and docs/05 are in scope. Stop on hang or device loss; no automatic retry.

`cargo build --release -p cli --locked` and
`target/release/psxrs-build.exe relink --outdir games/FirstLight -o FirstLight --machine`
both exited 0; the existing lift image already holds the current runner.

## Built

Release host SHA-256 `16015865ed3379dba6b46b3457b2c87d22e22697ee76423336d47721dc6cec9f`;
lift image `e93953f171991a8612856e8bc148544050279c51e98be9ab086eb8a6372e2af5`.
No changes to runtime or settings. Git listed only the primary checkout; `psxrs-rules`
was an empty directory, removed non-recursively (0 bytes of files).

## Tests

One real-title baseline, no code changes. `PYTHONDONTWRITEBYTECODE=1` throughout:

```powershell
py scripts/play.py firstlight-play --exe games/FirstLight/FirstLight.exe --bus 04 --seconds 340 --label flwin-base
py scripts/play.py frames build/play/20261212-174130-flwin-base 259 319
py scripts/play.py summary build/play/20261212-174130-flwin-base 259 319
```

## Verified

RTX 5090 bus 04 verified by log and nvidia-smi. 420 s outer limit. PIDs 65104/66120
(harness), 27432 (player), 61236 (lift), all gone. 175/175 steps, 47 captures, 321.5 s.
Player quit and exited 0; **harness failed (1)**: 32 F6 mutex unlock refusals
(`80020001`, thread 17) and a lift-image exit 1 (`DONE 1`). No observed device loss.

Shot 032 at 238 s is still cinematic. Shots 036, 040 and 044 show the pier with HUD and
changing camera under input; PID-verified PrintWindow at 040 agrees with the game shot.
Use 259–319 s only: 2,500 guest frames, **41.681 fps**, median/p95/p99/worst intervals
22.254/31.510/33.140/39.108 ms, zero stalls over 100 ms. Away from captures 42.076 fps.
Presentation samples: 2,454 shown in 58.5 s (41.949 fps). Machine load 25–27%, mean 25.7%.
Coarse 10 s buckets: 2,660,240 draws / 2,515 flips, about 1,058 draws/frame (light).
Reads 22.5 s, looks 22.2 s and programs 15.0 s overlap across workers; not additive.

## Unproven

No heavy-pier measurement or proof of stability. At 41.681 fps the mean interval needs to
fall from 24.0 to 16.67 ms. Next test: bus 04 interleaved frames-ahead off/on/off/on,
matching draw counts and views before comparing. Check for the same runtime faults.

## Slips

None.

## Questions

None.

## W-FL60 / P — Windows lift execution plan (2026-12-12)

`wave-fl60`, `D:\Projects\psxrs-fl60`, base `e4f942da8`. P is this appendix only.
All commands below that build, test, touch a title or use a GPU are **proposed for E**.
No dump or GPU allocation in P. Scope: CUSA00575 01.04, Windows, lift. The result we owe
is a few minutes of real movement at 60 fps, correct picture, no crash, owner's settings
(docs/01 X8–9, docs/05 W-FLWIN, docs/11 §1 correction). If short, deliver the fastest
verified correct version, both workloads, remaining bottleneck and measured headroom.
docs/09 §§6–7 supply safeguards and diagnostics, not a new owner requirement for 2×600 s.
Keep the lift ABI, shared `Args`, guest-visible PM4 memory/event/flip semantics and Vulkan
ordering (docs/00, docs/02 §§2.5, 4–5). No native, substitute movie, save hack, survey,
skips, lowered detail/resolution, arithmetic relaxation or synthetic frames.

### P1. Evidence audit and budget

Re-read `D:\Projects\psxrs\build\play\20261212-174130-flwin-base` in place. `run.json`,
`result.json`, `report.md`, `game/lift-run.log`, `player.out.txt` and the sheet agree on
the route/build above (host revision in the lift log itself is *unrecorded*, use hashes).
`frames ahead: off`; RTX 5090 PCI 04; MAILBOX 1236×637 swapchain, 040 game PNG 1920×1080,
owned-window PNG 1252×676. Silent test-run audio, no audible-play evidence.

* Recomputed via `scripts/play_frames.py`: `1797115306901/1000 - 1797115290.5024638`
  = +16.398536 s from CSV origin to harness time; require **both** interval ends inside
  259–319. 2,500 / 59.979 s, 41.681 fps, 23.992 ms mean; nearest ranks and max as above,
  24 intervals >33.34 ms, none >100, no full rolling 60 s. Six consecutive 10 s selections
  give 39.590/43.099/43.030/40.706/41.469/42.167 fps. Away from capture requests through
  replies ±1 s only 1,173 frames / 27.878 s remain. Shown-frame delta 2,454/58.5 s is
  separately sampled (`game/metrics-27432.csv`); do **not** subtract 2,454 from 2,500
  as drops. Process CPU 261.4% is not the six machine samples 25/27/25/26/26/25%.
* The sheet shows menu at 075, therapy at 126, boat story at 216, close-up at 238,
  reticle/map, boat lettering, buoy and flashlight at 259/281/303. The `play` step name
  starts during the film. Shots are legacy game fallbacks with no captured frame ID; e.g.
  036 requested 258.172, replied 259.110. `steps.jsonl` plus `game/run.log` show input,
  not travel. The overlapping 3 s LLeft/RRight holds one second apart, plus Cross, can
  rotate a blocked character. **Treat this as a light HUD/camera baseline, not proof of
  locomotion**, particularly given the Mac report of fixed boat landmarks after walking.
* `scripts/play_progress.py` tags lines by the preceding progress stamp. Its six graphics
  buckets sum to 60.034 s, 2,515 flips and 2,660,240 draws (1,057.75/flip). Adjacent
  `draw path inclusive wall unix_ms` boundaries minus spawn are approximately **256.721
  to 316.758** s, not CSV 259–319. Per-counter swaps and pending work also straddle
  boundaries. Use these for stage estimates only. CSV itself totals reads 22.535 s,
  `read_looks_ms` 17.877 s (`measured/read_kinds.rs` counts `Looks`, `LoneLooks`
  and `ProgramLooks` spans across callers, **not** `Phase::Looks`),
  programs 15.063 s, batch waits 7.210 s, zero new modules/pipelines. `frame_parts.rs`
  differences are between flips, not tagged jobs. No warm gameplay case here for a
  compile-cache project. 465.87 GB `patch-compared` counts whole kept lengths, not bytes
  touched (`renderer/kept_patch.rs::patched`); 3.50 GB materialized, compare dirty spans.

Raw last six `player.out.txt` groups, normalized by **2,515**; ms/flip rounded:

| Where | Total | ms | Interpretation |
|---|---:|---:|---|
| `submission.rs::Host::run_buffers` measured scope | 55.6433 s | 22.12 | serial command service including blocking, after initial locks |
| of it: timers / phases / tracking / rest | 31.758 / 23.575 / .269 / ~.042 s | 12.63 / 9.37 / .11 / .02 | same-thread partition only |
| of timers: 322,961 direct dispatches | 22.684 s | 9.02 | 128.4/flip × 70.24 µs, not GPU time |
| renderer programs / hand-offs / bind waits | 15.035 / ~.95 / 7.560 s | 5.98 / .38 / 3.01 | largely in command phases |
| `gpu-looks` / `gpu-binds` reads + binds | 22.157 / (22.506 + 4.524) s | 8.81 / 10.75 | different workers; excludes some handoff/return work |
| batch waits / buffer-end timer | 7.206 / .031 s | 2.87 / .012 | different sites; full batches alone report 6.957 s waited |
| draw batch GPU / wave runs GPU | 16.943 / 14.271 s | 6.74 / 5.67 | sums of reported spans, neither union nor complete queue coverage |

`measured/{packets,mod,open}.rs` wraps `DISPATCH_DIRECT`; `Open::leave` subtracts
nested measured spans **and phases on that thread**. `executor/operation.rs` calls
`reads_done` per `reads_order.rs` before the dispatch; `platform/lent_memory.rs::drain`
times `BindWaits` separately. Its cause totals (dispatch 5,031 drains / 4,049.1 ms,
labels 2,555.1, waits 625.1, DMA 301.2, event writes 38.2) track the 7,560 ms phase
with wrapper/rounding differences. **Don't subtract 4.049 s again from 22.684**, or
assume dispatch own time is pure compute: uninstrumented locks, submits, retirements
and driver waits can still be inside. Recheck FLWIN-REF round 5's attribution on this
tree with inclusive, exclusive and blocked times. `summary`'s 105.8 s renderer total
and percentages against rounded zero submit time are not a critical path.

`crates/build/src/cli/lift_run/graphics/host_calls.rs::submit` normally times a queue
push (CSV .003 ms/flip); the job lands prior writes and calls `submit_ahead`.
`present_then` waits **before** enqueue; `Kind::Flip` measures present (CSV 1.233 ms),
not the entire wait. `graphics/queue.rs::AHEAD=1` permits a push when ≤1 frame is
queued/running (`gpu/.../command_thread.rs::wait_ahead`); also check SubmitDone.
This is distinct from the guest's N−1 wait and Vulkan batch/run slots. The command
thread feeds `request_draw.rs` → `stages::load` → `Binds::hand_off` → first pass →
`request_reads::reads` → recorder → `render/flight.rs`, interleaved with compute.
Waiting for bindings exposes the tail, not all worker CPU; waiting for a fence on the
recorder matters only if it backs up that chain. Likewise do not sum GPU and CPU.

**Implication:** light needs −7.33 ms (30.5% shorter, 1.44× throughput). At unchanged
work, even fully hiding everything outside 22.12 ms serial service suggests only
~45.2 fps; that service itself needs ≥5.46 ms less per flip. Dispatch alone would
need ~42.5 µs removed per dispatch just to do that. Even eliminating all bind waits
cannot suffice. These are conditional bounds, not predicted gains. Historical heavy
`fd-3` 24.2 fps at 2,569 draws (FLWIN-REF round 5) needs ~41.32 → 16.67 ms, −24.65,
2.48×; **6.49 µs/draw per serial stage even with zero fixed work** vs light's 15.76.
Light looks 8.33, reads+binds 10.16, programs 5.65 µs/draw: if those slopes held,
heavy workers alone would take ~21.4 and 26.1 ms. Refit from real heavy samples;
don't extrapolate a measured heavy result or promise two frames will fix it.

### E0. Reproduction, authorization and safety

Request sole read-only W-FL60 use of `E:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575`
(docs/05 title-specific path; verify title/version before proceeding), own build/test
slot and worktree-local `target/`. No shared caches, sibling checkout writes or dump
copies. Start in this worktree in clean pwsh, no inherited `PSXRS_*`, Python always
with bytecode off. Commands below are separate supervised steps; **stop on any failure**,
record exact argv, source revision/dirty diff, toolchain, date, PID tree, codes and hashes.
CPU grants proposed: 30 min build, 15 min relink, 30 min per milestone gate, one heavy
command at a time. Check `duf` first. Build once; do not use the lead's existing player.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$src='E:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575'
$out=Join-Path $PWD 'target/packages/fl60'
$data="$out/FirstLight_data"
$exe="$out/FirstLight.exe"
$cli='target/release/psxrs-build.exe'
cargo build --release -p cli --locked
& $cli info $src
& $cli build $src --outdir $out -o FirstLight --backend lift --machine
& $cli relink --outdir $out -o FirstLight --machine
Get-FileHash $cli,$exe,"$data/lift-image.exe","$data/manifest.json"
```

Expect 0, CUSA00575, lift build log `frames ahead for CUSA00575: 5 hooks`, verify
manifest/version and package. Save each release CLI by hash as A or B under this
`target/` before rebuilding (`Copy-Item $cli target/fl60-A.exe`, likewise B). For
code A/B set `$cli='target/fl60-A.exe'` or B and repeat **relink and hash before each
arm**, player closed. `cli/relink.rs::host` publishes the *invoking* executable;
`lift/relink/mod.rs` regenerates runner/runtime as needed. Require player SHA = chosen
CLI = harness host before/after; pin recorded image and manifest, same image for
host-only/switch tests. Explain any change, full `build` again for translator/site
changes with separate A/B package roots. Never swap a player alone over a stale runner.
Use identical cache policy: log cache reads, warm each build equally in correctness
passes, keep warm paired runs apart from first-use observations, no mid-series purge.

Every GPU/window invocation below needs a **lead ledger grant first**, exact expanded
command, bus, bound and owned process tree. Bus 02 correctness, 04 speed only; concurrent
other granted workloads OK, no shared package in use. Check immediately before launch
(`nvidia-smi`, harness conflict check, no owner's game there); verify selected PCI bus
in log and nvidia-smi, record clocks/load, driver, foreground changes and co-tenants.
Own only spawned py/Python/player/lift or cargo/test descendants, identify by parent,
path and start time; log PIDs on arrival. Foreground supervision, harness deadline
plus 90 s outer per game command (allows pipe quit, two 30 s waits and report).
Watch display, status, progress and driver from launch, particularly splash 20–27 s.
Stop immediately on hang/freeze, loss/reset, wrong bus/conflict, stalled presentation
or fatal fault. Cancel series, preserve logs/in-flight report, request fresh review
before another launch, **no automatic retry**. Pipe quit to owned player, verify
detach before DestroyWindow; if unresponsive terminate only verified owned PIDs
(`taskkill /PID <pid> /F`), check all gone before release. Do not await a timeout
on a frozen display. The inherited F6/quit anomalies require investigation and are
failed evidence, not by themselves a safety stop. Preserve the raw fault detector.

### E1. First prove control and resolve faults (02)

Use fresh isolated test-run saves and default decoding, settings and pace. First
replicate the old route, then the long-hold control. `--seconds` is a ceiling, not
how long steps last. `$base` below is a PowerShell argument array used throughout.

```powershell
$base=@('--source',$data,'--exe',$exe)
py scripts/play.py firstlight-play @base --bus 02 --seconds 340 --label fl60-check
py scripts/play.py firstlight-walk @base --bus 02 --seconds 660 --label fl60-walk
```

Review `report.md/json`, anomaly lines, `player.out.txt`, `game/{lift-run.log,run.log}`,
`steps.jsonl`, metrics, sheets and individual full-res shots, not just step/exit status.
Lift `play_preflight.py` refuses `--faults` at this base; use the always-generated fault
timeline and independent log scan. Require all steps/replies, actual releases, fresh
presents, quiet isolated input, no refusals, malformed modules, stale reads, hangs,
validation errors or leftover PIDs; player **and harness** exit 0 for acceptance.
During a granted 02 run use a second pwsh with bytecode disabled, `$player` verified
player PID, `$run` printed folder, `$tag` unique checkpoint, for PID-owned PrintWindow:

```powershell
py -c "import sys,pathlib;sys.path.insert(0,'scripts');from host_window_win32 import windows,user,MAIN_CLASS,metadata;from host_window_capture import capture;p=int(sys.argv[1]);assert user.SetProcessDpiAwarenessContext(-4);h=windows(p)[MAIN_CLASS];m=metadata(h,p);assert m['pid']==p and m['window_class']==MAIN_CLASS;print(capture(h,p,pathlib.Path(sys.argv[2])))" $player "$run/owned-$tag.png"
```

Require one visible owned player window, check title/DPI and compare with adjacent
game capture; ambiguous HWND, blank or stale window fails. Repeat early/late. Check
faces/skinned limbs and hair registration, planks/lettering/rail textures, geometry,
shadows/depth, light/exposure, haze/rain/dust/particles, HUD/minimap and motion across
shots. FLWIN-PIC's stale streams were device writes invisible to watch; zero checked
uses in an ordinary log prove nothing. If corruption, isolate first differing pass,
guest bytes vs kept bytes, write/retire order, bindings and shader before more speed work.

**Three independent fault tracks, before accepting any speed change:**

1. Lines 121–154 around splash: **at least** 32 identical F6 refusals, thread 17,
   `848011380`, word 0. `build/src/lift/runner_transport_c/sync.rs::sync_refused`
   stops printing after 32; the word is re-read after `sync_unlock`. Count all and
   trace bounded first failing caller, object lifetime, owner/depth at decision,
   lock/try/wait/reacquire/unlock and POSIX vs kernel result. Contrast a separately
   granted `py scripts/play.py firstlight-play @base --bus 02 --seconds 340 --env PSXRS_LIFT_SYNC_HOST=1 --label fl60-hostsync`
   against `os/src/startup_mutex/image.rs` (whole-run diagnostic only). If divergent,
   reduce to `lift/tests/round_trip/cond_races.rs` plus owner, timeout, destruction
   and contention fixtures; fix the proven transition. If both agree trace the
   guest caller and reference semantics; preserve real EPERM, don't mute the report.
2. Quit ~319.31, lifecycle-stop on thread 14, player 0, lift 1. `DONE 1 0 0 0 0 0
   7fff000000000048 140a6a6a0 3` exactly matches `lift_protocol/tests/stop_end.rs`.
   `lift_protocol/run.rs` snapshots `registry.lifecycle_stopped()` at DONE, not after
   teardown; `stop_end::host_stopped` needs it true. Instrument quit → `graphics/
   close_stop.rs` → registry stop → slot response/`lx_ending` → DONE/child exit with
   monotonic order and first failure. If close races a rejected call, publish actual
   stop before waking it; test both interleavings, pending wait, genuine pre-stop halt,
   unsupported target and worker fault. Otherwise track the real halt from dispatch
   source. Never classify by RIP or final exit alone. Check FLWIN-HOOK's separate
   focus/present failure by correlating focus, `present split`, metrics and flips;
   inspect `platform/present/mod.rs::Presenter::show`/swapchain recreation if divergent.
3. FLWIN-REF round 5 historical TDR: unfinished 13-draw batch after `d7fe6238`,
   seven `67899446` skinned draws suspected; following five also possible. Not a
   proven bone bug. Keep `platform/in_flight*.rs`; avoid a timing-changing per-draw
   global lock. Before aggressive scheduling changes use bounded sampled records of
   the three storage ranges, indices/streams, initialization/generation, CPU watch,
   producer writes/visibility, look/read/bind/submit/fence and resource reuse for
   `506f6d8a`/`fb2b730d`; inspect both batches. Check against fresh bytes at the
   same ordered read, never after a subsequent write. If stale fix the missing
   dependency/invalidation and reproduce with deterministic delayed-producer tests;
   else validate descriptors, lifetimes, clip outputs and adjacent batch, not a
   vertex skip. Loss ends the grant. Log exposures and failures including startup;
   a few clean boots cannot clear a historical ~1/10 risk.

### E2. Freeze a real movement benchmark before comparing

Proposed `scripts/scenarios.toml` additions `fl60-control`, `fl60-route`, `fl60-long`
extending `firstlight-stall` with the same lift env/frames, explicit complete `steps`,
windows and limits. Test expansion, timed releases, markers and invalid windows in
`scripts/test_play_*.py`. No saved images as references or pixel-driven harness.

* Calibrate on 02. Reuse the walk's NEW GAME prefix through the three start shots;
  fixed waits/shot checkpoints across the movie, boat and first prompt; start only
  after observed unlocked HUD. Read the prompt and satisfy it (including vertical
  look or focus/other button if required), capture its dismissal. Isolate sticks:
  neutral 5 s, `press RRight~1 ; 2`, neutral, `press RLeft~1 ; 2`, re-establish
  heading, then no camera input. Compare timed neutral at the same point with
  `shot before`, `press LUp~6 ; 3`, `shot during`, `wait 4`, `shot after`,
  reverse `press LDown~6 ; 7`, `shot back`; also try a clear lateral exit and
  `key w~6 ; 7` independently. `;` is settle **from issue**, not after release.
  Explicitly confirm neutral between actions; compare equal-duration no-input
  and right-stick-only checkpoints. Avoid facing hull/rail; follow objective.
* Require repeatable translation past two named world anchors (e.g. leave the
  LIGHTSPEED post, pass the buoy/crate onto the next plank section), near/far
  parallax at restored heading **and** map/objective displacement or next scripted
  objective; reversal changes direction, release arrests movement. Verify again
  later, not just an animation cycle, exposure or rotating map. If still pinned,
  trace `front/src/services/control/{press,key}.rs` → pad sample → `os/src/pad/
  port.rs::{read,read_state}` guest bytes/timestamps, full LUp y=0 vs neutral 128,
  held across polls and release; check button edges, pad identity, camera prompt,
  mission prerequisites and collision. Compare keyboard and pad. Fix demonstrable
  input/runtime failure with tests or solve the scripted route before calling it
  gameplay. A blocked route is a blocker, not a slower benchmark.
* Freeze shortest successful prefix plus waypoint-relative timed legs **before**
  inspecting speed. Scout both directions from the same spawn, near-boat light
  and open pier/city heavy, record exact holds, heading, prompt state and anchors.
  Use fixed out-and-back legs (start with 6 s forward/6 s reverse with 1 s releases,
  repeat twice per block, tune to avoid obstacles); capture before, midpoint and
  after each block. Two ≥30 s blocks per class, verification at both ends; extend
  the long route to ≥180 s continuous real play with turns, movement, actions and
  objective progression. If traversal leaves the pier, mark a separate scene,
  don't splice back. Repeat calibration once for reproducibility. If timing drifts,
  split into two independent fresh-start scenarios and align by the same visible
  milestone, recalibrate timings on 02, then freeze both arms again.
* Classify by state **and** full interior progress buckets: initially light 900–1,200
  draws/flip, heavy 2,300–2,900, report ~1,300 and transition/mixed separately.
  Verify two complete interior buckets per block, expand duration if needed. If real
  travel yields different loads, publish new bands on control runs before A/B.
  Match corresponding legs within 5% draws/flip and dispatches/flip, similar pass/
  target mix, same camera and no competing load shift >5 percentage points. Log all
  mismatches and tails, never substitute a light run or normalize unlike views into
  an FPS win. If heavy is unreachable report that explicitly; no heavy claim.

```powershell
py scripts/play.py fl60-control @base --bus 02 --seconds 660 --label fl60-control
py scripts/play.py fl60-route @base --bus 02 --seconds 660 --label fl60-cal
py scripts/play.py fl60-route @base --bus 02 --seconds 660 --env PSXRS_FRAMES_AHEAD=1 --label fl60-two-check
py scripts/play.py fl60-route @base --bus 02 --seconds 660 --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_RETIRES=1 --label fl60-path
```

### E3. Measure the critical path, then change one thing per experiment

02 diagnostics are for attribution, not speed comparisons. `gpu_gaps.rs` unions
timestamp spans of waited submissions and names gaps ≥100 µs by the following
submission, not necessarily the cause. Count missing spans/queue coverage including
present/copies; don't equate uncovered gaps with device idle. Add only missing probes
behind an opt-in e.g. `--env PSXRS_DIAG_FLIGHT=1` on the `fl60-path` command after
implementation. Proposed `gpu/src/services/measured/` sibling module, `submission.rs`,
`command_thread.rs`, `platform/{lent_memory,wave_lane,wave_lane_record}.rs` and
`build/src/cli/lift_run/{graphics/host_calls,frame_rows}.rs`: bounded per-thread
samples/counters, frame/submit sequence propagated to worker jobs, monotonic enqueue,
start/end, ready age, backlog/high water, waits by cause, flip completion, guest
label/particle wait and host wait-ahead. Keep CSV compatibility; aggregate off hot
path. Measure the time **outside** run_buffers too: `land_idle`, label delivery,
queue empty, guest work, locks, present. Use GPU timestamp order/queue IDs, not
subtraction of unrelated CPU/GPU clocks. Validate nested accounting with overlapping
synthetic jobs and known waits, lost rows flagged. Level 2 timers only in a separate
`--env PSXRS_LIFT_PROGRESS=2` diagnostic. `PSXRS_DIAG_DISPATCH_TIMES=1` forces lane
settles; never infer normal throughput from it. Verify probe-off parity.

Rank initially as below; reorder after measured light **and heavy** traces. Each step
needs a causal counter change, correctness and E4 paired results, or revert that
experiment, record the negative and pursue the next exposed cost.

1. **Use the existing two-frame experiment first.** No code needed for A/B. Check
   `lift/title_hooks/table.rs`, Windows `lift_protocol/slot_hooks.rs`, `frames_ahead.rs`
   and `frames_ahead/{rotate,particles}.rs`. A logs off; B must pass site bytes, log
   two frames and `third slots ready (56.2 MB)`, rotate safely, defer frees, N−2
   instead of N−1; verify allocation failure fallback, wrap, nested guest calls,
   particle wait 2 and join 1 untouched. Measure *actual* outstanding frames and
   input-to-visible response. ISSREF Mac 41.6→40.9 ms and FLWIN-HOOK's untimed
   Windows runs are weak priors. Expect only uncovered bubbles to shrink. If the
   guest is ahead but command service stays saturated, keep Windows off and go to
   2. If blocked at particle `settle`, measure the precise previous-frame writer;
   only trial an ordered completion token after proving all relevant stores and
   labels complete, never remove the join. If heavy alone benefits, require light
   non-regression and clean latency/picture before changing the Windows table flag.
2. **Reduce direct-dispatch service on the command thread.** Split `renderer/
   compute.rs::dispatch_compute`/`compute_binary`, `compute_state.rs::dispatch`,
   `compute_lane.rs::lane`, `compute_lane_run.rs::run_lane`, `live_reads.rs::
   before_dispatch`, `platform/wave_lane.rs::run_lane` and `wave_lane_record.rs::
   record` into sampled attribution: code/plan, descriptor validation, imports/
   places/copies, recorder submit wait, descriptor writes, flight lock, send/retire.
   Separate first after a draw from consecutive dispatches and group by program.
   322,871/322,871 program reuses in the reuse groups; look beyond code caching.
   If driver writes dominate, first batch the several `write_buffer` updates for
   one fresh set into one Vulkan update with stable backing slices; count calls and
   bytes. If planning dominates instead, borrow immutable compiled layout and
   precompute binding kind/index lists per exact variant; still re-read dynamic
   SGPRs, descriptor paths, bounds, aliases and each generation. Test changed T#/V#,
   unaligned/padded direct vs scratch, GDS, images, remap and set exhaustion. If
   waits dominate, trace the dependency to step 3/4. 10 µs off all direct packets
   is at most ~1.28 ms here. Reject savings that simply move to drains. ISSREF 8b
   late dispatch 39→1.6 µs but bind waits 3.2→11.1 µs/draw, 33.3→31.8 fps;
   R1/R2/R4, unlocking WaveFlight while waiting and Windows hold/join already lost
   or tied. Don't repeat them or weaken barriers.
3. **Heavy: lower the slowest draw-stage slope and its drain tail.** FLWIN-BIND
   moved 18.2→5.7 µs command work/draw; BIND-FL staged ~12.8→~8 µs, light 37→42–46.
   Time whole jobs including `first_pass.rs::Looking::looked` (outside timed Looks,
   scans answers for each asked range), `draw_looks.rs::look_once`, `binds.rs::made`,
   `request_reads.rs::reads`, `kept_patch.rs::patched`, pool returns, recorder
   backpressure. If repeated descriptor traversal dominates, carry validated
   per-draw descriptor decode/slot indices from first pass to reads, reuse within
   that draw only with identical word path, size, format, stamp and target identity;
   fallback on unknown/changed facts. If scans dominate, index answers in original
   order preserving duplicates and missing stamps. If copying dominates, measure
   actual dirty ranges and recycle scratch by size with immutable in-flight bytes.
   If programs dominate, factor invariant key construction in `stages.rs::stage`,
   preserving fetch/program checks, pixel state and second-pass word comparisons.
   1 µs/draw is ~2.57 ms heavy **only on the limiting stage**. If both workers
   remain above budget, prototype bounded parallel pure decode of immutable snapshots
   with ordered join before pool/live/recorder mutation; drain on write/wait/end,
   first error and cancellation before releasing lent memory. No cross-draw clean
   memo (R5a/b/c neutral or worse), single texture check per frame, or concurrent
   unchecked guest reads. Abort if reordering, copy cost or head-of-line wait wins.
4. **Recorder/device only if exposed.** Full batches waited ~2.77 ms/flip, not
   guaranteed recoverable. Trace queue age, flight-slot retirement and pass breaks
   in `platform/render/{batch,flight,record}.rs::{is_full,send,retire_slot,draw}`.
   If full-limit breaks starve the GPU or block binds, trial 16→32 (`constants.rs`
   `BATCH_DRAWS` is the present platform cap; check dependent pool sizing) on
   eligible Windows device batches alone, retain byte/image/sampler limits and
   mandatory EOP, target, live-read and visibility boundaries. Check earlier-vs-
   later label latency, memory high water, submit count, GPU union, tail and
   Neptunia (16 improved its EOP waits). Revert if queueing simply delays work.
   If GPU union itself exceeds budget, rank actual busy passes by module and
   draw/dispatch shape; sample timestamp pairs without forced settles. Attack the
   largest proven redundant pass break/copy or descriptor churn first; validate
   byte equality, access barriers and retirement. If shader-bound, reduce a hot
   module to a validation fixture and optimize equivalent lowering only with
   differential results; never cut lighting, effects or precision.
5. **Residuals and tails.** If GPU and command thread both idle, correlate guest
   submit starvation with `--env PSXRS_LIFT_SAMPLE=1`, import/slot waits, thread
   scheduling, event delivery, asset reads and F6; distinguish a spin on a late
   label from genuine lifted work. Follow the producer first. For a proven IPC
   cost target `lift_protocol/slot_workers.rs` wake/response handoff with ordered
   request IDs, nested callback and shutdown tests. For a pure lift hotspot inspect
   generated C and translator lowering, differential ABI/flags/FP tests, full
   rebuild both arms. For >100 ms frames correlate `stalls`, capture, loader,
   module/pipeline creation and texture upload bytes. FLWIN-STALL/BACK already
   paced imports and deferred uploads; round 5 freeing off-thread lost. Treat
   startup/load stalls separately, never omit in-play ones.

### E4. Speed protocol, tests and finish

04 first switch experiment, **one supervised grant per line**, same relinked CLI and
image, same route. No loop. Later patches repeat these four lines with unique labels,
relinking matching saved A/B hosts and fixing the switch to the accepted value on
both; for a new independent flag vary only it. After changing defaults verify unset.

```powershell
py scripts/play.py fl60-route @base --bus 04 --seconds 660 --env PSXRS_FRAMES_AHEAD=0 --label fl60-a1
py scripts/play.py fl60-route @base --bus 04 --seconds 660 --env PSXRS_FRAMES_AHEAD=1 --label fl60-b1
py scripts/play.py fl60-route @base --bus 04 --seconds 660 --env PSXRS_FRAMES_AHEAD=0 --label fl60-a2
py scripts/play.py fl60-route @base --bus 04 --seconds 660 --env PSXRS_FRAMES_AHEAD=1 --label fl60-b2
py scripts/play.py frames $run $lo $hi
py scripts/play.py summary $run $lo $hi
py scripts/play.py stalls $run $lo $hi
```

`$run` from harness; `$lo,$hi` from predeclared leg markers in steps, in harness
seconds. Report every block, elapsed intervals/FPS, median/p95/p99/max, >33.34/100/
250 ms counts, slowest 60 s where available, shown delta and exact sample span,
capture sensitivity, timings and workload per flip/draw/dispatch. Compare complete
inner progress groups by wall stamp, not simply summary filters. Reject invalid
states, missing work, wrong hashes, showcase-only travel or faults. Require same
direction in both matched pairs, mean interval improvement ≥3% beyond within-arm
spread in target class, corroborating service/wait reduction, no repeat >3% median
regression in either class or material tail/input/visual regression. For capped
scenes use reduced misses/tails with stable throughput. One fresh quartet maximum
for ambiguous load/route after correcting the cause and obtaining grants; otherwise
inconclusive, retain accepted default. Correctness fixes stand on their own evidence.

CPU-only inner checks as relevant; gates at milestones, not each edit. Add failing
fixtures before fixes. All must exit 0; check nonzero selected test counts. Keep
GPU/window/dump variables unset. Split new Rust siblings by concern under docs/00
limits, unsafe only in platform; editor one file at a time.

```powershell
cargo test --locked -p cli frames_ahead
cargo test --locked -p cli slot_hooks
cargo test --locked -p cli stop_end
cargo test --locked -p gpu --lib measured
cargo test --locked -p gpu --lib reads_order
cargo test --locked -p gpu --lib command_thread
py -m unittest discover -s scripts -p 'test_play_*.py'
cargo test --locked -p cli -p gpu -p os -p front
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked
```

Include any additional changed crates. Device correctness under separate 02 grants,
15 min per focused fixture, from the respective A then B source revisions, in
fresh shells with `PYTHONDONTWRITEBYTECODE=1`; no env leakage to play. Retain A pixels
locally until review. On B replace OUT assignment by
`$env:PSXRS_BATCH_PIXELS_IN="$PWD/target/fl60-pixels.bin"`.

```powershell
$env:PSXRS_GPU_BUS='02'
$env:PSXRS_VULKAN='1'
$env:PSXRS_BATCH_PIXELS_OUT="$PWD/target/fl60-pixels.bin"
cargo test --release --locked -p gpu --test device_batch_scenes -- --nocapture --test-threads=1
```

Require PCI 02, 300 seeded scenes byte-equal together/apart and vs A. In a fresh
02 fixture shell with the same BUS and VULKAN settings, no pixel file variables,
run relevant targets sequentially under grants:

```powershell
cargo test --release --locked -p gpu --test lane_aliases --test lane_path --test lane_path_images -- --nocapture --test-threads=1
cargo test --release --locked -p gpu --test device_batch_order --test device_batch_label -- --nocapture --test-threads=1
```

Check overlapping buffer writes, image results, ordering and labels. Add targeted
lane/barrier, delayed writes, slot wrap, cache mutation/alias, cancellation and
watch differential fixtures for touched paths; validate with SDK layer enabled in
the granted test shell (`$env:VK_INSTANCE_LAYERS='VK_LAYER_KHRONOS_validation'`),
zero new VUIDs and no wrong labels/pixels. For suspect watch changes separately run
`py scripts/play.py firstlight-play @base --bus 02 --seconds 340 --env PSXRS_WATCH_CHECK=1 --label fl60-watch`;
expect nonzero checked uses and zero disagreements, report actual coverage (slow
mode may not reach pier; use focused range fixture then). Recheck full route with
shipping defaults. For shared changes request lead-assigned existing local packages
or lead-run relinks and 02 regressions; no implicit ownership:

```powershell
& $cli relink --outdir target/packages/neptunia-slots --machine
py scripts/play.py neptunia-play --exe $cli --bus 02 --seconds 600 --label fl60-nep
& $cli relink --outdir target/packages/tetris-slots --machine
py scripts/play.py tetris-play --exe $cli --bus 02 --seconds 480 --label fl60-tetris
py scripts/play.py fl60-long @base --bus 02 --seconds 780 --label fl60-final-check
py scripts/play.py fl60-long @base --bus 04 --seconds 780 --label fl60-final
```

Verify combat and board actions, normal pacing, clean exits and pictures. Final 04
line is the default B confirmation; if comparing sustained speed use `fl60-long`
for **all four** A/B/A/B arms. Keep diagnostics off except standard route telemetry.
Engineering target: both guest and shown rates near 60 (flag <59.5), mean/median
near 16.67 ms, inspect p95 >17.5, p99 >20, rolling dips and every stall; show actual
distributions and movement evidence even if short. No claim of audible/physical
play from quiet runs. Record each accepted/reverted commit, costs, failure counts,
PIDs and checks here, not screenshots in git.

After each win re-profile both classes. Fit per-stage fixed, draw and dispatch costs
from varied matched blocks, check on held-out legs; if counts covary, report direct
stage measurements instead. Compare max(serial command service, slowest worker,
GPU union, guest production interval) with actual period; trace the remaining
dependency gaps and queue starvation. Calculate required cut and upper bound for
each next lever, e.g. service minus its measured removable portion, other stages
unchanged. Don't claim a hardware wall from one busy thread, summed GPU spans or
failed switch. Continue against the new limiter until target or reproducible
plateau: two distinct causal experiments on the remaining limiter fail paired
gates and trace shows why, or measured irreducible service alone exceeds budget.
Report the best correct build, range by workload, what is still software-limited,
what experiment could disprove that ceiling, and any missing gameplay/fault proof.

**Mac coordination before E edits:** check lead's active ownership and diff against
incoming Mac work, especially shared `scripts/scenarios.toml`, pad, `frames_ahead*`,
`title_hooks/table.rs`, `renderer/{binds,first_pass,compute*}`, `platform/{wave_*,
render/*,driver_settings.rs}`, shader and telemetry. ISSREF §9 gates apply: leave
MoltenVK defaults, its 128-draw policy, event landing, range barriers, submission
joining and single-process memory model intact. Coordinate with `issref-item6-wip`
on framebuffer fetch/attachments. Use existing driver/capability choices with
both forms tested; Windows slot transport and F6 are not the Mac runner. Separate
shared changes per commit, arrange Mac replay through the lead, refresh A after
integration. No ledger edits, merge, push or other checkout changes by this wave.

## E — Windows lift execution log

Lead allocation docs/05 W-FL60, 2026-12-12, `9c8ce65a`: E0 local CPU slot, read-only
title; individual supervised grants only. Absolute package paths, owned main window
at DPI context −4 and Path output above. 22.12 ms is observed service including
blocking, not intrinsic. Mac reserves `flmac-*`; coordinate before shared changes.
Preflight `duf D:` 1001.9G available, clean branch and no inherited PSXRS switches.

* E0: `cargo build --release -p cli --locked` 0 (pwsh 69628, cargo 71280,
  48.29 s, 1800 s bound). `info $src` 0: PS4 CUSA00575, UP9000-CUSA00575_00-FIRSTLIGHTSHIP00,
  **01.00 base folder**. `services/overlay.rs::folder_layers` selects a matching
  patch at build, not at info. E0 lift `build` above (63312 → 71152, 1800 s).
* E2 control probe: `py -m unittest discover -s scripts -p test_play_fl60.py`
  failed missing `fl60-control`, then passed. `py -m unittest discover -s scripts
  -p 'test_play_*.py'` 102 passed (60 s bound). `scripts/scenarios.toml` keeps
  the slow walk prefix, separates rest/turns and captures during and after the
  mutually exclusive forward/back/keyboard holds. These checks verify timing
  intent only. No change to the existing play or walk.
* E0 lift build 0, 260.369 s, 117 misses, 5 verified hooks, manifest CUSA00575
  `-patch` overlay, main `a382d52557e3…`. Relink PID 57452 unchanged image, 0
  (900 s). CLI/player `f3180f7585be…` = saved `target/fl60-A.exe`, image
  `878660bce9d3…`, manifest `8eba0242aacf…` (new build, not the lead's hashes).
* E1 `20261212-181559-fl60-check` exact E1 command above, 430 s bound; pwsh
  70084 → py 48424 → Python 71352 → player 67744 → lift 71284, RTX 5090 02
  by log and nvidia-smi, off. CPU test compilation concurrent.
  Driver 616.92; 30%/2835 MHz at splash, 36%/2917 MHz later. No conflicting game.
  Patch-only `info` refuses absent icon0.png; decoded `sce_sys/param.sfo` table
  APP_VER 01.04, TITLE_ID CUSA00575 (matching manifest.patch and five hooks).
* CPU reproduction, 900 s bounds: `PSXRS_LIFT_PROBE=1 cargo test --locked -p cli
  --bin psxrs-build -- closing_waits_for_a_job f6_distinguishes --test-threads=1`
  69052 → 56528 failed both: closed lookup saw lifecycle=false while the queue
  still joined; compiled guest received expected errno but three indistinguishable
  refusals. Publish lifecycle before closed device/queue replies, outside locks.
  Keep pre-stop and unsupported checks. F6 now reports the observed same-thread
  EDEADLK → release → EPERM sequence including sites and decision word separately;
  reacquire/wait/destroy invalidate history. No changes to lock answers, host
  implementation or harness detector. Counts sampled through 32 then powers of two.
  Compare FAULT-FL's 1402fc049 → 1402fc078 → 1402fe21b on title before accepting.
  Same probe with filters `close_tests f6_distinguishes stop_end tests::faults`
  70984 → 51448 12 passed. `round_trip::mutexes round_trip::cond_races` with
  TEMP/TMP=target, 55480 → 57628 2 passed incl. contention and real wrong-thread
  refusal. `cargo test --locked -p cli --test style` 59752 → 70396 both pass.
  `cargo fmt --all --check` 54260 → 5412 OS 206 (argv); `cargo fmt -p cli
  --check` 43876 → 69240 passed.
* Added read-only `py scripts/play_buckets.py RUN START END`: tests red absent
  module, then truncated header combined unrelated groups; fixed, 105 `test_play_*.py`
  pass. Last baseline bucket 306.750–316.758: 421 flips, 1058.68 draws/flip,
  22.001 ms command, 9.034 direct dispatch, 3.033 bind wait, 1.612 dispatch
  drain (overlaps). Clock approximates swap, not exact job boundaries.
* **Safety checkpoint. No more launches without review.** E1 on original A,
  not `103f1d50`: at harness 223.11 s status pipe deadline exceeded. `frames.csv`
  clock starts +1.139 s; 219.514–224.381 s gap 4866.543 ms including 3772.187 ms
  batch waits. Second 2174.348 ms gap then 236.179–243.745 s gap 7566.250 ms
  across step 111 `shot play` (234.25 to next action 244.77); 5384.405 ms reads,
  10719.593 ms summed looks, no new modules/pipelines on either long row.
  `py scripts/play.py stalls build/play/20261212-181559-fl60-check 200 250`
  calls the latter capture-associated, not causal. Host load 63, 86, 85% at
  218.95/229.67/244.81; workspace clippy concurrent (71504 → 70700,
  `cargo clippy --workspace --locked --all-targets -- -D warnings`, 1800 s, 0).
  Don't infer a TDR or GPU execution time. No VK_ERROR/device loss or matching
  Display/nvlddmkm/DxgKrnl System event found. `sceKernelUsleep` on thread 20
  also took 4446 ms. Require CPU isolation for next safety diagnosis.
* Supervision slip: historical gap noticed after recovery; confirmed deadline in
  steps and stopped by verified `play_control.pipe(67744,'quit',5)` at +269.19 s,
  **not at 223.11**. Need live independent timeout notification while supervising.
  Reply `quitting`, detach 1797117629.247 before DestroyWindow .325, player 0,
  harness 1 (130/175 steps, 35 captures; 32 F6 faults, plus status errors at
  manual end). Confirmed zero remaining tree including conhost 69416. SHA unchanged.
  No other title grants spent. No speed result. Owned HWND 16385552 DPI 96,
  `owned-early.png` title, `owned-story.png` dark pier railing and figures,
  `review.png` final 20 game shots. Shot 034 reticle left of flashlight above
  dock; next view turns away. No verified objective change or traversal. Test
  short aim/hold at light before walking only after review (Mac hypothesis).
* `game/lift-run.log` 437 bytes, opening only, last write at launch. No proof
  of child status. `cli/play/run.rs:56,96` writes opening then truncates and
  rewrites at worker end. `run/host.rs:27` awaits only panel and presentation;
  `closing.rs:38` joins the detach worker, not lift-run. Plausible loss of final
  evidence (including Mac zero-byte report); coordinate append and bounded
  completion with continued message pumping separately from lifecycle ordering.
* Diagnostic lead: `play_buckets.py` on 200–250 s gives 163 flips in
  211.313–224.381, 27.049 ms/flip BatchWaits (~4409 ms) but matching `batch
  times` only 406 ms draw waited plus 331 ms wave waited. These are different
  scopes. `executor/deferred.rs:97`, `platform/render/{flight.rs:69,168,
  batch.rs:103}` vs `platform/resources/{command_submit.rs:57,fence_state.rs:68}`:
  isolate handover/lock, fence and query times before concluding a device stall.
  Coordinate these paths, `renderer/request_reads.rs`, `platform/lent_memory.rs`
  and `cli/play/{run.rs,run/host.rs,closing.rs}` with Mac. For strict fail-fast,
  `scripts/play_lift_run.py:62` currently logs one missed status and continues;
  propose opt-in stop on first missed established status plus lag watchdog.
  Next proposed grant after review only: E1 `fl60-hostsync` on 02 430 s outer,
  relink corrected host/image and record hashes, no concurrent build or test.
* Lead confirmed Windows owns `cli/play/run.rs` and `run/host.rs`. `game/run.log`
  front clock ctl quit 269.10, close request 269.12, detached/closed 269.25.
  Follow-up: keep cancel_host_wait, panel.close and async detach progressing;
  poll lift-run completion inside the existing 20 s front deadline, join only
  finished worker, preserve both runtime and detach errors. Both front loops
  abort on close error/timeout: do not conflate a logged guest error with a
  failed detach. Mac context only: `runner_macos_c/transport.rs::lx_ending`
  sets halted=1 and main_ended for main; `entry.rs:21` uses main_ended to skip
  a diagnostic, but :91 still returns 1 for a continuing halted guest.
  `single_process.rs:99–110` forwards it and `backend_run.rs:50–55` reports
  stop first, otherwise nonzero halt. Completing the log could expose that
  error; no inference from DONE alone, no Mac edits.
* CPU gate `cargo test --workspace --locked --quiet`, TEMP/TMP=target, 1800 s,
  67016 → 11352, exit 0: 8985 passed, 43 ignored, 0 failed (`target/fl60-tests.{log,err}`).
  Synthetic fault stderr expected. CPU and player trees gone. GPU stopped for lead.

### E continuation from 0a3a142a (18:26 Windows)

Lead review docs/05 lines 45–54: require tested first-miss cancellation,
bounded nonblocking lift-run completion and preserved errors. Verify paired
F6 sites/counts separately from refusals; never change guest results. No
concurrent heavy commands with game. Per-crate fmt workaround. First grant
only `fl60-hostsync`, then conditional `fl60-fixed`, then walk/control/cal
only after safe exits. Harness-only `PSXRS_FL60_SUPERVISE=1`, never retry.
No speed arms or GPU edits. Checkpoint on safety/blocker, proof or 75 min.

* `py -m unittest discover -s scripts -p test_play_supervise.py` red missing
  module, then `test_play_*.py` exposed mock cleanup regression; corrected and
  all 114 passed. Windows opt-in consumed before player env; first missing
  startup/status, busy capture, fatal output and stalled accepted presents
  latch quit to live owned PID. Independent 100 ms monitor, 4 s presentation
  bound (cold splash 2.58 s), existing status 2 s, initial handshake 1 s.
  Quit first on safety instead of sending further controls. Default path retains
  prior cleanup and capture retries. No title launched yet.
* `cargo test --locked -p cli --bin psxrs-build detach_is_not_completion`
  62800 → 69756 red (detached with runtime still blocked). After change
  `-- play::run::tests close_tests stop_end --test-threads=1` 62236 → 52560
  10 pass, both 900 s. Runtime appends terminal line, including real errors;
  failed writes name file and guest error. Polling keeps front deadlines and
  asynchronous detach; only join finished handle after detach, never treat
  runtime failure as a surface failure.
* F6 Windows compiled probe `PSXRS_LIFT_PROBE=1 cargo test --locked -p cli
  --bin psxrs-build f6_distinguishes` (all probes TEMP/TMP under target, 900 s):
  56612 → 65040 fixture index corrected for sorted host table; 69396 → 65636
  red missing totals. New CLI reports final paired and unpaired counts after
  worker shutdown, independent of capped sites; JSON/Markdown carry first sample
  and totals. Conservative same-thread TLS, same ID/object/epoch, clear on
  intervening attempt, wait or destroy. Static-unlock EPERM also reported.
  `-- f6_distinguishes round_trip::mutexes round_trip::cond_races --test-threads=1`
  65676 → 57128 3 pass: probe exactly 2 paired and 5 raw including second
  unlock, reacquire, busy try, destroy/reuse and another thread. Both runner and
  host returned expected errnos. No change to ownership or raw fault matching.
* `py -m unittest discover -s scripts -p 'test_play*.py'` 134 passed (60 s);
  `cargo fmt -p <name> --check` via workspace metadata one at a time (900 s)
  62872 → package 60276, front 68968, config 34408, input 69908, cli 65260,
  gpu 71184, os 34356, shader 67836, loader 71048, relinker 65780,
  translator 71020, runtime 66920, runtime_native 68112, all 0.
  `cargo clippy --workspace --locked --all-targets -- -D warnings` 68820 →
  62684 0 (1800 s).
* Read-only replay of every `ctl=status` in `fl60-check/steps.jsonl` into
  `Guard.status(reply,t)` with mocked live PID/pipe: first trip exactly 223.11,
  missing or invalid status, one quit, no earlier false positive. This exercises
  captured status cadence, not actual driver behavior. Mac owns guest pad tracing;
  if blocked, propose a separate 02 diagnostic at settled pier prompt without
  right stick (≥30 s between verifying captures), Windows measurements only.
* `cargo test --workspace --locked --quiet` 5964 → 69996 8987/0/43
  passed/failed/ignored, 1800 s. `cargo build --release -p cli --locked`
  40056 → 69592 0 (1800 s), saved `target/fl60-fixed.exe`; E0 relink
  39680 → 60872 0 (900 s), Windows runner linked from 117 kept objects.
  CLI/player `3922c8b12289…`, image `e2b6b547f427…`, manifest `ea2ab7629711…`.
  Revision `a9bf2753`, doc dirty. Heavy slot released before game.
* `20261212-183605-fl60-hostsync`: E1 `py scripts/play.py firstlight-play
  @base --bus 02 --seconds 340 --env PSXRS_LIFT_SYNC_HOST=1 --label fl60-hostsync`
  (absolute local paths; harness-only supervision, 430 s). 63164 → 71436 →
  68504 → 22704 → 70740, conhost 65320. No conflict, Chrome 32428/35696,
  0% 101 MiB before, bus 02 confirmed log + nvidia-smi, frames ahead off.
* **STOP — confirmed device loss / Windows driver recovery. No retry.** Host
  sync, no concurrent build/test. PID 22704 HWND 17171984 verified PrintWindow
  `owned-early.png` (NEW GAME, normal), 100% 2932 MHz 3168 MiB sampled near
  transition. `steps.jsonl`: Cross issued t=24.31, last 666 flips/presents,
  running status 27.08, **first** stopped status 27.36, safety quit acknowledged
  27.39. No missed status. `game/run.log` front clock run stopped and ctl quit
  both 27.28, close requested 27.31. System `nvlddmkm` 153 record 11787
  18:36:32.780 `\Device\Video11` GPUID 200; Display 4101 record 11786
  18:36:33.034 confirms driver stopped responding and recovered.
* 2/175 steps, 28.8 s, player **1**, harness **1**. `game/lift-run.log`
  1619 bytes contains opening AND full guest error. No detach/DestroyWindow
  evidence (G40 failed); fatal queue submit -4, retaining submitted owners.
  Verified zero tree/children after notification, all three hashes unchanged.
  No `fl60-fixed`, walk, control, calibration or speed launch. Host confirmed
  thread 17 mutex `0x848011380` extra EPERM following EDEADLK (said once);
  no ordinary refusal. Not title F6 pairing proof.
* `build/play/20261212-183605-fl60-hostsync/player.out.txt` SHA `2cdefed3ddd3…`,
  `game/lift-run.log` `21e15f906fd1…`, `report.json` `c72ce87e9b92…`.
  Lines 300–354: fence wait `VkResult -4`, unknown IP `0x2010823c0` precision
  `0x10`; reporting bind 1 V# `0x868020000`, stride/records 0, command buffer
  6 `0x848ec2000` PM4 word 1314. This is the observer, not proven cause.
  Submission 13909 lane `d7fe6238` ×4 finished, 13910 queued 13 draws unfinished,
  13911 five draws not marked queued (`command_handoff.rs:55–58` marks only
  successful return). Same seven `67899446bd9789f9` / `40e452571fb6c89a`
  alternating counts 35136/10092/6219/6921/6990/5286/13809 as FLWIN-REF
  1655ff. Difference from lo93 description: extra full-screen `df12508f` /
  `0a946e5b` before the seven, `504 × 2` starts 13911. Prioritize 13910;
  do not assume a specific draw or corrupt bones.
* Request CPU-only investigation first: coordinate `gpu/src/services/` paths
  `renderer/request_reads.rs`, `platform/{in_flight.rs,in_flight_report.rs,
  render/flight.rs,resources/command_handoff.rs}` for bounded per-submission
  snapshots of descriptors, three storage inputs, indices/streams, producer
  generations and retirements. Compare ordered fresh bytes and validate with
  synthetic delayed producer/reuse. No GPU changes yet. After safety review
  only, seek separate short instrumented 02 startup grant before any route.

### E safety continuation 18:38, 451a076b — CPU only

Lead ledger 57–62: all GPU grants suspended. No game, dump, device/window
tests or heavy game builds. Preserve 183605 evidence. Read the 13909→13911
handoff against FLWIN-REF 1655ff, follow read planning, producer ordering,
buffer snapshots and descriptor ownership through completion. Test CPU-only
boundary arithmetic, delayed producers, stale generations, command reuse and
report attribution. Refuse proven invalidity before submission; do not infer
invalidity from timing, a changed guest byte alone or robust out-of-range reads.
Expected under `crates/gpu/src/services`: `renderer/request_reads.rs` and
adjacent probe/tests, `platform/in_flight{,_report}.rs`, `platform/render/flight.rs`,
`platform/resources/command_handoff.rs` and adjacent modules/tests as needed.
Opt-in, bounded diagnostics only. Focused CPU regression, fmt gpu and clippy,
one heavy command at a time. No change to driver policy, shaders or presentation.

* `cargo test --locked -p gpu --lib platform::in_flight::tests` (600 s)
  53528 → 34408 exit 101: after recycling pipeline handle 0x20 the deferred
  report lost the old 0x11/0x22 module pair. Capture it at bind in the two
  dispatch-only fields, without enlarging the ring; exercise actual State::bind.
  66240 → 67864 exit 0, 2 passed. This corrects attribution, not a TDR cause.
  `record_draw.rs` records pipeline changes and large draws only: 13 bindings
  do **not** imply exactly 13 draws. Prior log cannot rule out additional draws.
* `cargo test --locked -p gpu --lib flight::preflight` (600 s): 60480 →
  67408 exit 101, 3 red against the existing address/readonly-alignment
  conditions factored into a new request gate. 59332 → 68520 exit 0, 3 green.
  Pure CPU shader/request fixtures, synthetic invalid final inputs. Before
  `RenderDevice::add` check 16/32-bit index containment (Vulkan binds an offset
  into shared memory without a slice end), nonempty imported storage, offset
  alignment including stores, checked ends and device range limit. In
  `bound.rs:104–125` stored ranges bypass the read-only alignment fallback;
  `held.rs` uses offset plus a whole aligned import displacement and passes
  bytes directly to the descriptor. No assertion these cases occurred in 13910.
  In particular the **reported** zero-record V# was a copied read error:
  `bound_buffer::copied` pads a successful zero-byte read to four, not an
  empty imported descriptor. No shader input or output substitution.

#### Correction to 183605 and FLWIN-REF interpretation (CPU audit)

**Withdraw the inference that 13909 completed or the fault was necessarily
in a draw.** `resources/fence_state.rs:43–51,69–74` poll returns true for
failed as well as completed generations. `resources/completion.rs:111–126`
holds the state mutex during the wait, while `context::vk_error` schedules
the asynchronous report. The reporting thread's poll can see `failed` after
the mutex releases. `in_flight_report` called that "finished". Synthetic
failed `Done::wait()` plus ready poll reproduced exactly `submission 13909,
queue 13909 ... finished`. This establishes a false-positive mechanism, not
which fence failed. Other polls can say false after loss even for earlier
completed work (Vulkan status error → false). No extra waits in diagnostics.
13904–13909 remain candidates, especially the last four `d7fe6238` dispatch
bindings and preceding `929b8015`; 13910's repeated seven draws are still
interesting. 13911 has **no queue confirmation**, not proof it never entered
the call. Successful empty replacement would not prove original work.

* `cargo test --locked -p gpu --lib platform::in_flight` 68020 → 63440
  exit 101, 3 passed/1 red. New output says ready-or-failed, not observed
  ready, queue unconfirmed. `-- platform::in_flight flight::snapshot
  flight::preflight` 25584 → 63476 exit 0, 10 passed. `delayed_inputs`
  66576 → 61244 exit 0, 2 passed (all 600 s). `cargo fmt -p gpu` 820 →
  70928 and 70456 → 42452 exit 0, 120 s. `cargo clippy --locked -p gpu
  --all-targets -- -D warnings` 70640 → 49736 exit 101 (fixture chunk
  iterator lint), switched to `as_chunks_mut`, 57420 → 39992 exit 0 (900 s).
* `PSXRS_DIAG_FLIGHT=1` only: independently scan at most 65,536 indices
  per PS4 draw, do signed lowered vertex/instance byte arithmetic and name
  definite non-robust overreach before `add`. Robust outside is reported,
  not refused; larger index scans/unknown widths are unchecked. Last 16
  draws including pipeline repeats per retained command recording, first
  8 streams / set entries per stage, first/last 32 bytes fingerprinted per
  copied input, actual buffer places, import handles and removal counts,
  arena epoch and sets. No guest reread or extra resource references.
  Record submit entry, timeline values, chain mode, fence, failed result,
  and draw slot wait outcome where observed. Evidence follows the existing
  24-submission loss ring, not a continuous log. Queue and retirement
  annotations use try-lock, report lock misses; absent observations and
  fingerprint matches are not proofs. No forced barriers or device calls.
  Probe can perturb timing and is not for FPS comparisons.
* Regression `cargo test --locked -p gpu --lib -- platform::in_flight
  flight::snapshot flight::preflight delayed_inputs descriptor_arena::tests
  slots::tests::overlap_ fence_state::tests wave_stream::writes::tests
  submission::chain::tests live_reads::tests bound_buffer::tests
  first_pass::tests look_batch::tests vertex_range::tests
  host_spans::tests::only_memory device_writes::` 71328 → 66880 exit 0,
  65 passed (600 s). `device_writes::` not the internal module name; use
  `deferred::carry::tests` separately. No Vulkan/dump environment.
* Same test command with `-- deferred::carry::tests only_the_explicit_probe`
  45764 → 67656 exit 0, 5 passed (70 distinct CPU cases total). Separate
  process `PSXRS_DIAG_FLIGHT=1` with `-- platform::in_flight flight::snapshot`
  66228 → 68756 exit 0, 8 passed (600 s each). New switch fixture needed
  assertion wrapping: `cargo fmt -p gpu --check` 33916 → 62620 exit 1,
  64788 → 61448 exit 0 (120 s); final same Clippy 69860 → 49644 exit 0.
  Read-only rehash of 183605 player output, runtime log and JSON matches
  the recorded SHA prefixes. No title, device, window, dump or release build.

#### Producer/consumer and lifetime audit, 18:57

* `wave_lane_record.rs:124–140` copy-back, padded read spans, **logical**
  stored spans. `wave_stream::send` ends with all-command write→read/write
  and shader/transfer→host barriers (`wave_batch.rs:143–166`). The normal
  unchained queue waits on the preceding timeline value at ALL_COMMANDS,
  early batch first when present, then signals its own. `command_handoff`
  reservations and successful queue returns are distinct. No evidence of
  a missing barrier in these paths; actual range coverage remains unverified.
* `Ordered::before` → `WaveFlight::before_host` → `Writes::reaches` →
  `WaveStream::retire_now`: a zero-length read still probes one byte
  (`length.max(1)`), so this observer can surface a prior wait failure.
  Failed waits leave owners sent; only after success are the lane/queued
  ranges and status pages published to the watch. `watch_many` failure gives
  unknown, forcing the read path. CPU fixtures publish a delayed final
  halfword on overlap through real `Looking` → `Pool` → indices and copied
  V# use: high index 122→245, both caches refreshed, prior Arc bytes intact.
  Same address with changed layout rereads, failed producer propagates;
  observer 0x868020000 length 0 propagates failure or pads success to 4.
  Mock visibility assumes correct producer bounds; no replay of actual data.
* `live_reads` orders overlapping later stores; imported reads use queue
  order, not copied snapshots. `host_span_runs` keys views by address and
  serial, invalidates imports on removals. `DrawObjects` holds chunks,
  pipeline, kept streams and descriptor lease. Flight swaps memory and
  arena with the command owner. `retire_slot` waits successfully before
  discard, object release, memory restart and completed/reset; pending
  arena or remaining lease blocks reset. Failed retire quarantines. No
  premature recycle demonstrated. Poll readiness is not the retirement gate.
* **Next request: CPU only**, coordinate `platform/resources/{completion,
  fence_state,command_submit}.rs` and `platform/wave_lane_record.rs` for
  explicit serial-specific successful/failed wait evidence (including proxy)
  and bounded producer read/write spans. Verify delayed, failed, reused,
  joined and empty-replacement generations with synthetic fixtures
  `cargo test --locked -p gpu --lib -- fence_state::tests platform::in_flight
  wave_stream::writes::tests delayed_inputs` (600 s, Vulkan/dump unset).
  No title retry recommended. Preflight cannot prove shader-dependent
  indices or workload cost, identify which producer wrote actual guest
  values, or prevent a further TDR. GPU grants remain suspended.

### E serial checkpoint plan — 18:59, 7b46e457, CPU only

Lead ledger correction read. No device, window, title or dump access; preserve
183605. Mac reports `5dca7741` flmac-center through 030 (12 s LUp past
booth), for later route review only. Test whether a failed proxy's readiness
can complete its dependent and whether a later failure obscures earlier
completion. Separate generation outcome from submission acceptance and
empty recovery; keep diagnostic reads passive. Bound lane range observations
and check descriptor coverage before exposure. Expected `platform/resources/
{completion,fence_state,command_submit,command_handoff}.rs`, `wave_lane_record.rs`,
existing in-flight probe/report and narrow associated modules + CPU fixtures.
No changes to Mac, shader, driver or guest semantics. Run granted filtered
gpu lib test and related CPU tests (600 s), gpu fmt and Clippy sequentially.
Checkpoint by 19:43 or blocker; no retry.

* Red `cargo test --locked -p gpu --lib fence_state::generations` 61788 →
  57228 exit 101 (600 s): proxy `is_done=true` after a failed last wait
  made the member mark itself completed and its own wait incorrectly succeed.
  Positive signal control passed. Replaced the inner boolean with pending,
  signalled or failed; only a real signal advances `completed`. Preserve
  external readiness and propagate errors through the real wait. Old completed
  serial is distinct from a newer failure. Green `fence_state::` 67376 →
  33468 exit 0, 6 passed. This is a joined proof bug, **not a Windows TDR
  explanation**: `driver_settings::joins_submissions` selects MoltenVK only.

### 19:11 Windows lift resumption — owner revision f98f36c3

Read lead AGENTS and ledger lines 69–83. Supersedes prior suspension.
Finish CPU gates (including bounded snapshot retention without owner refs),
E0 release and relink existing package, verify hashes. Bus 02 sequential
with supervision, no concurrent heavy commands. `py scripts/play.py
firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1
--label fl60-loss-check` (150 s outer). Separate expected incomplete steps
from faults; preserve any loss, check process exit and recovery before review.
After clean startup and exit adapt `5dca7741` flmac-center through settled,
12 s LUp with owned shots in scripts/scenarios.toml and focused step tests.
`py scripts/play.py fl60-center @base --bus 02 --seconds 720 --label fl60-center`
then only on verified movement repeat with `--env PSXRS_FRAMES_AHEAD=1`
and label fl60-center-two (810 s outer each). First bad status, 4 s without
accepted presents, fatal, hang, reset or freeze stops the run. No blind retries.

* E CPU results (`cargo test --locked -p gpu --lib --`, 600 s, Vulkan/dumps
  unset): `fence_state::generations platform::in_flight::probe` 68960 → 33424
  9 passed; add `record::coverage` 1592 → 68044 red missing/short/kept/prefix
  checks; add `lane::kept::tests` 65604 → 65260 green 22. `cargo fmt -p gpu`
  63376 → 67996 (120 s), `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  62232 → 71288 (600 s) passed. Granted `fence_state::tests platform::in_flight
  wave_stream::writes::tests delayed_inputs` 64788 → 71008, then after owner-free
  retention 66700 → 71464: 19 each. `fence_state::generations record::coverage
  lane::kept::tests lane::places::tests only_the_explicit_probe` 61148 → 33972
  23 passed. `PSXRS_DIAG_FLIGHT=1` `fence_state::generations platform::in_flight
  record::coverage only_the_explicit_probe` 65112 → 71288 19 passed. Final
  fmt --check 68760 → 61328 and same Clippy 68164 → 71328 passed.
* Off: cached switch and optional pointer checks, no ticket allocation or
  lane text. Always check final range/place pairs and span sums (linear),
  including the empty-vector mapping miss in copied_place. Clear remembered
  copies on rejection. No observed title violation or measured overhead yet.
  On: last 24 records without Done owners or diagnostic polls, 8 lane
  dispatches × first 12 bindings each. Immutable generation observations
  remain distinct after reuse; runtime poll respects sticky wait failures
  even on old proxies. Empty replacement result is separate from original
  failure. No extra lock under the fence; missing observations unknown.
  183605 has logs and captures but no replayable command/input trace.

### 19:16 — fl60-loss-check, lift, grant 1 blocked

* D: 934.7 GiB available, rustc 1.99.0, no inherited PSXRS variables.
  `a6d94668` E0 `cargo build --release -p cli --locked` 64324 → 68952
  (1800 s, 24.01 s, exit 0). `target/release/psxrs-build.exe relink --outdir
  target/packages/fl60 -o FirstLight --machine` 68016 → 70616 (900 s, exit 0).
  Route test only dirty by relink. No runner rebuild needed. CLI/player
  8a7010cb32b47cbe3c72ee0b93b6edff25f78fa390c9cf465221bf412a198003;
  same image e2b6b547f427…, manifest 0209994545a7… now names new runner hash.
* Above grant 1 exact command, `@base` relative to worktree, both harness
  flags 1, frames ahead off, no host-sync flag. `build/play/20261212-191400-fl60-loss-check`.
  65616 → py 68868 → python 69544 → FirstLight 62568 → lift-image 59328
  and conhost 68960. 5090 bus 02 driver 616.92, Chrome 32428/35696, 97 MiB
  0% before, log + nvidia-smi confirmed at 1.4 s. No concurrent heavy job.
  Load samples 8/12/11%; 20.4 s 3141 MiB 5%. Unfocused, dropped inputs.
* **Not cutoff**. 559 frames, 1/175 steps, no input, no successful capture.
  Last running status front 23.28, first capture requested 23.59 harness.
  Supervisor tripped device lost, quit broken pipe at 25.2 s, cleanup quit
  deadline, player and harness 1/1, 30.4 s. No verified detach. System
  nvlddmkm 153 record 11788 GPUID 200 19:14:25.515, Display 4101 record
  11789 recovery 19:14:26.593. All PIDs gone; both 5090s responsive,
  Windows codes 0, 02 back to 96 MiB/0%/225 MHz. No second launch.
  SHA256 preserved, player.out.txt, game/lift-run.log, report.json respectively:
  `1B675F872AC7625C1ABBEFC39CB0A6ECD3556A95BE8E59320BD2CC5A7FBE2086`,
  `0A065EAB3C7B5EA9534D7B3E56C11E3A561781D83FFF27D10CB70EF52E9FC653`,
  `C231988A822319DB4D65A9C46C1C38A1855179E598E74AF757A6E9CD06367815`.
* Output 320–326, 875–1334: unknown IP 0x20107a920 precision 0x10;
  122 cumulative probe misses. 7779 last observed successful wait.
  7780–88 unobserved (7788 68 binds, tail includes 929b8015).
  **7789 queue accepted, fence 0x42281b92dd0/81 wait failed**, d7fe6238
  ×4 [2,1,1]. 7790 and 7791 both accepted, completion unobserved. Later
  fatal queue submit -4 not attributable to either accepted call. 7790
  fence 0x42282371610/943 unobserved after /941 and /942 signalled.
  13 binds but 16 snapshots: ten skinned draws including previously
  invisible 10692/3435/11979 repeats. 7791 five binds, 16 snapshots.
  32/32 and 25/25 retained stream reaches inside respectively. No
  preflight rejection. No proof of shader addressing, timing or culprit.
* PM4 word 3261 command 6 0x84a6c2000 V#7 [848022000,869e20000)
  overlaps 38 sampled nonzero stores from 7785–89 including all four
  492-byte stores of 7789. `deferred::sections_for` can return None on
  failed landing; `bound.rs` falls through to copied read refused above
  256 MiB. Consistent with FLWIN-REF:1509, not proof of a bad descriptor.
  F6 confirmed in title: thread 17 mutex 848011380 EDEADLK 1402fc049 →
  release 1402fc078 → EPERM 1402fe21b, sampled count at least 256.
* Prepared `fl60-center` only. 274 s nominal to neutral, after historical
  259 s Windows HUD, retain 019→020 dwell and 030 settled, 031–033 during
  isolated LUp, 034 after release. `py -m unittest discover -s scripts -p
  test_play_fl60.py` 67536 → 61480 red missing scenario; `test_play*.py`
  61980 → 62516 green 135 (60 s each). No Windows walk, screenshot or FPS claim.
* **Review proposal, not run:** same package/supervision, one 60 s
  `py scripts/play.py firstlight-play @base --bus 02 --seconds 60
  --env PSXRS_DIAG_FLIGHT=1 --env PSXRS_DIAG_LANE_TIMES=1 --label fl60-lane-isolate`
  (150 s outer, same stop conditions, no retry). `compute_lane_run.rs`
  disables deferral; `wave_lane.rs` settles before and after each lane.
  Failure before draw acceptance narrows the window; successful lane waits
  followed by loss instead narrow the later queue interval. Different
  batching, scratch reuse and timing confound a clean result. Slow startup
  missing the transition is inconclusive. Grants 2/3 prerequisites unmet.

### 19:17 — lane-isolate plan, Windows lift 6fa845a3

Lead ledger 85–91 grants exactly the above changed diagnostic once on
02. Same hashes verified, Chrome only, 95 MiB 0%, no heavy command.
Check d7fe6238 completion and actual draw coverage separately. Compare
retained observations offline, test a correction only if supported. No walk.

#### Lane-isolate result — 19:22, Windows lift

* `build/play/20261212-191751-fl60-lane-isolate`, exact command above,
  `@base` relative, PYTHONDONTWRITEBYTECODE and PSXRS_FL60_SUPERVISE 1,
  150 s outer. Same CLI/player 8a7010cb32b4…, image e2b6b547f427… and
  manifest 0209994545a7… before and matching run metadata. Driver 616.92.
  51188 → py 63928 → python 68676 → FirstLight 69628 → lift-image 69212,
  conhost 70724. Bus 02 confirmed log/nvidia-smi at 1.4 s; Chrome
  32428/35696, unfocused, dropped user events. CPU samples 5–16%, 02
  sampled 33–36% 3093–3133 MiB after 20 s. No concurrent heavy commands.
* Planned cutoff (7/175, mid-step 8, harness 1, player **0**); 61.9 s
  including cleanup. No guard trip, anomaly, driver event 153/4101 or
  loss. `game/run.log` quit 60.11; detach before DestroyWindow at 60.25,
  destroyed true. Runtime metrics status 0; F6 paired **364**, unpaired 0
  (still reported). All owned PIDs gone, both 5090s respond, Windows codes
  0, bus 02 92 MiB 0% 225 MHz. Not a scenario or performance pass.
  SHA256 player.out.txt, game/lift-run.log, report.json respectively:
  `0595A46EA1470734C5D98AD249627BB64E37DA1F8E5001083F333004DB6A8B0B`,
  `6EDB52771E8A32A8B261C7D5C61AD092F3D8FEA13B1E038D168C0FF85CF4FEA8`,
  `8D47A140020ECC21500C6E99B9D60E759EF9BF1076667C4467259AB47925B8A0`.
* Actual lane coverage: 52 complete top-12 reports × 2,000 runs; summing
  the printed counts gives 4,244 d7fe6238 and 80,569 929b8015, lower
  bounds. First report already has 64 and 1,164 respectively. These are
  **after successful settlement**: `compute_lane_run.rs:162,175` defer
  false → `compute_lane_cut::run` → `wave_lane.rs:88–91,160–165` settle
  before/after each, errors propagate before `compute_lane.rs:161–164`
  counts Lane::Ran. Not the identity of four particular guest dispatches.
* CPU comparison, `py -` 56996 → 70528 (30 s, 0): `review.png` made from
  all three owned captures shows title scene with two figures, NEW GAME,
  then story text. Cross 24.42, Options 31.38, Circle 40.31, Cross 44.45.
  Compare both frames.csv on submits, modules, pipelines and every read
  byte count (ignore timings). Last completed loss-check row 559:
  2/0/0, textures 3072, streams 3545032, indices 0, buffers 263734,
  descriptors 140800, programs 0. 15 matches before loss, 44 in isolate
  rows 513–584. Longest matching suffix only two rows; failed frame itself
  has no row. Title scene and workload class reached, **not proof of the
  exact affected draws**: normal exit does not emit the loss ring.
* CPU interval comparison, `py -` 61236 → 67092 (30 s, 0): parse 191400
  output from submission 7780 onward. 203 printed lane bindings across
  26 retained dispatches (133 copied, 70 kept). Pairwise half-open scratch
  intersections all explained by same guest range/slot reuse. No retained
  kept read intersects a preceding sampled store. Missing 60 dispatches
  of 7788 in the per-range sample preclude excluding stale inputs.
  7790–91: 64 distinct set handles; all 85 printed vertex/index placement
  lengths match snapshot lengths. Only intersection: 7790 #15 and 7791
  #16 v0, same buffer offset 0 length 1040, same edge e02ff399c8aca28b.
  7790 #4–10 share 28,656-byte b0 edge 9d737ded0b5ceaf1, #11–13 share
  31,584-byte b0 edge a5a678954ce147a7. Edge hashes do not test matrix
  interiors. Neither run contains raw vertex/index/storage payloads for
  vertex execution or a matched draw differential. No proven incorrect
  alias, missed barrier or invalid draw; no production change justified.
* Next proposed discriminator: leave lanes batched and reuse intact within
  each dispatch stretch. Opt-in only, `renderer/execution.rs::draw` before
  shell/bind handoff, settle outstanding compute once on transition to
  draws (not every dispatch or every draw). Propagate errors before handoff.
  Test pending→success, failed→no handoff, no double settlement and off.
  Same supervised 60 s/150 s firstlight-play + DIAG_FLIGHT, replace lane
  timing by that single boundary switch. A failed settle before drawing
  excludes the following draws for that occurrence; later failure after
  settlement separates the windows. Timing can still mask failure. Seek
  matched draw counts using the existing bounded draw trace only separately
  if needed (historically intrusive, FLWIN-REF:1577). No further run here.
  Require a clean uninstrumented default startup/exit before fl60-center;
  shots 030–034 must show translation before the two-frame comparison.

### 19:24 — Windows lift draw boundary plan, d3dee175

Read lead ledger 93–107, active AGENTS and protocol. Add renderer-local
`PSXRS_DIAG_DRAW_SETTLE=1` only: arm after successful dispatch, first
draw before shell or handoff checks actual pending wave work under its
lock and retires if needed. Count transitions and exact ten-count shape
with module identity, bounded output. `renderer/{execution,mod,device,
draw_settle}.rs`, adjacent tests and `platform/wave_flight.rs`. CPU
red/green (600 s), fmt, Clippy, E0 release/relink. Bus 02 same @base and
supervisor/bytecode flags; exact grant lines 98,100 (150 s each), then
default center/conditional two or, only after failed default and recovery,
line 105 isolated center (810 s). No heavy overlap or automatic repeats.
Verify process trees, title coverage, exit, driver and owned shots, not speed.

* CPU red `cargo test --locked -p gpu --lib -- draw_settle::tests`
  19820 → 59584 (600 s) 1 pass, 2 failures: missing retirement and
  handoff on failure. Green same plus `fence_state::generations
  platform::in_flight wave_stream::writes::tests delayed_inputs` 68356 →
  50052, 25 pass. Single check per successful dispatch stretch before
  shell, under wave lock; idle distinct, errors return before draw.
  Candidate counts only hash module words; first match and shutdown
  totals, not proof of completion. Disabled by default, no recorder change.
  `cargo fmt -p gpu --check` 62968 → 69792 module ordering red then
  59988 → 54632 green (120 s). `cargo clippy --locked -p gpu --all-targets
  -- -D warnings` 63188 → 65940 exit 0 (600 s). D: 934.7 GiB free.
  Mac `f43ebf4a` speed route and `c8382594` noted for next wave only.

### 19:41 — cc1e018d Windows lift, CUSA00575: movement, then close failure

`cargo build --release -p cli --locked` 63476 → 68764 (1800 s),
`target/release/psxrs-build.exe relink --outdir target/packages/fl60 -o FirstLight --machine`
67700 → 61068 (900 s), both 0. CLI and player, unchanged image, manifest SHA256
respectively, checked again after route:

    35C660734632F3A9035D9658BA55F3D2CADFDD1D608C3765CA79CE4248310488
    E2B6B547F427F551DCE0DDCB12BC3E28B4089B9013B6F0830CDFAE16D53CD53B
    A6F597F11763435D1EA5FCB3BB7B46B0B260CF1EA89019CF538FB27A73B48002

Sequential `py scripts/play.py` with `PYTHONDONTWRITEBYTECODE=1`,
`PSXRS_FL60_SUPERVISE=1`, @base = `--source target/packages/fl60/FirstLight_data
--exe target/packages/fl60/FirstLight.exe`. Exact suffixes:

    firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --env PSXRS_DIAG_DRAW_SETTLE=1 --label fl60-boundary
    firstlight-play @base --bus 02 --seconds 60 --label fl60-default
    fl60-center @base --bus 02 --seconds 720 --env PSXRS_DIAG_DRAW_SETTLE=1 --label fl60-center-isolated

`build/play/20261212-` + names below. Bounds 150/150/810 s outer.
Log + nvidia-smi confirmed 02 at 1.4 s each, driver 616.92, Chrome
32428/35696, no concurrent heavy build, test-run dropped window events.
CPU load min/mean/max 5/12.5/16, 9/14/18, 5/18.4/26%. Harness 1 each.

* `192823-fl60-boundary`: 25704 → 58340 → 51996 → 71288 → 50452,
  conhost 61548. 62.0 s, intentional cutoff 7/175, 2045 frames, three
  captures. Player 0, status 0, F6 363 paired/0 unpaired, detached then
  DestroyWindow true. First exact ten-shell match at 49 settlements,
  final 4727 settled, 1 idle, **1560 matches**. Counts + both SPIR-V
  hashes confirm title workload at request level, not identical bindings,
  batch boundaries or successful execution of each historical draw.
* `192944-fl60-default`: 58652 → 70444 → 30400 → 49376 → 43408,
  conhost 68444. 63.6 s, 7/175, 2738 frames, three captures. No probe.
  Both startup sheets show title and figures; last CSV rows identical
  across nine workload fields (2/0/0/3072/4037448/0/265310/159776/0).
  Quit 60.29, detached +33 ms but no window destruction or final metrics.
  `result.json`: independent deadline ended player, exit 1. F6 relock
  reported, no totals. Preserved, reviewed; no reset, both adapters code
  0, 02 idle 75 MiB 225 MHz, owned PIDs gone. Default failed qualification.
* `193137-fl60-center-isolated`: 61788 → 60056 → 55656 → 40168 → 59552,
  conhost 70776. 402.5 s, **62/62**, 34 game captures, 10926 reported
  frames, 10931 frames.csv rows. First match after 48 settlements, final
  35042 settled/1 idle/2297 matches. F6 relock, no totals. Player
  **3221226505 (0xc0000409)** after quit; no completion credit. Series
  ended here. No device loss or Windows 153/4101 across series. All trees
  gone, including PrintWindow Python 61684/55252/40056/820/59572/57860/
  66752/55396 checked gone. Both GPUs responding, codes 0, 02 96 MiB,
  0%, 225 MHz. No default center, two-frame check or retry.

SHA256 in run order, each player.out.txt / report.json / game/lift-run.log:

    393F032D5D4A998B80C5AC84CCABD88485BAB1A009E510252EBC44FE795F20A8
    C01BA9910CC7777E87EFED1F554A7621E075EF09F3DC7DDECC6676E101223447
    1BA773BC81F3B90705EBD28CA5D00DBF9E586B5A03477579D368C7D8B9F95AA8
    A4D4B499B5B54D209C5E4B96CD7D8D29C15EBF0A84C968A16E9DCB6E7F02D08A
    9CAF553C344E5D06D4B9FFB1F7C6E860D67722B78C4258FFE02652F235DBFBB9
    7F89ACB0F1C2E7E72BB908AC5301399FA72678D2F5AFAB61BDCFBD95CE3C57DB
    9DA9B6E7927C6F21177F10C367240C67056FB8C21AC7626D87B601968DE8AAE6
    2C7BFFEF506907AC54A23969866B5579F78F6961043C4DB03B39002A9FF5DBA9
    7F89ACB0F1C2E7E72BB908AC5301399FA72678D2F5AFAB61BDCFBD95CE3C57DB

#### Window and movement

PID 40168 verified HWND PrintWindow method above at 001/012/029/030–033
and after release, not a simultaneous 034. `py -` 18532 → 51996 and
64848 → 71024 (30 s each, 0): `prompt.jpg`, `travel.jpg` (game left,
window right), `tutorial.png`. 012 readable flashlight instruction.
030/031 near glare, reticle, minimap. Right stick neutral since 349.95.
LUp only 362.66–374.66 (128,0 → 128,128); 032 near officer moves past
left, later window shows unobstructed booth, blue float, second officer.
033 booth leaves left edge, second beam ahead. Release and stopped views
retain new pier position. Different adjacent poses, consistent landmarks.
Translation verified; no camera-only attribution. Compared to Mac report
`f43ebf4a:docs/waves/W-FL-MAC-BASE.md` 574–586, later progression:
beam still prominent through 030, no readable left-stick instruction at
023–030; 033 faint inversion hint, 034 banner ends without legible Circle
text. Release window precedes 034. Do not claim identical HUD or gate.

#### Close blocker and next experiments (proposals only)

Route quit 380.35; player lines 4686–4697 show lifecycle-stop, actual
swapchain/surface detach +70 ms and pipeline cache saved. Window fatal
+20.031 s. `cli/play/run/host.rs::close_ready` needs both close worker
and runtime thread finished. The timeout string alone misattributes this
to detach. Both failed runs sampled main in `14060bb40`, return
`14018de8a`; route repeated after detach with same stack and target.
Read-only generated `chunk_00013.c:8819–8842`: `f_14018de50` loads
target at object +1b88, delays 0x32 while unsigned indexed dword from
`*0x140f2e0b0` is below target; r14 ad6/default and 2bf9/route. Actual
value and writer unobserved. No proof of a lost producer, GPU fault or
safe guest patch. Next CPU fixture: quit while guest polls without an
import after a producer stops; distinguish completed detach from runtime
join, test existing lifecycle cancellation at lift safe points, preserve
normal polling and final log. No fabricated counter advance or longer timeout.

After supported correction and new grants verify uninstrumented startup
then center on 02 with clean exit. After coordinated inclusion of `c8382594`
adapt `f43ebf4a` flmac-speed, allow neutral dwell past 034 for readable
Circle, then Circle+LUp 12 s, verify neon, ESCAPE COPS and roof travel
on 02. For each validated route separately, bus 04, same warmed package,
fresh saves, supervisor, 720/810 s; `py scripts/play.py <route> @base
--bus 04 --seconds 720 [B only: --env PSXRS_FRAMES_AHEAD=1] --label
fl60-<route>-<arm>` arms a1,b1,a2,b2. No diagnostics. Use capture-free
timed holds with before/after landmarks; compare seconds 2–11 relative to
actual input down separately for walking and neon, require matched motion,
HUD, releases and cleanup. Report accepted presents/s, p50/p95/p99 interval,
>16.67 ms share, reads/programs/looks and batch waits, CPU and GPU load.
Stop on first bad status, 4 s presentation gap, fatal, loss or failed close.
No speed inference from 02.

### E continuation 19:43 Windows lift plan from eff02274

Lead ledger 109–138, AGENTS and protocol reviewed. Correct objective ESCAPE
DOCKS. Standalone `git cherry-pick -x c8382594`, shader tests. CPU reproduce
main polling after detach, trace the lifecycle stop to a real lift safe
point in build/runtime runner and test normal execution, errors and quit;
separate front/host close stages. Reassess by 20:08. Adapt only route
from f43ebf4a in scripts/scenarios.toml and test_play_fl60.py with dwell,
before/after captures and no captures inside measured holds. Sequential CPU
gates, release/relink once, then exact supervised grants 120–136 on the
same code, @base as above, 150 s startup then 810 s each. Require clean
player close, PID/driver checks, verify PrintWindow and route on 02 before
04 ABAB, compare walking/neon seconds 2–11 only if matched. Stop on first
failure and diagnose. No other Mac changes.

* `d138daa4` standalone -x pick. `cargo test --locked -p shader --test
  gfx7_smrd_literal` 32592→70660 six passed. Runner probe enabled
  (`PSXRS_LIFT_PROBE=1 cargo test --locked -p cli --bin psxrs-build --`):
  `main_in_a_clock_loop` 65024→71192 red timeout after registry stop,
  then `threads::poll:: stop_end:: graphics::tests:: threads::slots::
  --test-threads=1` 63236→62688 12 passed including finite clock loop,
  cancellation, crash and malformed DONE, callback, slot and fault cases
  (600 s per gate). Real translated loop, Windows runner and Rust mapping,
  no GPU. Publish a separate cancel word after registry stop, never shut
  down the slots early. Main returns through halted checks on RDTSC,
  RDTSCP or PAUSE. No clock/label changes. Distinguish panel, presentation
  worker and runtime wait under same 20 s deadline. Import-free code
  without these instructions is not covered. Rebuild lift from E0 source
  required for changed emitted instructions. D: 934.4 GiB available.
* `cargo clippy --workspace --locked --all-targets -- -D warnings`
  62688→53920 0, `cargo test --workspace --locked` 5964→69348 9510
  passed, 43 ignored (1800 s each). `cargo fmt --all --check` Windows
  command length 206; rustfmt changed files then `cargo fmt -p <each>
  --check` 56356 all packages 0 (300 s).
* `17b228b5` E0 release 63576→71476 exit 0 (1800 s). Route tests
  `py -m unittest discover -s scripts -p test_play_fl60.py` 61528 red
  missing route, `-p test_play_*.py` 70780→66272 117 green (60 s,
  bytecode off). Frozen fl60-speed: match center through 030, LUp 12,
  stopped then 8 s dwell, prompt, Circle+LUp 12, keyboard walk 16,
  two 28 s runs, angled 12 s, onward 28, keyboard 16. No command
  within a hold; at least one second between expiry and game capture.
  Compare first 2–11 s after confirmed down per leg (also 14–23 s
  for long holds if valid), never combine different view classes.
  Prepare `scripts/play_fl60_legs.py` offline selection and synthetic
  cases in test_play_fl60.py so the same clock and exclusion rules apply
  to each arm; still require visual and game-log release review separately.
  `py -m unittest discover -s scripts -p test_play_fl60.py` 21336→31228
  4 pass (60 s), including repeated command timestamps, overlapping
  capture and missing acknowledgement rejection.

#### E Windows lift runs — `build/play/20261212-` prefix

E0 build 63068→68124 0 (1800 s), 117 misses, 5 hooks CUSA00575;
relink 64088→69336 0 (900 s), unchanged image. `17b228b5` binaries,
`c965081c` scripts. SHA256 CLI=player, image, manifest:

    F04F66A021690D300A5464BF66D59AD543706A86397F1A197BF6EF6B4F19689F
    F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
    39C851BE96CB7600056F052B2F55E0113A5087407D61BC32A833FBB06EF1E6B9

`PYTHONDONTWRITEBYTECODE=1 PSXRS_FL60_SUPERVISE=1 py scripts/play.py`
with @base as above. One at a time with no concurrent heavy work.
Trees pwsh→py→Python→player→image (+conhost); SHA prefixes player.out/report.json.

* `195850-fl60-quit-check` `firstlight-play @base --bus 02 --seconds 60
  --label fl60-quit-check` (150 s). 56160→72224→71836→50356→71716
  (+68784), PrintWindow 67596 title HWND 14944008. Player 0, harness 1
  only planned cutoff 7/175; 61.7 s, 2754 frames, F6 363/0. Detached
  +34 ms, destroyed +79 ms. CPU 5–17%. aa2ed5937beb/220a066adaaf.
* `200023-fl60-walk-default` `fl60-center @base --bus 02 --seconds 720
  --label fl60-walk-default` (810 s). 71584→64708→9600→72588→69996
  (+66740), HWND 46664028 PrintWindow 64400/69016/60872/69520/54772/
  68860/18908. Both 0, 62/62, 381.6 s, 11113 frames, F6 8658/0.
  Detached +78 ms destroyed +161 ms. CPU 4–24%. ab759950c950/8a3c60a75eb3.
  `py -` 71756→71808 (30 s) travel.jpg pairs. 030 left stick instruction,
  LUp only 361.89–373.88; officer and booth pass left, second beam, 034
  readable Circle light-speed prompt, matched in release window. Default
  walking verified, closer to Mac progression than isolated. Both runs
  frames ahead off, runtime 0, no leaks, all PIDs gone, no 153/4101,
  adapters healthy, 02 idle 80 then 68 MiB, Chrome 32428/35696.
* `200812-fl60-speed-check` `fl60-speed @base --bus 02 --seconds 720
  --label fl60-speed-check` (810 s). 69484→62288→71336→66892→56756
  (+10284), HWND 20842232 PrintWindow 49376/70804/22704. Frames ahead
  off, CPU 7–26%, Chrome 32428/35696, bus confirmed +1.4 s. **Safety
  stop**, 60/76, 32 captures, 392.6 s. Harness 1, player 0 after guard
  quit, runtime 0, no leaks or reported runtime fault, F6 9084/0.
  Surface detached +70 ms, window destroyed +147 ms. All PIDs gone,
  no 153/4101, both GPUs code 0, 02 idle 72 MiB 225 MHz. Package
  hashes rechecked unchanged. Logs and captures retained; SHA256
  player.out.txt, report.json, game/lift-run.log:

      9CCCAA3E6C28D0FE97EBB180CDCDE163B634FD20608BB869D0DBE1D8B23A65E1
      C6BC5F3940822475EDF27800A5F4494C436E14609757D2312B97A64B1AB13BF5
      7509BCE0C6EFC978CF8B7A67EBD73EF693FD5B9AF9D8C628D182B981610DADE4

#### First neon transition — cold pipeline creation, not a timing result

`py -` 65840→71756 (30 s, 0) `transition.jpg` from owned frames:
030 move instruction; LUp 362.95–374.94 front seconds, 031/032 and
owned-031 agree on moved pier and readable Circle prompt. Both Circle
and LUp down 386.16, acknowledged harness 386.20. No further capture.
Accepted presents reached 11571 at 386.50 and remained there through
390.42 with valid status. Guard quit 390.5 before scheduled release.

`phases::in_frame` timestamps the end of `WaveBank::take` creation
(includes words/key work). Align to result.spawned_unix. Twelve
nonoverlapping dispatch-time builds 386.285–390.608 s, **4223.3 ms**
total, about 3924 ms inside the four-second no-progress interval.
Largest 1387.7 ms. Final build ended after quit was requested. This
accounts for the stall without inferring hang or device loss. No neon
or ESCAPE DOCKS verification. `wave_bank.rs:94–174` builds misses
synchronously, queues persistence, then preloads retained keys on next
boot. 79 read/built/given, 13 created at dispatch including one earlier
0.3 ms. 24 records newly kept; pipeline cache saved 32741263 bytes.

Read-only `py -` 69476→68952 (30 s, 0) checked all **91** kind-5
records and corresponding kind-3 SPIR-V under modules-d0edb8ce90f83022
for magic, layout, kind, common version, length, payload digest,
length-prefixed SHA key, binding count/size and SPIR-V magic. 12 new
pairs with timestamps matching the 12 creates. SHA256 of sorted new
kind-5 filename stems joined by LF, no trailing LF:
`4d423e1263bcea7356c636be7668727df52a8d71d2e40fee4f09a8195392e247`.

Default speed check grant spent. Stop before two-frame/04. Request a
changed cache-state check `py scripts/play.py fl60-speed @base --bus 02
--seconds 720 --label fl60-speed-warm` (810 s outer), same supervisor
and four-second limit, same package, no cache edits. Verify 91 boot
keys and no repeat of this burst, review post-Circle movement, new builds,
HUD and shutdown. Further unseen pipelines possible. Only after clean
default route, check two and then matched 04 quartet per ledger. No
driver changes, bypass or retry here.

### 20:17 — changed-cache qualification and conditional ABAB from a70f1f6a

Read lead grants 19:58–20:15 and 126–136, AGENTS and protocol. Same
verified three hashes, no inherited flags. One manual command at a time:
`py scripts/play.py fl60-speed @base --bus <bus> --seconds 720 [--env
PSXRS_FRAMES_AHEAD=1] --label fl60-speed-<arm>`; env argument only two/b1/b2.
Bytecode off, supervisor on, 810 s outer. 02 warm, warm2 only after a
later confirmed cold-only stop with new persisted records and healthy exit.
Require correct walk/neon before 02 two then 04 a1 b1 a2 b2. Reuse
PID/window capture procedure via local build/play wrapper, no automated
series. Inspect stops, exit, recovery, cache loads, views, release and HUD
before advancing. Matched legs only per criteria above. No heavy overlap.

#### Changed-cache results, Windows lift, 20:34 — qualification stopped

Both exact 02 commands above, suffix warm then conditional warm2. Same
host/image/manifest hashes as E, before/after and in both run.json files.
Local `build/play/fl60-one.ps1 <arm>` invoked once per grant. First status
or 4 s accepted-present guard, no diagnostics, frames ahead off, fresh saves,
bus confirmed by log and nvidia-smi +1.4 s each, Chrome 32428/35696. No
heavy concurrency. Both 60/76, 32 captures, harness 1 **safety stop**,
player 0, runtime 0, no leaks or runtime faults. Not intentional cutoffs.
All listed PIDs checked gone; no system 153/4101, both GPUs responding
with codes 0 after each. `build/play/20261212-` prefix.

* `201808-fl60-speed-warm` 44528→72408→71168→56820→70700 (+70900);
  HWND 23332228 PrintWindow 72332/70520/70192. CPU 5–23%, 395.8 s.
  F6 8658/0. LUp 362.11–374.08 front, Circle+LUp down 385.32. Accepted
  count 11120→11124 then stuck; guard 391.36 harness, detach +2315 ms,
  DestroyWindow true +2386 ms, 02 idle 53 MiB. 91 queued/read/built/given,
  **16 different later builds** (7381.9 ms including work after quit;
  ~3938 ms of last 4 s), no other runtime failure. 16 new pipeline/SPIR-V
  pairs persisted within 3 ms of creates; verified 107 before warm2.
  Player/report SHA256 respectively:

      AF9FF43352F5C95D5A6A1122F78C9DF8DBE23FF60564A43CEFCB854B69B4CDB8
      F1C9C6F1F9BFCF170971FDA93FE0A8058120485AF6DC1FA301BE02F9D92E6286

* `202605-fl60-speed-warm2` 44208→72388→72512→67452→70648 (+71400);
  HWND 8652524 PrintWindow 69744/63884/70336. CPU 5–25%, 392.5 s.
  F6 8733/0. LUp 361.81–373.78 front, Circle+LUp down 385.04. Accepted
  count 11161→11166 then flat through last status, guard 390.06 harness,
  final closing metrics row 11167. Detached +335 ms, destroyed +411 ms,
  02 idle 72 MiB. 107 queued/read/built/given; 15 new builds 4357.1 ms
  (~3752 ms of last 4 s), 15 new pairs within 2 ms, now **122** verified.
  Player/report SHA256:

      21A99BCE07AE95393F696B6454678B8F975D6D45E45EE5415CAC4D223A928AF3
      D58F8A9EB8A41C3163A7587B5DA704BBF9B2029A0899E86D0CB9775C44B33494

Offline `py build/play/fl60-review.py warm` 39680→46820 and `warm2`
68008→33712 (30 s each, 0): same record checks as above. Sorted new
stem digests respectively 2b39530f17fc4da3a692608f85893f055b1cb245d02b916193d3e2ca86213501
and 33a0412f7f8ce61d64589ffd2fc2ae70299175248ce0b2cf4e52519cbbda0686.
Both legs.jpg/windows.jpg show move prompt, translation past booth to
blue float and Circle prompt by 032. No 033 or later picture, no proof
of neon or ESCAPE DOCKS. Neither press reached second 11. Stop series;
no two, no 04 arms, no eligible timing or gain.

`py -` 63024→72564 and 70064→54516 (30 s, 0) aligned absolute ends:
warm2 final frames.csv row [1797125551304.809,1797125555356.875] ms,
4052.066 ms interval, 13 pipelines, zero module translations. 13
nonoverlapping `in_frame` wave builds wholly inside total **3815.9 ms
(94.2%)**. Reads 38.404 ms, batch waits 72.291 ms, flip 4.981 ms;
these are not additive. No complete 10 s compute/drain group inside
the stopped hold. 43 distinct module hashes across 12+16+15 misses,
all local size 64×1×1. 42 have >3 storage bindings, exceeding the
wave model's map/status/optional GDS, consistent with lane uses.

Next proposed lever: isolate first-use pipeline creation cost before
another long route. `platform/wave_lane.rs:137` → `wave_bank.rs::take`
→ `compute_objects.rs::create_pipeline` synchronously calls Vulkan.
Test the same 43 validated SPIR-V/binding pairs in a bounded CPU-keyed
device fixture on a new grant, separate empty VkPipelineCache per arm,
counterbalance order and record driver-cache contamination. Compare
current flags to `DISABLE_OPTIMIZATION` for first-use misses only,
measure per-key and burst creation times; no driver cache deletion.
Only pursue if repeatable; retain optimized boot builds, test output
equivalence and lifetime before any gameplay change. A new 122-key 02
qualification would test persistence, not cold cost. Preserve original
guard, require 033+ progression and clean close before two and 04 ABAB.

### 20:36 — discovery plan from a6245612 (Windows lift)

Reviewed lead ledger 20:18/20:26, AGENTS and protocol. Add a harness-only
discovery guard in scripts/play_supervise.py or sibling, activation and
report exclusion in play_lift/result/fl60_legs, CPU replay and synthetic
tests. Strict watchdog unchanged. Require successive fresh, completed
wave builds since last accepted present; 4 s from last work, 30 s absolute
no-present cap, all existing failure stops. Preserve raw stalls. No player
changes. `py scripts/play.py fl60-speed @base --bus 02 --seconds 720
--label fl60-discover` with supervisor, bytecode off and harness-only
PSXRS_FL60_CACHE_DISCOVERY=1, then unset for strict fl60-speed-warm3;
two and 04 ABAB only on qualification. 810 s each, no heavy overlap,
same ownership, recovery and measurement requirements as above.

* Bytecode off `py -m unittest discover -s scripts -p test_play_discovery.py`
  44528 red warm2/continuous work and env rejection. `-p test_play_*.py`
  65180→72372 then 58652→67704 after checking implicit GPU bus argument,
  127 pass (60 s). Strict Guard unmodified; discovery subclass recognizes
  only full newline-terminated records, age 0–500 ms, strictly increasing
  timestamps after last present, second completion onward. Deadline based
  on event time not observation. CPU tests include warm2 actual burst,
  cap, stale/duplicate/partial lines, reset, fatal/status, harness-only
  gating and measurement exclusion. Three package hashes unchanged.

#### Windows lift results on 12b51415, 02 only

Exact commands/bounds above via local fl60-one.ps1, one per grant, no
heavy overlap. Chrome 32428/35696, log + nvidia-smi confirmed 02 at
+1.4 s each. All listed PIDs gone after each, no 153/4101, both NVIDIA
devices code 0. Same three package hashes. `py build/play/fl60-review.py
<arm>` 59344/66820/73428 verified records, actions, legs.jpg/windows.jpg.
Player/report SHA256 in order. Prefix build/play/20261212-.

* `203914-fl60-discover` 70828→54048→45964→69744→69484 (+69860),
  HWND 9111276 helpers 71568/38816/65924. CPU 7–25%, 569.2 s, 76/76
  both exits 0, F6 10269/0, destroyed +146 ms, 02 idle 73 MiB.
  Discovery only, not eligible. 122 read/built/given; 172 new pairs
  verified (294), 51943.8 ms dispatch creation after 360 s, 51944.1
  total, 167 fresh completions counted. `py -` 66500: frames.csv retains
  157 >100 ms, including 10328/10225/7294/4159/5114 ms over 4 s.
  Game 033 pink trail and ESCAPE DOCKS, 038 roof, dark 039–040 and
  pier again 041. Owned shots through 031 only (fixed local watcher
  separator to match actual 033-speed_stop and 038-steer_stop thereafter).

      E29AA72A8C39FFC0D29ED82273E8F924F122DFE08993FBBAB48A2A70F6D7FA2D
      2F22EEBEDBA1A7A05B6F4666FE79B2792FE9EC3DA4B06BEEF6F976B3FC4DED34

* `204959-fl60-speed-warm3` 70532→65480→62192→69396→61508 (+61996),
  HWND 20710928 helpers 73040/71644/53532/51388/70788/65108/61132/
  68584/61548/33328. CPU 4–26%, strict, ahead off, 567.1 s, 76/76
  both exits 0, F6 10816/0, destroyed, runtime 0 no leaks, 02 64 MiB.
  294 read/built/given, 10 new verified pairs 1553.6 ms after 360 s.
  Owned and game: walk past booth, 032 Circle prompt, Circle+LUp
  385.48–397.45 front to green canoe rack with neon and ESCAPE DOCKS
  033, 038 roof edge, 041 pier. Strict default route qualified, no
  proof of finishing objective. Discovery unset here and in two.

      A21BDA617BB0E8D47120D5DD15BE5A2321A85DA63AA0938F3910876DF7AFB017
      803E7AAC52294635058B199337568CB0D5BABD3680A481985D419F7F41F519B5

* `210025-fl60-speed-two` 69324→66064→60692→68368→61592 (+72956),
  HWND 16581958 helpers 72724/71880/73524/66816/60860. CPU 5–24%,
  N-2 and third slots ready 56.2 MB, copy mode 0→0. 304 read/built,
  275 given, 18 new verified pairs 9262.8 ms after 360 s (322).
  LUp 362.44–374.42 then Circle+LUp 385.62–397.60 matched to rack
  033, diverged by 035 (back at pier). Next Circle+LUp 425.03.
  **Strict stop** 441.22 after 12165 accepted; builds occupy 3984.8
  ms of last 4 s. Quit, detach +83 ms but runtime worker deadline
  +20020 ms; no DestroyWindow confirmation. 65/76, 463.4 s, harness 1,
  player 3221226505, 02 idle 65 MiB. No 04 arms. No timing from failure.

      E55117A05665C494F7A78F3FF64D873395954D5F4E7DD812B7D978D56DB89E2A
      C38574B3145211882A9DDA8CE8E7D5175CDFEA997D5BBE697E638612396B92D1

#### 21:10 — CPU correction plan after strict stop

After lifecycle stop main repeatedly reports 14018de50 from 140480f97,
rbx 147f9a3a0. Generated chunk_00013.c:8830 invokes hook 4 before
translated cancellation. This manager's host previous-label wait in
frames_ahead/particles.rs has no stop test. Reproduce in CPU slot fixture,
cancel outstanding host label polls via lifecycle, answer halted through
slot_hooks.rs, test normal completion and unchanged guest labels. No
rebuild of game, no more GPU commands until revised qualification grant.

* `cargo test --locked -p cli --bin psxrs-build
  close_interrupts_a_pending_particle_join` 70876→73048 red: no answer
  until test supplied missing label. Host polls now observe the same
  cancel word published after registry stop or terminal slots stop;
  noninteger reply halts lx_hook rather than resuming at a fake label.
  Test synchronizes on the outstanding wait and verifies label unchanged.
  `PSXRS_LIFT_PROBE=1 cargo test --locked -p cli --bin psxrs-build --
  slot_hooks frames_ahead runner_poll stop_end` 41240→51456 19 passed;
  actual translated runner filter `clock_loop` 69876→66172 2 passed.
  `cargo fmt -p cli --check` 70280, `cargo clippy --locked -p cli
  --all-targets -- -D warnings` 72440→27432 and `cargo test --locked
  -p cli --quiet` 72124→67424 (337 pass) all 0, 600 s limits except
  fmt 120 s. CPU reproduction and correction, not runtime confirmation.

#### Strict default workload only — no bus 04 comparison

`py scripts/play_fl60_legs.py RUN` first two rows (early pipe close;
full measure 11 windows via py - 72136), status deltas py - 70380.
02 warm3 correctness diagnostics, not a performance arm. Seconds 2–11
after acknowledgement, no captures, all intervals over 16.67 ms.

| leg | harness s | guest n / Hz | accepted status Δ / s | shown metrics Δ / s | guest p50/p95/p99 ms | >100 / >250 ms |
|---|---|---|---|---|---|---|
| booth |364.25–373.25|166 / 18.468|161 / 8.70|133 / 7.1|55.853/59.806/61.715|0/0|
| neon to rack |387.53–396.53|63 / 7.338|62 / 8.54|50 / 7.1|115.877/207.25/799.184|59/2|

Booth per flip 25.327 ms reads (19.933 looks), 17.280 programs,
5.363 batch waits, 1.854 flip; zero new modules/pipelines. Neon
35.551 reads (26.993 looks), 35.324 programs, 10.225 batch waits,
2.415 flip and five new pipelines: not warm steady state. Overlapping
workers, not additive. `py scripts/play_buckets.py RUN 351 401` no
complete 10 s group inside either leg; 361.443–371.445 straddles
onset, excluded. Inside 425.27–453.26 Circle hold, buckets via 72136
431.575–441.587 and 441.588–451.589: 3345/2400 draws, 316/299
dispatches per flip, command 62.20/48.34 ms, dispatch 17.34/13.68,
dispatch drain 4.03/2.65, reads 27.07/19.49. Route already diverges
by then; these cannot substitute for booth or initial neon.

Request strict walking-first fallback before more cold work: rebuild
host/relink once then `py scripts/play.py fl60-center @base --bus 02
--seconds 720 [--env PSXRS_FRAMES_AHEAD=1] --label fl60-booth-<arm>`
default then two; if clean 04 same A1 B1 A2 B2 with env only B, each
810 s, verify 030→031 and releases with center-specific offline selector.
For continued neon use a separately granted strict two after default
on that package; match through 033 only if landmarks agree.
Next candidate for walking: `lift_protocol/write_watch_many.rs::groups`
currently allocates per union and sorts under the shared pages lock.
Build flat sorted member spans before locking, retain per-union report,
layout/epoch checks and per-draw isolation; validate against existing
group results and compare look service and bind waits on matching draws.
The measured looks include queries; savings from grouping alone unknown.

### 21:15 — matched booth plan from 7b9d72e1, Windows lift

Lead ledger 21:10 supersedes center proposal and long grants. Freeze
fl60-booth as speed through 034 neutral, test prefix and selector.
Corrected release build/relink once. Strict supervision, no discovery,
bytecode off, fresh saves. One at a time, 810 s each:
`py scripts/play.py fl60-booth @base --bus <bus> --seconds 720
[--env PSXRS_FRAMES_AHEAD=1] --label fl60-booth-<arm>` 02 default/two
then 04 a1/b1/a2/b2, env only two and B. Require release, clean exits,
correct hooks and views. Compare 2–11 s walk and first neon independently,
check workloads, stalls, cache and service, same thresholds. If secondary
prevents qualification propose through 032. Only after series investigate
look grouping vs query/lock costs and CPU-test flat spans if justified.

* `cargo build --release -p cli --locked` 73492→64744,
  `target/release/psxrs-build.exe relink --outdir target/packages/fl60
  -o FirstLight --machine` 71340→45068, 1800 s bounds, both 0.
  `py -m unittest discover -s scripts -p test_play_fl60.py` 37844
  red missing prefix/selector, `-p test_play_*.py` 61432→68640
  green 129 (60 s). Frozen host, image, manifest SHA256:

      CF59115E8E34ED1A63065295DBFB6AB5F0864F8116D0355A3ECD6CA545A02ED1
      F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
      61CE6D8F97FF6956E6C47E9A7239BC48799D0D9714D4A1323CF20DB5AB474E80
