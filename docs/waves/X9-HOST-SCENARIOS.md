# X9-HOST-SCENARIOS — bounded scenario trust follow-on

## Plan and ownership (before code)

Base `3ec2c22`, existing branch `wave-host-controls`, checkout `D:\Projects\psxrs`.
Own only Python harness/scenarios, focused Python tests, and this document. Read docs/10
section 5/H10/H11 and current HOST-CONTROLS/X9-CONTROLS; nxrs is read-only behavioral reference.

Expected owned files under `scripts/`: play.py, play_lift.py, play_lift_run.py, play_steps.py,
play_control.py, play_screens.py, play_route.py, play_report.py, play_progress.py,
play_paths.py, play_native.py, scenarios.toml; small new deadline/result/preflight modules
and focused test_play_*.py fixtures as needed. Split by concern at source/test line limits.

1. Make required routes authoritative, structured and failure-stopping; validate generic input
   replies and release held/timed input through bounded cleanup.
2. Enforce an independent monotonic spawn deadline, bounded pipe/matcher workers and cleanup.
3. Keep diagnostic/observation/controlled evidence separate from performance eligibility;
   remove empty-window FPS fallback and include runtime output faults in final verdicts.
4. Validate external references before launch; snapshot checks/reference hashes; discover actual
   nested captures and refuse missing/unreviewed checkpoint acceptance. Refuse unsupported flags.
5. Clarify current Tetris/Neptunia purposes and route selection. Preserve strict +4 board checks.
   Add save seeding only if bounded and convincingly tested; otherwise explicitly defer it.
6. Run the existing full Python suite and focused negative fixtures, review diff/status/log and
   diff --check, then commit only owned files on the existing branch with the supplied trailer.

## Verification boundary

CPU-only `py` with `PYTHONDONTWRITEBYTECODE=1`; fake processes/clocks/pipes, no game/window/GPU,
Rust build, relink, physical input, or queries to owner processes. Owner nxrs-build PID16500
is compiling an unrelated game; no interference. GPU grants remain with lead.
Normal interactive Tetris is expected to wait at title; automation belongs only to named scenarios.
Runtime APIs, package paths/hashes and existing normal-launch behavior are outside this patch.

## Remaining scope to report

This is a bounded H10/H11 subset, not full completion: live input/capture causal timing,
single-drop ambiguity, line-clear/score/hold coverage, sustained board policy, strict Neptunia
reviewed endpoints, accepted-present performance instrumentation and visible F-key handoff remain
unproven. No checkpoint artwork or neptunia-controls.json will be manufactured.

## Built

- Required navigation now records `required/verdict/stage/completed/reason` and stops every
  scenario on failure, including historical watch variants. A zero player exit cannot override
  failed routes, incomplete required steps, bad input replies, cleanup failure or report failure.
  The CLI returns1 after cleanup/results for these failures. Process outcome remains separate.
- Generic presses/releases/touches validate acknowledgements. Both held and `~seconds` grammar
  remain intact. Lost press replies still schedule exact-input cleanup; quit releases first.
  Cleanup checks the owned process handle before contacting its PID, and skips exited hosts.
  Route presses now release in `finally` in watch variants too. Existing +4 board assertions
  and control policies are unchanged; local request/reply times do not pretend to be host
  application times.
- A monotonic watchdog starts at spawn, independently of status/matching. At the run limit,
  normal control paths stop; a2-second grace permits release/quit, then the watchdog kills only
  its owned Popen handle. The host's existing guest job dies with that host. Pipe exchanges bound
  open/write/read, cancel synchronous Windows worker I/O and join for at most1 additional second.
  Matcher startup/exchanges bound at20s (remaining run time caps live exchanges), kill their
  peer on timeout, and bound exit wait at2s. Input cleanup has a2s budget; watcher join is10s;
  host quit/termination waits remain individually bounded at30s. Failed cleanup is recorded.
  Final deadline cleanup makes an additional owned-handle kill/wait attempt if necessary.
- Reports run in a separate killable Python process with a60s budget and2s termination wait.
  `result.json` starts failed/pending, and becomes successful only after all required checks and
  report outputs complete. Runtime fault/check facts are saved before sheet encoding. Faults in
  `player.out.txt`, front logs and lift runtime logs retain source/line/text; Vulkan surface/device
  failures propagate even after exit0. Report exceptions/timeouts retain failed results and a
  failure report; an unwritable output path raises and cannot return success.
