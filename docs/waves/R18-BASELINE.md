# R18-BASELINE — First Light baseline and critical path

**Owner steering, 2026-12-10:** focus on First Light end-to-end until it meets
the gameplay/graphics/speed objective. Second Son work and its run grant are
deferred. Its in-progress build (PID/process group 23636) was stopped with SIGTERM;
all 17 group members tracked at stop exited. Partial artifacts are preserved.
The earlier two-title plan below is allocation history, not continuing scope.

## Brief

Base `b6ab997f`, branch `r18-baseline`, worktree
`/Users/chris/Projects/psxrs-r18-baseline`. Goal: fresh lift/MoltenVK evidence for
both patched inFAMOUS titles after L1 and R18-STENCIL, identifying the next
measured fix rather than assuming historical performance or complete graphics.

Own this report and local `games/`/`build/` outputs. Both external title dumps
are read-only inputs for this allocation; never copy them or write into them.
No implementation instrumentation without a proposal and lead approval.
No further agents. Existing audit/stencil context and docs/18 govern the scope.

Hypotheses to settle:

- First Light still reaches controllable pier gameplay, but both host critical
  path and GPU service demand need work; old 172/190 ms numbers are inherited.
- Second Son reaches its billboard after L1; that route is not proof of tutorial
  completion or sustained movement.
- Known hair/halo/green faults require new scene-matched judgments. Stencil
  correctness alone does not establish their cause or texture completeness.
- Current counters may identify remaining waits, but only a synchronized trace
  can attribute overlapping thread/GPU intervals to the critical path.

Falsifiers: named new stops or changed scenes invalidate old timing windows;
different load/cache/image identity prevents a speed comparison; missing trace
evidence remains explicitly unproven rather than an additive timing estimate.

## Allocation and expected files

Sole sequential heavy CPU/GPU grant: release host build (1800 s), each normal
game build (7200 s, `--jobs 8`), First Light `firstlight-walk` (780 s), then
Second Son `secondson-load` (600 s), exact report commands from R18-STENCIL.
Inspect flags and any reusable build identity before launch.

Inspect installed xctrace templates and propose an exact bounded attachment;
no tracing before the separate grant. Owner's game may coexist; agent GPU
work remains sequential. Record concurrent load and owned PIDs, monitor psxrs
device faults excluding the log process, stop on hang/device loss without retry.
Capture only through the game's in-process path, visually inspect those images,
close via socket quit and confirm owned PIDs gone.

Expected tracked change: `docs/waves/R18-BASELINE.md` only. Preserve reports,
captures, raw logs and identity evidence locally for lead review.

## Built

Host release build passed (owned Cargo PID 21037). SHA-256:
`8a5a1aa09712263b0a465be8ed30527417bf8666c6838d6c2774e0e02631043e`.
Compiler: Apple clang 21.0.0, arm64-apple-darwin27.2.0; Rust 1.100.1.
No inherited PSXRS environment overrides.

The only existing images found under the project's worktrees were R1's First
Light builds. They have unaccepted runner provenance; no artifacts were copied.
Fresh builds target this worktree's normal `games/` directories.

First Light's initial build failed before compilation: the supervisor used
`start_new_session=True`, making the builder a session leader, while
`services/platform/job.rs:66` calls `setpgid(0,0)`, which then returned EPERM.
The command's flags were correct. Corrected the supervisor, not repository code,
to let the builder establish its own group; the corrected build passed.
Both logs are retained under `build/r18-baseline/`.

First Light: CUSA00575, lift/arm64, base plus `CUSA00575-patch`, 46786 functions,
116 objects, 0 cache hits / 116 misses. Fresh image SHA-256
`0d0ea6f656c4f568c517b0bcae7d063d9ba892194ff0cce234a35b1a73dce4a2`
matches the manifest. Build total 322676 ms; no pipeline cache before first run.

## Tests

Host/game builds are recorded above. The granted cold First Light route ran and
failed its required capture; details below. No Second Son game run occurred.

