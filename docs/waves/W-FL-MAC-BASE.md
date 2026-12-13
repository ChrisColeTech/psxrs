# W-FL-MAC-BASE — First Light lift, 2026-12-12

Mac lead on `macos` at `fe607e5f`, matching fetched origin. Measure the current default
against 16.67 ms/frame. Verify the release host and patched CUSA00575 lift first.
Use ISSREF's patched MoltenVK and one locked firstlight-walk. Check the in-process pier,
turn and movement captures; compare windows 22–40 with ISSREF only where gameplay is
confirmed. Separate later views, report interval tails, GPU gaps, clock and faults.
Stop on hang, device loss, reset or freeze; no automatic retry. Quit via socket and check PIDs.

`git worktree list` showed only this checkout and `psxrs-issref` (8543c987, merged,
clean tracked files). The latter holds the patched driver and game build, so it is live.
Reclaimed 0 B; 355 GiB available. Item 6 remains on `issref-item6-wip` at `53bd15bf`.

Release host: `cargo build --release --locked -p cli --bin psxrs-build`, PID 55633,
exit 0 in 19.39 s. Both old image hashes match their manifests but neither runner.c
contains lx_hook. Keep both builds; build the current lift in target. Sequential grants:

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLight -o FirstLight --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-walk \
  --source "$PWD/target/FirstLight/FirstLight_data" --exe "$PWD/target/release/psxrs-build" \
  --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_GPU_PSTATE=1 \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --label w-fl-mac-base
```

CPU 1200 s; M2 Ultra 660 s plus harness cleanup. Finish the movement steps beyond
ISSREF window 41. Lift preflight refuses `--faults`; inspect the run logs directly.

## Built

PID 55724 exited 0 in 64.738 s. Manifest: lift, CUSA00575 and CUSA00575-patch;
runner.c now has lx_hook. SHA-256 host, image (matches manifest and after run), driver:

```
7fb1b24437f4caebf66541025e6473e9e15d6a806826239b4f46c407968088a0
64595a30d816634a92c6ce5f507a6f72376099cd16ab88277b7284ea43534a35
4b720b6dd7509069a1494112b9d83262a1ff789c9aea4f7f579a70c4bffc71ea
```

## Tests

`build/play/20261212-174804-w-fl-mac-base`: harness 55816 **failed** (1), 49/49 steps,
34 input events, 24 captures. Player 55817 accepted socket quit at 527 s, exited 0;
both gone, build/gpu.lock released. 14 primitive restart warnings, three unavailable
captures (001/006/007 recovered), lift-run.log reports guest halted (exit 1).
No device loss seen. No rerun. Host load 10–25%; WindowServer, Terminal and OpenCode
active at launch. Driver log confirms psxrs MoltenVK 1.4.2, concurrent dispatch, chain
render, two frames in flight and third slots ready.

## Verified

008 still cinematic; 009–016 flashlight prompt. RRight rotates through glare to the boat
and clears the prompt (017–019). 020–024 show the same boat and post after W, pad back,
A, pad right and S. Camera control verified; no clear sustained player displacement.

frames.csv end_ms plus 3.460707 s to align with spawn; only whole intervals inside each
range. FPS = 1000 / mean ms; median FPS = 1000 / median ms; nearest-rank tails.

| View (seconds) | n | FPS | median FPS | median/p95/p99 ms |
|---|---:|---:|---:|---|
| Pier 252–435 | 4670 | 25.52 | 25.66 | 38.97 / 40.88 / 46.53 |
| Turn 435.83–443.29 | 205 | 27.73 | 28.63 | 34.93 / 43.30 / 50.78 |
| Boat inputs 443.29–526.64 | 1764 | 21.17 | 21.15 | 47.27 / 51.67 / 57.29 |

ISSREF windows 22–40 median of medians 39.0 ms (38.3–39.3); window 40 includes
the turn. For unmixed 10 s windows ending 270–430 vs 460–520 s, per flip: queue
submits 21.83 vs 26.77, busy 22.65 vs 22.71 ms, idle 16.26 vs 24.44 ms, idle before
full batches 7.42 vs 15.79 ms; mean state 8 vs 6.49. The heavier view adds queue
gaps, not appreciably more busy time. Even busy time alone exceeds the 16.67 ms target.

## Unproven

Check movement away from the boat with intermediate shots; isolate guest shutdown
status and profile batch preparation before attributing the gaps to a specific thread.

## Slips

None known.

## Questions

None.

## Follow-up for review — `macos` 371d4c8d, lift, 2026-12-12

Lead review (docs/14, In flight): **P1 discovery first**, existing lift and host.
Windows owns shutdown; P0 remains a correctness gate. Only `flmac-exit` and this
report in the first milestone. The above is the prior run. Goal:
correct First Light gameplay at about 60 fps for minutes of real movement, light **and**
heavy, with a clean report and normal interactive confirmation (docs/11, docs/18 §11).
Keep the patched CUSA00575 image and patched MoltenVK fixed for host comparisons. Second
Son is deferred. Priorities below are dependencies, not separate
profiling campaigns: carry the independent checks on the first route that can answer them.

### What the existing files add

`20261212-174804-w-fl-mac-base` only. Same whole-flip cuts and origin as above; 11,481
CSV rows, first interval empty. Recomputed from `interval_ms`, not the report's 22.1
whole-run mean. Times below in ms; slow subset = rows after rank ceil(0.95 n), sorted
by interval. Inclusive, cross-thread costs are **not additive**.

| frames.csv | Pier | Boat inputs |
|---|---:|---:|
| mean / max interval | 39.183 / 59.294 | 47.230 / 69.816 |
| counts >16⅔ / >33⅓ / >50 / >66⅔ | 4670 / 4670 / 17 / 0 | 1764 / 1763 / 311 / 2 |
| mean reads / programs / pipelines | 7.21 / 5.60 / 1.69 | 11.74 / 8.52 / 2.46 |
| mean descriptor reads / batch waits | 1.62 / 7.59 | 3.01 / 9.71 |
| slow subset mean descriptor reads / batch waits | 2.59 / 9.22 | 5.09 / 14.72 |

`player.out.txt`: sum renderer and gap rows divided by summed graphics flips for the
same unmixed 17/7 windows above (`draw path inclusive wall unix_ms` aligned to CSV
start). Pier/boat: 4344/1479 flips, 1419/1921 draws per flip, looks 9.69/18.38 ms
(6.83/9.57 µs per draw), binds 4.29/6.14, bind-waits 6.48/9.47 ms. Read-backs **5/4
total**. Full gaps 27426/16437, i.e. 6.31/11.11 per flip at 1.18/1.42 ms each.
More draws **and** higher cost per draw; not proof the looking thread starves the GPU.
`frames.csv`'s ~2 guest submits are not the stream's 22–27 queue calls.

`gpu_gaps.rs::gaps` unions waited device timestamp spans; only holes ≥100 µs count,
named for the **next** flush. Missing work, intra-span bubbles, window edges and clock
changes matter. At current coverage, even zero measured idle leaves ~22.7 ms (~44 fps);
budget needs ~6 ms less covered time **plus** essentially all gaps, or e.g. 14 ms work
and ≤2.67 ms exposed gaps. This is a planning split, not a hardware floor. Saving only
the extra boat gaps still leaves pier speed. No extrapolation from ISSREF's M3 or the
old docs/20 125 ms frame; ISSREF §10 item 1 is the nearer control (39.6 ms).

### P0 — Make the route and failure signal trustworthy

1. **Shutdown.** `game/run.log` quit and close at 527.00, `player.out.txt` ends
   `DONE 1 0 0 0 0 0 7fff000000000048 140a6a6a0 3` (unsupported address/class both
   zero), `game/lift-run.log:3` halted, no named import stop. Hypothesis: a close
   releases a blocked import and the runner converts cancellation to halt. Under
   `crates/build/src/`, trace `cli/play/run/host.rs::quit_requested` →
   `cli/lift_run/graphics/close_stop.rs` → `single_process.rs::serve` (`Err` → None)
   → `lift/runner_macos_c/transport.rs::lx_ending` (`main_ended`, halted=1) →
   `entry.rs::report_main`/`lx_runner_run` → `cli/lift_run/backend_run.rs::macos`.
   Sequence-stamp close request, first stop **reason**, thread/import/caller, GPU error,
   runner return and join. `execute` unconditionally stops lifecycle after `image.run`;
   a late stopped flag cannot prove cancellation. Reject if halt precedes close, no
   matching lifecycle response, or a genuine fault wins. Propagate explicit requested
   close separately; never map all code 1 to success. Extend `lift/tests/runner_main_end.rs`
   and host tests: close during wait, close before registry installation, independent
   guest halt, import/GPU failure racing quit (fault preserved). Rebuild lift only if
   generated code/ABI changes. Docs/19 §6's old mutex is not this report's diagnosis.
2. **Capture and stalls.** `report.md:17–19,37–39`: misses at front 29.21/139.42/176.16
   coincide with flips ending at spawn 31.856/142.351/189.499 lasting 12.648/17.792/
   24.693 s; `pipelines_ms` 10648/16397/23453, 142/204/324 new pipelines. Another
   6.385 s flip ends 164.805. Compilation is a strong candidate, not proof of a lost
   frame. `crates/gpu/src/services/host.rs::last_frame` collapses retained-lock timeout,
   `last_surface` error and absence into None; split these through `graphics.rs`,
   `cli/play/run/host.rs` and `crates/front/src/services/platform/macos/capture.rs`.
   Correlate request/reply, actual retained flip ID and pipeline create/cache timings.
   Test delayed valid frame, genuine absence, driver error, deadline and stale frame;
   preserve bounded behavior in `scripts/play_lift_run.py`, `play_capture_retry.py`
   and `test_play_capture_retry.py`. A recovered request is not a clean run; black
   006/007 need adjacent actual frames. If misses follow lock contention, decouple
   retained-frame access from long work; if cold creation dominates, verify cache
   load/save and key identity in `renderer/device.rs` and `platform/render/pipeline.rs`,
   compare first vs repeat vs new scene before scheduling exact pipeline preparation.
3. **14 restart warnings** (`player.out.txt:381–386,395,431–436,1894`): correlate
   MoltenVK messages with pipeline result, topology, guest restart state, index width
   and all-ones usage. `platform/render/pipeline.rs::create` defaults restart off;
   `renderer/vertex_range.rs` counts every index. Check actual geometry against CPU
   assembly for indexed strips with/without sentinel, both widths, and lists. If
   Metal would drop a real vertex, use equivalent reindexing/expansion preserving
   winding, degenerates and range; request supported restart only where equivalent.
   Reject on coverage mismatch or refused draw. Keep `scripts/play_progress.py::fault`
   and `play_result.py::runtime_faults` strict; retain raw logs, no warning filter,
   no lift `--faults`. Require zero unexplained faults and harness **and** player 0.

### P1 — Prove traversal before naming gameplay windows

`scripts/scenarios.toml:298–321` actually turns twice then W/LDown/A/LRight/S, no
LUp. `game/run.log` confirms W down/up 443.21/463.21, not its guest value. All five
shots follow release. M7 §28.9's booth/blue lamp is a landmark hypothesis on a much
slower build. Two 2 s turns now may overshoot the flashlight or face a collision.

* Add `flmac-exit` alongside `firstlight-walk`, keep the original comparison.
  Reuse the intro to the confirmed prompt, with timed `shot` checkpoints like
  `firstlight-turn`; shorten the long pier wait only after confirming readiness.
  Capture neutral, then `press RRight~0.25 ; 0.5`, shot, up to eight measured increments
  to locate light/prompt transition; use the observed count in replay, hold neutral
  3 s to confirm the next instruction. If overshot, use short RLeft corrections in
  discovery. Face open boards along the pier, away from the boat, not into its side.
  These are bounded timed steps, not image recognition. Inspect in-process shots
  manually; abort a wrong route rather than scoring the scheduled seconds.
* For each of `press LUp~12` and `key w~12`, start with 1 s settle, shoot during
  hold at ~1/4/8/11 s and after release +2 s (`wait`/`shot`, `scripts/play_steps.py`);
  check actual timestamps and releases, neutral control, reverse briefly and resume.
  Require successive near-post crossings relative to distant lamp/booth, minimap
  translation relative to fixed features, stop/reversal on demand, and continued
  travel past the next objective/trigger. Camera yaw, flickering light, animation,
  isolated shot differences and prompt disappearance alone fail. Repeat from the
  same start with input order swapped if the second leg is blocked.
* If stalled, sample changes only: `crates/front/src/services/control/key.rs`,
  `cli/play/run/host.rs::axes_changed` and `crates/os/src/pad/port.rs::read` /
  `read_state` (guest-visible left/right bytes, timestamps, neutral, call count).
  Test equivalent W/LUp, independent sticks, timed release and focus transitions.
  Missing samples → fix the first divergent layer; correct samples → compare open
  heading vs blocked, center flashlight and obey the actual next prompt, check guest
  waits/progress and HLE refusals. No guessed skip, save injection or title patch.
* Freeze the successful sequence as `flmac-traverse`, record landmark, input,
  flip range and actual time for each leg. Seek ≥180 s active movement: repeatable
  open walkway/low-density traversal, then turn into wider populated/streaming
  scenery, follow mission to effects/action and a scene transition. Confirm light
  vs heavy by draws, dispatches, bytes, passes and newly seen pipelines; if not
  distinct, extend to the next evidenced objective. Report separate ≥30 s contiguous
  active samples of each, transition and full route. Exclude menus, cinematics,
  neutral and loading from active time, **retain** traversal hitches. If a checkpoint
  fails, carry its last shot, input and first fault into the next fix.

### P2 — Close both budgets, largest exposed cost first

Paths below relative to `crates/gpu/src/services/`. On the first diagnostic route
use a bounded, opt-in batch ring: monotonic host time, flip/batch/slot/timeline ID,
draw count/bytes and flush reason; join to device timestamps by submission ID, not
by subtracting unrelated clocks. Record lost samples. Compare with Metal System
Trace encoder intervals and a CPU sample during matched movement, not their overhead
as a speed result. Test overlap, gaps, joined submits, wrap and delayed retirement
in `tests/gpu_gaps.rs` and `platform/render/tests/`.

1. **Producer starvation vs deliberate hold.** Stamp shell ready, look start/end,
   bind/drain, record ready, full by draw vs memory, slot wait, enqueue, submit,
   GPU start/end and retire. Targets `renderer/binds.rs::{hand_off,first_pass,drain}`,
   `renderer/look_batch.rs::{batch,look}`, `platform/render/flight.rs::{record_overlapped,send}`,
   `platform/resources/command_{handoff,joined,submit}.rs`, `batch_times.rs`.
   Check which submission path actually runs. For the largest full-gap intervals:
   empty queue and late looks → batch repeated descriptor/page checks within the
   same proven write generation (invalidate on CPU/GPU writes, remap, alias and
   ordered label); test changed pages and byte parity. Ready work held until prior
   completion → inspect `command_joined.rs::due`/`follows` if active, submit ready
   consecutive work earlier without bypassing dependencies. Blocked slots → time
   oldest fence and release/retention before altering scheduling. Already submitted
   work → trace timeline waits/driver encoders, not CPU starvation. Reject a theory
   if its delay does not precede gaps or the paired change only moves waits, grows
   memory/latency or worsens tails. Preserve order, two-frame policy and coherence.
   Do not reapply ISSREF 8b, filler, or defer rare readbacks without new evidence.
2. **Device work.** Rank per-flip union and critical encoder chains by render,
   compute and copies on both legs; avoid summing overlapping stages. Use
   `platform/render/pass_causes.rs`, `platform/wave_program_times.rs` and
   `wave_retire_causes.rs` to identify producers. If self-reads split expensive
   passes, revisit ISSREF §10 item 6 only after proving cost: inspect `53bd15bf`
   as reference, map export → actual pipeline colour place in `platform/render/pipeline.rs`
   before porting own-pixel lowering (`shader` own_pixel/fetched, `renderer/stage_fetched.rs`
   proposed). Test sparse MRT, invalid slot, format/sample compatibility, offset
   reads and unsupported devices against copy fallback; no invalid Metal pipelines.
   If compute dominates, benchmark the actual hottest program with populated inputs,
   verify wave/lane outputs and synchronization before changing barriers; if copies
   dominate, remove only proven redundant transfers. Reject on output differences,
   missing work or no reduction in device union **and** wall time. ISSREF §9 device
   gates and Windows coordination apply; record reference functions and new work.
3. **Tails and fidelity throughout.** Rank worst flips and >16⅔/33⅓/50/100 ms
   counts, consecutive misses, cold vs warm, capture overlap, new pipelines, bind
   drains, waits, P-state and load. Averages cannot clear a recurring stall. Compare
   matched in-process intro face, pier, turn, boat, moving and new-scene shots for
   hair, glare recovery, white rims, shadows/depth, texture mip/layer, aliasing,
   HUD, transparency, particles and temporal corruption. For a defect, trace one
   matching flip backward from scanout to first bad writer, with bounded target
   dumps, formats, shader IDs and sampled bytes; prove with a minimal device fixture.
   Docs/20 §6's older lighting record is not the current frame. No presenter tint,
   reduced resolution, fast math, omitted passes or synthetic flips. Check ISSREF
   §11 range/targetless/in-wave/depth issues where observed; stop on any GPU hang.

### Proposed grants and gates (after review only)

Lead records exact expanded command, timeout, owned PIDs and release in docs/14
per invocation. Single heavy CPU gate, sequential: targeted regression tests first,
then at milestone (600 s each, GPU/dump opt-ins unset):

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```

