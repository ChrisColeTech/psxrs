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