Approved script correction: completed explicit-busy replies are reissued only
after new frame progress, with each request bounded by the remaining original
file deadline. Ambiguous transport timeouts still passively await late files.
Status loss and replacement hard errors stop immediately.

- Before fix: 20 capture tests, 3 failures + 1 error. The new busy→busy→success
  fixture failed because no third request was issued; replacement hard error and
  status loss were hidden behind the passive wait.
- After fix: **21 capture tests passed**, including repeated-busy deadline bound,
  no-progress refusal, status loss, hard error and a busy reissue followed by an
  ambiguous timeout whose file lands late.
- Adjacent `test_play_deadline`, `test_play_control`, `test_play_lifecycle`,
  `test_play_close`: **28 run, 24 passed, 4 Windows-only skipped**. These cover
  bounded control, lifecycle/quit and report handling without a real device.
- Logs: `capture-tests-before.log`, `capture-tests-after.log`,
  `capture-adjacent-tests.log` under `build/r18-baseline/`. Diff whitespace clean.
  No Rust source changed or Rust rebuild performed for this script correction.

## Verified

Checked branch/base, free disk (482 GiB), build/play flags and harness behavior.
The harness's Mac GPU watcher is inert (`scripts/play_gpu.py`), so the granted
psxrs-only device-fault watcher must be provided by run supervision.
Recorded four source folders' top-level metadata and eboot/SFO hashes in
`build/r18-baseline/dump-identity-before.json`; this is bounded identity evidence,
not a full-byte hash of every asset.

### First Light cold run: capture starvation prevents the pier baseline

Run: `build/play/20261210-164214-wp0-fl-merged`, 271.4 s, 20/49 steps,
2660 accepted presents. Player exited 0 after socket quit, but the harness
correctly reports **failed**. Harness PID 24590, player 24596, fault watcher
24589; all owned run processes exited. The capture observer PID 24674 was stopped
after the route ended; no pier was available to inspect, so the trace was never
attached and its grant was not consumed.

The psxrs-only `preparedBytes`/`GPU Restart` watcher had zero hits. This was not
a measured GPU hang: status and frames continued to advance. Owner's
NFSMWRecomp PID 24226 ran concurrently at approximately 621–667% CPU; harness
machine load was 35–46%. This complies with the owner's revised coexistence rule,
but these numbers are not a quiet-machine A/B or a current pier timing.

The source metadata and eboot/SFO checks remained unchanged after the run;
`firstlight-dump-after.json` holds the comparison. Image hash remained unchanged.
GPU cache started empty; `pipelines.bin` now holds 29,765,004 bytes. The player
reported 1700 in-frame module-translation lines and 69 wave-pipeline-at-dispatch
creation lines. Lane translation may still be outside that counter (§18 audit).

**Visually inspected** the in-process contact sheet and full-resolution
`game/captures/006-wait.png`. Reached title/loading and Fetch's therapy scene:
skin, jacket, chair and floor/signage render; hair has strong white/pink highlights.
Later captures 007/008 are dark/noisy transition images. No pier, movement,
hair-tile closure, halo closure, or complete-texture claim is justified.
The test run's audio was silent by design; no audible-audio claim.

**Immediate failure, settled from logs and source:**

- Capture 009 requested at ~230 s returned `no retained game frame` at 233.32 s.
- Its sole replacement request returned the same explicit error at 243.87 s.
- The harness then waited for the file without asking again, and quit at 271.1 s.
- During that wait, frames resumed: final status samples advanced 2640→2657
  from 267.07→270.60 s, still reporting the runtime running.
- `scripts/play_capture_retry.py:57-64` sends exactly one replacement request,
  discards its reply, then only polls for a file. An explicit “busy/no retained
  frame” response has completed the request and will not later create its file.
  This is distinct from a transport timeout whose request may still finish.
- `gpu/src/services/close_gate.rs:65-83` bounds capture access while a submission
  owns the device. It explains the busy response, not a permanently stopped game.