Require exit 0 and actual assertions exercised. For changed runner only, separate
1200 s CPU grant for the exact lift build above. Verify build result, new behavior,
manifest/base+patch, SHA-256 host/image/driver before launch and image after, no
stale executable. For changed GPU paths, separate M2 Ultra fixture grants (600 s
each), resolve `$ICD` first to patched, then SDK MoltenVK and KosmicKrisp ICDs;
record driver-specific failures/capabilities, including docs/20 §15 prior failures.

```sh
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val \
  cargo test --locked -p gpu --lib -- --test-threads=1
```

Approved P1 discovery after the Python gate above and preflight (one M2 Ultra
grant, 720 s + 60 s harness cleanup, harness and its player only):

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-exit \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-exit \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1
```

Later proposals replace scenario/label/seconds with `flmac-traverse` /
`flmac-trace` / `960`, add `--env PSXRS_DIAG_PASSES=1 --env PSXRS_DIAG_RETIRES=1`;
on confirmed legs add these owned profiler PIDs to the diagnostic
grant only (30 s bounds each, unique absolute `$OUT` under ignored build, `$PID`
verified player). If needed isolate `--env PSXRS_DIAG_DISPATCH_TIMES=1` from speed.

```sh
sample "$PID" 3 -file "$OUT.sample.txt"
xcrun xctrace record --template 'Metal System Trace' --attach "$PID" --time-limit 4s --output "$OUT.trace"
```

For speed use that traversal command, 960 s each, labels `flmac-a1`, `flmac-b1`, `flmac-a2`,
`flmac-b2`, verified baseline/candidate release hosts in turn, only the frames env,
same route/cache class/settings and sparse checkpoint schedule. No automatic loop.
Re-align each CSV from its own start and spawn; report n, elapsed FPS, median,
p95/p99/max and misses by leg plus load, CPU, memory trend and anomalies. Require
repeatable improvement beyond control variation on matched legs without correctness,
tail or stability regression; mixed results are inconclusive. Repeat scene entry
and save/reload via normal UI, check for unbounded memory, stale textures or stalls.
Final separate interactive grant (1200 s, player only, physical input with owner):

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  target/release/psxrs-build play "$PWD/target/FirstLight/FirstLight_data"
```

Require owner-observed minutes of real movement at about 60 fps on both workloads,
correct picture, physical keyboard and pad, audible normal-rate audio and clean
shutdown. Silent automation is supporting evidence. For every run check allocation,
lock and load, one agent GPU/window at a time. Stop immediately on hang, loss, reset
or freeze; no automatic retry. Socket `quit` via harness or `nc -U`, check every
owned PID gone and lock released, terminate only a stuck owned PID and report it.
Only the Python gate and single discovery route above are granted.

## P1 discovery — `flmac-exit`, lift, 2026-12-12

* `scripts/scenarios.toml` before `firstlight-turn`: same startup, six wait shots
  (baseline 009 already at the prompt), still pair, two groups of four quarter-second
  right pulses, then LUp, reverse, W, pitch up and turn back partway for another
  LUp. The headings are probes, not a claim of open ground. Keep all shots on sheets.
* Python discovery command above: exit 0, 120 tests in 19.478 s, 4 skipped, two
  unclosed socket ResourceWarnings. Read-only `load_scenarios` / `play_lift.preflight`
  and `play_steps.expand` checks passed: 83 steps, 47 shots, nominal 345.6 s plus
  control/capture time. Asserted eight RRight pulses and hold/stop ordering. LUp and W
  aim for +1/4/8/10 s within 12 s and +14 s after release; last LUp +1/5/9/14 s.
* Host, manifest image and patched dylib SHA-256 match **Built** above; patch path
  confirmed. Before launch no other psxrs play/build or `build/gpu.lock` seen;
  load averages 1.36/1.89/2.39, WindowServer, OpenCode and Terminal active. Mac
  allocation is by lead (scripts/play_gpu.py has no Mac conflict detection).
* Exact 720 + 60 s discovery command above, `build/play/20261212-181157-flmac-exit`:
  harness PID 56326, player 56327 (verified PPID and test-run path); driver log
  confirms psxrs MoltenVK 1.4.2 concurrent dispatch and chain render.

### Discovery result — camera confirmed, tutorial exit not demonstrated

`report.md`: **failed**, harness exit 1 after 372.3 s, 83/83 steps, 47/47 shots,
58 input events, 8990 frames. Player accepted socket `quit` at front 372.00 s,
shell closed 372.01, exit 0. `ps -p 56326,56327` empty after harness exit; no
`build/gpu.lock` seen. Image hash unchanged. No retry. Event-driven log/metrics
watch and post-run review found no hang, reset or device loss. Harness load 6–31%
(19–31% from sweep); Windows App, WindowServer and Chrome active during turn.

* All four sheets reviewed. 006 dark, 007–008 cinematic, 009–013 flashlight prompt.
  **First** RRight at harness 285.81 s already removes text by 014 (287 s);
  glare moves off the **left** edge, not into the reticle. 014 shows open boards.
  015–018 instead center the cabinet; 019–023 rotate toward the end of the dock.
  The first travel probe thus faces boards toward the red buoy, not a confirmed
  route inland. No new instruction or objective completion observed.
* `steps.jsonl` confirms LUp y=0 at 302.26, LDown y=255 at 318.59, W at 325.55
  (front key 0x57 down/up 325.47/337.47), LUp again at 356.12. First LUp
  024–027 replies +1.44/4.91/9.38/11.85 s, 028 +16.33; W 031–034
  +1.44/4.95/9.41/11.85, 035 +16.34. Reverse 029 during, 030 after. 023→024
  reframes vertically; no sustained parallax or reversal. On `sheet-3.png`
  (480×270 cells without title), the red buoy spans x=364–394 with top y=81
  in **every** shot 025–035 (red >65 and >2× each other channel in x=340:420,
  y=40:130). Light changes, posts and crate stay put. 036–042 tilt and pan to
  a city backdrop; 043 faces the cabinet, 044–046 during and 047 after LUp
  still show it against the same boat and skyline. No minimap travel established.
  Front replies alone don't establish what guest pad reads returned.
* 14 restart warnings (`player.out.txt:373–378,382–388,390`) are the reported
  runtime faults. No unavailable capture this time; longest whole-run interval
  810.884 ms, no baseline-scale compile stall. **New logging evidence for Windows:**
  `game/lift-run.log` is **zero bytes** after exit even though `player.out.txt`
  ends with the identical baseline `DONE 1 ... 7fff000000000048 140a6a6a0 3`.
  `crates/build/src/cli/play/run.rs:56,96` writes an opening then rewrites the file
  on the worker. Check truncate/write vs process teardown and worker join ordering;
  absence of a reported halt is not proof of clean guest shutdown.

`frames.csv` origin +1.376986 s, whole intervals within harness ranges, nearest
rank, captures included. **View/input costs only**, no gameplay FPS claim.

