# W-FL60-RETIRE — Windows lift, 02515a0d

## 23:12 plan

Ledger 21–29. Exclusive CPU slot. Instrument only `PSXRS_DIAG_RETIRES=1`:
short Unix-time buckets per thread, packet/cause/detail, direct full
vs oldest-only vs oldest falling back to full. Count actual waits,
separate their elapsed time from full cleanup and notifications and
residual bookkeeping. Preserve errors, lifetime, ordering and default
timing. No hazard changes. Test routing, attribution, boundaries and
failure behavior, GPU fmt/Clippy, style, release CLI and retained relink.

One strict supervised `py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-causes`
(810 s outer, bytecode off). Verify owned PIDs, bus, exits, health,
prompt, booth travel and neon separately. Align complete buckets with
hold seconds 2–11 and frame work. Do not sum overlapping renderer
phases. WAIT-FL §4: reduced settle time alone did not shorten frames
on Mac. Require a falsifiable Windows target, not a speed claim.

## 23:27 result — c5aea02b, Windows CUSA00575 lift

**Neon: investigate ReleaseMem first. Walk: investigate write-watch looks.**
Oldest-only recycling cost under 0.11 ms in either entire sample.
No hazard, submission, retention or guest visibility policy was changed.

### Measurement contract

`diag retire ns <unix_ms> <thread>|<scope>;<packet>;<cause>;<detail>;`
followed by calls, errors, wait calls, wait ns, cleanup ns, notify ns,
other ns, max call ns. Repeat from `|` per key. Missing names are `-`.
Local aggregation, one line per nonempty thread bucket at rollover or
thread-local drop. No global counter lock. Each nonempty retirement
belongs to one 250 ms bucket by completion, not by start. `Direct` and
`Fallback` both retire whole; `Fallback` is requested through oldest.
`Oldest` takes one back. Empty settles and send errors clear context
without a wait sample. No extra clocks in the normal wait loop.

Elapsed starts after send, excludes flight lock acquisition and bucket
output. `wait_sent` includes handoff, completion and timing retrieval,
not just time blocked on GPU. Full cleanup starts after recycling the
last run: pending drops, status/pages, range assembly, reset and flag
handling, less `device_wrote` (notify). Other includes loop accounting,
recycling and timer overhead. Sum only these four columns. Max is not
additive. No adding renderer reads, batch waits, WaveSettles, dispatch
or command spans to retire time. Different stages can overlap; these
are costs under the flight guard, not recoverable frame time.

### Run and reproducibility

`PYTHONDONTWRITEBYTECODE=1`. Commands below exited 0. CPU gates (600 s
except fmt 120 s), no device flags; Vulkan-gated test bodies skipped:

- `cargo fmt -p gpu` 73548, `cargo fmt -p gpu --check` 68276.
- `cargo test --locked -p gpu --lib --quiet -- wave_retire_causes wave_stream
  wave_flight wave_run::lane::kept executor::lander draw_settle`
  75364 → 75684: 37 pass. New tests cover single-use names within a
  packet, separate scopes/details and 750 ms boundary, exclusive
  accounting including failed waits, exactly one notification with
  either observer and unchanged error. No pre-change red run.
- `cargo clippy --locked -p gpu --all-targets -- -D warnings` 59000 → 54156;
  `cargo test --locked -p cli --test style --quiet` 67560 → 74432 (2 pass).
  `git diff --check` clean.
- `cargo build --release -p cli --locked` 73268 → 74764 (1800 s);
  `target/release/psxrs-build.exe relink --outdir target/packages/fl60
  -o FirstLight --machine` 73548 → 68068 (900 s). Saved WATCH host
  `target/fl60-watch-generation.exe` SHA256 4A93FE7A…4E678D; 6280
  module bins before relink, pipeline cache hash unchanged across it.
  Release CLI = new host. Host/image/manifest matching run and post-run,
  then pre-play pipeline cache SHA256:

      DD1DFC661B94E6D364980C0B2A4D47D0B72E4E06D76B840E30C221309DB10D55
      F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
      B6C07DC0455999AB3DF73161D44B54F3EB25C4B583AD292D3204482B5ACA6139
      D0B587B60202165454A7263CAC885B552085A0F97191C9D8BC2C1D37E8CAA453

