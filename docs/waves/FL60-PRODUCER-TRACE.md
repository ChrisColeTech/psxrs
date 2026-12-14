# W-FL60-PRODUCER-TRACE — Windows lift X9

From `1f7c0358`, `wave-fl60-producer-trace`. Test the conditional
`868e52f1` producer reconstruction against complete lane placement
records, independent of lossy flight observations. A different writer
at ordinal 24 b6 would reject that prediction, not prove a fault.

Plan: exact opt-in bounded recording in GPU platform `wave_lane_record`,
`wave_stream`, `producer_trace` siblings, narrow loss and close hooks,
GPU constants and CPU fixtures. Select consecutive 68+4 runs, preserve
first and latest separately, report gaps and uncertainty. No guest data
or execution claims. CPU gates only per lead ledger, 1200 seconds each.

## Built

`19ffcdf7` adds `PSXRS_DIAG_PRODUCERS=1`. Only the exact value `1`
opts in. No dependency on `PSXRS_DIAG_FLIGHT` or its eight-entry,
try-lock snapshot ring. The target is the two lane runs in the
`5f5c9872` FL60-LOSS-AUDIT suffix, **not** an assertion that the
surrounding draws or a device fault match. No policy change.

* GPU `wave_lane_record.rs` observes final checked places after
  dispatch recording, before the lossy lane note. Program comes
  from the same thread-local as the ordinary bind; `stream.queued`
  supplies the one-based ordinal, including any non-lane dispatch
  that would create a gap. `producer_trace_lane.rs` projects metadata
  only. No guest read, shader contents, Vulkan ownership or polling.
* `wave_stream.rs` records new run IDs and seals at **send entry
  before handoff**, after the run barriers. Require exactly 68
  `929b8015` dispatches starting at ordinal 1, then exactly four
  `d7fe6238` starting at 1 in the next opened run. A fourth consumer
  alone cannot prove there is no fifth. Check final dispatch counts,
  contiguous ordinals, command and key stability within each run,
  same scratch handle and same full-retirement counter across both.
  Mixed generation, missing or excess observations invalidate the
  candidate. `wave_stream_retire.rs` marks successful full drains
  through the opened run. This counter is not a fence serial.
* `producer_trace.rs` and `producer_trace_report.rs`: one writer
  under the existing stream guard. Three preallocated windows, each
  at most 72 dispatches and 864 binding records. Reject empty, short
  or over-12 lists rather than publishing a truncated dispatch.
  No per-dispatch formatting, allocation, output or new lock. First
  publication moves into a single-writer `OnceLock`; subsequent
  complete pairs swap buffers via `try_lock`, never wait. Disabled
  streams have no recorder. The process archive follows the first
  opted-in stream only; additional streams count toward uncertainty
  and never supply records to it.
* Normal `Host::close_window` calls the reporter once alongside
  source-close, before detach. A window close need not drop the GPU.
  The existing first-loss latch stops new observations; the existing
  `gpu-lost` thread reports the latest sealed pair (first if only one)
  before flight polling. No extra thread, submit, device wait, or
  renderer lock. Close after a latched loss does not substitute a
  different pair. A loss during close can produce both labeled events.

### Reading the deferred stderr report

`producers close first` / `producers loss latest` gives sampled run
progress, ordinal, retired-through run, pending dispatch count
(`partial`), most recent rejection and count, mixed/truncated run
IDs, number published and missed flag. Zero run IDs mean none
observed. `unmatched`, `partial`, `rejected-or-partial`, `no-stream`
or `incomplete archive-unavailable` do not certify a complete window.
The first loss before any stream attaches has no producer callback.

Require a `producers begin` and matching `producers end runs=A:B`,
full numbered lane rows and exact binding counts. The header gives
the common scratch handle and retirement counter. `age=tail` means
only the latest observed stream run, not the queue tail. `age=stale`
means another run was seen or the pair was fully retired. A stale
first pair is expected on a long normal run. A pending newer pair
does not overwrite the last complete one. Treat `missed=true`,
`uncertain=true`, multiple streams, a busy archive or interrupted
output as limitations on attribution. Progress counters are sampled
individually; a seal racing the loss latch is not an exact fault time.

`producer lane` prints run, ordinal, raw command identity, program,
key, groups and count. Its following `producer bN` records give
guest start (hex), logical bytes, optional padding, effective read,
logical store or zero, offset and size. `copy` and `kept` refer to
the shared scratch; `filled` distinguishes zero fill, `spans` counts
copy regions. `direct` uses its own buffer and alignment prefix.
Intervals are half-open. Allocation alignment gaps are not reads.

## Tests

Seven new CPU fixtures. No pre-change trace or prior failing product
test. The synthetic pair supplies 680+24 rows, including an exact
151,968-byte producer b6 and consumer b1 at `0x8691a7b20`, in
different scratch slots. An offline join **from emitted text** finds
the last intersecting store at ordinal 24, then 25 in a different
window. The recorder does not require the prediction to match.

Controls cover first/latest rotation through three windows, partial
and extra consumers, ordinal gaps, wrong program, intervening wave
work, run/retirement/scratch mix, retirement and newer-run staleness,
oversized and short lists, recovery after rejection, unrelated runs,
exact disabled values, and actual `Place` projections for copy,
kept and direct, including logical 6 / padded 7 / slot 8.

## Verified

Windows, `D:\Projects\psxrs-fl60-save`, Dec 13 2026 UTC−05.
No inherited PSXRS variables. CPU-only, 1200 s outer per command.
PIDs are PowerShell → cargo. No game build, launch, package access,
relink, GPU opt-in or live timing measurement.

| Gate | PIDs | Result |
|---|---|---|
| `cargo test --locked -p gpu --lib producer_trace` | 72012→82356; 48904→85396 | 0, initial 5 then 7 passed |
| `cargo test --locked -p gpu` | 74088→74140 | 0, 19:13:39–19:16:04; lib 838 passed / 3 ignored; 143 result lines total 7,624 passed, 45 ignored, 0 failed including repeated harness tests |
| `cargo fmt -p gpu --check` | 14124→80432; 76292→76296; 72728→81300 | 1, 1 formatting diffs corrected by hand; final 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 85072→63728 | 0 |
| `cargo test --locked -p cli --test style` | 79696→86100 | 0, 2 passed |

Staged code `git diff --cached --check` clean.

## Unproven

No real placement, window close, loss delivery or overhead measured.
No proof of queue acceptance, execution, intervening host/DMA writes,
shader bounds or fault cause. A failed report-thread start or process
termination can prevent delivery. No raw payload or allocation lifetime
is captured. Next, under a separate grant, check the first b1 against
all preceding nonempty store intervals and compare the latest writer's
run, ordinal, binding, exact start and length with the predicted 24 b6.
Check kept slots against earlier copies within their own run, including
the predicted 46 b0 and 59 b1–5. A mismatch rejects that reconstruction.

## Slips

None.

## Questions

None.
