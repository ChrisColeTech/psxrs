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