23:16:43, plan command once with `PSXRS_FL60_SUPERVISE=1`, first
missed deadline watchdog, default frames ahead, bus 02 confirmed by
log and nvidia-smi +1.4 s. Existing Chrome load; CPU 8/18.1/23%
low/mean/high. `build/play/20261212-231644-retire-causes`.
pwsh 67320 → py 74652 → Python 72040 → FirstLight 70836 →
lift-image 66064 and conhost 66076. PrintWindow 73892/60060/73924
on HWND 41682530 owned by 70836. 409.1 s, 58/58 steps, 32 shots,
quit; harness/player/lift status 0, no runtime faults, cleanup errors
or reported leaks. Detached +79 ms, destroyed +147 ms. Owned tree
gone, 02 idle 47 MiB, both controllers code 0, no new 153/4101.
`player.out.txt`, `report.json` SHA256:

    1F4284F558175BF0ABA3A22D9050AE3FD720C7C0EDE5D3BCDBFA00A7B6599E97
    8BB085FEC84B1595DE2487D5EF24AFA6F407DC4D7B1307B4D738150FDC11A9D4

Offline `py -c` review (local fl60-review.py with retire glob) 45836,
`py -`/`py -c` frame/log checks 46820/74660/46916/68264/73180/72908/
40292 (30 s). 73180 printed measurements then indexed a generator
in the presentation lookup (exit 1); corrected via `row['presents']`
40292. No replay. `legs.jpg` and owned windows: move instruction
024–028, walked past booth to Circle 029–030, neon to green canoe
rack and ESCAPE DOCKS 031–032; magenta glow/red border at 032.
Front LUp 364.05–376.05, Circle+LUp 387.28–399.27, right stick
neutral, both released. No module/pipeline creates in either selector.
337 validated wave records; 15 new builds totaling 2293.1 ms after
movement (first completion +403.649 s), excluded.

### Alignment and attribution

`play_fl60_legs.measure` seconds 2–11, capture-free, guest complete
intervals and shown aggregates. Diagnostic only, not speed eligible.

| Hold | harness seconds | guest n/FPS | p50/p95/p99 ms | shown n/s/FPS |
|---|---|---|---|---|
| Walk |366.11–375.11|163/18.15|55.58/58.24/74.42|130/7.0/18.57|
| Neon |389.34–398.34|75/8.43|112.27/204.39/273.02|58/7.1/8.17|

Use spawn Unix 1797135404.3792403 s; round lower edge up and upper
down to 250 ms. Sum records where start is in [a,b); normalize by
flip **ends** in that same range (`frames.csv` start 1797135405461
ms + end_ms), not by complete intervals (157/72) or shown frames.
Each inner window is 35 buckets, 8.75 s. A call may straddle an
edge; longest 1.994/28.535 ms. Selecting by bucket midpoint over
the original 9 s instead gives 105.76/1708.24 ms wait, same split.

| Hold | [a,b) Unix ms | flips | reads / read looks / programs / batch waits ms per flip | descriptor MB/flip |
|---|---|---:|---|---:|
| Walk |1797135770500–1797135779250|158|25.38/17.51/16.74/5.78|1.401|
| Neon |1797135793750–1797135802500|73|34.49/21.13/31.39/9.94|2.066|

Exclusive totals in **ms per window** (rounding). Looks = `gpu-looks`,
no packet, `a draw's looks / a run stores there`. Release = `gpu-commands`,
`ReleaseMem / host write / a run may read any memory`. Oldest =
`gpu-commands / DispatchDirect / runs all in flight`, no detail.

| Hold / scope / cause | calls | waits | wait | cleanup | notify | other | total |
|---|---:|---:|---:|---:|---:|---:|---:|
| Walk Direct Looks |317|2960|103.141|4.253|48.423|0.742|156.560|
| Walk Oldest |23|23|0.043|0|0|0.021|0.064|
| Neon Direct Release |111|1043|1683.993|19.189|21.435|0.256|1724.872|
| Neon Direct Looks |74|1117|1.076|1.176|3.461|0.268|5.981|
| Neon Oldest |46|46|0.071|0|0|0.033|0.104|

