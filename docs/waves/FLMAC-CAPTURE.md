# FLMAC-CAPTURE — Mac lift front diagnostics

## Plan

CPU only, `flmac-capture` from `macos` 59a73c12. A2's socket workers
outlived the last successful status. Distinguish waiting for dispatch from
time inside a capture and from failure to deliver the reply.

* Add opt-in bounded tracing in `crates/front/src/services/platform/pipe_macos.rs`
  and Mac-only siblings. Correlate commands including quit through the existing
  channel without changing wire replies, deadlines or late execution.
* Instrument dispatch in `macos/message_loop.rs` and capture stages in
  `macos/capture.rs`. Sample atomic state on timeout without waiting on the
  host or event thread. Leave close policy and shared GPU code alone.
* CPU socket pairs and fake operations: queue delay, blocked capture, late
  reply, abandoned client, independent next request, inactive mode and bounds.
* Docs/14 sequential gates, 600 s each: `cargo test --locked -p front`,
  `cargo fmt --all --check`, `cargo clippy --locked -p front --all-targets -- -D warnings`.
  Record outcomes and PIDs here.

## Implementation and interpretation

`PSXRS_DIAG_MAC_CAPTURE=1` at Mac pipe startup enables `mac-ctl` records
on stderr. Otherwise there is no reporter or numbering lock. Only `tick`
changed in `macos/message_loop.rs`; the close decision belongs to FLMAC-CLOSE.
No shared request, GPU, portable capture or protocol changes.

`pipe_macos.rs` routes every valid request and every timed follow-up through
one `Pipe::post`. `macos/request_trace.rs` numbers sends under a per-session
producer mutex. The single AppKit consumer counts dequeues in that same FIFO
order, including releases without a reply listener. The two sides share
one trace via `pipe::start` on the thread that starts and runs the session.
No parallel metadata queue or lookup by command text. Invalid syntax never
enters the FIFO; ID 0 is reserved for unnumbered requests. The existing
`ctl:` log is receipt before parsing; diagnostic ID order is enqueue order,
not connection order. Keep all future producers on this path.

* `us` and `tick_us` are monotonic microseconds from trace creation, not
  wall time. Tick is the last normal tick entry, not an AppKit heartbeat
  during shutdown. `id` names the reporting request. `last` and `phase`
  are sampled together in one atomic load. `dequeued=false` on timeout
  means the pump had not marked this command at sampling time; look at
  `last` for the request ahead. `returned` means its handler returned,
  not that a client read the reply. A race at the deadline can show a
  later stage. Use IDs and timestamps, not stderr interleaving.
* Capture and quit record `enqueue` attempt, `dequeue`, `reply` or
  `error_reply` and socket `written`. `closed` means enqueue failed.
  `timeout` and `disconnected` distinguish the two channel failures that
  still return the same legacy timeout text. `receiver_gone` on late
  dispatch means the channel receiver has gone away; `write_failed`
  means socket delivery failed (see the existing I/O error in `run.log`).
  Successful writes do not prove client consumption. A request timing
  out does not cancel it. Production reply deadline remains 10 s.
* `macos/capture.rs`: `path` covers path selection/checks; `host` covers
  `video_frame` including host readback and BGRA conversion; `png` covers
  the shared RGB conversion, encoding and file publication call. `publish_done`
  precedes success bookkeeping; `feedback` starts on return to the caller
  including error paths. These are front boundaries, not measurements of
  individual GPU waits or separate filesystem operations.
* `macos/request_report.rs`: timeout sampling reads only atomic state and
  the clock; no host, logger, producer or UI lock. Nonblocking `try_send`
  to a 128-record worker queue; up to 2048 regular capture records, 64 quit
  records and 128 other fault records per session. Routine status traffic
  is quiet. Slow output, shutdown or budget exhaustion can lose diagnostics;
  absent lines alone are not proof of a stall. No request paths or reply
  bodies in the new trace.

## CPU verification

Sequential 600 s bounds in `/Users/chris/Projects/psxrs-flmac-capture`,
no inherited `PSXRS_*`, `VK_*` or `CARGO_TARGET_DIR`. Launcher exec'd Cargo
in place. All five PIDs verified gone.