- Removed empty-window metric fallback. Watch FPS is explicitly diagnostic, never eligible;
  failed required routes expose no diagnostic menu FPS in the report. Controlled intervals still
  require consecutive positive states, advancing counters and whole contained progress rows.
  Observation mode remains non-promotable. All60fps/sustained eligibility stays false.
- Preflight validates route score names, finite bounds, regions, PNG readability, external paths,
  containment, strict Neptunia's reviewed HUD/action pairs and distinct localized endpoints.
  Missing references are inconclusive failures before launch. Metadata snapshots full resolved
  definitions/checks, reference hashes/dimensions, effective PSXRS values, host/image/manifest
  hashes and fresh-save origin. Reports reject changed reference files.
- Capture discovery uses `steps.jsonl` paths and supports nested three/four-digit legacy captures.
  Checkpoint recording requires explicit independent review (`--reviewed`), all declared shots,
  readable images and unambiguous names; it publishes only after validation. References now live
  in the external reference root, including `checkpoints.json`; missing/unreviewed references or
  missing captures never become on-route passes. No reference was generated in this wave.
- Explicit `--stall`, active `--diag`, and `--faults` requests refuse before launch for all current
  backends. Replay and save-seed declarations also refuse rather than silently do nothing.
  Save copying is deferred; fresh isolated save roots remain the only harness save mode.
- Added `tetris-route`/`neptunia-route` (navigation only) and input-free30s smoke variants. Existing
  gameplay/battle names remain diagnostic route-and-watch variants, without historical fixed
  gameplay-window claims. Use `tetris-controlled` for bounded strict board probes and
  `neptunia-observe` for acquisition; strict `neptunia-controlled` requires external reviewed
  response data. Normal owner-play remains the independent interactive CLI and waits for input.
- GPU conflict checks now inspect both cards once immediately rather than waiting30s for a second
  look. This is a conflict check, not a grant; only the lead can authorize execution.

### Files and reference study

Existing owned scripts changed: `play.py`, `play_control.py`, `play_controls.py`, `play_gpu.py`,
`play_lift.py`, `play_lift_run.py`, `play_native.py`, `play_progress.py`, `play_report.py`,
`play_route.py`, `play_screens.py`, `play_steps.py`, `scenarios.toml`; focused compatibility
assertions in `test_play.py` and `test_play_native.py`.

New concern splits: `play_artifacts.py` (metrics/capture discovery/sheets), `play_deadline.py`
(I/O bounds/watchdog), `play_preflight.py` (reference validation/identity), `play_result.py`
(final verdict/report worker), `play_shell.py` (shell lifecycle), `play_watch.py` (observations).
All changed/new production Python files fit200 lines wrapped at100; new focused tests fit250.
New tests: `test_play_{trust,deadline,references,lifecycle}.py`.

Read-only nxrs behavioral study: `scripts/play.py:271–379` (watch/deadline, saves, report lifecycle)
and `scripts/play_route.py:198–253` (checkpoint/discovery/missing reference semantics), alongside
docs/10's source census. No nxrs file was copied or changed; the split modules move local psxrs
logic or implement this harness's own boundaries. No new provenance port is claimed.

## Tests