| View or hold (s) | n | FPS | median/p95/p99 ms |
|---|---:|---:|---|
| Prompt 221–285.81 | 1646 | 25.41 | 39.13 / 41.30 / 44.63 |
| Sweep 285.81–302.26 | 434 | 26.40 | 38.65 / 43.40 / 45.86 |
| LUp 302.26–314.26 | 255 | 21.38 | 47.51 / 51.89 / 58.39 |
| LDown 318.59–322.59 | 83 | 20.89 | 48.21 / 52.29 / 61.84 |
| W 325.55–337.55 | 248 | 20.71 | 48.70 / 52.36 / 60.48 |
| Tilt/return 341.89–356.12 | 229 | 16.14 | 51.39 / 86.14 / 93.31 |
| City-facing LUp 356.12–368.12 | 143 | 12.07 | 82.67 / 87.35 / 89.03 |

Return hitch 350.867 s: 320.476 ms, 240.289 pipelines_ms. Last two 10 s progress
windows (ending ~361.90/371.92 s; 242 flips, include turn tail and stops):
3876 draws, 42.10 queue submits, 34.25 ms covered, 48.15 idle, 40.18 idle before
full, 42.78 looks ms per flip, state 6.8/6.7. This is a reproducible **candidate**
for heavy-view diagnosis; capture and load confound comparisons. Neither budget fits.

### P1 follow-up — `flmac-aim` approved by lead (docs/14)

Add `flmac-aim` before `firstlight-turn`, same verified lift and intro. 013 shows
the light above-left; 014 shows right turns away. Try small RLeft then RUp pulses
(0.08–0.12 s), pause with reticle on the light, bracket it in both axes with
shots and 3 s dwell, record the actual prompt. Then turn toward 014's open boards,
test LUp/W with earlier mid-hold shots and reverse. If still locked with a centered
target, request guest pad sampling before more blind routes. CPU: same 600 s Python
gate and expansion/preflight. One M2 Ultra lift grant, harness and child only,
720 s + 60 s cleanup, same safety and exit rules:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-aim \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-aim \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1
```

* Python gate exit 0: 120 tests, 4 skipped in 19.648 s, same two socket warnings.
  Read-only expansion and preflight passed: 77 steps, 45 shots, 374 s nominal.
  Checked 100 ms pulses settle before shots and ≥3 s dwell follows each grid shot;
  LUp and W shots at nominal +1/4/7/13 s around 12 s holds, reverse at +2/6 s.
  Host, patched CUSA00575 manifest/image and driver hashes match the baseline.
  No conflicting game/build or lock seen. Load averages 1.55/3.04/2.99,
  WindowServer, Terminal, Chrome, Windows App and OpenCode active.
* `build/play/20261212-182203-flmac-aim`: exact approved command above,
  PID 56624 harness, 56625 lift player (PPID/path checked).

### Aim result — dwell missed center; no demonstrated travel

`report.md`: harness **failed** (1), 401.1 s, 77/77 steps, 45 captures, 59 input
events, 9546 frames. Player socket quit and shell close at front 400.80 s, exit 0;
both PIDs gone (`ps -p 56624,56625` empty), no `build/gpu.lock`, image hash unchanged.
One run only. Patched MoltenVK 1.4.2 confirmed, concurrent dispatch and chain render.
Harness load 6–26% (23–26% during aim and holds), WindowServer, Chrome, Terminal,
Windows App active. No hang, loss, reset or capture miss observed. Same 14 restart
warnings (`player.out.txt:373–378,382–388,390`), no other reported runtime fault.
Unlike either prior ending, `game/lift-run.log` contains identity and silent audio
only, and `player.out.txt` ends in bind drains with **no DONE**. Guest shutdown
unverified; share this third ending with the shutdown owner.

All four in-process sheets reviewed. 009–013: “USE RIGHT STICK [R] TO LOOK AT THE
FLASHLIGHT”. Text gone by 014 after first RLeft; no subsequent instruction visible.
014–032 do move the camera. The closest sampled glare is **still above-left**:
in 480×270 cells excluding headers, centroid of pixels with all channels >249 in
x=[0,300), y=[0,130) goes from (74,42) at 013 to (144,50) at 026 and (165,55)
at 027, versus reticle ~(240,103). 026/027 requests at 326.47/329.98 s span a
3.51 s dwell. 028 moves back up and left; 031/032 at 343.20/349.76 s show no
new prompt. Glare centroid is a guide, not a hit test. No evidence of centered
dwell or a completed tutorial; prompt removal alone again fails.

033–034 turn toward open boards. 035–038 LUp, 039–040 reverse, 041–045 W and
neutral show a small camera adjustment but the same cabinet, posts, boat and light
bearer, no sustained parallax, minimap travel or reversal. `steps.jsonl` accepts
left y=0/255; LUp replies +1.48/4.94/8.42/14.91 s, W +1.43/4.90/8.33/14.84 s;
front 0x57 down/up at 380.47/392.48. Both holds sampled before and after release.

`frames.csv` +1.396644 s to spawn; whole intervals, nearest rank, captures included.
These are view costs. No interval >100 ms in these cuts.

| View or hold (s) | n | FPS | median/p95/p99 ms |
|---|---:|---:|---|
| Prompt 221–285.98 | 1638 | 25.24 | 39.46 / 41.41 / 46.85 |
| Aim 285.98–350.20 | 1464 | 22.81 | 40.66 / 59.89 / 63.30 |
| Turn 350.20–358.69 | 194 | 22.90 | 43.48 / 48.02 / 52.82 |
| LUp 358.69–370.69 | 172 | 14.39 | 70.56 / 76.39 / 79.26 |
| LDown 373.60–377.60 | 55 | 14.09 | 70.57 / 75.82 / 76.78 |
| W 380.56–392.56 | 161 | 13.58 | 73.32 / 76.98 / 80.09 |

Last three progress buckets (~361.93–391.98 s including stops), 415 flips:
3487 draws, 41.28 queue submits, 31.51 ms covered, 40.71 idle (29.94 before full),
35.75 looks ms per flip, state 7.8–8.0. This expensive view is not moving gameplay.

### Guest-visible pad trace — approved with `flmac-center`, docs/14

* Coordinate shared `crates/os/src/pad/port.rs::{read,read_state}`, new sibling
  `pad/read_trace.rs` registered in `crates/os/src/pad.rs`, and tests in
  `crates/os/tests/pad_axes_queries.rs`. Proposed `PSXRS_DIAG_PAD_READS=1`, off by
  default. At each successful `args.write_memory` observe the **same** 120-byte
  buffer, including each history entry; no second sample, drain or guest write.
  Use `pad/data.rs` layout: buttons 0–3, LX/LY/RX/RY 4–7, triggers 8–9, connected
  76, sample µs 80–87. Record API, handle, requested/returned count, sample index,
  error paths separately, and host monotonic read time aligned to control events.
  `PadInput::change` stamps changes; `drain` can repeat `now`, so identical sample
  times alone do not mean no polls. Emit transitions and one-second count/last-state
  summaries with bounded output and a drop count. Never label a failed write delivered.
* Test neutral → held → repeated read → release and ordered multiple changes for
  both NIDs, bad pointer, diagnostic off/on byte and return parity. Compare with
  `crates/build/src/cli/tests/pad_route.rs`. Expect LY 128→0→128 for LUp/W,
  128→255→128 reverse; verify short aim pulses actually reach reads. If missing,
  follow `crates/front/src/services/platform/macos/presses.rs::app_key` →
  `crates/build/src/cli/play/run/host.rs::axes_changed` → `cli/pad_route.rs::axes`
  → `PadInput::set_axes`/history. If delivered, test the tutorial gate first.
* Request host-only rebuild after coordination, same image, then one separately
  granted `flmac-center` lift route with trace. Extend left/up beyond 027 instead
  of reversing there. Prefer bounded `scripts/play_watch.py` operator pulses after
  inspecting in-process shots (requires explicit command-file scope), or predeclare
  a wider timed sweep. Require two shots ≥3 s apart with source at reticle and
  capture any new instruction before scoring motion.

Lead review: coordinate only the four OS files above, this report and the new
scenario before `firstlight-turn`. Trace successful writes only. Use per-port
state under the existing lock, record process µs for sample/read age and Unix ms
for alignment. Bound noisy transitions and total output. Check on/off in separate
test processes with private environments. The route starts with a larger left/up
scan and timed LUp/reverse/W, then a timed lower sweep and another LUp.

### `flmac-center` gates — 2026-12-12, `macos` 371d4c8d + wave changes

The port checks the env once at registration. `read_trace.rs` uses the actual buffer
after `write_memory` succeeds, under the existing port lock. `calls` counts first
successful writes, `writes` all landed entries; `index` zero-based, `batch` selected
length, **not** a promised return if a subsequent write fails. State reads show
requested/batch 1. No additional samples or guest reads. Per API: control changes
and first write each process second, at most 32 lines/s, cumulative skipped changes;
4096 lines/port total with limit marker. Off: no trace allocation, clock or formatting
in the read path. No error-path logging in this successful-write-only grant.

Sequential CPU gates (600 s each, PID captured before exec, exit 0 unless noted):

| Command | PID | Result |
|---|---:|---|
| `cargo test --locked -p os --test pad_axes_queries` | 56738 | 3 passed; child-private env on/off: held, history, release, bad handle/count and failed write |
| `cargo test --locked -p os` | 56788 | 552 passed, 0 failed/ignored; includes rate bound and held-state rollover |
| `cargo fmt --all --check` | 57406 | clean |
| `cargo clippy --locked -p os --all-targets -- -D warnings` | 57417 | clean |
| `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'` | 57613 → 57639 | exit 1: `test_lift_scenarios_are_timed_sequences_without_pixel_reading` excludes `watch`. Replaced with timed correction, no operator file. Rerun 120 tests, 4 skipped, same socket warnings, exit 0 |
| `cargo build --release --locked -p cli --bin psxrs-build` | 57666 | 16.28 s, binary contains switch and trace prefix |

Patched CUSA00575 lift image and driver hashes unchanged, ICD SHA-256
`ca22418e4c2f7b4458f6181461fe057c7a88e558f2615b50fa89a5f7bb473fd8`; new host
`20f7f2d763e11c2d3f207ca0e2013cb65d9e221c750d804f6c2e109adde729a8`.
Preflight, expanded pulse/dwell and hold/stop assertions passed: 83 steps, 48 shots,
389.2 s nominal. Single M2 Ultra lift grant, 720 + 60 s cleanup:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-center \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-center \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

`build/play/20261212-183708-flmac-center`: harness 57700, lift player 57701
(verified PPID and path). Pre-launch no conflicting player/build or GPU lock,
load averages 3.69/4.68/4.00, Chrome, WindowServer and Terminal active. Patched
1.4.2 concurrent dispatch and chain render verified. First `scePadReadState`
reports connected, neutral, sample_us 0, read_us 1310836.

### Center result — first confirmed pier travel on this host

`report.md`: **failed**, harness 57700 exit 1, 418.9 s, 83/83 steps, 48/48
captures, 65 input events, 9276 frames. 14 restart warnings (`player.out.txt`
374–379, 383–389, 392); no other reported runtime fault or capture miss.
`game/lift-run.log` opening and silent audio only, no `DONE` in player output,
so guest shutdown still unverified. Socket quit front 418.29 s, shell closed
418.30, player 57701 exit 0, both PIDs checked gone, no GPU lock present, image
hash unchanged. Event-driven safety watch and log review found no hang, loss or
reset. No retry. Load 8–29% (27–29% during travel and subsequent holds).

**Visual evidence** (all four in-process sheets and full frames 019/034):

1. 009–012 flashlight prompt. 013–019 turn left/up. 019 at 305.34 s request
   still shows the light above-left of the reticle; during the neutral dwell
   the beam lowers by 020 at 308.85, before the next input. 021 reveals the
   person holding it. 023–030 explicitly say “USE LEFT STICK [L] TO MOVE”.
   The game accepted the look; exact pixel centering is not established or
   needed to infer the transition. Preserve this sequence including the dwell.