| Command | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p front` | 69077 | 1.97/3.56/4.17 | 0, 52 passed; deprecated atomic method warning |
| `cargo fmt --all --check` | 69225 | 2.65/3.66/4.20 | 1, wrapping in new tests and phase array |
| `cargo test --locked -p front` | 69251 | 2.12/3.27/4.00 | 0, 29 unit + 23 integration passed, 0 ignored |
| `cargo fmt --all --check` | 69278 | 2.11/3.25/3.99 | 0 |
| `cargo clippy --locked -p front --all-targets -- -D warnings` | 69282 | 2.27/3.21/3.96 | 0 |

Corrected wrapping and used `try_update` before final gates. Eight new
`macos/request_tests.rs` regressions passed on both test invocations; no
pre-change trace existed. Real Unix socket pairs and the production dispatch
path with fake work verify:

1. An undequeued capture times out, still executes late, and cannot answer quit.
2. Worker timeouts behind fake video, PNG and feedback report the blocking
   capture ID and corresponding stage; the last probe is quit.
3. A departed peer produces a socket write failure after a valid channel reply.
4. A dropped reply sender produces disconnect with unchanged wire text.
5. Closed-shell enqueue and response retain the same ID.
6. A synthetic release consumes one position without a false abandonment.
7. Disabled tracing preserves multiline replies; successful status stays quiet.
8. A stalled sink and exhausted capture allowance leave independent fault
   and quit allowances.

The tests inject the trace and inspect queued reports without opening a
window. Actual AppKit timing, stderr delivery under game load and A2's
blocking operation remain unverified. Next CPU scope if needed: mock the
host's gate, queue and fence stages behind a separate diagnostic bridge;
retain the same timeout and resource-lifetime rules.

## FLMAC-CAPTURE-V2 — combined lift host, CPU only

Plan at `8fc2ebdf` in `psxrs-flmac-verify`: update `scripts/play_close.py`
and `scripts/test_play_close.py` to recognize Mac close evidence from the
logs, check the actual worker and the front separately, reject mixed or
failed sequences and retain Windows timestamp semantics. Replay retained
logs read-only; G40 must not change the run verdict or suppress anomalies.
Correct the external monitor design here. Run the five docs/14:207–216
CPU gates sequentially (600 s each), recording PIDs and exits.

### G40 evidence and CPU results

`scripts/play_close.py` selects the Mac check from anchored front events,
not the reporting host, graphics driver or folder name. Require one actual
`presentation close` worker stop → swapchain retired/surface destroyed pair
in `player.out.txt`. Independently require one front log with dispatched
`quit: control socket` → `presentation detached; closing window` →
`psxrs shell closed`. `ctl: quit` is receipt only. Reject extra, split,
mixed-platform, failed or backwards sequences. File order matters even
when printed times tie. The front acknowledges only after `close_ready`;
its elapsed seconds cannot be directly sorted against Unix worker stamps.
Check that the worker interval fits inside the front interval, and when
`result.json` exists require exit 0 and timing consistent with spawn and
elapsed duration, allowing for printed precision. Markdown shows both
sources. Windows still uses its original `DestroyWindow` timestamp test.
G40 is independent of harness success, captures, cleanup and runtime faults.

Eight new Mac tests in `scripts/test_play_close.py` cover valid ties,
partial/duplicate or spoofed evidence, reversed line and clock order,
mixed sources/platforms, failure markers, stale/failed results, impossible
cross-clock intervals and preserved warnings/recovered errors. Existing
Windows cases include interleaved log order and missing evidence.

| Command (600 s each) | PID | Launch load 1/5/15 | Exit, outcome |
|---|---:|---|---|
| `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'` | 82147 | 3.22/3.84/4.59 | 0, 155 run, 4 skipped |
| `cargo test --locked -p front` | 82177 | 2.84/3.67/4.49 | 0, 57 passed including 8 trace and 5 detach tests |
| `cargo fmt --all --check` | 82221 | 2.47/3.57/4.44 | 0 |
| `cargo clippy --all-targets -- -D warnings` | 82224 | 2.78/3.59/4.44 | 0, existing Cargo manifest warning about translator `runtime` |
| `cargo build --release --locked -p cli --bin psxrs-build` | 82398 | 3.01/3.60/4.43 | 0, 4.43 s |
| Same Python gate after strengthening mixed-session and time bounds | 82434 | 3.29/3.46/4.27 | 0, 156 run, 152 passed, 4 skipped |

