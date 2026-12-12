# WAIT-FL: WP2, the waits that are not dependencies

Worktree `/Users/chris/Projects/psxrs-wait`, branch `wait` from `macos` at `a9ef2503`. Title
CUSA00575 (inFAMOUS First Light), `lift` backend on MoltenVK, M2 Ultra. Owned: the executor's
drain rules (`executor/reads_order.rs`, `operation.rs`, `submission.rs`), the binding stages
and their lender (`renderer/binds.rs`, `execution*.rs`, `platform/lent_memory.rs`), the
recorder's sends and finishes (`renderer/recorder*.rs`), the render batches' flight
(`platform/render/flight.rs`, `slots.rs`, `ending.rs`), the wave stream's retirements
(`platform/wave_stream*.rs`, `wave_flight.rs`, `wave_retire_causes.rs`), their tests, this doc.

## Gate (docs/18, WP2)

"same labels/interrupts, `WAIT_REG_MEM` results, CPU/GPU coherency and shutdown; no premature
reuse, no new fault or image difference; interleaved A/B reduces the identified critical-path
interval and improves or preserves scene-matched frame distribution."

Falsifier: "capacity increases merely grow residency/input latency, or waits move elsewhere
without throughput improvement. Stop increasing limits; fix the consumer/dependency instead."

Each change is one commit, checked by one walk: pier median (windows 22 to 40), the waits it
targets in ms a frame, the capture sheet against the base's. Kept when the pier frame is
shorter, the picture unchanged and the watch check at 0 disagreements; otherwise reverted with
its numbers recorded here.

## Where it starts (BIND-FL's final, `7e8b002f`)

Pier 45.7 ms. No thread near full (busiest 24 to 26 ms). GPU in batches about 27.8 ms a frame.
`batch-waits` 11.2 ms a frame (24 batches), `bind-waits` 7.3 ms a frame (12 drains: at
dispatches, labels and DMA writes).

## How it is measured

- `scripts/play.py firstlight-walk` under the machine lock (scratch `walk.sh`), from this
  worktree's own `target/` and image (`games/FirstLight`, built once from the base binary;
  the translator does not change in this wave).
- Pier: windows 22 to 40 of `lift progress graphics:`, median.
- The renderer's rows over the same windows: `bind-waits`, `batch-waits`, the `bind drains:`
  line (drains by cause, draws waited for, time), `batch times`.
- `sample <pid> 5` at harness time 300 s: each thread's busy ms a frame (innermost frame not a
  blocking call) and, for the command thread, its waits by the call that waits.
- The base walk alone runs with `PSXRS_DIAG_RETIRES=1`: every wave-run retirement by packet,
  cause and what reached it.
- Picture: the capture sheet against the base's; `PSXRS_WATCH_CHECK=1` on the final walk.

## Plan

0. **One base walk** names what each batch-wait and drain waits for. That orders 1 to 3.
1. **Drains only for draws that depend on the dispatch or label.** Today a dispatch or a label
   drains both binding stages of every draw handed off before it. Instead, the dispatch or
   label waits only when a queued draw needs it; otherwise its work goes through the binding
   stages' queue in its place, so the stream order of everything that touches the same bytes
   is kept.
2. **Retire only what is required.** Where a batch-wait waits for a whole batch or every run
   in flight while the reader needs one run's bytes or one slot, wait for that one.
3. **The largest remaining wait** with no real dependency behind it, as step 0 names it.

No capacity is raised unless step 0 shows starvation from that bound. Disproved (not retried):
FLWIN-REF R1, R2, R4; REC-FL worker encoding and push descriptors; BIND-FL's one look per
armed range a frame.

Files expected: `executor/operation.rs`, `reads_order.rs`, `renderer/execution.rs`,
`binds.rs`, `recorder*.rs`, `platform/lent_memory.rs`, `platform/render/flight.rs`,
`ending.rs`, `platform/wave_stream*.rs`; their tests.

## Steps