2. 030→031→032→033 on LUp: pass the near person on the left, approach the lit
   booth and utility cabinet, then pass them toward the second light. The boards,
   posts and minimap move relative to the player, not just the view angle. By
   034 after release a different stretch of pier, lamp and blue float are ahead.
   Full 034 reads **“PRESS AND HOLD ○ TO RUN AT LIGHT SPEED”**. This establishes
   a short controlled walk and progression, not exit from all tutorial gates.
3. 035–040 reverse and W, 041–045 right-stick adjustment, 046–048 LUp: the Circle
   instruction persists. Camera and animation change, no further sustained travel
   or reversal established. No Circle was requested at this stage.

**Guest evidence.** 473 trace lines, only `scePadReadState`, connected throughout,
last counters 9276 calls/writes, no skipped changes or limit. Match `unix_ms/1000`
minus `result.json.spawned_unix` 1797118628.212842 to `steps.jsonl` (rounded
command replies); delay = (`read_us` − `sample_us`)/1000 on the first held write.
Every one of 21 stick/key commands after 012 has its own guest edge and neutral
return. Even 100 ms pulses can span just one poll. The 304.58 s RUp~0.12 was
delivered 304.591–304.748, three writes, before the light changed. Counts below
are the difference in cumulative calls between the two edges, not printed lines.

| Control (s) | guest left | first write → neutral (s) | delay ms | held writes |
|---|---|---|---:|---:|
| LUp 346.47 | 128,0 | 346.489 → 358.506 | 19.29 | 171 |
| LDown 361.62 | 128,255 | 361.638 → 365.699 | 16.51 | 48 |
| W 368.58 | 128,0 | 368.595 → 380.599 | 12.12 | 145 |
| LUp 405.24 | 128,0 | 405.305 → 415.298 | 67.56 | 130 |

Each returned to 128,128; right stick neutral throughout those holds. W was down
at front 368.21 and up 380.22. This rejects missing host delivery for these holds;
it does not show how the title handled each sample. No input remapping indicated.

`frames.csv` shift +1.681158 s, whole intervals, nearest rank, shots included:

| Cut (s) | n | FPS | median/p95/p99 ms |
|---|---:|---:|---|
| Prompt 221–282.67 | 1579 | 25.61 | 38.88 / 40.81 / 45.15 |
| Aim/transition 282.67–346.47 | 1055 | 16.56 | 57.08 / 76.84 / 79.44 |
| First LUp command 346.47–358.47 | 170 | 14.23 | 69.86 / 76.06 / 79.74 |
| Movement bracket 031 reply–033 request 347.98–354.58 | 94 | 14.40 | 69.22 / 75.81 / 76.98 |
| W under Circle prompt 368.58–380.58 | 144 | 12.08 | 83.11 / 87.46 / 91.95 |
| Final LUp 405.24–415.24 | 129 | 13.01 | 77.10 / 79.40 / 82.37 |

No >100 ms intervals in these cuts. The two 10 s buckets ending ~372.28/382.32 s
are **Circle-prompt**, not walking: 241 flips, 3733 draws, 43.10 queue submits,
37.14 ms covered, 45.92 idle, 36.80 before full, 39.12 looks ms per flip. No
unmixed 10 s bucket fits the short confirmed movement bracket.

### `flmac-speed` — approved, `macos` 5dca7741

Add one timed scenario before `firstlight-turn`. Replay `flmac-center` through
034 including the first 12 s LUp. Replace the reverse with `press Circle+LUp~12 ; 1`,
shots at nominal +1/4/7 and after release, then a neutral and W leg to check free
movement. Verify button bit `0x2000` with LY=0 then both neutral, light-speed
effects, successive landmarks and the actual next objective; reject scoring if
the look or Circle checkpoint is absent. Same host and image, no rebuild. Request
the same 600 s Python gate, then the exact center command above with scenario
and label both `flmac-speed`, one M2 Ultra lift run 720 + 60 s, harness and player
only, same safety and cleanup. Score only capture-bracketed active movement.
`front/src/services/control/press.rs` parses each `+` word as an axis or button
before applying any; `services/tests/press.rs` covers Cross+LUp with one timed
release. Circle uses the same grammar (30 s maximum). Check actual combination
and neutral writes. Follow the first hold with W, longer runs with checkpoints,
a steering leg and a final keyboard leg. No new code or build needed.

2026-12-12 CPU 600 s: `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'`,
PID 58385 exit 0 (120 tests, 4 skipped in 19.768 s, two socket ResourceWarnings).
Lift preflight/expansion passed: first 62 expanded steps identical through shot
034, all holds within 30 s, mid-hold and post-release order asserted. 105 steps,
70 shots, nominal 493.8 s. Host, image, manifest output, patched driver and ICD
hashes match center; no conflicting psxrs workload or lock seen. WindowServer,
Terminal and Chrome active, load averages 4.31/4.34/4.13.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-speed \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-speed \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

`build/play/20261212-184853-flmac-speed`, harness 58450, player 58451 (PPID
and path verified). Patched MoltenVK 1.4.2 concurrent dispatch and chain render;
trace active, initial state neutral and connected.

### Speed result — first Circle dispatch blocked by gfx7 SMRD

**Failed**. `report.md`: 63/105 steps, 34/70 captures, 396.9 s. Harness 58450
exit 1; socket quit front 396.51 s, player 58451 exit 0. Both PIDs checked gone,
no GPU lock, image hash unchanged. One launch; no relaunch. Harness load 9–31%
(30–31% during walk), Metal compiler service and biomesyncd busy near Circle.

* Reviewed sheets 1–3 and full 034: flashlight prompt 009–012, beam drops at 020,
  left-stick instruction 023–030, pass the person, booth and cabinet 031–033,
  “PRESS AND HOLD ○ TO RUN AT LIGHT SPEED” 034. First LUp written at harness
  345.844 s and neutral at 357.817 (169 held writes). **Only scored movement:**
  031 reply to 033 request, 347.24–353.77 s, `frames.csv` shift +1.378184 s,
  whole intervals, captures included. 93 flips, **14.40 FPS**, nearest-rank
  median/p95/p99 70.74/75.29/77.08 ms (center: 14.40 FPS, 94 flips). No clean
  10 s GPU bucket fits. No light-speed or follow-on FPS can be inferred.
* `steps.jsonl:1607`: `pressed Circle+left stick y 0` at 360.75. In
  `player.out.txt:2110,2161,2168`, `scePadReadState` writes 8605–8607 all show
  `buttons=0x2000 left=128,0 right=128,128 connected=1`, skipped 0. First write
  360.759 s (unix_ms/1000 − 1797119333.476816), 12.642 ms after sample; last
  366.139 s. `game/run.log:1558` timed Circle release at front 372.67;
  `steps.jsonl:1681` cleanup acknowledges both released. **No subsequent guest
  read**, so guest neutral after this combination is unverified.
* Final CSV intervals 5293.262 and 83.260 ms, last ends 366.221 s; front stops
  advancing at frame 8605. Capture 035 reported no retained frame twice. Control
  continued responding during the harness's built-in 30 s capture recovery;
  it stopped at the deadline and quit. No device loss/reset observed. Fourteen
  restart warnings again; opening/silent lines only in lift-run.log, no DONE.
  The capture failure is downstream of stalled rendering, not a movement result.
* First concrete blocker: `player.out.txt:2180,2182,2303`. Lane fallback on
  program `00000000f55227cd`, gfx7 byte **0x1b94**, `s_buffer_load_dwordx4`
  `source Special(255) is not translated`; wave fallback refuses “an SMRD offset
  with no rule”. Draw command buffer 0 at `0x84bf9a640`, PM4 word **1315**
  `DispatchDirect`; 121 `not run:` rows including that packet. No evidence that
  extending the capture deadline would fix this. Also record for shutdown owner:
  the queued error did not promptly end the still-responsive player.

### Next grant proposal — fix SMRD before another traversal

Coordinate shared shader ownership with Windows. `crates/shader/src/formats/scalar.rs`
62–70 uses `fixed` for non-immediate offsets. `formats/operand.rs` leaves 255
special there, whereas `Sources::literal` consumes an extension word and
`formats/mod.rs` derives length from the reader. Hypothesis: gfx7 IMM=0, offset
0xff requires a literal extension. Verify against ISA/reference and actual words;
rule out earlier decode drift and confirm offset units before changing it.
`translate/descriptors.rs`, `translate/gfx10/guest/bounded.rs::scalar_first` and
`wave/emit/smem.rs` distinguish dword constants from byte register offsets.
Do not blindly multiply a literal by four, change all `fixed` operands or skip
the dispatch. Test immediate 255 vs extended 255, SGPR, truncated input, following
instruction alignment, address and bounds on lane and wave paths. No matching raw
program found by filename under `build/`.