Sequential gates; no GPU/dump opt-ins. Rust commands set the Mac validator.
Both Python runs printed two `ResourceWarning` messages for unclosed
Unix sockets; not suppressed. All PIDs gone. Release host SHA-256
`cfa9737f86c02592689f8be684ab31deaf863a3074abd17824b476960fa369d6`;
binary contains the capture switch, `mac-ctl` prefix, v2 marker name and
front detach message. No window or guest launched.

**Retained runs, read-only** (`play_close.summary` + `play_result.runtime_faults`,
PIDs 82148 and 82435, both exit 0). Compared existing `report.json` worker
steps and surface errors and `result.json` runtime faults for exact equality.
Both previously showed false for missing `DestroyWindow`; both now return
Mac G40 true. The saved reports were not regenerated.

* `build/play/20261212-223356-flmac-lifecycle-v2`: worker lines 1160–1161,
  front 256–258 at 64.35/64.39/64.39 s. Verdict still failed, 13 restart
  warnings plus the recovered capture 002 no-frame error.
* `build/play/20261212-223838-flmac-lifecycle-ramp`: worker lines 3110–3111,
  front 702/708/709 at 172.50/180.74/180.75 s. Verdict still failed,
  14 restart warnings, 006 and 007 no-frame errors, incomplete steps and
  cleanup failures. Broken pipes after close are not a second detach.

### Correction to my external monitor for the next grant

I incorrectly treated 15 s without a flip plus 12 s without an `in the
frame:` line as a hang. **Retire that rule.** Those lines miss graphics
worker builds. Offline timeline replay (82426 exited 1 on a pre-initialization
status lacking `accepted_presents`; corrected reader 82431 exited 0) checked
all 783 kind-4 records, header/length, payload SHA-256 and order-zero key
digest. The 18.16 s flip ending at +133.823 had 201 new key timestamps;
status showed 3496→3497 at +133.84, permitting 006 recovery. After the last
flip at +156.400, 220 records through the last successful status at +172.14
and three more before my quit demonstrate **223** builds, despite frame
3758 holding steady. Largest spacing in the first 220 was 314 ms. At that
point the correct action was to keep observing 007 recovery, not send quit
or request a replacement PNG. No inference of eventual recovery.

Proposed external observer, not a harness change:

1. Verify ownership, lock, hashes, driver and scenario before launch. Watch
   the owned child and harness by PID, complete log lines, `steps.jsonl`,
   metrics, frames and cache directory changes with independent monotonic
   deadlines. Check deadlines even with continual file events. Never equate
   log writes, CPU load or socket receipt with a successful UI tick.
2. **UI:** track valid status replies, tick timestamps and `mac-ctl`
   capture/quit IDs separately. Before GPU initialization accept frame 0
   without the optional present counter. Record host/PNG/feedback vs
   not-yet-dequeued snapshots. A 3 s explicit no-frame reply proves the
   handler answered. While the harness is inside its bounded capture call,
   allow its own follow-up status check. Missing/invalid status at its 2 s
   deadline, mute UI, control failure outside recovery, fatal runtime,
   device loss/reset, actual hang or display freeze always stop immediately,
   even with fresh pipeline records. No secondary status or capture issuer.
3. **Workers:** baseline existing keys before spawn. Track new completed
   kind-4 records from this package's active store. Validate header, kind,
   version, digest and key, deduplicate, and use the payload's embedded
   Unix ns (`pipeline_bank.rs:136–142`, after build), not discovery time.
   Reject stale, partial, out-of-run or future samples. Track timestamped
   completed wave builds separately. A new key shows compilation progress,
   not UI health, presentation, or permission to retry. Existing keys,
   cache-file size/mtime, translations and queued jobs are not completion
   evidence. A missing record alone is not proof of a hang.
4. **Presentation:** only actual frame/present advance counts. Let
   `play_capture_retry.py` own recovery: responsive status every ~0.5 s,
   up to 60 s from recovery entry to advance beyond `frames_before`, then
   30 s for file recovery; a further busy request requires fresh advance.
   No manual retries. Respect these fixed deadlines even if workers stay
   busy. Outside recovery propose a 60 s hard no-present bound from last
   advance, never extended by compiler work. Do not start another allowance
   on a repeated busy reply. Overall 720 s remains absolute.
5. **Shutdown:** latch the first stop and socket quit once; after dispatched
   quit, normal ticks stop. Observe worker log, detach, shell and PID exits
   rather than expecting more status. Preserve timeout, cleanup errors,
   warnings and recovered captures. No relaunch, no process-name kill.

### Proposed grant only — one diagnostic lift ramp