The cold frame ending 240.49 s lasted **24,997.105 ms**, with 324 pipeline and
567 module counts in that row. Other long frames: 18,276.276 ms ending 167.33 s
(205 pipelines/522 modules), 13,210.958 ms ending 34.06 s (141/282).
These are frame wall times/counts, not independently measured compilation CPU
time. They support a cold-start pressure diagnosis without adding overlapping
timer totals. Later frames continued; no current pier critical path was captured.

The run also logs 32 early mutex-unlock refusals and a class-0/address-0 halt
at shutdown. The latter follows the harness failure/quit in the final output;
it is not established as the cause of the capture stop. Keep both in the
inventory rather than suppress them or invent a guest-instruction failure.

## Unproven

The synchronized CPU/GPU critical path remains unmeasured because the attempted
trace did not finalize. First Light reaches the pier, but sustained free movement,
physical controls, audible audio, correct complete graphics and 60 fps are not
proven. Cold pipeline work and capture recovery are observed; the harness fix
does not establish a renderer speedup. Second Son is deferred by owner direction.

## Slips

The trace reached its 10 s recording limit but did not exit within the granted
60 s outer timeout. SIGINT was sent at that timeout; the further 10 s cleanup
wait also expired. A subsequent cleanup check found profiler PID 32858 already
gone, so no additional signal was sent and its exit status is unavailable.
This exceeded the intended outer duration during cleanup and yielded an
unexportable trace. It was not retried. Source/test edits stayed within grants.

## Questions

Separate trace grant requested; installed-template inspection accepted this
combination through `--show-recording-options` without starting a recording:

```sh
xcrun xctrace record --template 'System Trace' \
  --instrument 'Metal Application' --instrument 'GPU' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 10s \
  --output "$PWD/build/r18-baseline/fl-pier.trace" --no-prompt
```

Proposed outer timeout 60 s; owned player PID, one recording after an in-process
capture confirms the pier. No blind timestamp attachment and no trace before
grant. `System Trace` is a template, not an addable instrument: an earlier
non-recording configuration query using it as an instrument was rejected.

The lead granted this exact trace after inspection, but the cold route ended
before the required scene; no attachment attempt or trace retry occurred.

### Proposed immediate unblock (awaiting lead scope/run grant)

**Brief extension approved by lead, 2026-12-10:** own only
`scripts/play_capture_retry.py`, `scripts/test_play_capture_retry.py` and this
report. Implement the explicit-busy retry correction with failing-before/
passing-after tests; no Rust rebuild. One `wp0-fl-warm` repeat is granted,
780 s outer bound, same MoltenVK host/image/source and lifecycle watch. The
unused single 10 s pier trace carries forward, with a 60 s outer bound and
capture-confirmed scene first. Preserve the failed cold evidence.

Hypothesis: a completed busy response cannot produce a late file, so a fresh
request after frame advance can recover within the existing deadline.
Falsifier: the new request does not produce a capture before the fixed deadline;
then keep the failure and investigate renderer capture ownership rather than
extend waits or call the route successful.

Fix only the capture retry's explicit-busy handling in
`scripts/play_capture_retry.py`, with regression cases in
`scripts/test_play_capture_retry.py`. After a completed busy response, reissue
only after another observed frame advance and while status remains responsive,
inside the existing fixed retry deadline; never reset that deadline. Preserve
passive file waiting for ambiguous transport timeouts, late-file success,
immediate hard errors and termination for stalled/unresponsive players.
This addresses a demonstrated harness failure, not a renderer speed claim.

Smallest settling tests: busy→busy→success must require a third request and pass;
perpetual busy must remain bounded; no-progress/unresponsive/hard-error cases
must still fail; existing late completion/transport-timeout tests stay valid.

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover \
  -s scripts -p 'test_play_capture*.py'