Request CPU-only reference/decode work first; sequential 600 s gates:
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --locked -p shader`,
`cargo fmt --all --check`, `cargo clippy --locked -p shader --all-targets -- -D warnings`,
`cargo build --release --locked -p cli --bin psxrs-build`. After the fix and
applicable device fixtures under separate grants, request one M2 Ultra lift
verification, 720 + 60 s, same `flmac-speed` command above with label
`flmac-smrd` and `--env 'PSXRS_DIAG_COMPUTE_DUMP={run}/compute'` added for
offline word verification (`renderer/compute.rs` calls `compute_dump`).
Verify 035 onward, guest release, real traversal, output and faults; no automatic
retry. If raw bytes are necessary before implementation, request the diagnostic
grant separately rather than guess.

### SMRD correction — CPU grant, 2026-12-12

**Evidence before editing.** AMD [Sea Islands ISA 70653, rev 1.3](https://docs.amd.com/v/u/en-US/sea-islands-instruction-set-architecture_0)
§7.1 table 7.1 distinguishes IMM=1 unsigned dwords, SGPR bytes and SQ_SRC_LITERAL
32-bit extension (inline constants not allowed). Units of the extension checked
independently:

* LLVM `llvm/lib/Target/AMDGPU/SMInstructions.td::SMRD_Real_Load_IMM_ci` sets
  bits 8:0 to 0xff, bits 63:32 to offset, only for gfx7 loads (ops 0–4, 8–12).
  `llvm/test/MC/AMDGPU/smrd.s` contrasts `c00083ff` (255) with
  `c00082ff 00000100` (256). `test/CodeGen/AMDGPU/smrd.ll` smrd2 and
  smrd_load_const2 use CI 0x100 for 0x400 bytes. No extra alignment padding.
* `shadPS4-main/src/shader_recompiler/frontend/decode.cpp` decodeInstructionSMRD
  and decodeLiteralConstant, `translate/scalar_memory.cpp` S_LOAD_DWORD and
  S_BUFFER_LOAD_DWORD lines 42–87: use the literal verbatim as a dword index;
  shift SGPR bytes right two. Same translator in `iss_mac_port/port/gpu_v2/shadps4`.
* Observed in `flmac-speed`: decoded opcode, offset, `Special(255)`, not raw
  program bytes. Given a valid boundary, bits 8:0 must be 0xff: IMM=1 would be
  Constant, the base field cannot produce 255. The literal value and destination
  are unknown. Read-only content scan of 151 `.bin` and 152 `.rec` code sections
  (`build/compute`, `build/d2/crec*`, PSXRSCR1 header and user count; no blobs):
  143 distinct byte streams, 14 long enough to include 0x1b94. **Zero** aligned
  words with prefix 0x18, load opcode and bits 8:0=0xff, even before filtering by
  instruction boundaries. These archives cannot establish earlier decode drift.
  No game dump access. Verify surrounding boundaries and branch targets on the
  actual program when available.

Plan: change only the shared gfx7 scalar decoder plus a focused synthetic shader
fixture. Normalize extended offsets to the existing constant dword path for lane
and wave. Keep IMM=1/255, SGPR and non-load encodings distinct. Reject unsupported
byte-address overflow by name, not wraparound. Check width, following instruction,
truncation, table location, buffer indexing and validated SPIR-V on both paths.

### CPU correction and results

`crates/shader/src/formats/scalar.rs::smrd_offset` now reads exactly one
little-endian `Reader::literal()` for IMM=0/0xff on the two load families.
The reader delta sets `Instruction::dwords` to 2; the next instruction starts
at +8, also when the first word is at 4 mod 8 (as 0x1b94 would be). A missing
word is a named `literal constant` error at +4. The non-load, IMM=1 and other
register paths keep their original length. This is gfx7 only (`formats/mod.rs`
`next` gives gfx10 its own decoder). No broad `fixed` change or 249 extension.

`Operand::Constant` already means dwords to `translate/descriptors.rs::table_load`,
`scalar_first` and `wave/image_paths.rs`; `wave/emit/smem.rs` scales it by four
once. No duplicate lowering or emission changes. The encoding holds 32 bits,
but the current wave path uses **32-bit byte offsets**. Refuse a literal whose
last accessed dword exceeds `0x3fffffff` explicitly before conversion or adding
indices. This is an implementation limit, not a claim about hardware overflow.
No title-specific substitution or assumption about the following guest word.

`crates/shader/tests/gfx7_smrd_literal.rs`: synthetic `c28404ff 00000101`
(`s_buffer_load_dwordx4 s[8:11], s[4:7], 257`), **not** bytes recovered from
f55227cd. Exercises immediate 255, literal, register, following `s_endpgm`,
non-load, truncation, last representable x4 span and rejected overflow. Table
descriptor path is dword 257; the lane's last-word reach is 261, wave SPIR-V
contains byte offset 1028. Short and extended 255 yield identical lane IR and
identical wave SPIR-V. Both large modules pass `spirv-val` (Vulkan 1.3).

Sequential grants, each ≤600 s; PIDs recorded via exec:

| Command | PID | Exit / evidence |
|---|---|---|
| `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --locked -p shader --test gfx7_smrd_literal` | 58637 → 58662 → 58703 | 101 before (5/5 failed incl. same lane `Special(255)`; extension decoded as another instruction); after 5 passed, then 6 passed with non-load and emitted-byte checks |
| `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --locked -p shader` | 58711 | 0, 540 passed, 0 failed/ignored |
| `cargo fmt --all --check` | 60347, 60482 | 0 both |
| `cargo clippy --locked -p shader --all-targets -- -D warnings` | 60367 → 60485 | 101 on shared test validator's `panic!`; used the sibling fixtures' test-only lint allowance, then 0 |
| `cargo build --release --locked -p cli --bin psxrs-build` | 60547 | 0 in 16.35 s |

Release host SHA-256 `0c17d360716032fc802a615c25363ef44cc662266afce75752797e407c713a88`;
verified new SMRD range diagnostic and pad trace strings. No game, dump, GPU
or window run. No shader-specific raw code, GPU results or corrected gameplay
claimed. The earlier decoder issue can itself cause **later** drift; it does not
prove alignment up to the failing PC.

### SMRD synthetic fixture approved; verification route not granted

1. Approved test-only scope `crates/gpu/tests/lane_path.rs` and
   `crates/gpu/tests/support/smrd_literal.rs` for
   `smrd_literal_x4_reads_the_last_word`. Reuse that file's `Memory`, `lane`,
   `wave` and distinct output/input V#s. Same synthetic program, 64 lanes:
   set distinct sentinels at wrong-unit offsets and at `INPUT + 1040` (dword
   260); check every output against the last sentinel with 1044 bytes available,
   then zero with only 1040, untouched next word and source preserved. Neither
   an existing short-offset test nor validation alone proves this. CPU first
   `cargo test --locked -p gpu --test lane_path --no-run`, 600 s, opt-ins off.
   Then separate foreground M2 Ultra fixture grants (600 s each, cargo and its
   own test child), one command per `$ICD` in this order:
   `/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json`,
   `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json`,
   `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/libkosmickrisp_icd.json`.

   ```sh
   VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val \
     cargo test --locked -p gpu --test lane_path smrd_literal_x4_reads_the_last_word \
     -- --exact --test-threads=1
   ```

2. Only after fixture review and a new grant, one corrected-host diagnostic
   (M2 Ultra lift, 720 + 60 s, harness and child only, stop on safety event
   or first named command failure, no retry):

   ```sh
   VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
     PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-speed \
     --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
     --exe "$PWD/target/release/psxrs-build" --label flmac-smrd \
     --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
     --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
     --env 'PSXRS_DIAG_COMPUTE_DUMP={run}/compute'
   ```

   Inspect `compute/00000000f55227cd.bin` from entry to 0x1b94, including earlier
   literal lengths and branch destinations, and next word at 0x1b9c if confirmed.
   Check hash identification, dispatch completion, retained shots 035 onward,
   actual movement and guest release separately. If this program is absent, no
   title-specific verdict.

### Synthetic fixture results — 2026-12-12, `macos`, M2 Ultra

Ran item 1 above only, all foreground and sequential, 600 s limit each.
No conflicting workload or lock seen; WindowServer, Terminal, Chrome and
Windows App active. Load averages at exec (1/5/15 minutes), PIDs from exec and
the fixture's own stderr. Root `lane_path.rs` 243 lines, support module 47.

| Gate / selected ICD | Cargo / test PID | Load | Exit and actual count |
|---|---|---|---|
| CPU `--no-run`, opt-ins unset | 60608 / — | 2.20/4.06/4.16 | 0, built only, 6.74 s |
| Patched MoltenVK 1.4.2 | 60639 / 60640 | 2.34/3.95/4.12 | 0, 1 passed, 8 filtered, 0.61 s |
| SDK MoltenVK | 60668 / 60670 | 2.42/3.89/4.09 | 0, 1 passed, 8 filtered, 0.13 s |
| SDK KosmicKrisp | 60686 / 60687 | 2.73/3.91/4.10 | 0, 1 passed, 8 filtered, 1.54 s |

Each device test printed all four post-assertion results, not an opt-in skip.
Fresh memory per dispatch; all 262 source dwords distinct. Both `execute_lane`
and `execute_wave` wrote 64 × `0x5a000104` for the 1044-byte descriptor, then
64 × zero for 1040 bytes despite the same physically present sentinel. After
each dispatch the 65th output word was still `0xcccccccc` and all 262 source
words matched. No driver differences in results; timings are test durations,
not a speed comparison. `ps` confirmed each pair gone before advancing or
releasing, no lock left, no failure, hang, loss, reset or retry. No game run.
Request item 2 above only after review: actual shader alignment, Circle
progression, guest release and gameplay remain unverified on the new host.

### Corrected-host diagnostic — `flmac-smrd`, approved 2026-12-12

Item 2 command above, M2 Ultra lift 720 + 60 s, `build/play/20261212-190855-flmac-smrd`,
harness 60718 and player 60719 (verified parent and test-run path). Preflight
passed, 105 steps including identical 62-step center prefix. Host SHA-256
`0c17d360716032fc802a615c25363ef44cc662266afce75752797e407c713a88`, SMRD diagnostic
and trace switches present. CUSA00575 plus patch; manifest and image `64595a30…`,
driver `4b720b6d…`, ICD `ca22418e…` match full hashes above. Runtime confirms
patched MoltenVK 1.4.2, chain render, concurrent dispatch, neutral initial read.
No conflicting workload or lock seen. Launch load 2.11/3.43/3.89, WindowServer,
Terminal, Chrome and OpenCode active.

**Result: the shader blocker cleared and the route finished; harness failed.**
`report.md`: 105/105 steps, 70/70 captures, 65 input events, 10331 frames in
541.8 s, harness exit 1. Player accepted socket quit front 541.11, shell closed
541.12, player exit 0. `ps -p 60718,60719` empty, no lock present, image hash
rechecked unchanged. Load 8–33% (22–29% after the walk). Single launch, no
control failure, capture miss, `not run`, `gpu-commands` error or safety stop.
Event-driven watch on logs, control and frame progress; long hitches below, no
10 s frame standstill, loss, reset or freeze observed. No relaunch.

#### Title bytes and alignment

281 compute binaries. `compute/00000000f55227cd.bin` 9824 bytes, SHA-256
`68e06eb27278a602b187df790f27897430959b73a8b303852ddcd36316de6fa7`,
group [64,1,1], resources 0x9e. Little-endian words, offsets in bytes:

| At | Word | Interpretation |
|---|---|---|
| 1b8c | c0800d28 | s_load_dwordx4 s[0:3], s[12:13], immediate 0x28 |
| 1b90 | bf8c007f | s_waitcnt |
| 1b94 | c28000ff | s_buffer_load_dwordx4 s[0:3], s[0:3], IMM=0, selector 255 |
| 1b98 | 00000108 | literal **264 dwords**; reads dwords 264–267, bytes 0x420–0x42f |
| 1b9c | bf8c007f | s_waitcnt |
| 1ba0 | d01c006a 00000711 | next two-word vector instruction |

Read-only raw-word length walk from byte zero (class prefixes, short scalar/vector
literal/tag selectors, MADMK/AK and two-word encodings, load-only SMRD extension).
Before 1b94: 759 one-word and 503 two-word instructions, **no earlier SMRD
extension**. Only 1b94 takes this form. 1803 instructions total (1150 short,
653 long), `s_endpgm` 265c, exactly 2660 bytes hex. All 33 direct SOPP branch
targets (10 branches before 1b94; PC+4+4×signed16) land on starts, none on
1b98; notably 157c→1b8c enters the descriptor load, 1bb0→1c90 exits past it.
Strong evidence against earlier length drift, not a dynamic branch trace. Actual
V# overlaps the destination, unlike the synthetic fixture. No refusal for this
hash, and subsequent frames, reads and objectives advanced. The dump is taken
before dispatch; it alone is not proof of each output value.

#### Guest sequence and captures

564 `scePadReadState` trace rows, no skipped changes or limit. `unix_ms/1000`
minus spawn 1797120535.282326. Each row below ends at the next neutral write
(buttons 0, both sticks 128,128). Held count = cumulative call delta. All
Circle holds have `0x2000`, other legs 0, right neutral.

| Action | Left | Write → neutral (s) | Held writes |
|---|---|---|---:|
| LUp | 128,0 | 346.213–358.192 | 166 |
| Circle+LUp | 128,0 | 361.252–373.521 | 18 |
| W | 128,0 | 385.283–402.074 | 69 |
| Circle+LUp | 128,0 | 406.470–434.405 | 297 |
| Circle+LUp | 128,0 | 438.365–466.379 | 370 |
| Circle+diagonal | 70,0 | 469.985–481.985 | 183 |
| Circle+LUp | 128,0 | 484.810–512.809 | 354 |
| W | 128,0 | 518.021–534.035 | 236 |

All six sheets reviewed. 009–012 prompt, 020 beam lowered, 023–030 movement
instruction, 031–033 booth walk, 034 Circle instruction. **035 retained**, 036
neon trail and “ESCAPE COPS”; 037 identical PNG and same pre-shot frame 8439
as 036, so not a second displacement sample. 038–042 advance past the officer,
boxes, boat and shed; W shows the character running. 043–046 healing warning,
neon movement toward green boat and water. 047 dark then 048 back by the shed;
050 atop the shed, 051 black then 052 back by boxes. 053–055 stuck near a bin.
057–060 move from dock to boat/roof then 061 splash, 062 dock again. 063–065
another edge/return. 066–068 W approaches the shed then the edge; 069–070
back on the pier. Repeated apparent resets, not continuous city progression.
Persistent glare/bright hair and dark transitions need review; no claim that
each black frame is a rendering fault or that the scene is faithful.

#### Timing and faults

`frames.csv` shift +2.052674 s; whole intervals, nearest rank, captures included.
Short moving samples only (first shot reply to last request); no stationary,
reset or cutscene score. Not a speed A/B.

| Movement | Seconds | n | FPS | median / p95 / p99 ms |
|---|---|---:|---:|---|
| 031–033 booth | 347.63–354.17 | 90 | 13.92 | 72.20 / 76.28 / 81.41 |
| 044–046 toward boat | 407.77–418.59 | 63 | 6.00 | 96.31 / 357.80 / 2172.92 |
| 062–063 dock to shed | 498.31–503.39 | 67 | 13.41 | 72.47 / 80.26 / 157.73 |
| 066–067 keyboard to shed | 519.49–524.58 | 66 | 13.14 | 75.73 / 84.19 / 87.44 |

Cold transition cost matters: the first Circle write→neutral contains 17 complete
intervals totaling 11.725 s (6 >100 ms); the following W contains 68 totaling
15.056 s (9 >100 ms). These include 7.723 and 5.335 s hitches respectively;
using only whole intervals inside 035–037 or 040–042 would discard those tails.
The 044–046 bracket includes 18 >100 ms and also crosses an 876 ms interval at
its start. `player.out.txt:370` module store `modules-dbacdfa94084e0d6` read
**zero** modules, queued zero pipelines. From 361.25–405.99 s, 152 “wave pipeline
created at its dispatch” lines sum to 29.928 s. 40 creations totaling 6.825 s end
within the 7.723 s flip, 15 totaling 6.977 s in the 7.407 s flip ending 381.105.
This implicates `platform/wave_bank.rs::take` cold creation, not proof of exclusive
time. Even without creation, the mixed late bucket ending ~530.94 s (130 flips,
includes the edge) has ~32.1 ms device spans, 44.7 idle, 34.1 idle before full,
~3341 draws/flip, state 6.7. Neither budget fits.

14 primitive restart warnings and `game/lift-run.log:3` “lift guest halted (exit 1)”
remain. `player.out.txt:7079` DONE 1, unsupported fields zero. Lane fallbacks
`a8b68717` (binary64) and `c73c37c1` (lane mask vs integer) at 732/6086;
neither stopped play. No clean guest-exit claim.

### `flmac-escape` — approved, `macos` f43ebf4a

Correction from full-size `flmac-smrd` 041/043: objective **ESCAPE DOCKS**, not
“ESCAPE COPS” as read on the reduced sheet above. The officer, blue cooler and
shed mark the first gap. The minimap in 043 suggests a left bend near the green
boat; a turn there is a hypothesis, not a known route. Use brief steering and
separate timed legs. A warm cache may change distance per second.

Scenario and wave doc only, `flmac-escape` before `firstlight-turn`.
Preserve through 034. Use short Circle+LUp bursts, release before the shed and
steer slightly left **before** contact, straighten down the boards between the
bin and shed, then checkpoint every 2–3 s through the next bend and objective.
Avoid long blind holds past the water. Record warm-store boot counts, cold creates,
guest edges, route continuity, cut-crossing stalls and active-only distributions.
If the store queues zero again, investigate persistence/worker drain before
attributing improvement to warming. No new build. CPU 600 s:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'`.
Then one M2 Ultra lift grant, 720 + 60 s, harness and player only, same stop rules:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-escape \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-escape \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