Final CPU-only gate on2026-12-03, concurrent owner nxrs-build workload declared by the brief;
no quiet-machine wait or owner-process/device query:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'
py -m unittest discover -s scripts -p 'test_*.py'
```

**133 passed,0 failed,25.666s**: existing86 plus47 new meaningful cases. Coverage includes failed
watch routes/no later input; exact failed stage; rejected/lost generic input replies and cleanup;
empty windows/no menu fallback; runtime-output-only Vulkan faults; report/encoder exceptions;
missing control evidence and unfinished steps; independent fake-process deadlines; blocked pipe
open/read, partial-reply errors, blocked matcher/startup; bounded report-worker termination;
missing/unreadable/unreviewed/ambiguous checkpoints; nested1000-series captures; path escapes;
missing strict Neptunia manifest; unsupported flags; reference identity and scenario purposes.

The Windows cancellation fixture creates its own fake named-pipe server under the test Python
PID, deliberately withholds its reply, and verifies that the client worker cancels/joins **while
that fake server remains connected**. This proves the Windows cancellation path, not game input.
Other process/clock/route fixtures are synthetic; existing stand-in-player tests also remain.

Earlier gates:86 cases exposed two native-report assertions expecting the former process-only
outcome labels; corrected them to assert both failed scenario and preserved process outcome.
The121-case gate caught the new test's8.3 versus resolved Windows temporary-path comparison;
the fixture now resolves its root.127 and131 passed before final review added failed-peer-kill
cleanup and in-checkout checkpoint-output refusal, plus a false-PNG-extension negative.
No pre-change red run of the new APIs is claimed.

## Verified

- Actual CPU CLI: `py scripts/play.py --list` exits0 and lists15 scenarios, including distinct
  route/smoke/controlled/observation purposes.
- Actual CPU CLI: `py scripts/play.py tetris-route --stall 30` refuses with
  `--stall unsupported by backend lift: nothing was started` (exit1).
- Full Python suite above; production wrapping/line census; Git diff/status/log inspection and
  `git diff --check`. No Rust/PowerShell/build/relink/title/window/GPU run was performed.
- Scope preserves both package paths and declared image hashes. No package, runtime API,
  normal-launch code, docs/05, docs/10 or read-only nxrs file was edited. This is scope evidence,
  not a fresh binary hash inventory or runtime pass.

## Unproven and exact later commands

Only after a lead grant naming bus04, timeout and owned PIDs, from `D:\Projects\psxrs`:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'
$hostExe = 'D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe'
py scripts/play.py tetris-route --exe $hostExe --seconds 600 --label host-tetris-route
py scripts/play.py tetris-controlled --exe $hostExe --seconds 240 --label host-tetris-controls
py scripts/play.py neptunia-observe --exe $hostExe --seconds 360 --label host-neptunia-observe
# Strict only when the independently reviewed external response manifest exists:
py scripts/play.py neptunia-controlled --exe $hostExe --seconds 360 --label host-neptunia-controls
```

These are **recipes, not runs or authorization**. Execute only the specifically granted command;
do not loop/retry on faults. Suggested enclosing bounds:780s for the600s route,420s for240s
controls,540s for360s acquisition, including bounded cleanup/report work. Preserve existing
`target/packages/tetris-slots` and `target/packages/neptunia-slots`. Select the explicit host
above to test the current CPU-reviewed host rather than the older dist copy; its prior identity
is documented in X9-HOST-CONTROLS and was not executed again here.

Required external inputs under `%LOCALAPPDATA%\psxrs\references` or `PSXRS_REFERENCES_DIR`:

- Tetris: `tetris/run-tetrischeck/{title,menu,library,page,twtitle,select,type,setup}.png`.
- Neptunia route: `neptunia/run34/dpi-{c,d,f,h,l,m,q}.png` and
  `neptunia/run31/window-{382,561}.png`; acquisition also needs `neptunia-tutorial.png` and
  `neptunia-loading.png`.
- Strict Neptunia additionally needs **real reviewed** `neptunia-controls.json` with HUD and
  move_left/move_right/camera/attack before/after files/regions; optional enemy pair is separate.
  It remains absent/unproven per the audit; this patch creates none of it. Legacy shell-check
  scenarios require reviewed external `checkpoints.json`; no automatic migration/acceptance.

Independent normal-play handoff under its own visible grant:

```powershell
& $hostExe play .\target\packages\tetris-slots
```

Title waiting is expected. X/Space maps Cross; Enter maps Options. No harness auto-input is added.
Visible F1/F-key operation, actual guest input effects, host cap behavior and return-to60fps work
remain with the lead's visible handoff and docs/09 follow-on.

**Bounded functionality still open:** full H10/H11 is not claimed. Abrupt harness death is not yet
covered by a new harness-owned kill-on-close job; the new watchdog bounds live harness execution
and relies on the host's existing guest job. Asynchronous next-frame capture, true captured-frame
IDs and host-applied/released timestamps remain runtime dependencies. Stored frame values are
explicitly pre-capture status counters, not invented captured-frame IDs. Save-seed copying, replay,
regional checkpoint grammar, live diagnostic/fault hooks and native interactive parity remain
unimplemented/refused. The fixed report budget can intentionally fail a capture-heavy run rather
than claim completion. Generic filesystem/output failure returns failure, not guaranteed artifacts
on an unwritable disk. Parent harness force-kill and real stalled-driver cleanup remain unproven.

Tetris's+8 versus+4 ambiguity, line/score/hold effects, sustained placement policy and600s60fps
remain unproven. Neptunia strict encounter recognition/hit endpoints need reviewed acquisition;
observation cannot promote them. Accepted real presents versus guest flips remain distinct, with
no sustained performance acceptance here. Current host visible acceptance and P07a/H01 lifecycle
integration are unchanged dependencies; a final-log surface fault now fails the scenario.