M2 Ultra, same worktree and patched ICD, one harness and its owned player,
720 s + 60 s cleanup, observer as above. No rebuild. Existing CUSA00575 +
patch, image `6c67e49c7d3e9f6488754bf64db8b21b552991f5c38b37975ffa64661dccfc51`,
manifest `32b39fd7ed9d15a77cc7a3142363e084fe762527a0e57aa0efb90342ed2ac08f`.
Check actual trace output, controller and camera response, frame/worker
progress, captures, all fault evidence and Mac G40. No stencil change.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-capture-v2-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

## Granted diagnostic ramp — 2026-12-12, `2a826350`

Exactly the command above, docs/14:207–222. **One launch, 136/136 steps,
88/88 in-process 1920×1080 PNGs, 9303 flips, 94 inputs. Player 0, harness
1, Mac G40 true.** `build/play/20261212-225731-flmac-capture-v2-ramp`,
508.2 s player duration, no safety trip, forced termination or relaunch.
`result.json` failed solely on final-log faults: 14 MoltenVK primitive
restart `VK_ERROR_FEATURE_NOT_PRESENT` warnings and the first 081 no-frame
reply. All retained. Zero skipped draws. Separately `player.out.txt:5039`
reported one `VK_INCOMPLETE` cache write error around +463 s. No observed
device loss, reset, freeze, guest halt report or unresponsive UI.

### Controls and observer

* Same lift CUSA00575 and patch, preflight and v2 export verified. Host,
  image and manifest SHA-256 matched the proposal before and after. No
  inherited PSXRS/VK settings, competing player or lock. `run.json` confirms
  diagnostic opt-in. Patched MoltenVK 1.4.2 psxrs, M2 Ultra. `player.out.txt`
  368–389: 30,267,636 pipeline-cache bytes loaded in 63 ms; 2560 modules,
  783 graphics and 67 wave pipelines queued in 543 ms. Two frames in flight,
  third slots ready (56.2 MB).
* Observer 82524, harness 82525, player 82526 (parent and executable checked).
  Launch load 1.87/2.64/3.71, screen sharing, OpenCode, WindowServer,
  Terminal and Windows App active. Harness load 8–32%; 27/25/24% around
  346/356/366 s. Observer watched file writes and process exits, checking
  deadlines independently. It started with 783 known kind-4 files, validated
  new records and timestamps separately from status, frames and dispatch
  completions, and credited 359 new keys. Only the harness requested PNGs.
* All 803 `mac-ctl` records accounted for by ID: 88 full nine-event capture
  sequences, one seven-event no-frame sequence and four quit events. No
  timeout, disconnect, abandoned receiver or failed write in these traces.
  Two stderr records ran into stdout (`:6220` quit reply + `DONE`, `:6222`
  quit written + boundary). Parsed by fields; a whole-line or `^DONE`
  reader would miss them. Preserve this as a reporting issue.

### First blocking stage and recovery

Successful capture median / maximum ms: enqueue→dequeue 0.664 / 1.687,
host→PNG 43.526 / 2229.175, PNG→publish_done 395.528 / 478.303,
feedback→reply 0.631 / 0.782, enqueue→written 447.709 / 2640.400.
The first >500 ms host stage was 035 (ID 1461, 1677.242 ms). Longest
successful host stage was 068 (ID 1781). Captures perturb the run; these
durations are not all extra frame time.

* `game/run.log:2093–2097`, `steps.jsonl:2184–2189`,
  `player.out.txt:5685–5719`: 081 request ID 1917 dequeued in 0.818 ms,
  path 0.096 ms, entered `host` at trace 482.885774 s and reached feedback
  at 485.886035, **3000.261 ms** later. Error reply was written. No PNG
  stage. This locates the delay inside `FrontHost::video_frame()`, consistent
  with the 3 s presenter acquisition limit. `gpu/src/services/host.rs:91–96`
  also maps a missing surface and readback errors to `None`; no proof of
  the internal blocking operation, and no evidence of socket queue starvation.
* Harness status went from 9142 before request to 9145 at spawn +486.29 s,
  before replacement ID 1919 (467.161 ms host, 408.114 ms PNG, 877.119 ms
  overall). Recovery reported taken after 1.0 s extra. Flip 9145 ended
  +483.271, just **before** the request at +483.281; the status advance
  reflects the harness baseline, not a fresh flip during the failed call.
  Flip 9146 ended +486.895, after the replacement started. No capture frame
  ID is supplied by this path.