Python gate PID 63646 exit 0, 120 tests, 4 skipped, 19.731 s, two prior socket
ResourceWarnings. Preflight and timing checks passed: identical first 62 steps,
133 total, 88 shots, 445 s nominal, all holds ≤30 s and no scheduled overlap.
Host `0c17d360…`, patched CUSA00575 image `64595a30…`, driver `4b720b6d…`, ICD
`ca22418e…` match full hashes above. No conflicting workload or lock; launch
load 4.41/8.21/6.64, WindowServer, Chrome, Terminal and Windows App active.
`build/play/20261212-192629-flmac-escape`: harness 63683, player 63684 (parent
and path verified); patched 1.4.2 concurrent dispatch and chain render confirmed.

### Escape result — warm cache, travel up to the canoe rack

**Failed report**, 133/133 steps, 88/88 captures, 88 input events, 10116 frames
in 492.2 s. Harness exit 1; front 491.78 socket quit, shell closed 491.79,
player exit 0. Both PIDs confirmed gone, no lock left, image SHA-256 unchanged
after. Single launch, load 8–26% (18–26% from first walk onward). Event-driven
monitor saw no command failure, hang, device loss, reset or freeze. No retry.
14 restart warnings, `game/lift-run.log:3` guest halted exit 1, `player.out.txt:2785`
DONE 1 with zero unsupported fields. Same two lane fallbacks at 437/2159 as
`flmac-smrd`, neither fatal. No missing captures or SMRD refusal.

**Control vs progression.** All eight sheets reviewed. 009–012 flashlight,
016 beam lowers, 019–030 move prompt. 031–034 repeat booth walk to Circle.
035–037 neon past the officer and toward the gap; left bias takes the player
past the shed but into the cooler (038–040). 041–043 burst reaches water by
the green **canoe rack**. 044–046 left turn takes a narrow finger pier, not
the ramp. 047 dark, 048 back at the officer. 049–052 W then passes the officer,
boxes, shed, cooler and red bin; 053 reaches the rack again. Full-size 053
shows water directly ahead, connected boards **right** of the piling past
the net bin to the yellow cart; the red ramp is across the water to the left.
054–063 repeated forward holds leave the player at the edge despite neon effects.
064–065 dark/return. 066–070 reach the rack again; 071–079 blocked, 080–082
another return. 082–084 W approaches the shed, 085–088 blocked. “ESCAPE DOCKS”
remains. Repeatable short travel, not sustained escape or city gameplay.

`steps.jsonl` vs `pad-read` Unix ms minus spawn 1797121589.971567: 555 trace
rows, connected, zero skipped, 10109 calls at last summary. All 18 control
intervals from the booth walk on have guest onset and return to neutral. First
Circle+LUp (`0x2000`, left 128,0) 361.080–364.246 s, 31 writes; bias 102,0
365.600–367.542, 22 writes; W 368.596–373.573, 58 writes. Second burst
375.205–379.219, 40 writes. W after return 393.106–403.083, 126 writes. Even
the two stationary bursts starting 405.328 and 415.164 delivered 91 and 90
writes. Later steering reached 166,0 and 89,0. Do not infer travel from input.

**Active samples only.** `frames.csv` +1.462433 s, first reply through last
request, whole intervals incl. intervening captures, nearest rank. 035–037
includes release/coasting between inputs. Stop cuts before visible blocking;
no scoring fades, resets, stationary bursts, or whole scenario.

| Movement | Seconds | n | FPS | median/p95/p99 ms | >100 ms |
|---|---|---:|---:|---|---:|
| 031–033 booth | 347.48–354.03 | 94 | 14.47 | 68.67 / 73.75 / 76.35 | 0 |
| 035–037 first burst and bias | 362.52–366.55 | 39 | 10.11 | 86.14 / 203.21 / 225.26 | 5 |
| 041–042 toward rack | 376.31–378.12 | 18 | 10.14 | 95.20 / 122.50 / 122.50 | 5 |
| 049–052 W past shed | 394.46–401.39 | 87 | 12.69 | 77.03 / 91.51 / 170.26 | 2 |
| 068–069 neon past boxes | 440.58–442.62 | 22 | 11.07 | 91.03 / 99.28 / 102.85 | 1 |
| 082–084 W to shed | 474.17–478.67 | 62 | 13.88 | 70.80 / 78.87 / 88.13 | 0 |

**Persistence verified.** Same `modules-dbacdfa94084e0d6`. Boot line 391:
3831 modules read, 896 pipelines and 286 wave pipelines queued in 820 ms;
prior `flmac-smrd` line 370: 0/0/0. Queued is not proof every pipeline was
built or consumed: no end-of-run bank totals. Count and sum `in the frame`
lines by completion stamp in `player.out.txt` (elapsed wall, not exclusive).

| Diagnostic | `flmac-smrd` cold | `flmac-escape` warm |
|---|---:|---:|
| Module translations, whole run | 3831 / 2141.3 ms | 12 / 12.0 ms |
| Wave creates at dispatch, whole run | 287 / 38702.7 ms | 13 / 891.1 ms |
| Wave creates ending 361.25–405.99 s | 152 / 29927.8 ms | 12 / 889.9 ms |
| Whole-run intervals >1 s / worst | 11 / 7722.5 ms | 0 / 858.8 ms |

Only one warm dispatch create before 361 s (16.98, 1.2 ms); all remaining
creates at 383.50–386.79 during the left turn. None during the 049–052 walk.
Worst interval after 361 s 363.0 ms at 433.62, outside that cluster. Cache
reuse removed the observed multi-second tail on this run; changed inputs,
load and absence of the compute dump preclude a controlled speed comparison.

### Next bottleneck and proposal (not granted)

Closest progress bucket around W (392.22–402.25 s, **mixed** onset and hold,
not an FPS score): 130 flips, 453047 draws, 4162818 tracker looks by delta
(9.19 per draw, all callers). Per flip: `Phase::Looks` 39.0 ms, binds 11.5,
programs 22.0, reads 25.0, 44.1 queue calls, 34.0 covered, 42.8 idle including
33.4 before full, mean state 7.8. Earlier 362.02–372.06 mixed approach:
108 flips, 3832 draws/flip, 44.6 ms looks, 36.9 covered and 55.7 idle
(41.8 before full). 049–052 itself averages 13.85 ms `read_looks_ms` and
7.12 ms descriptor reads per flip; 035–037 20.18 and 10.67. These are
overlapping counters: `measured/read_kinds.rs` combines batched, lone and
program looks; full labels identify the next submit, not who stalled it.

**First fix candidate:** Mac single-process draw watch batching. `gpu`'s
`renderer/binds.rs::first_pass` → `draw_looks.rs::look_once` → `look_batch.rs`
already asks once per draw; `executor/deferred.rs::watch_many` orders the
allowed ranges. But `crates/build/src/cli/lift_run/single_process/access.rs`
implements only `watch`, so `crates/os/src/graphics_host.rs:28` loops and
`access/track.rs::watch` retakes the table lock, increments epochs and updates
four counters per valid range, even on `track_clean.rs` hits. Aggregate counts
do **not** isolate batchable calls. Measure ranges/batch, clean hits, lock time
and misses first. Try a one-lock clean fast path within a draw, preserving input
order, per-range stamps and layout/write-generation rechecks. Drop the lock for
the existing slow path on misses; no cross-draw reuse or ordering bypass. Test
against sequential answers for overlapping/disjoint/invalid ranges, CPU fault,
device writes, remap and stale stamps. Reject on any false unchanged answer,
or no matched reduction in look time, full gaps and frame tails. If watch is
small, split `renderer/draw_words.rs::prepare` and `draw_looks.rs::textures`
instead. Even eliminating gaps leaves device work above budget: rank encoder
union in matched movement before choosing a GPU pass to change.

**Request next:** coordinate Mac `single_process/access.rs`, `access/track.rs`,
new `access/track_batch.rs` and focused tracker tests for the CPU-first candidate.
Sequential 600 s gates: `cargo test --locked -p cli --bin psxrs-build single_process::access`
(verify nonzero focused count), `cargo fmt --all --check`,
`cargo clippy --locked -p cli --all-targets -- -D warnings`,
`cargo build --release --locked -p cli --bin psxrs-build`. For route discovery
on the existing warm host **before** changing host hash, request `flmac-ramp`
before `firstlight-turn` and wave doc, same Python gate and `flmac-escape`
command above replacing scenario and label with `flmac-ramp`, one M2 Ultra
lift run 720 + 60 s, harness and player only, same safety rules. Use less left
bias at 036; steer right before the water at 042, take the boards past the
net bin, turn left only beyond the rack toward the red ramp. Require captures
of the cart, ramp, then changed objective. Compare performance only on matched
legs with the same cache class under separate later grants.

### `flmac-ramp` and CPU attribution — approved, `macos` f43ebf4a

First, one existing-host route as above, shorter shed correction and a right
offset toward the connected walkway. Then, only after normal player/harness
cleanup, instrument the Mac tracker in the files above. No optimization. Keep
the default watch operation, ordering, stamps and synchronization. Separate
single from multi-range requests, clean hits and misses, and sample total cost
independently of lock acquisition timing. No game run on the new binary yet.

`flmac-escape` Python gate above PID 63838 exit 0 (120 tests, 4 skipped,
19.371 s; two socket warnings). Preflight passed: 136 steps, 88 shots, identical
first 65 steps, nominal 444.2 s and no scheduled hold overlap. Host/image/driver/ICD
hashes as escape; no conflicting workload or lock. Launch 1.77/3.38/4.76,
WindowServer, Terminal and Chrome active. Exact escape command with scenario
and label `flmac-ramp`, M2 Ultra lift 720+60 s, `build/play/20261212-193953-flmac-ramp`,
harness 63875, player 63876 (PPID/path verified). Patched 1.4.2; 3843 modules read,
901 pipelines and 298 wave pipelines queued in 806 ms.