## Slips

None. All edits used one-file apply_patch operations; no writing scripts, delegation, branch
switch, owner-process interference, GPU grant use, main edit or push. Test failures above were
corrected, not waived. Only this wave document and owned Python/scenario/test files are committed.

## Questions

None blocking this bounded patch. Remaining runtime evidence and external strict references are
explicit verification inputs, not a request to fabricate checkpoints or relax board assertions.

## Bounded send-back — build console classification (plan before code)

Base `2cdf093`, same `wave-host-controls` branch. Lead reports grant2 refused before launch:
launcher20932's descendant39616 is `C:\WINDOWS\system32\conhost.exe`, parent24948 is an
`nxrs-build.exe` compiling Super Mario Galaxy2. This is supplied lead CIM evidence, not a
process query performed by this wave.

Own only `scripts/play_gpu.py`, a small new `scripts/play_gpu_process.py` classification split,
new `scripts/test_play_gpu_process.py`, and this document. Preserve uncommitted docs/05 and
other agents' scripts. Fix the launcher/console classification using only existing synthetic
`pid: (parent, image)` records: a known Windows console host with a continuous recognized-build
ancestry back to the launcher is build support. Games, unknown children, unrelated consoles and
consoles behind a game/unknown intermediary remain conflicts. Do not exempt builder subtrees.

First reproduce the failure with CPU synthetic fixtures, then test the correction and existing
pure GPU classification tests. Both cards must remain checked. No process/GPU queries, title
launches, heavy CPU work or grant retries. Keep the existing filename-based BUILD limitation
explicit: `nxrs-build*.exe` can also host play, but command-line-aware process schema is outside
this send-back. Commit only the listed owned files with the supplied trailer once.

### Built — send-back

Split the pure ancestry/classification functions into `play_gpu_process.py`, retaining their
`play_gpu` imports for callers. The launcher child census and individually listed processes now
use the same build-support predicate. The new exception requires an exact, case-insensitive
`<drive>:\Windows\System32\conhost.exe` image and at least one recognized builder, with only
recognized builders between the console and launcher. Missing/cyclic ancestry, an intervening
game/unknown process, a different console path or a console directly under the launcher cannot
qualify. A separately listed console without that proof is a conservative conflict. Actual games
and unknown builder descendants remain conflicts; the both-card loop is unchanged.

### Tests — send-back

With `PYTHONDONTWRITEBYTECODE=1`, only synthetic CPU fixtures:

```powershell
py -m unittest discover -s scripts -p 'test_play_gpu_process.py'
py -m unittest scripts.test_play.Gpu
```

Before the product fix, the9 new tests reported12 failures including subtests, reproducing the
reported launcher/compiler/console false positive and lack of conservative unrelated-console
handling. After the fix: **9 passed in0.001s**, plus **5 existing GPU tests passed in1.003s**.
The14 cases cover the reported tree, a compiler chain, mixed game/build trees on either card,
unknown children, unrelated consoles, game/unknown intermediaries, unreadable/non-system console
paths, incomplete/cyclic ancestry, and preflight with supplied rows. No actual process/device
enumeration occurs. The lead's prior133-test full-suite pass is supplied evidence, not a new
full-suite run by this send-back.

### Verified — send-back

Synthetic classification and preflight only; Git diff/status/log reviewed and diff --check passes.
Only the four planned files are staged. Lead's uncommitted docs/05 remains outside this commit;
other scripts, packages and runtime code are untouched. No grant retry or live workload query.

### Unproven — send-back

Actual grant acceptance remains for the lead. The existing BUILD regex still classifies
`nxrs-build*.exe` by filename, regardless of whether its command is build or play. This patch
does not fix that false-negative possibility or add command-line process-query fields. Nonstandard
Windows installation paths cannot obtain the new System32-console exception and stay conservative.

### Slips — send-back

None. One-file apply_patch edits, synthetic CPU tests only, same branch, no push or delegation.

### Questions — send-back

None blocking this narrow product correction.

## Second send-back — complete replies at Windows pipe disconnect (plan before code)

Base `6fc1931`, same branch. Read grant3's existing `result.json` and `player.out.txt`: the
first status failed with an incomplete-reply exception, host37672/guest40384 exited normally,
elapsed0.938s, no recorded runtime faults or remaining owned PIDs. This is prior lead evidence,
not a launch or process query by this send-back. Read-only front pipe source confirms
write_all -> FlushFileBuffers -> DisconnectNamedPipe -> close.

