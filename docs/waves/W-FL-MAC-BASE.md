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

### Next request — `flmac-speed`, not granted

Add one timed scenario before `firstlight-turn`. Replay `flmac-center` through
034 including the first 12 s LUp. Replace the reverse with `press Circle+LUp~12 ; 1`,
shots at nominal +1/4/7 and after release, then a neutral and W leg to check free
movement. Verify button bit `0x2000` with LY=0 then both neutral, light-speed
effects, successive landmarks and the actual next objective; reject scoring if
the look or Circle checkpoint is absent. Same host and image, no rebuild. Request
the same 600 s Python gate, then the exact center command above with scenario
and label both `flmac-speed`, one M2 Ultra lift run 720 + 60 s, harness and player
only, same safety and cleanup. Keep moving, prompt and transition cuts separate.