No Fallback observed anywhere: 2307 bucket lines, 26476 calls
(3834 Oldest), zero measured errors. Walk 156.623 ms total, **0.991
ms/flip**, 0.653 waiting. Neon 1730.957 ms total, **23.712 ms/flip**,
23.084 waiting. Release alone 23.068 wait ms/flip, >10 ms summed
wait in every neon bucket. Not a single hitch. Cross-check against
command-thread WaveSettles at 381.617–391.643 s: 98/779.5 ms vs
98/779.57 by midpoint; 391.644–401.657: 157/1478.2 vs 155/1469.79
(boundary quantization). Looks worker time is not in those counters.
Adjacent groups 361.57–371.60 and 391.64–401.66 show 3132/4095
draws, 229/509 dispatches, 52.34/109.16 command ms per flip;
these straddle hold edges, not exact selector workloads.

### Next implementation and rejection criteria

1. **Neon first.** `operation.rs` executes `memory_release.rs` stores
   on the host. `Writes::reaches` reports the first matching test:
   `reads_any` can come from `wave_run.rs` `read(None)` or exceeding
   4096 tracked ranges. This proves neither a real alias nor a false
   dependency. First bucket ReleaseMem by select, interrupt, alignment,
   import eligibility, reads-any origin and next dependent access.
   If eligible wait dominates, prototype only select 1 immediate,
   aligned imported dword, no interrupt, ordered prior work and no
   conflicting deferred labels. Reuse `WaveRunner::label` barriers
   and queued range tracking; ensure prompt submission even if guest
   polls without another dispatch. Preserve validation, guest write
   invalidation, watch visibility, completion ordering and exactly-once
   delivery. Keep existing host path for all other cases; propagate
   errors after recording. Never infer disjointness from `reads_any`.
   Test prior readers, later overlapping reads/stores, unrelated work,
   pending labels, polls, no following submit, failure, GDS, clock,
   64-bit and interrupt fallbacks. Require device readback and guest
   ordering tests. Reject if eligibility is rare or stall merely moves
   to the next wait, label landing, bind drain or batch.
2. **Walk.** `read_looks_ms` (outermost batched, lone and program
   watch calls, nested in other work) dwarfs all retirements. Split
   by kind and all-allowed frequency before attributing to Windows
   queries. Prototype `services/watch_many.rs::forward` passing the
   original slice directly when every look passes, avoiding mask/copy/
   scatter allocations. Evaluate each predicate once in order, retain
   unknown padding/truncation and mixed refusal behavior. Test empty,
   all/mixed/none, duplicate ranges, short responses and side effects;
   benchmark 12/20 looks and reject if negligible in real frames.
3. For either candidate require fresh grants: same warm image, strict
   bus 02 visual and movement qualification, then diagnostic-off bus
   04 interleaved A/B/A/B with matched endpoints, workload and no
   selector builds. Require repeatable improvement in guest and shown
   throughput and check p95/p99, faults and exit. WAIT-FL's displaced
   waits are a specific reason not to accept a smaller timer alone.

## 23:30 follow-up plan — 0707d275

Ledger follow-up. Static work only until lead releases the CPU slot.
Under the existing retire switch classify ReleaseMem by raw data and
interrupt selects (3 distinct), width/alignment, existing import coverage,
deferred overlap and unbounded-read origin. Attach measured wait to the
initiating class and observe subsequent dependencies, stating blind spots.
No speculative mapping, landing, submission or changed ordering. Test
decode, overlap, provenance, attribution and displacement boundaries.
After explicit release: targeted GPU CPU gates, fmt, Clippy, style,
release CLI and retained relink. Same strict 810 s plan command as above
with `--label retire-release` once on 02. Recheck PIDs, health, movement,
workload and complete buckets. Recommend a candidate only from measured
coverage and dependency risk; otherwise use the larger alternate target.