* That 3623.582 ms interval contained two dispatch builds ending +484.813
  and +486.587, 1529.0 and 1629.6 ms (3158.6 ms combined), only 4.94 ms
  graphics pipeline phase. Both followed named lane refusals (`c83407ff`,
  `deed60fb`, bindings 10/11: T# type 8 vs compiled plane 9). This is strong
  overlap evidence, not proof a particular mutex or fence consumed 3 s.

### Route and predeclared timing

Guest pad samples show right stick left at +282.461, up at +286.745 and
later rightward corrections. Sheets 2–3 show flashlight displacement,
officer and movement prompt, then forward +346.437–358.475 past the officer
and booth to the Circle prompt at 034. **Primary 031 reply → 033 request
matches.** Forward + Circle first seen +361.598, next neutral +367.156.
035 still shows the prompt, 036 officer, 037–040 neon and red edges,
042–047 blocked at cargo, 048 facing the boat after right-stick left.
The shed gap and cooler are not at the prescribed 037/039 landmarks.
**Reject secondary 035–039 as a matched speed comparison.**

Sheets 5–8: dark transition 051–052; 053–055 still dockside despite
`street` labels. Another dash, then canoe rack 064, net and boat 065–066.
Aerial by 067 through the city and Salmon Lake sign, still a tracking shot
at 084–086; 087–088 street view. No sustained controlled street segment.
Last pad report: 9304 calls/writes, zero skipped, neutral.

`play_frames` shift +1.736769 s. Whole intervals only, including interior
captures, FPS = count / summed seconds. Nearest-rank ms; crossing intervals
shown separately. With fewer than 100 samples p99 is the maximum.

| Spawn cut s | n | FPS | p50 / p95 / p99 / max ms | >100 ms | crossing start/end ms |
|---|---:|---:|---|---:|---|
| 031–033 347.890–354.499 | 89 | 13.694 | 73.74 / 81.21 / 97.04 / 97.04 | 0 | 76.99 / 77.26 |
| Forward hold 346.437–358.475 | 158 | 13.200 | 75.96 / 90.08 / 92.95 / 97.04 | 0 | 69.03 / 89.95 |
| 035–039 unmatched 364.700–373.916 | 9 | 1.161 | 91.46 / 3760.56 / 3760.56 / 3760.56 | 4 | 89.36 / 4239.15 |
| 082–086 tracking shot 488.940–498.406 | 80 | 8.556 | 89.59 / 323.22 / 541.97 / 541.97 | 26 | 86.57 / 988.44 |

Primary 6499.210 ms, no module or pipeline creates; all 89 missed 16.67 ms.
Mean reads/programs/draw pipeline/batch waits 21.68/17.61/4.36/13.72 ms.
The mixed 140-flip bucket ending +352.333 measured 32.56 ms device busy,
38.85 idle including 27.24 before full per flip. Even without first-use
work, the device and submission gaps both exceed budget. Not a speed A/B.

### First-use costs and next recommendation

* First CSV row 8 pipelines, 9302 measured intervals another 1492; close
  totals 1142 built on graphics workers, zero built at draw, 67 wave boot
  builds given to dispatch and 291 at dispatch. Those 291 sum to 39,884.9 ms.
  Assigning logged completions to `(previous end, end]`, all 16 intervals
  over 1 s had pipeline creates; 11 had wave-bank builds. Combined wall
  38,303 ms, wave dispatch builds 27,695 ms and graphics pipeline phase
  5785 ms. These timers may overlap. Not all creates block a frame.
* From first forward to final capture reply, 1293 whole intervals:
  165 with pipeline creates consumed 76.63 s; 68 of 69 >250 ms intervals
  had creates. The 1042 with neither pipeline nor module creates had
  p50/95/99 76.27/101.30/143.53 ms across mixed scenes. The 035–039 whole
  rows alone contain 52 pipeline creates, 49 dispatch builds totalling
  5952.7 ms. The excluded end crossing adds 15 dispatch builds / 3715.6 ms.
  In the +376.407 bucket, 8807 of 9681 idle ms preceded wave submissions.
* `wave_bank.rs` serves **both** lane and wave paths. All 357 persisted
  kind-5 records verified by payload and key digest, 67 pre-existing and
  290 new by file timestamps. Of the new records, 283 start with storage
  binding 0 and seven with dynamic storage binding 0 (wave params, then
  map/status; `wave_lane.rs:109–138`, `wave_run.rs:94–104`). The six
  longest logged creates total **8752.2 ms**. Each follows a type-8 vs
  plane-9 refusal and has one new wave-layout record timestamped 1.5–2.5 ms
  later. Timestamps are circumstantial, not a dispatch-key trace. Do not
  attribute the entire burst to fallback: 101 of 102 new records timestamped
  +361–381 s have the lane layout.
* Recommend one separately granted **warm replay** with the identical
  diagnostic configuration and verified preload of the expanded store.
  Check whether the same burst and fallback builds disappear; only compare
  matched landmarks. Post-run cache 64,269,478 payload bytes, wrapper
  checksum verified, file SHA-256
  `68b045cebaaec844560008a08e08308948ee5e25900ac349516a436d83dd23ec`.
  Next targeted CPU work: correlate `compute_lane_run.rs` refusal with
  direct vs table T# origin, `compute_lane_for.rs` specialization and
  `wave_bank.rs` build key/path. Test a type 9→8→9 descriptor change
  against cached and fresh modules before changing specialization.
  Preserve validation and wave fallback. For persistent host waits, split
  gate acquisition from `last_surface`/conversion diagnostics. No stencil
  or bypass change. Separately format each `mac-ctl` record including LF
  before writing to reduce mixed stdout/stderr framing.

### Shutdown

Quit 2006 enqueued/dequeued/replied/written at trace
507.289531/507.290404/507.290427/507.290436 s. `player.out.txt:6220–6223`
contains `DONE 1 0 0 0 0 0 14018de50 140480f97 4` and backend status 0,
59,998,953 calls. `game/lift-run.log:3`: `The run ended without a stop.`
Worker stop and surface destruction at Unix 1797134759.357 (`:6229–6230`).
`game/run.log:2206–2208` socket quit 507.29 → front detach 507.51 →
shell closed 507.51 in that order. `report.md:165` and independent replay
both give Mac G40 true. `quit (quitting)`, no cleanup errors. Observer
elapsed: player exit +508.292 s, harness exit +580.255 s after reporting.
All three PIDs verified gone, lock absent.

## Warm replay — 2026-12-12, isolated `e714de2c`

One M2 Ultra lift launch under docs/14:211–224. Same diagnostic command
above changing only `--label flmac-capture-v2-warm` (720 + 60 s cleanup).
`build/play/20261212-231522-flmac-capture-v2-warm`. Identical 136 steps,
CUSA00575 + patch, v2 export verified. Preflight passed, no inherited VK
or PSXRS overrides, competing player or lock. Host/image/manifest hashes
match the full hashes above before and after. Driver and ICD unchanged.

Observer 82782, harness 82783, player 82784 (parent and executable checked).
Launch load 2.29/2.68/3.40, WindowServer, OpenCode, screen sharing, Terminal
and Chrome active. Samples 10–32%, 31/31/29% near the cuts vs 27/25/24%.
The observer baselined 1142 keys, distinguished new worker records from
status and frame progress and credited 184 new graphics keys. No recovery,
safety trip, manual quit, forced termination or relaunch.

### Store acceptance and remaining first-use work

`player.out.txt:368–391`: patched MoltenVK 1.4.2 psxrs **loaded** the prior
`68b045ce…` cache's 64,269,478 bytes in 131 ms. Two frames in flight, third
slots ready. `modules-dbacdfa94084e0d6` read 4891 modules (4877 draw + 14
wave), queued 1142 graphics and 357 wave-bank pipelines in 1039 ms. Loading
is not a per-pipeline hit guarantee.

| Evidence | Prior ramp | Warm replay |
|---|---:|---:|
| Graphics keys at boot → final | 783 → 1142 | 1142 → 1326 |
| Graphics built on workers / at draw | 1142 / 0 | 1325 / 1 |
| Wave-bank boot built / given to a dispatch | 67 / 67 | 357 / 326 |
| Dispatch builds / summed ms | 291 / 39884.9 | 83 / 8306.8 |
| Reported module translations / ms | 2331 / 1492 | 652 / 403 |
| Completed intervals >250 ms / >1 s | 83 / 16 | 44 / 4 |

Warm total 1766 pipeline creates = 1326 graphics + 357 boot + 83 dispatch;
CSV first row 8, later intervals 1758. The sole draw-time create took
0.9 ms. All 652 new kind-1 draw records appeared after +389 s; kind-2
wave modules stayed at 14. **The module counter does not count every lane
variant:** `compute_lane.rs:48–64` calls `compile_lane` directly, unlike
`modules_compile.rs` and `compute_wave_store.rs` using `phases::translated`.
Neither a create nor a translated module equals a lane cache miss.

All 439 final kind-5 records passed payload and key digest checks. The 82
new records all start with the lane storage layout, none with the wave
dynamic-params layout. Each file mtime matches one dispatch completion
within −1/+10 ms; the unmatched build is 1.2 ms at +17.063. Layout and
timing are evidence, not an instrumented mapping from dispatch to shader.
Worst flip 9105, +440.484–445.119, 4635.195 ms: 35 creates, **33 dispatch
builds / 4179.8 ms**, five module translations and 63.71 ms draw pipeline
phase. In contrast flips 9148/9160 took 1095.7/1161.8 ms with zero dispatch
builds and 937.4/991.6 ms draw pipeline time. These timings can overlap.

### Route and matched intervals

Guest pad right stick left +282.215, up +286.581, later corrections. Sheets
3–4: pass officer and booth, 034 Circle prompt, 035 purple burst, 036 shed
approach, 037 left gap, 038 beyond shed and 039 cooler; no red border there.
Forward +346.149–358.106; Circle + forward +361.232–364.391, correction
+365.698–367.017, W +367.991–372.042. Both predeclared legs qualify here.
**Only the booth matches the preceding v2 ramp.** That run's 035–039
had different landmarks and 49 dispatch builds in nine whole intervals;
its 1.161 FPS is not a paired baseline. Warm burst instead matches the
earlier off-state dock geography (A1 10.298, A2 9.980 FPS, different host).

Whole intervals, `play_frames` shift +1.507928 s, nearest ranks, captures
included. Primary 6460.411 ms vs prior 6499.210 ms, 14.395 vs 13.694 FPS
(+5.1% descriptive only); prior p95/99 81.21/97.04 ms. Neither primary
had creates. Warm secondary 7978.429 ms. All listed intervals missed 60 Hz.

| Spawn cut s | n | FPS | p50 / p95 / p99 / max ms | >100 ms | boundary crossings ms |
|---|---:|---:|---|---:|---|
| 031–033 347.570–354.159 | 93 | 14.395 | 71.12 / 76.19 / 82.27 / 82.27 | 0 | 76.95 / 73.99 |
| 035–039 362.680–370.728 | 80 | 10.027 | 91.16 / 165.72 / 218.41 / 218.41 | 15 | 245.99 / 96.31 |
| 078–080 later dash 467.430–471.960 | 52 | 11.639 | 82.14 / 115.40 / 268.92 / 268.92 | 5 | 83.97 / 104.02 |

Full forward hold 166 intervals at 13.970 FPS, p95/99 78.61/82.27;
burst through W release including pauses 105 at 9.792, 176.85/218.41.
No new modules/pipelines from +346 to +376.2. Mixed buckets ending
+352.108 and +372.140: busy/idle/before-full 31.80/39.39/27.50 and
38.84/61.14/45.33 ms per flip. First-use work cannot explain that deficit.

042 already aerial vs 067 previously. 053–056 still tracking; police HUD
by 058. Sheets 6–8 show wall and rooftop traversal, Seattle Center street,
stop at brick wall, another dash to Paramount. 078–080 is active but not
a cross-run match (12 modules, three graphics creates). 081–088 blocked
at parapet despite forward input; exclude from walking scores. Different
routes and cache contents preclude a whole-run speedup claim.

### Warm type-8 evidence and actionable CPU experiment

The same six distinct programs still fell back from lane to wave, type 8
vs compiled Plane `Some(9)`: `406fbf28`, `8607c0db`, `ae955b19`, `6148a7c6`
at binding 11 (`:2576–2579`, bracketed +376.140–377.091); `c83407ff` at
10 and `deed60fb` at 11 (`:2799–2800`, +398.104–399.151). Both brackets
have zero pipeline creates and zero translated modules. The prior six
associated long builds (8752.2 ms) did not recur there. `LaneState::tell`
reports once per hash, not how many dispatches fell back. Warm reuse hides
the build cost, not the descriptor mismatch.

Read-only decode of the 14 checked kind-2 records (`module_codec.rs`,
`resource_codec.rs`): twelve single-image records with 14 user SGPRs and
group [64,1,1], six Plane and six Line, all full T# at **s0, zero hops**.
Hashing the encoded SPIR-V with the length prefix joins those six Line
modules to the prior slow kind-5 names `cb44b38e13`, `ea7ea54e42`,
`ea4d888a42`, `9f06882786`, `659b776e89`, `82a49e7a78`. These are wave
binding 4, not the lane binding numbers. Strong evidence for direct user
data, not proof of the exact prior lane cache state or a logged 9→8→9.

**Proposed next CPU-only scope**, `crates/gpu/src/services/renderer/`
`compute_lane.rs`, `compute_lane_for.rs`, `compute_lane_run.rs`,
`compute_state.rs`, `platform/wave_bank.rs` under `services/`, and their tests:

1. Reuse the production lane lookup and extract the pre-device descriptor
   decision through `lane_inputs` for a CPU fixture. `compute_state.rs:91–99`
   keys program number, group size and resources. `compute_lane.rs:105–112`
   starts with `last[Key]`, caching both success and refusal by `(Key,LaneFor)`.
   `image_tables` only keys paths with hops. But `ShaderRegisters::words`
   reads direct SGPRs during compile; the type check can refuse before the
   next specialization (`compute_lane_run.rs:95–122`). Do not alter the
   shared program key or remove that check.
2. Start with `shader/tests/support/wave_images.rs` LOAD + store, [64,1,1],
   output V# s0–3, T# s4–11 (word 3 = user[7]); add the observed s0 T#
   placement with nonoverlapping output. Hold code, group and resources
   fixed; vary only bits 31:28 of descriptor word 3, 9→8→9, with valid
   one-row extents. Compare each reused lookup with an empty-cache compile,
   `buffer_memory`/`lane_inputs`, shape, SPIR-V and module key. Require a
   fresh Line success before attributing a cached refusal to stale Plane.
   If fresh also refuses, preserve fallback and report the real refusal.
3. If reproduced, include only direct path/type pairs in `LaneFor`, refreshed
   from current user words **before** reusing a specialized entry, including
   cached failures. Preserve bounded planning and `Again` for indirect
   descriptors; never store direct types only in `registers.tables` because
   direct reads bypass it. Require Plane→Line→same Plane key, exactly two
   final variants excluding planning, no new shape for address-only changes.
   Test reverse order, indirect table mutation, short/missing/unsupported
   descriptors and unchanged refusal semantics. Validate both SPIR-V variants.
4. Keep `WaveBank` keyed by actual SPIR-V plus binding kinds. Add bounded
   opt-in counters distinguishing lane compiler misses, typed refusals and
   worker hits versus dispatch builds only if needed to join later evidence.
   Proposed gates with Mac validator, device and dump opt-ins unset:
   `cargo test --locked -p gpu --lib compute_lane`, `cargo test --locked -p gpu`,
   `cargo fmt --all --check`, `cargo clippy --locked -p gpu --all-targets -- -D warnings`.
   No implementation or test launch under this replay grant.

### Trace, faults and close

88 complete capture sequences, no recovery, timeout or lost reply. Median/max
ms enqueue→dequeue 0.686/2.004, host 34.09/1333.31, PNG 396.20/528.17,
feedback→reply 0.646/0.900, overall 437.48/1668.46. Longest 069 (ID 1801)
overlaps flip 9105. No repeat of the prior 3 s no-frame error. Quit 2005
has all four events, but `DONE 1 0 0 0 0 0 14018de50 140480f97 4` interrupts
`phase=returned` across `player.out.txt:4336–4337`; 796 trace prefixes,
795 intact records. Keep the framing issue open.

`game/lift-run.log:3` clean end, backend status 0, 63,689,844 calls.
Worker stop and detach `:4345–4346` at Unix 1797135817.636, front
`game/run.log:2204–2206` socket quit 495.28 → readiness then shell close
at 495.53. **Mac G40 true** in `report.md:161` and independent replay.
Player 0 (+496.024 observer seconds), harness 1 (+566.398 after reports).
All three PIDs gone, no lock. 495.9 s player, 9603 flips, 136/136 steps,
88 in-process 1920×1080 captures. Only harness failure: 14 primitive-restart
warnings. Zero skipped draws. Separately one `VK_INCOMPLETE` cache write
at `:3656`; final 73,445,708-byte payload length and checksum verified,
file SHA-256 `abd7db281dda2b11ae05c628d4c5b1d926e8cb49c2211f2f6cb7357e90fd64c5`.
No observed loss, hang, reset or freeze.
