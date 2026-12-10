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

First Light pier/movement and synchronized critical path remain unmeasured.
No profiler overhead exists to quantify because no trace started. Cold pipeline
work and the capture retry defect are observed; their fixes do not by themselves
establish 60 fps. Second Son is deferred by owner direction.

## Slips

None.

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