**Stopped on the first failed command**, not a completed route. At front 429.72
capture 061 returned `no retained game frame` after 3 s. Safety monitor sent
socket quit at 429.73 (`quitting`), shell closed 429.73, player exit 0, harness
exit 1 with normal report/cleanup, no cleanup errors. `ps` confirmed both gone,
lock absent and image unchanged before CPU work. No retry, hang, loss, reset or
freeze observed. 100/136 steps, 60 captures, 9444 frames, 430.5 s, load 8–26%.
14 restart warnings and capture error; no DONE, launch-only lift log. No named
GPU command failure. Four new lane fallbacks (`406fbf28`, `8607c0db`, `ae955b19`,
`6148a7c6`), binding 11 T# type 8 vs compiled Plane/9. 25 wave pipeline creates
sum to 13115.7 ms. Flips ending 383.22/425.39 took 4112.7/5676.7 ms. A 3252.1 ms
dispatch-time creation ended at 429.338 s, overlapping the failed request
426.8–429.8; no further completed flip past 426.012. Check shape specialization
and retained-frame lock timeout separately, not proof the fallback caused failure.

031–034 booth and Circle objective repeated. 035–039 pass the shed and cooler,
040–046 blocked by boxes at the right edge (043 is not proof of the boards).
047–050 left turn and dash over a roof; 051–052 dark/return. 053–055 W to shed,
056 blocked; 057–058 neon over shed, 059 white transition and **060 overhead
view of yellow cart, red ramp and upper pier**. No proof of climbing the ramp
or new objective. `scePadReadState` confirms right bias (151,0) with Circle
375.001–377.492 s and full right at 378.720; no neutral read until 382.953,
across a hitch. Final observed write 9446 at 425.970 still Circle+LUp.

Whole intervals, CSV shift +1.440440 s; only short moving brackets scored:

| Shots | Seconds | n | FPS | median/p95/p99 ms |
|---|---|---:|---:|---|
| 031–033 | 348.90–355.54 | 95 | 14.42 | 69.74 / 76.15 / 78.91 |
| 035–039 | 364.17–372.15 | 87 | 10.99 | 83.33 / 148.47 / 222.68 |
| 053–055 | 404.95–409.48 | 61 | 13.63 | 72.04 / 81.92 / 92.23 |
| 057–058 | 414.86–416.94 | 21 | 10.70 | 87.19 / 92.94 / 240.59 |

### Mac watch attribution — CPU only after ramp cleanup

`crates/build/src/cli/lift_run/single_process/`: `access.rs` forwards a draw's
`watch_many` slice to the tracker, retaining unknown answers when tracking is
off. `access/track.rs` retains one ordered operation per range, including the
original table/arming locks, stamps, updates, counters and invalid-range path.
`access/track_batch.rs` adds **measurement only**. No combined locks, cached
answers across draws or extra lookups. `PSXRS_DIAG_TRACK_BATCH=1` read once
at tracker creation; otherwise no diagnostic allocation, TLS draws, clocks
or reporting. An empty slice returns empty without sampling.

* Per-thread randomly seeded generator selects disjoint cohorts by **call**, not
  range. Each 1/512. One times the ordinary call including result collection,
  without per-range clocks. The other counts clean-cache hits, misses and
  invalid ranges and times table-lock acquisition per valid range. Sampling
  here includes lock acquisition overhead and possible scheduling, not lock
  hold time or pure contention. A back-to-back clock pair per probe estimates
  timer cost. No probe timing enters `total_ns`. Aggregation and output happen
  after the guest operation and outside its locks.
* `watch-sample` rows, one per class per ~1 s window, max 900 windows. `direct`
  = `watch`, `one` = singleton `watch_many`, `multi` = ≥2 ranges supplied to
  `watch_many` after caller filtering. Treat only multi as potentially batchable.
  Use `unix_ms`, `span_us`, sequence and actual sample counts. Sum complete
  windows in each matched leg; exclude incomplete triples. Sampled multi share
  = multi `ranges` / all `ranges`; time share = multi `total_ns` / all
  `total_ns`. Scale by 512 for estimated totals; compare valid probe ranges ×
  512 to deltas of `lift progress track` as a sampling check. `hits` /
  (`hits` + `misses`) describes cache eligibility, **not** unchanged bytes.
  `all_clean` / `probes` gives fully clean call fraction. Report raw
  `lock_ns` / valid probed ranges and `clock_ns` / probes, plus lock cost per
  probe vs ordinary time per call, separately for each class. Do not subtract
  the two sampled totals as though they timed the same calls. These are estimates;
  no production cost or speed improvement claimed.
* `access/tests/track.rs` exposes its fake to sibling tests only.
  `access/tests/track_batch.rs` forces cohorts via thread-local state, never
  process env changes. Compare ordered answers, stamps and counters against
  independent sequential calls across duplicates, overlaps, invalid ranges,
  CPU writes, device writes and remaps. Assert classification, hits vs misses
  and invalid, and that the report cap does not stop guest operations.

Sequential 600 s CPU commands, no GPU opt-in:

| Command | PID | Exit / result |
|---|---|---|
| `cargo test --locked -p cli --bin psxrs-build single_process::access` | 63977 → 64018 | 0 both, 12 passed incl. 3 new, 135 filtered; removed unused test import |
| `cargo fmt --all --check` | 63998 → 64023 | 1 on generator line; named multiplier, reran tests and fmt, 0 |
| `cargo clippy --locked -p cli --all-targets -- -D warnings` | 64026 | 0 |
| `cargo build --release --locked -p cli --bin psxrs-build` | 64033 | 0, 3.67 s |

New host SHA-256 `35731aa6199d1be0430a0df45c201cb7b16ff8873d7bfc70c48051434de166ff`;
verified diagnostic switch, output prefix and `probed_ranges` present. No run
on this host. No further GPU grant consumed.

### Matched attribution grant — approved, 2026-12-12

