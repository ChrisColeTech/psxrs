# W-FL60-LOSS-DELIVERY — Windows lift, CPU only

Plan from `1e705a7d`: force delayed detached reporting in a child
that exits with pending GPU ownership. Reproduce missing delivery,
then emit a bounded, opt-in, once-only binding tail and producer
identity before launching ordinary reporting. No driver calls,
blocking state locks, polling or owner release in the summary.
Compare the normalized audit signature, test contention and limits,
and run the five ledger CPU gates (1200 s each). No live inference.

## Built

Code `69934a76`. **The faulting thread can exit before the detached
report prints.** The CPU child demonstrates that ordering, not that
it happened in roof-06.

### Diagnosis

`48898be8:docs/waves/FL60-ROUTE.md` records a fence loss, unknown
IP `0x2025faa50`, immediate fatal line and no final queue or producer
text. At `1e705a7d`, `platform/context.rs::vk_error` calls the fault
report, then `in_flight::lost`. The latter claims `REPORTED`, spawns
`gpu-lost` and returns. `resources/completion.rs` can enter this
path while holding the fence state. The ordinary report therefore
polls on another thread. `resources/commands.rs::submit_timed` passes
a failed pending result to `resources/uncertain.rs::synchronous`,
which prints the fatal message and exits 1 to prevent owner unwinding.
Nothing requires the worker to have reached stderr at that point.

### Correction

* `in_flight_report.rs` uses the existing once-only claim. With
  `PSXRS_DIAG_PRODUCERS=1` only, `loss_delivery.rs` writes one
  `loss emergency begin` … `loss emergency end` block to stderr
  after fault reporting and **before** spawning `gpu-lost`. The
  normal worker still performs the full reports. There is no join,
  fence check, driver call or new per-binding/submit lock.
* `STATE.try_lock()` copies scalar evidence, never `Done`, probe
  records or owners. Same ordering as the full report: confirmed
  queue positions first, then unconfirmed in submission order.
  At most 24 submission headers and the last 48 compressed binding
  rows **total**. Each header identifies submission, queue position
  or `unconfirmed`, command buffer, shown/total raw binding counts
  and truncation. Separate earlier-submission count covers history
  no longer retained. No-state, busy/poisoned and empty are explicit.
  Reusing the binding formatter preserves lane key, program, groups,
  pipeline, repeats and draw vertex/pixel hashes, count and instances.
* `producer_trace_report.rs` registers `loss_delivery_pair.rs` on
  first opted-in stream attachment. Copy first/last lane scalars
  from the latest sealed pair with `try_lock`; use immutable first
  only while latest is empty. Contention reports unavailable, not
  an older substitute. Report runs, command handles, scratch, sampled
  progress, partial count, rejected/mixed/truncated runs, streams and
  missed publication. Stale if the end differs from last run or is
  retired. Stale, partial, multiple streams or missed publication
  mark uncertainty. No stream or no sealed pair is explicit.
* The two summary locks never overlap; each is released before
  formatting its evidence and before stderr. The write is capped
  at 16 KiB, with a short explicit truncation fallback. Output is
  best effort; a missing footer is incomplete. Neither a queue ID
  nor a producer match proves successful execution or completion.

## Tests

`tests/loss_delivery.rs` uses isolated CPU children, no device.
For the fatal cases a synchronous channel acknowledges that the
worker entered a parked callback. The test then takes the real
pending exit path. Only the fixture waits for this handshake.
The parent drains stderr concurrently and bounds each child at 5 s.

* Before the correction the regression failed: `device lost at
  fence wait` → `worker delayed` → `fatal: GPU completion uncertain`
  with `VkResult -4`, no summary. Afterward the complete emergency
  block precedes the worker marker, once despite two loss calls.
  Latest 20:21, stale with three pending lanes, not first 10:11.
  No detailed lane dump, completion poll, owner drop or return.
  Exact child exit 1 and fatal text required.
* Holding both state mutexes on the failing thread gives two
  unavailable markers and the same fatal exit. Before attachment
  the queue still prints; setting `0` suppresses the emergency block.
* In the nonfatal control the parent acknowledges the worker's last
  ordinary draw via stdin. One emergency block, latest tail 20:21,
  72 detailed lanes, one full report and one ordinary completion
  poll, child exit 0.
* `tests/loss_delivery_queue.rs` reconstructs the last 42 rows
  from retained bench-03 text with synthetic handles and keys.
  Shuffled submissions and an unconfirmed last draw give the same
  rows as ordinary reporting. Removing handles and lane keys and
  joining with LF, no trailing LF, reproduces the five-loss digest
  from `5f5c9872:docs/waves/FL60-LOSS-AUDIT.md`:
  `153073613faf57cfd3e4d22361399ea098e92fd89d21ba6da2c9b9cbd8a4065b`.
  A separate 24 × 49 distinct-binding fixture keeps 48 newest rows,
  marks both ring and aggregate omissions and stays below the cap.

## Verified

Windows Dec 13 2026 UTC−05, `wave-fl60-loss-delivery`.
PowerShell → Cargo PIDs. Each outer limit 1200 s. CPU only.

| Command | PIDs | Result |
|---|---|---|
| `cargo test --locked -p gpu --lib loss_delivery -- --nocapture` | 75176→86420 | baseline 101, missing summary |
| same | 77912→86048, 70100→29444 | 0, 10 passed each |
| `cargo test --locked -p gpu` | 85732→78312 | 0, 7716 passed, 45 ignored across 143 result lines; lib 848 passed, 3 ignored |
| `cargo fmt -p gpu --check` | 81288→43448, 75796→75384 | 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 71588→86500, 78184→22420 | 101 duplicate test module, then 0 |
| `cargo test --locked -p cli --test style` | 70524→39160 | 0, 2 passed |

Initial formatting preview showed diffs and hit a closed output
pipe; corrected formatting and ran the full check directly. The
test-only `#[path]` loads private `uncertain.rs` under the child
fixture with a local `duplicate_mod` allowance, avoiding visibility
or behavior changes to ownership code. This also includes its three
existing overlap tests in the focused count. Staged whitespace clean.

## Unproven

No historical interleaving, fault cause, GPU timing or roof-06
signature established. Output size is bounded, not OS stderr latency
or delivery under concurrent process exit. On a separately authorized
loss, isolate the emergency block before normalizing its last 42
rows; never splice it together with the worker report. Check missing
rows and queue confirmation before comparing.

## Slips

None.

## Questions

None.