```

Then request one First Light repeat on the same host/image with its now-partly
warm cache, 780 s outer bound, unchanged scenario and label `wp0-fl-warm`.
Same PID/fault watcher and capture review; transfer the unused single 10 s pier
trace grant to that run. A warm run does not erase or pass the failed cold run.

## Warm First Light result (approved repeat completed)

Script fix committed `3d9e42e6`; host/image stayed byte-identical to the cold run.
Run `build/play/20261210-165257-wp0-fl-warm`: **503.2 s, 49/49 steps, 24 captures**,
4276 accepted presents, socket quit and player exit 0. Harness verdict remains
**failed**, on 32 mutex-unlock refusals. No capture error or retry occurred on
this warm route, so its completion is not proof that the new retry branch fired
live; the negative/positive fixtures prove that branch. The cold failure stays
in its separate run folder.

PIDs: harness 28992, player 28996, fault watcher 28991, capture observer 29030.
All exited. Zero psxrs-only device-fault watcher hits. Owner's NFSMWRecomp
PID 29152 appeared during the run (initial sample ~602% CPU, then ~143–145%).
Harness machine load ranged 11–31%. Do not compare this as a controlled speed
A/B with the cold run or the historical L1 run.

Warmth: 1700 stored modules read; 831 graphics pipelines and 69 wave pipelines
queued in 437 ms; pipeline payload 29,764,948 bytes loaded in 59 ms (file framing
accounts for the larger file size recorded above). The route still logged 75
first-seen module translations and 7 wave pipelines created at dispatch. This is
a partly warm route, not a guarantee of compile-free play.

Source top-level metadata and eboot/SFO hashes remained unchanged after this run
(`firstlight-dump-after-warm.json`). Full asset byte hashes were not computed.

### Visual/control evidence

Read both contact sheets and full captures 014, 019 and 024 (also cold 006):

- The therapy/cutscene faces render rather than the old missing-face appearance.
  This does not identify which historical fix caused that improvement.
- Capture 011 shows a conspicuous bright green patch on the character near the
  boat. Pier captures show strong white outlines across rails/boats/buildings,
  washed-out or ghosted-looking scenery and pink-white hair highlights.
  These are open graphics defects, not “correct pictures.”
- Capture 014 shows Fetch at the pier with the minimap; capture 015 includes
  the right-stick/flashlight prompt. The subsequent right-stick steps visibly
  change the camera toward the cabinet/boats (019).
- Keyboard and scripted pad commands were acknowledged and the route finished,
  but the later shots remain near the cabinet. They do not prove minutes of
  unrestricted traversal or completion of the next gameplay objective.
- No physical-pad or audible-audio check occurred: this is the quiet test harness.
  Its audio counters show extensive underruns/drift, which require investigation
  rather than being dismissed by the older “audio is fine” observations.

### Frame evidence and profiler contamination

`fl-window-analysis.json` uses the harness's frame reader and whole intervals,
aligned by `start_unix_ms` and `spawned_unix`. The standing pier is confirmed by
the adjacent captures, not just a historical timestamp.

| Window (harness s) | Whole frames | Median / p95 ms | FPS | Qualification |
|---|---:|---:|---:|---|
| 350–395 | 136 | 303.304 / 499.930 | 3.041 | Before profiler; includes scene/capture variability |
| **380–395** | **50** | **288.697 / 319.033** | **3.421** | Narrow standing-pier baseline; no capture within 1 s |
| 398–408 | 22 | 414.068 / 578.899 | 2.308 | Profiler attempt; includes captures near end |
| 480–500 | 69 | 284.186 / 296.341 | 3.517 | Late scripted route; profiler exit time not known precisely |

Profiler launch was at **396.920 s**, PID 32858, after visually reading capture
014. The requested recording lasted 10 s according to xctrace's own log, but
finalization stalled. Its directory contains only `Trace1.run/`; export failed
with **Document Missing Template Error**. `fl-trace.log`,
`fl-trace-timing.json` and the incomplete `.trace` are preserved. No retry.

The attempted-trace window's median is about 43% above 380–395 s, but this is
**not an isolated overhead measurement**: exact recording boundaries were not
exportable, captures differ, and concurrent scheduling can differ. Treat the
attempt/finalization interval as contaminated. Profiler absence was confirmed
only by the later cleanup check at ~505 s; do not label the late route a known
post-profiler control. There is no same-frame GPU union or thread-state table
to report, and old D2/L1 GPU times must not fill that hole.

### Current bottleneck evidence: what is actionable without inventing a split

The uncontaminated 380–395 s window's **mean recorded phase timers**:

| Timer | ms/frame | Meaning / limits |
|---|---:|---|
| `reads_ms` | 91.445 | Draw-request preparation, not just memory copying |
| `programs_ms` | 21.542 | Read/hash/lookup and related program work, not translation alone |
| `pipelines_ms` | 5.916 | Pipeline take/create/wait path |
| `batches_ms` | 31.423 | Recorder batch work |
| `batch_waits_ms` | 78.316 | Wait timers, overlapping GPU work and possibly other threads |
| `read_looks_ms` | 12.615 | Nested watch cost; **do not add to reads** |
| `read_descriptors_ms` | 10.560 | Nested guest descriptor-read cost |
| `read_buffers_ms` | 2.621 | Nested guest buffer-read cost |

Do not add these to obtain a CPU frame or subtract them to infer GPU busy.
`renderer/request_draw.rs:98-196` wraps planning, index/stream/binding resolution
and request assembly in `Phase::Reads`; its name alone cannot tell whether
91 ms is CPU execution, locks, hazard retirement or scheduling.

The progress block at `player.out.txt:1276-1298` (35 flips; approximate progress
end 394 s, not an exact same-frame cut) reports 3760 ms packet runs, 1100 ms wave
settles, 423 ms watch looks, 653 ms bindings; these are existing nested/exclusive
timer categories, not stack samples. It also reports 420 kept-stream uploads,
2.6 MB, **256 ms** including waits (~7.3 ms/flip in that block). Source
`platform/render/stream_buffers.rs:112-153` synchronously submits and waits for
each new kept copy. This is a real optimization candidate, but no longer supports
prioritizing uploads from the much larger cold-load block's cost.

The write-watch lines report zero **checked** comparisons for skipped reads.
Their “0 disagreements” is not an independent coherency validation in this run.
The sole observed lane fallback remains `a8b68717` (f64).

## Next First Light allocation recommendation

First Light is not working at the target; this baseline is a handoff to fixes,
not goal completion. Prioritize **R18-FL-DRAW-PATH**, a bounded diagnostic-to-fix
wave for the largest current host cost:

1. Attribute the 91 ms draw-preparation phase and command-thread backpressure.
   Prefer a short, simpler trace that finalizes, or explicit low-volume aggregate
   timings around recorder queue waits/device drains and host hazard retirement.
   Proposal must name exact changed files/counters before implementation.
2. Select and implement the largest *demonstrated* avoidable serialization or
   repeated preparation cost. Preserve pending writes, label/interrupt ordering,
   imported-memory visibility, and resource lifetime. Do not begin by increasing
   `AHEAD` or batch slots blindly.
3. Re-run a state-matched First Light pier/movement route with unchanged
   host/image/settings identity apart from the candidate. Compare unprofiled
   intervals under recorded load, and preserve the bad-picture inventory.
4. Keep the known copied/direct-buffer alias correctness gap as a separate
   focused fixture/fix wave, not a claimed cause of the photographed artifacts.
   Graphics producer/consumer localization and deeper progression remain required.

No new implementation, additional game run or replacement trace is authorized
by this recommendation. A repeat trace needs a new explicit grant, not reuse
of the failed attempt. The next fix must retain the goal of both correct graphics
and 16.7 ms throughput; CPU work alone cannot be credited with meeting the GPU
budget without a fresh device measurement.

Smallest replacement recording proposal, validated as an installed configuration
with `--show-recording-options` only:

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s \
  --output "$PWD/build/r18-baseline/fl-pier-metal.trace" --no-prompt
```

Request a 180 s outer limit for finalization, recording still only 6 s, in a new
granted First Light run. This drops the System Trace instrument load; it cannot
by itself promise full thread-wait states. If blocked attribution remains absent,
the proposed narrow diagnostic files are `renderer/recorder.rs` (queue/drain),
`platform/wave_flight.rs` (host hazard retirement) and
`renderer/request_draw.rs` (preparation sub-boundaries), with a small aggregate
timing module rather than per-draw logging. The lead chooses that allocation;
nothing here claims the next speed fix is already proven.