One M2 Ultra lift run, 720 s + 60 s cleanup, harness and player only, no build
or scenario change. Same patched ICD and image; verify new host, lock and load.
Stop on first failed command, hang, loss, reset or freeze, socket quit, check
owned PIDs gone, no retry.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-ramp-track \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_TRACK_BATCH=1
```

`build/play/20261212-195441-flmac-ramp-track`, harness 64115, player 64116
(PPID/path verified). Preflight and exact 136-step equality with `flmac-ramp`
checked. Host `35731aa6…`, patched image `64595a30…`, driver `4b720b6d…` and
ICD `ca22418e…` match full hashes above. No conflicting workload or lock seen.
Launch 2.01/2.69/3.68, WindowServer, Terminal, Chrome and OpenCode active.
Patched 1.4.2 confirmed; same module store, 3892 modules read, 907 pipelines
and 322 wave pipelines queued in 1160 ms.

#### Result and landmark match

Stopped on the first failed command. Capture 051 requested at front 397.53 s
returned `no retained game frame` at 400.53; monitor sent socket quit immediately
(`quitting`), shell closed 400.54, player 64116 exit 0. Harness 64115 exit 1,
87/136 steps, 50 captures, 8814 frames, 401.6 s. Both checked gone; no lock,
unchanged image SHA-256, no retry. Load 9–29% (27–29% in the matched cuts).
14 primitive restart warnings, capture error at `game/run.log:1723`, opening
and silent-audio lines only in lift log, no DONE. No named GPU command failure,
device loss, reset or freeze seen.

* Sheets 3–5: 031–033 repeat the person/booth walk, 034 Circle, 035–039 neon
  and walking past the shed and cooler. 040 **diverges**: clear of boxes this
  time. 041–044 beside canoe rack and blue boat toward yellow cart. 045–050
  overhead transition along red ramp to street; not evidence of player-controlled
  street travel. Earlier 053–055 and 057–058 comparisons unavailable.
* Guest writes (`pad-read` unix ms minus spawn 1797123282.153306): LUp
  346.150–358.169, Circle+LUp 361.274–364.258, bias (115,0) 365.635–366.813,
  W 367.831–371.888, Circle+(151,0) 373.425–375.945, right 377.006–378.318.
  Each returned to neutral. Last logged call 8816 at 394.648 still Circle+LUp.
* Same cache namespace, vs prior 3843/901/298 modules read/pipelines queued/wave
  queued, not proof of exact hit count. 23 dispatch-time wave creates total
  9250.6 ms; none in either matched cut. Later 3421 ms flip ending 385.81
  includes a 3210 ms creation. Last flip ends 394.734; a 3159.9 ms creation
  ends at 398.036 during the failed capture. Six type-8 vs compiled Plane/9
  lane fallbacks including new `c83407ff` binding 10 just before that creation
  and `deed60fb` binding 11 after. Timing proximity does not identify a pipeline
  key. No neutral write, movement or continued rendering inferred after this.

CSV shift +1.754694 s. Whole intervals inside the same shot reply→request
brackets, captures included; no scoring blocked or overhead views.

| Match | Seconds | n | FPS (prior) | Median/p95/p99 ms | >100 ms |
|---|---|---:|---:|---|---:|
| 031–033 | 347.62–354.21 | 91 | 14.04 (14.42) | 72.15 / 76.21 / 82.19 | 0 |
| 035–039 | 362.61–370.49 | 81 | 10.43 (10.99) | 87.20 / 170.45 / 234.89 | 10 |

#### Attribution: do not optimize Mac tracker batching first

All 330 sequences had all three classes. For the two rows above take only
complete sampling windows, respectively 289–293 (348.515–353.535, 71 flip
ends) and 304–309 (363.579–369.705, 63). Estimates = sum ns × 512 / 1e6 /
flip ends in those windows. Separate disjoint total and lock cohorts; raw lock
includes acquisition, scheduling and timing cost. “Adjusted” subtracts the
mean adjacent clock-pair duration per valid acquisition as a sensitivity check,
not a precise measure of contention. `one` adds 0.023/0.004 ms per flip.

| Leg, class | Timed calls/ranges | Probes; hits/misses/invalid | Total ms/flip | Lock vs clock ns | Lock raw / adjusted ms/flip |
|---|---:|---:|---:|---:|---:|
| Booth direct | 526/526 | 560; 464/96/0 | 2.52 | 423 / 18 | 1.71 / 1.64 |
| Booth multi | 452/3595 | 417; 1681/1682/6 | 4.64 | 68 / 19 | 1.65 / 1.20 |
| Shed direct | 510/510 | 560; 512/48/0 | 3.12 | 439 / 19 | 2.00 / 1.91 |
| Shed multi | 405/3561 | 442; 2388/1629/30 | 4.51 | 48 / 18 | 1.56 / 0.96 |

Multi accounts for 87.2/87.4% of ranges but only 64.6/59.1% of tracker time.
Only 47/417 and 62/442 multi calls were entirely clean. Direct locks cost more
in aggregate than multi locks and cannot be eliminated by within-draw batching.
Sanity check across the surrounding three mixed progress windows 342.212–372.243:
11,945,508 valid looks (397.8k/s) vs 387.0k/s estimated from probes over the
29 contained windows (−2.7%, edges differ). These include all tracker callers.

**Ceiling, not a predicted gain:** eliminating the entire multi call costs at
most its observed work, ~4.6 ms/flip at the sampled means. Even deleting every
multi acquisition saves only ~1.6 ms raw, before retaining the first lock,
miss handling, or CPU/GPU overlap. For sampling sensitivity, resampling whole
one-second windows with replacement (10k draws of 5/6 windows, seed 1234,
2.5–97.5 percentiles of ratio of sums) gives 4.16–5.20 / 3.98–5.06 ms for
multi total and 1.15–2.16 / 1.20–1.89 for raw multi locks. Use **~5.2 ms
all-work / ~2.2 ms lock-only** as optimistic planning limits for these legs,
not hard statistical bounds or a claim of independence. Largest individual
window multi total 5.61/5.57 ms. The samples measure work, not critical path.

No complete GPU bucket lies inside either short leg. Nearest mixed 10 s buckets
ending 352.220/372.243, per flip: waited-device span union 32.1/36.7 ms,
idle ≥100 µs 39.1/57.5, before full 27.7/42.9, looks 32.7/46.1, programs
15.9/27.9, reads 20.5/27.8. State 6.6/7.0. Across all three surrounding
buckets (375 flips), union 34.14, idle 45.65, before full 33.08, looks 38.11
vs 4.54 multi tracker ms/flip on the contained windows. Even zero idle leaves
more than twice the 16.67 ms budget. Within actual moving CSV cuts,
`read_looks_ms` 12.45/17.17 and `read_descriptors_ms` 5.83/10.14 are broader
than the tracker; do not add nested timers or interpret their difference as
pure lock time.

#### Proposed next experiment — not granted

1. Route blocker first: correlate new type-8 fallbacks and seconds-long pipeline
   creation. In `crates/gpu/src/services/renderer/{compute_lane,compute_lane_for,
   compute_lane_run}.rs` trace only a changed type: binding, direct vs table,
   current and compiled kind, chosen `LaneFor` and module key. Pair with
   `platform/wave_bank.rs::take` hit/build duration by key. `image_tables`
   collects only table paths; `compute_state.rs::Key` omits user data. Test
   unchanged program with alternating direct type 9→8→9, then table equivalent,
   checking against `shader/src/model/dispatch_descriptors.rs` and wave output.
   If stale specialization reproduces, key by required type bits and recompile
   before binding; preserve descriptor checks. Reject if type mismatch isn't
   tied to the expensive builds; investigate capture retention separately.
2. Steady-state priority: determine whether `gpu-looks` is spending time on
   ordering before `Access` or resolving descriptors. Existing
   `services/measured/draw_path.rs` fine clocks expose hazard lock/retire,
   recorder and prepare. Pair with a short CPU sample; inspect
   `executor/deferred.rs::before/landed`, `platform/wave_flight.rs::before_host`,
   `watch_many.rs::forward` vs `renderer/{draw_looks,draw_words,read_resolve}.rs`.
   Predict elevated pre-watch checks or descriptor resolution during full gaps.
   Reject that priority if samples show the stage waiting for work or recorder
   backpressure; trace ready→submit instead. Only coalesce checks with proven
   range/order parity. Independently rank device render/compute/copy union before
   changing passes. No tracker optimization justified.

Smallest **existing-host** follow-up request to distinguish steady-state causes:
one M2 Ultra lift grant, same command as attribution above with label
`flmac-ramp-fine`, replace `--env PSXRS_DIAG_TRACK_BATCH=1` with
`--env PSXRS_LIFT_PROGRESS=2`. Bound 720 + 60 s cleanup. Include one owned
`sample "$PLAYER_PID" 3 -file "$RUN/looks.sample.txt"` (30 s limit, verified
child PID, absolute run directory) during 035–039. Compare fine timers and
stacks, not speed, against the low-overhead result. Stop on first command
failure or safety event. Any shared edits, new fixture or Metal trace require
separate coordination and grants. No further run started.

### `flmac-ramp-fine` — approved one-run attribution, 2026-12-12

Exact command in docs/14 `flmac-ramp-fine` (above tracker command with label
`flmac-ramp-fine` and `--env PSXRS_LIFT_PROGRESS=2` replacing tracker sampling).
`build/play/20261212-200634-flmac-ramp-fine`: harness 64246, child 64247
(PPID and test-run path verified), M2 Ultra lift 720 + 60 s. Hashes as track,
136-step match and preflight verified; no conflicting workload or lock. Load
1.98/2.95/3.52, WindowServer, Windows App, Terminal, Chrome active. Patched 1.4.2,
3965 modules read, 926 pipelines and 344 wave pipelines queued in 803 ms.

**Finished all 136 steps, 88 captures, 9731 frames in 492.9 s. Report failed**
on 14 primitive restart warnings (`report.md:20–33`). No capture or command
failure, hang, loss, reset or freeze observed. No retry. `game/lift-run.log`
opening and silent-audio lines only, no DONE; guest end still unverified. Socket
quit front 492.51 s, shell closed 492.52, player exit 0, harness exit 1. Image
SHA-256 unchanged, `ps -p 64246,64247,64298` empty, no GPU lock. Load 8–32%.

One foreground-observed sample, 30 s bound. Triggered on 035 reply after checking
64247 still had PPID 64246 and this test-run path. PID 64298, exit 0, spawn
362.423 s, observed finished incl. symbol processing 366.284 s; load averages
6.05/4.59/4.04. `RUN` = absolute folder ending `20261212-200634-flmac-ramp-fine`.

```sh
sample 64247 3 -file "$RUN/looks.sample.txt"
```

**Landmarks and scope.** 031–033 repeat the booth walk (347.41–353.96,
86 whole intervals, median/p95 75.18/84.03 ms; CSV +1.482202 s). 034 still
shows the light and person, not the same clear Circle text as track. 035–036
neon along the boards, 037–038 near the officer, 039 approaching the shed;
behind track's position by 039. Guest writes Circle+LUp 360.994–364.165,
(115,0) 365.845–366.988, W 368.025–372.131, each returns neutral. 035–039
362.41–370.72: 60 intervals, median/p95/max 94.93/279.74/558.41 ms; 20 >100.
**Diagnostic, not speed**: fine clocks and the sampler perturb the path. Do not
compare this bracket as an A/B. 041–056 reach the canoe rack and stick, then
fade/return. 061–070 another rack approach; 071–073 fade/return. 074–076
pass the shed and reach the canoe walkway. 077–088 overhead ramp and city to
SALMON LAKE, not controlled city travel. Last pad summary neutral.

#### Decision: avoid repeated wave-stream mutex acquisitions on disjoint reads

`looks.sample.txt`: 820 samples per named thread, **not** 3000. Count stacks
once per category (subtract direct child counts to recover self samples, then
attribute each self count to its ancestors; totals checked to 820/thread).
Counts include blocked samples, not CPU milliseconds. Nested categories below
must not be summed.

* `gpu-looks` 13496180, lines 5059–5532: 447 under `draw_looks::look_once`.
  `DrawWords::prepare` 138, **70 inside `WaveFlight::before_host`**, leaving
  68 outside that check. `LookBatch::batch` 146, 60 inside `before_host`,
  42 inside the Mac tracker. Together 130 in `before_host`, 56 in mutex wait,
  32 in mutex wake/drop, 35 in clock paths. The repeated cost crosses both
  descriptor resolution and the watch batch. 303 samples in command-thread
  condition wait; this stage isn't continuously fed.
* Packet `gpu-commands` 13496190, lines 7141–8551 (`Host::submit_ahead`):
  145 inside `before_host`, **112 in `__psynch_mutexwait`**, 2 in mutex drop,
  30 in clock paths. 136 of 145 are under draw shell/program work (e.g.
  `stages::second::numbered → words_at → read_into → Ordered::before`).
  Separately, 129 samples under `compile_lane` from dispatch. The first
  `c73c37c1` lane-mask fallback is near 365.27 s. Not every slow sample is a
  lock and that compile has no per-hash time here.
* `gpu-binds` 13496181: 19 `before_host` (13 mutex wait), 342 condition waits.
  Recorder `gpu-commands` 13496179 (`record_overlapped`), 446 recording,
  298 in the outer queue wait. `gpu-submit` 13496192: 808 under receive.
  This is not a recorder consistently holding up the producer.

Fine clocks (`player.out.txt` draw path lines 2099/2201 and next two buckets),
inclusive **ms/flip summed over callers**, not serial savings. `hazard-lock` is
the wave-stream mutex in `platform/wave_flight.rs:107`, **not** `Tracker.table`.

| Bucket end s | flips | hazard locks/flip | lock / retire ms | recorder ahead / lock / drain ms | device union / gaps / before full ms |
|---|---:|---:|---|---|---|
| 351.950 | 134 | 53394 | 15.26 / 0.04 | 0.56 / 0.62 / 5.28 | 31.59 / 43.15 / 31.42 |
| 371.996 (sample) | 79 | 74087 | 38.16 / 0.66 | 0.87 / 1.04 / 10.84 | 38.23 / 88.05 / 66.12 |
| 382.022 | 107 | 70779 | 24.15 / 0.56 | 0.68 / 0.80 / 7.02 | 34.30 / 59.53 / 47.10 |
| 392.044 | 107 | 71077 | 23.90 / 0.55 | 0.69 / 0.81 / 7.95 | 35.14 / 58.23 / 47.34 |

In the sampled bucket 5,852,908 acquisitions vs **92 retirements**. This is
not a measured negative-cache hit rate. `recorder-queue` 14.67 includes work
other than waiting; `recorder-ahead` is the backpressure boundary. Fine timers
amplify contention (the hazard timer ends while the guard is held); prefer
the unsampled neighbors for scale. The lower-overhead track shed cut had
17.17 ms/flip outer watch and 10.14 descriptor reads, of which multi tracker
work alone was ~4.51. No inference that 38 ms is recoverable. Device union
still exceeds budget even after removing every gap.

**Separate late costs.** No dispatch-time wave pipeline creation from 340–392 s.
23 across the run total 2857.0 ms (one at 17.014, five at 454.00–454.43,
one at 467.17, sixteen after 470 totaling 2129.4 ms). Type-8 vs Plane/9
fallbacks 406fbf28, 8607c0db, ae955b19, 6148a7c6 near 460.66–461.09 s;
no same-stamp pipeline attribution. In the overhead city bucket ending
483.124 s, 24 flips, 6056 ms graphics pipeline phase, 4542 ms recorder-ahead
and 4302 ms bind drains at dispatch, 8683 ms queue gaps. Recorder pressure
is real **there**, not the steady dock diagnosis. No type-8 change proposed
from these timing coincidences.

#### Specific next patch request (not granted)

Coordinate Windows first. Request **only** `crates/gpu/src/services/platform/`
`wave_flight.rs`, a new `wave_flight_reads.rs`, `tests/wave_flight.rs` and
`tests/wave_flight_reads.rs`, plus this doc. No `renderer/execution.rs`,
descriptor, Mac tracker, pipeline or shader edits. Use existing
`wave_stream_writes.rs::Writes::touch`, which covers `any`, stores and queued
label/copy destinations. Implement a bounded thread-local negative page cache
for **host reads only** while flying, behind a comparison switch, off until
review. Design:

1. Key by non-reused flight identity, mutation generation and page. Invalidate
   under the exclusive stream lock **before** exposing mutable stream access;
   publish stable generation only after mutation/retirement and watch notification
   complete, including error exits. Use ordered atomic versioning with an
   in-progress state, disable on exhaustion, no address-only identities. Keep
   the current acquire/release `flying` protocol. Read-only checks must not
   themselves invalidate the generation: inspect via `as_ref()` first and
   acquire mutable access only when retirement is needed.
2. On a slow-path negative read under lock, cache a page only if `touch` says
   **the entire page** is clear. A subsequent contained read can omit this
   mutex only with a matching stable generation (revalidate before return).
   All writes, ambiguous sizes, overflow, cross-page ranges, stale entries
   and possible overlaps take the original exact path. Never bypass
   `Ordered::landed`, change actual memory reads, defer a retirement or share
   the stream itself. If mutation invalidation cannot be guaranteed at every
   publication point, do not enable the shortcut.
3. Differential tests: compare every skip against `touch` on generated ranges;
   same-page disjoint vs overlapping stores, unbounded writes, label/copy,
   cross-page and overflow; overlapping host writes against device reads;
   invalidate on newly recorded work, retire/error, replaced flight, and
   concurrent writer paused mid-publication. Verify stale cache never admits a
   read and correct bytes/notification after retirement. Include bypass counts
   vs exact negatives and locked retirements, without per-read clock calls.
4. Reject if hit rate is poor, any ordered output or retirement differs, or
   fewer acquisitions merely move waits. Require materially fewer hazard locks
   **and** lower full gaps and whole-interval times on repeated matched dock
   legs with no p95/p99 regression. Use the same release binary toggled off/on,
   identical warm cache, normal progress, interleaved A/B under separate grants;
   exclude transition and failed legs. Do not use profiler FPS as control.

Proposed first grant CPU only, sequential 600 s each:
`cargo test --locked -p gpu --lib wave_flight`,
`cargo test --locked -p gpu --lib wave_stream_writes`,
`cargo fmt --all --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`.
Request device fixtures and play only after CPU review. No further run started.

Require comparable boot store and matching **landmarks**, starting with 031–033
and 035–039. Check the 053–055 and 057–058 cuts only if reached in the same
state. Isolate dispatch creation windows and compare to frame rows and full gaps.
If multi clean locks are a material exposed cost, propose a differential tested
fast path; if direct or miss costs dominate, pursue that path instead. Keep
capture availability and type-8 fallbacks as separate issues.