Own only `scripts/play_control.py`, focused pipe tests (new `test_play_control.py` and narrow
existing fixture adjustments if required), and this document. First reproduce the real server
disconnect sequence with a harness-owned Windows pipe. Accept normal EOF/WinError109/233 only
after a nonempty, valid UTF-8, newline-terminated reply, retaining multi-line framing until
disconnect. Empty/partial/invalid/error/cancelled exchanges must fail; preserve native error
code/context and existing maximum-size/deadline/cancellation limits. Run focused and full Python
gates with bytecode disabled. No host/game/GPU launch, owner-process query or grant retry;
preserve lead's uncommitted ledger and all other-agent scripts. Commit only the bounded fix.

### Built — second send-back

The real owned-server reproduction exposed a second detail: Python's CRT-backed FileIO.read
turns the server's disconnected pipe into generic errno22, losing WinError233. The Windows
reader now uses synchronous `_winapi.ReadFile` on its already-owned file handle, retaining
native WinError values. No generic EINVAL exception is treated as EOF. Other platforms keep
their stream read path; the open/write/close ownership and worker cancellation model are intact.

Only zero-byte EOF, ERROR_BROKEN_PIPE109, or ERROR_PIPE_NOT_CONNECTED233 can finish a reply.
Completion requires nonblank bytes, a final newline and strict UTF-8 decoding. A complete first
line does not end a multiline status: the reader continues until the server disconnects.
Empty/whitespace-only replies, partial final lines, invalid UTF-8 and every unexpected read
error fail. Transport failures retain errno, WinError, original exception as cause, and pipe/
command context. Native transport timeouts keep those fields rather than being reclassified
as harness deadlines. The1MiB limit, deadline and bounded CancelSynchronousIo cleanup remain.

Owned files: `play_control.py`; new `test_play_control.py`; two existing mocked read fixtures in
`test_play_deadline.py` now inject at the read-chunk boundary; this wave document. The real
Windows cancellation fixture still exercises actual OS I/O rather than that injected boundary.

### Tests — second send-back

All commands used `PYTHONDONTWRITEBYTECODE=1`:

```powershell
py -m unittest discover -s scripts -p 'test_play_control.py'
py -m unittest discover -s scripts -p 'test_play_deadline.py'
py -m unittest discover -s scripts -p 'test_*.py'
```

Final: **11 reply tests passed in0.104s**, **12 deadline tests passed in0.345s**, and
**153 total Python tests passed in25.998s**, with no failures/skips. New tests use either
synthetic stream chunks/errors or a real harness-owned Windows pipe server. That server writes
full reply bytes, flushes, disconnects and closes like front. A gated two-write response proves
the first newline does not return early; empty/partial/invalid UTF-8 cases are real server tests
too. Synthetic cases cover EOF and109/233, split UTF-8, unexpected codes5/6/234/995, generic
errno22, native timeout1460, original error preservation, maximum size and cancellation after
a complete line. Existing real blocked-pipe cancellation and the full stand-in suite still pass.

The initial10-test reproduction reported9 failures and4 errors including subtests; the actual
server test showed `OSError: [Errno 22] Invalid argument` beneath the old incomplete-reply error.
After the first correction,10 reply tests and the152-test suite passed. Review added the native
timeout preservation negative, which failed once and was fixed before the final gates above.
An initial dotted-module deadline-test invocation failed to import the scripts path; the correct
discovery invocation above then passed. No product check was disabled or waived.

### Verified — second send-back

Verified the protocol fix against owned Windows test pipes and all Python fixtures. Read prior
grant3 artifacts only; no game/GPU run, host launch, owner-process query, or grant retry. Reviewed
Git status/log/diff and diff --check. Lead's uncommitted docs/05 and other-agent scripts remain
outside this four-file commit.

### Unproven — second send-back

The fresh host's next real status/visible-window run remains for the lead's separate grant.
This is protocol framing verification, not an F-key, gameplay, capture or performance pass.
The existing runtime reply schema has no message length/trailer beyond disconnect/newline;
semantic status/action validation remains with its callers. Previous wave limitations remain.

### Slips — second send-back

None. One-file apply_patch edits, CPU-only fixture runs, same branch, no push or delegation.

### Questions — second send-back

None blocking this correction.
