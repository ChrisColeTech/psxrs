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

## 23:49 follow-up result — b39121f8, Windows CUSA00575 lift

**Prototype a chain of ordered release words, not a single skipped
settle.** All 1637.086 ms of neon ReleaseMem `wait_sent` met the
observed candidate conditions. Every first predicted blocker was the
next ReleaseMem, less than 1 ms after the original retirement. A rule
accepting only interrupt 0 would cover **zero**. No policy change here.

### What the new counters mean

`PSXRS_DIAG_RETIRES=1` adds `diag release ns <unix_ms>|...` on the
command thread, one line per nonempty 250 ms bucket. Each `|` group:

1. Space-separated data select, interrupt select, bytes, guest address
   mod 8, import, deferred, unbounded-read origin, follows, queued overlap.
   `written` gives width; raw interrupt 3 is separate from 0 even though
   `memory_release.rs` returns false for both. `mapped` requires the
   full range in `WaveMemory::locate` with dword-aligned buffer offset,
   including any existing straddle. No `reach`, import or map change.
   `none` means no lookup; `missing` means no existing coverage.
   `try_lock` on deferred entries before `dispatches_done` distinguishes
   empty, apart, overlap and busy without landing or waiting. On actual
   write hazards record `stream.follows()`, queued-range overlap and
   `read(None)` (wave), range cap, both or bounded. Dashes/zeroes for
   unsampled hazards do not establish that the stream was empty.
2. Semicolon fields: cause; detail; next opcode; first draw/dispatch
   before or at the predicted blocker; first target access; first
   WaitRegMem outcome; blocker opcode; reason; gap bin. Gap from end
   of measured retirement, **after** the actual wait, not GPU slack.
3. Last field: releases, retirement calls, wait calls, actual wait ns,
   packet and work counts through first blocker or end of observation.
   Charge to the initiating retirement completion (last if multiple;
   none multiple here), else packet end. Delayed output, never add to
   `diag retire ns`: same `Sample.wait`, checked against the old rows.

Observe through the next release's own operation, then replace the
previous record. Only detached address metadata survives, not buffers
or proofs. An opt-in `DeviceWrites` wrapper forwards each call once;
on this command thread only, compare later host accesses with the
released bytes and retired `Writes::reaches`. Also observe the actual
in-order wait decision and next nonempty full retirement. A met wait
is a use, not a forced flush. This is a prediction under the old
hazards. No observation of raw guest CPU polls, other threads' accesses
or arbitrary shader addresses. Dispatch counts are packet opportunities,
not proof of useful overlap. Aggregation cannot link successive
releases into exact chains or determine their counterfactual duration.

### Gates and retained build

After explicit CPU release. Bytecode off throughout; CPU-only, no
Vulkan flag. All gates exit 0. `cargo fmt -p gpu` 75548/75024,
`cargo fmt -p gpu --check` 58856 (120 s). 600 s gates:

- `cargo test --locked -p gpu --lib --quiet -- wave_release
  wave_retire_causes wave_stream wave_flight executor::deferred
  executor::wait_order executor::written executor::memory::release
  executor::lander` 74396 → 72120, 42 pass. Final with
  `PSXRS_DIAG_RETIRES=1` and `executor::operation` replacing
  `executor::memory::release` 69724 → 13648, 48 pass. Device-gated
  bodies skipped. Tests new, no prior red run: actual executor writes
  once for interrupt 0–3 and raises events for 1/2 only; deferred
  overlap, busy and no landing; disjoint cap vs wave vs both; exact
  width, offset, zero and overflow; high-word met wait vs flush;
  first shadow match, error forwarding and delayed bucket accounting.
- `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  49420 → 69516 and 72384 → 75584. `cargo test --locked -p cli
  --test style --quiet` 70920 → 65860 and 32928 → 61548, 2 pass each.
  Staged diff check clean.
- `cargo build --release -p cli --locked` 13124 → 68936 (1800 s),
  `target/release/psxrs-build.exe relink --outdir target/packages/fl60
  -o FirstLight --machine` 21912 → 5824 (900 s). Prior DD1DFC66… host
  saved as `target/fl60-retire-causes.exe`, 6310 module bins, pipeline
  cache unchanged by relink. CLI = host. Host, unchanged image, manifest
  checked against run and after exit, then pre-play pipeline cache:

      FF0610F6AC2CA12B51AF9BEF1CFF5C09E7F9E638F08FFC891B1FA6E1D9C8B7F4
      F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
      10EAC75EDE950663B3A8C9F2B9F4CE5656B37F63055A1BDB6AC4BF809FE0720A
      12A7320F8F40D70D6BB255A4E467D89C51F3848DB119113EF3440C2AD4AB27E8

### 23:40:40 `build/play/20261212-234040-retire-release`

One `PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-release`
(810 s). First missed deadline supervision, frames ahead off, no discovery.
Bus 02 verified by log and nvidia-smi +1.4 s, existing Chrome load,
CPU 7/17.4/24% low/mean/high. pwsh 73176 → py 68748 → Python 74628 →
FirstLight 34108 → lift-image 73180 and conhost 73864. PrintWindow
74996/75116/67996 HWND 29623824 owned by 34108. 406.3 s, 58/58,
32 captures, quit. Harness/player/lift 0, no runtime faults, reported
leaks or cleanup errors. F6 7510/0. Detached +39 ms, destroyed +132 ms.
All owned run PIDs gone; 02 idle 67 MiB, both controllers code 0, no
new System 153/4101. `player.out.txt`, `report.json` SHA256:

    19A928ABB096944742F2620C7425D630B443B83877CA121F62802D0BCAD21719
    74D1152AEEF6BD903D792564E2A14B2B97DF15997B4AB3A942495FEE0AE78AEB

Offline `py -c` review using local fl60-review.py retire glob 66852,
`py -` bucket and class checks 72596/72452, 30 s each, 0. 337 validated
wave records, 337 built at boot, one 0.3 ms create +34.716 s; no new
pairs or selector builds. `legs.jpg` including owned windows: later
prompt than prior run (transition 024–025, move 026–028), translation
past booth 029, Circle 030, green rack and ESCAPE DOCKS 031–032.
Right stick neutral; LUp 362.83–374.82, Circle+LUp 386.02–398.01,
both released. Diagnostic only, not a matched speed arm.

| Hold | seconds 2–11 | guest n/FPS | p50/p95/p99 ms | shown n/s/FPS |
|---|---|---|---|---|
| Walk |364.88–373.88|148/16.49|61.70/66.57/80.00|118/7.1/16.62|
| Neon |388.08–397.08|69/7.80|118.54/212.23/282.26|54/7.1/7.61|

Same complete-bucket method, spawn Unix 1797136840.5510924 s, frame
origin 1797136841640 ms. Adjacent 361.40–371.41 and 391.43–401.44 s
groups: 3406/4301 draws and 233/490 dispatches per flip, not selectors.

| Hold | [a,b) Unix ms | flip ends | reads / read looks / programs / batch waits ms per flip | descriptor MB |
|---|---|---:|---|---:|
| Walk |1797137205500–1797137214250|145|28.22/19.70/24.75/5.69|1.597|
| Neon |1797137228750–1797137237500|68|38.56/25.37/37.78/9.42|2.211|

All 81,111 releases select 1, interrupt 3, dword at address mod 8 = 0.
Only 200 retired: 197 wave reads-any (2424.1153 ms) and three bounded
read overlaps (0.5298 ms). All 200 mapped, deferred empty, follows true,
no queued overlap. No range cap. Calls/`wait_sent` counts/ns reconcile
with ReleaseMem retirement rows per bucket and globally (200/2153/
2424645100); zero retirement errors.

- Walk: **0/1063** releases retired. Looks 290 calls, 92.588 ms wait;
  oldest 20 calls, 0.039 ms wait. Keep the read-looks target.
- Neon: **100/1855** releases retired. All direct, host write, wave
  `read(None)`, 958 waits, **1637.0857 ms = 24.075 ms/flip**, in 34/35
  buckets. Separate cleanup 21.283 ms, notify 20.455, other 0.240.
  Looks 68 calls, 1.008 ms wait; oldest 99 calls, 0.142 ms wait.
  Neither of these is included in the release table.

| Next opcode and observation | releases | waits | wait ms | share | first predicted blocker / gap |
|---|---:|---:|---:|---:|---|
| ReleaseMem, no intervening work |37|505|755.1854|46.1%|ReleaseMem <100 µs|
| WaitRegMem target met, DispatchDirect |30|79|134.6257|8.2%|ReleaseMem <100 µs|
| WaitRegMem target met, DispatchDirect |33|374|747.2746|45.6%|ReleaseMem 100–999 µs|

All 100 first matches were another host store against the old
reads-any set, not a reread of the released bytes requiring a flush.
The 63 met-wait paths had 1197 packets through the blocker, exactly
one work packet each. Their 881.9003 ms is 53.9% of release wait.
Neither a met compare after today's host write nor mapped coverage
proves that an asynchronous implementation is safe or faster.

### Recommended next change

1. Prototype **select 1, interrupt 3** only for this measured PS4 path.
   Validate all six words, guest write access, generation, dword and
   existing single-buffer coverage. Narrow to a live dispatch chain
   with the measured hazard, including its next eligible word even
   without another dispatch; do not queue the 1755 no-wait packets
   indiscriminately. Recheck under the flight guard. Reject ambiguous
   overlaps or missing proofs before recording. Never clear reads-any.
2. Keep `reads_done`, older deferred landing and live draw protections.
   Use the ordered word machinery (`QueuedWrite::Word`, `WaveRunner::label`)
   with a locate-only entry, transfer barriers, queued range and exact
   `guest_wrote` invalidation. Preserve the release submission boundary:
   record **before** `dispatches_done`, then send even when no work
   follows. A successful queued-write early return in `operation.rs`
   currently omits both that send and ReleaseMem invalidation. Do not
   just extend `memory::queued_write`. Preserve queue order for consecutive
   transfers, `to_host`, retained resources, status errors and completion
   for CPU polling. Propagate failure after recording, never replay.
3. `wait_order::met_in_order` already accepts `InOrder::Memory` plus a
   known queued word. Prove masked target matches, later overwrites,
   unknown or deferred conflicts and failed compares go through the
   correct path. Test two releases back-to-back and release → met wait
   → dispatch → release, same/different addresses, immediate host poll,
   prior shader reader, label overlap, generation change, errors and
   all fallback forms. Require real device readback with sentinels.
4. New grant: measure actual chain coverage, next full retire location,
   wait flushes, oldest pressure (16 runs), handoffs, bind/batch waits,
   status/visibility, movement and health. Reject displaced waits or
   regressions even if the ReleaseMem counter vanishes. Only then use
   matched diagnostic-off speed arms. No measured saving claimed here.

## 23:52 ordered prototype plan — 17b22b6d

Exclusive CPU slot. First establish packet semantics, control, writable
live destination and lifetime through completion. Only with those proofs
implement `PSXRS_QUEUE_RELEASE=1`, retaining deferred and live protections,
barriers, prompt submission, watch and guest notifications. No hazard
relaxation or replay. Test consecutive and dispatch-separated words,
masked waits, competing writes, fallback and failure; fmt/Clippy/style.
No compute_lane*, compute_state or wave_bank edits.

Ledger 43–52: one 600 s bus 02 `ordered_release_device` only after
CPU checks; require real prior read, CPU poll and sentinel readback.
Only if safe and green clear fixture environment, rebuild and relink,
then one strict 810 s bus 02 `retire-queued` lift diagnostic. Verify
movement, workload, displaced waits, PIDs and health. If proof fails,
stop the GPU path and pursue the next safe CPU lever.

### 23:54 proof gate — no guest write authority in the assigned path

`GuestAccess` provides read/write, watch, sections and queue_pending,
but no non-mutating write authorization. `GuestSections` supplies a
generation, views and duplicate handles, not guest protections. Windows
`lift_protocol/guest_access.rs::write` checks `inside` and, for the
mirror, `guest_track::allowed(..., Protections::WRITE)` separately from
the view. `protect.rs` changes protections after settling; this does not
require replacing a view. A writable imported handle, same generation
and successful read thus cannot prove permission. A zero-length write
returns before `allowed`; a same-value store is a real conflicting write.
The prior classification established coverage only. No eligibility claim
for any of its 100 waited packets. Do not consume the fixture or play
grant on a path that cannot establish this precondition.

CPU-only fallback plan: pin the refusal with an executor test. For
the 19.70/25.37 ms read-looks target, benchmark `watch_many::forward`
with 12/20 looks and mixed refusals; avoid copying all-allowed batches.
Keep a single ordered evaluation of each side-effecting predicate,
one inner call even on empty input, answer normalization and refusal
positions. Check both users and the prior device/deferred ordering gates.

**Semantics:** reference-matched, not console-measured. Upstream
`shadps4-emu/shadPS4` `3ab91d2b1ccca473e2c5be19e104382b6f318582`
`src/video_core/amdgpu/pm4_cmds.h` 328/339, 910–995: select 1
stores the low dword; 3 is DataAfterWriteConfirm without interrupt.
The older local fork `bd9aa7ec` 336/963–966 instead signals IRQ
for its undocumented 3. The newer upstream matches this executor.
That resolves the modeled store/event, not authorization or the
visibility of an asynchronous transfer to an unsynchronized CPU poll.

`cargo test --locked -p gpu --lib release_permission -- --nocapture`
57304 → 75772, 600 s, exit 0, one new test passed without Vulkan.
Real Windows pagefile section, modeled guest protections: same readable
word, serial and generation, same six-word select 1 interrupt 3 packet.
Read-only refuses before notification; once writable, 7 becomes 99,
neighbor stays 7, one exact guest_wrote, no IRQ. No pre-change red run.
This demonstrates why a GPU-only check cannot discriminate. A future
handoff needs a default-deny capability from `GuestAccess` and the
Windows lift owner covering this word's guest rights, view identity
and validity through completion, including protection/unmap races.
Do not infer that the actual game's words were read-only.

### 00:01 Dec 13 — CPU fallback e1b98ad7

`530f9907` permission regression, `2ab61143` explicit fixture errors.
`e1b98ad7` changes `services/watch_many.rs::forward`, used by
`executor/deferred.rs` and `gfx10/checked.rs`. The check can land
pending writes. Stop the initial scan at the first refusal; if none,
pass the original slice to the backing watch and reuse its answer
vector. Resize to the requested length (unknown padding or truncate).
Otherwise copy the accepted prefix, record that refusal, check only
the suffix, gather and scatter in order. No cached answers or merged
draws. No changes to watch epochs, hazard policy or guest memory.

`PYTHONDONTWRITEBYTECODE=1`, no PSXRS switches; CPU only. Intel Core
Ultra 9 285K load snapshots 4/2% at benchmark command starts. One
heavy gate at a time, 600 s outer except fmt 120 s. Commands exit 0
unless noted. `cargo test --locked --release -p gpu --lib
watch_forward_cost -- --ignored --nocapture --test-threads=1`
63740 → 67908 baseline and 58976 → 66336 changed. Median of nine
50,000-batch samples per cell, ns/batch. Includes a fresh answer
vector and synthetic predicate, no OS query, contention or actual
device. Mixed refuses one rotating position (all refused at size 1).

| Looks | All allowed before / after | Mixed before / after |
|---:|---:|---:|
|1|141 / 48|74 / 74|
|4|165 / 49|161 / 166|
|12|319 / 53|318 / 229|
|20|433 / 58|434 / 292|
|32|542 / 64|541 / 390|

All-allowed 12/20 saves 266/375 ns per batch here. Mixed four is
5 ns worse. The fraction of real all-allowed batches and the share
of read-looks time spent forwarding are unknown. No FPS inference.

- Before: `cargo test --locked --release -p gpu --lib watch_forward::
  -- --test-threads=1` 28988 → 73180 exit 101 as intended: original
  slice identity failed. Every refusal mask for lengths 0–6, duplicates,
  exact/short/long answers, ordered checks and one backing call passed.
- After: `cargo test --locked --release -p gpu --lib --quiet`
  74016 → 72388, 791 pass, 3 ignored. Includes both forwarding tests.
  Vulkan-gated bodies skipped. This builds only a CPU test executable.
- `cargo fmt -p gpu` 61516/66820/71452, check 58612 initially
  flagged a line wrap, formatted 74248; final fmt and `--check` 73600.
  `cargo clippy --locked -p gpu --all-targets -- -D warnings`
  8356 → 69604 first rejected unwrap/panic in mock trait methods;
  after explicit errors 60988 → 70400 clean.
- Final `cargo test --locked -p gpu --lib --quiet -- release_permission
  watch_many gfx10::checked executor::deferred executor::wait_order
  executor::operation` 73848 → 61792, 27 pass, benchmark ignored.
  `cargo test --locked -p cli --test style --quiet` 27432 → 62336,
  2 pass. Staged diff check clean.

No queued-release implementation enabled or delivered. Both GPU grants
unused. No CLI release rebuild or relink. Retained host FF0610F6…,
image F3BB72D8…, manifest 10EAC75E… match the full hashes above.
Next: coordinate the OS/lift capability and a completion proof before
reopening the device path. In particular, raw host polling must not
observe a success word ahead of prior writes or a failed status check;
`locate` plus a queue barrier alone does not establish that contract.

### Dec 13 00:03 — CPU permission/completion plan, f5d342ea

**Proof first.** Reusing `deferred_shared::land` unchanged is unsafe.
`Done::wait` on the last sent run proves fence completion, not the
shared stretch's `status_flags` (checked and consumed by full retirement,
not `oldest`). The lander can fail and leave the entry for retry. A later
dispatch may already be reading any address, including a word it needs
the lander to write; ordering the lander behind that run can deadlock.
`queue_pending` can also publish a label before host validation. Even
calling the normal `write` after completion alone can target a replacement:
AMM unmap skips settle and the same address can become writable again.
No basis for asynchronous release or device-visible success here.

Implement a narrower **synchronous**, opt-in Windows lift host contract
for a strict low-dword/no-IRQ packet. Take a one-use, default-denied
destination before submission. Capture explicit rights and live section
identity; serialize validation and publication against mapping changes,
never retain a mapping guard during GPU waits. Reject intervening changes,
including ABA. Use the normal watch-aware host write. Keep the executor
on this packet through dispatch send, full checked renderer finish,
earlier deferred writes and publication. No later reader can enter this
stream first; no later packet needed for CPU polling. Drop on failure;
never retry a failed publication. Unsupported hosts keep the original
path. This establishes correctness at a deliberately conservative cost,
not a stall reduction. Test denial, races, cancellation, ordered reads,
failures and exact notification. CPU-only changed-crate units, style,
fmt and Clippy. Both former device grants cancelled.

### Dec 13 00:25 — checked host publication, Windows lift, CPU only

Plan `01896990`; OS/lift `1b30c0ee`; executor and completion
`c248891e`; real runner CPU regression `a8a1c521`. No game, device,
dump, relink, package or cache operation. No push.

**Decision.** `PSXRS_CHECKED_RELEASE=1` opts a Windows lift `Access`
into a synchronous correctness path. This is deliberately distinct from
`PSXRS_QUEUE_RELEASE` (not implemented). `GuestAccess::release_word`
defaults to `Ok(None)`; other hosts, Mac and private/no-mirror runs
continue through the original host path. The executor only asks for
exactly `[0x62f, 0x23000000, lo, hi, value, 0]`, dword aligned,
40-bit address. This is a narrow CS_DONE fixture form, **not** proof
of which full controls the game used. Select 1 / interrupt 3 semantics
reference-matched above. Other forms retain the previous packet path.
An opted-in denial or any failure after acceptance stops the operation;
neither is a request to replay it.

**Permission and lifetime.** The capability is a borrowed one-use
host closure, not a buffer handle. Preparation changes no guest bytes
or protections. `guest_release.rs` checks bounds and an explicit
`Protections::region` covering the entire word with WRITE access;
unknown is not allowed. `guest_view_sections.rs` checks ready, mapped
and plain under the runner stripe, and captures the covering live
section including serial and offset. Protect/unmap take the optional
gate **after** any GPU settle, revoke overlapping tickets and keep the
gate through the runner reply and rights update. This includes AMM
unmap without adding a GPU settle. Map holds it until the placement is
known, revoked and recorded. Revocation is conservative at 16 KiB.
A ticket holds no guard while waiting; dropping it abandons the store.
At publication recheck ticket, rights and section. Store once with
`AtomicU32` Release under the gate, stripe and mirror read lock.

Refinement to plan: ordinary `write` follows the address again, can
take the private/pipe path and uses a byte copy. Instead, the checked
host store binds the original mirror identity through the aligned
atomic store. It brackets publication with `Tracker::changing_range`
so a concurrent look sees a change in progress and an older stamp
cannot answer unchanged. This does not make a protected page writable.

**Completion.** `reads_done`, prepare, dispatch send, verify each
submission answer, wait the last run's proof outside the flight lock,
live-read guard, full renderer finish (including wave status and recorder),
earlier labels in order, normal host-write hazard check, publish, exact
`guest_wrote`. A failed submit may signal the fence via an empty
replacement (`resources/command_handoff.rs`); waiting the fence alone
would not establish submission success. Earlier direct retirement
errors are remembered even if a watch translated failure to unknown.
Deferred proof waits drop the entries lock and compare serial again;
a winning lander is not replayed, and a lander failure blocks checked
publication. No mapping guard covers submission or completion. Existing
driver fence synchronization remains internal to the renderer.
No queue label, speculative wait value, later dispatch, or `reads_any`
exception. Full finish can be more expensive than the old path.

**CPU gates.** `PYTHONDONTWRITEBYTECODE=1`; no inherited PSXRS flags.
Shell → cargo PIDs; outer 600 s, fmt 120 s. Exit 0 unless noted.
New contract tests added with the change, no pre-change red claim.

- `cargo test --locked -p cli -p gpu --lib --bins -- guest_release
  checked_release release_permission` 75056 → 74828, 4 GPU passes;
  CLI filter matched zero. Corrected `cargo test --locked -p cli
  --bin psxrs-build guest_access::release -- --nocapture` 63484 →
  73360, 3 passed. Denied no backend, no mirror, missing or partial
  rights, read-only, invalid address, short view. Revoke/restore,
  AMM unmap/remap with reused identity, changed serial, unrelated
  unmap, cancellation and publication failure covered.
- `PSXRS_DIAG_RETIRES=1 cargo test --locked -p gpu --lib --
  checked_release release_permission wave_release` 67572 → 66228,
  4 passed. Final suite below adds ordered disjoint label failure,
  lander winning mid-wait and sticky failure. Fault injection at
  reads, preparation, send, submit answer, fence, live, status, hazard
  and publication verified no later step. Host polling, immediate
  masked wait, another word, exact range and no IRQ checked.
- `cargo test --locked -p os -p gpu -p cli --lib --bins --quiet`
  70136 → 68148: cli 294, gpu 796 (3 ignored), os 152 passed. No
  Vulkan; opt-in runner bodies skipped here. CLI fault text from
  injected test failures. `cargo test --locked -p cli --test style
  --quiet` 63540 → 75712 and final 73444 → 59680, both 2 passed.
- `PSXRS_LIFT_PROBE=1 cargo test --locked -p cli --bin psxrs-build
  checked_release_through_a_real_lift_mirror -- --nocapture
  --test-threads=1` 68900 → 56472 → runner 69580 and 63156 → 32596
  → 56632 after stripe checks, 1 passed each. Extended to raw polling:
  same command with filter `track::views::`, 69060 → 72576 → checked
  runner 70920, **2 passed**, including existing shared-view regression.
  Generated synthetic Windows runner, real pipe, mirror, map/protect,
  watch and executor, injected release capability and CPU renderer.
  Guest reported old `07070707` on another page while finish held,
  then polled the shared dword with acquire loads. Reached next import
  with no more packets. Runner READ bytes `6300000007070707`, prior
  clean stamp changed, one exact notification. During other finishes
  a second thread revoked/restored or unmapped/remapped. Both packets
  errored without notification; bytes remained all 07 or all zero,
  respectively. Probe children stopped and reaped by their owners;
  recorded PIDs absent at close.
- `cargo clippy --locked --workspace --all-targets -- -D warnings`
  29668 → 72728 and final 64284 → 53428 clean. `cargo fmt --all
  --check` 72764 hit Windows command length error 206; `cargo fmt
  --check -p <package>` 74060 passed for each of 13 workspace members;
  final CLI fmt/check 68276 clean. Staged diff checks passed.
- Iteration failures (101): 62160 → 73320 borrowed closure capture,
  63564 → 50396 test module path, 31228 → 55904 method visibility,
  75256 → 64372 and 57572 → 73772 Clippy test-only helper under
  combined cfg; separate test and Windows guards, changed-crate
  Clippy 63944 → 69588 clean. All superseded by green gates.

**Limits:** simulated device completion, no real submit, status,
device loss or gameplay evidence. The CPU contract is usable for a
future comparison, not an asynchronous optimization. Before trying
overlap, isolate a checked status per submission and ensure every
possible dependent dispatch waits for publication outside the queue
it would otherwise block. Establish actual full packet controls and
permission coverage before budgeting a device or title experiment.

### 00:26 Dec 13 — retire-coverage plan, e9fb6b84

The retained run omits the event, full data control, unused high
payload, exact length and guest rights. It cannot establish applicability.
Trace the actual `GuestAccess` handoffs. Extend only the ordinary
`PSXRS_DIAG_RETIRES` observation: preserve full controls and shape,
classify Windows rights, page and section snapshot with nonblocking
looks only. No ticket, mirror refresh, device operation or guest change
for diagnostics. Keep unknown/busy separate from denied. Split classes
by actual retirement and reconcile packet, wait and ns sums. Verify
both direct and fallback retirements remember faults before reuse.
Assess useful independent work before the next dependency, not just
the fraction with compatible controls. Redirect to walking read looks
if warranted. Analysis/edits until lead releases CPU by message. Then
CPU gates, release/relink existing warm package and one ledger-approved
supervised bus 02 `retire-coverage` lift run, 810 s outer, diagnostics
only. Check movement, workload, exits, driver health and capture evidence.

### Retire coverage — Windows lift, CUSA00575, d4fe53f8

Plan `723b3c2f`, fault retention `a1b44b4f`, nonblocking snapshot
`0655ae2c`, packet attribution `d4fe53f8`.

**Error audit.** The old `retire()` wrapper missed the fallback in
`oldest()`. `retire_now` clears the shared status before returning the
error. Remember the first failure at the full-retirement boundary and
at oldest reclamation (including `take_oldest`, timed or not), and
also on checking submit replies. A watch can retire between the first
submission check and finish while the fence is waited outside the
flight lock. After finish and earlier labels the checked path now
requires no remembered failure and no remaining submission. Ordinary
host publication is unchanged. Injected tests cover first error across
empty success and later failure, and a failure on this second check;
no live device failure was injected.

**Forwarding.** `lift_protocol/run.rs` clones the Windows `Access`
into `GuestMemory`; `lift_run::registry` attaches it to graphics.
`graphics/host_calls.rs` sends `active.memory` to `submit_ahead`,
`run_buffers` gives it to `begin_submission`, and `Ordered::carrying`
retains it in `memory.memory`. `Describing` wraps the renderer. Asking
`Ordered` as a `GuestAccess` would take the unsupported default; the
executor asks the underlying object, just like checked preparation.
Neither renderer `Noting` nor GFX10 `Checked` wraps this lookup.
`Observed` forwards the device-side submission check.

**Counters.** Begin at measured packet entry, before `reads_done`,
including nested and paired streams. After the gap field and before
the six totals, add `header/event/control/address_hi/tail... rights
waited next`. Hex, full type-3 header (including length and low bits),
both whole control words, high address, and every word past data-low,
including unused data-high. Also include unused low data for selects
0/3/4. Low destination residue as before. `waited` means at least
one actual `wait_sent` call, not a threshold on elapsed time. `next`
is the next observed release's snapshot for a matching checked body,
`other` for a different body, absent at end. No claim that it can
legally pass intervening work.

`eligible` is a **sample**, not authority: aligned, in bounds,
active mirror, explicit protection covers all four bytes with write
access, ready tracking, mapped/plain page and a covering mirrored
section at current log generation. `try_lock` rights, `try_read`
mirror, observe stripe busy twice. No ticket, mapping operation,
stripe acquisition, query of guest bytes, refresh or wait. Busy,
changing and untracked are unknown. Separate observations can race;
the lifetime gate and final revalidation remain necessary.

**Gates.** After lead release; no inherited PSXRS variables,
`PYTHONDONTWRITEBYTECODE=1`. All commands below exited 0. Added tests
with the change, no pre-change red run. Shell → cargo, 600 s bounds:

- `PSXRS_DIAG_RETIRES=1 cargo test --locked -p gpu -p os -p cli
  --lib --bins --quiet -- wave_release wave_stream wave_retire
  checked_release word_snapshot guest_access::release executor::operation`
  71752 → 66404; after second check, same plus `PSXRS_LIFT_PROBE=1`
  and `--nocapture --test-threads=1` 71360 → 75256, CPU lift runner
  74756. Each CLI 4, GPU 25, OS 1 passed; Vulkan fixture skipped.
  Raw unused bits and wait split, busy/partial/read-only and GPU
  write rights, actual mirror eligibility with no ticket backend,
  clean stamp preserved, revoke and unmap observed.
- `cargo fmt -p cli -p gpu -p os` 68920; final gpu fmt and individual
  `cargo fmt -p <crate> --check` for all three 64652 (120 s).
  `cargo test --locked -p cli --test style --quiet` 68856 → 68676
  (2 pass), `cargo clippy --locked --workspace --all-targets -- -D
  warnings` 68856 → 73308. Diff check from e9fb6b84 clean.
- `cargo build --release -p cli --locked` 68144 → 64452 (1800 s),
  `target/release/psxrs-build.exe relink --outdir target/packages/fl60
  -o FirstLight --machine` 9456 → 50488 (900 s). Saved prior host
  FF0610F6… as `target/fl60-retire-release.exe`. 6310 module bins,
  unchanged image and pipeline cache, manifest updated by relink
  (includes runner hash). CLI = player. SHA256 host, image, manifest,
  pre-play pipeline cache:

      910206F197FF64675FBE1D9136C5198E5E75863034ADDE5B1C42274043E44B38
      F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
      178A85CF92993C5729B113CE2B04B77C3C9A62229C089322A87945F99184FF13
      12A7320F8F40D70D6BB255A4E467D89C51F3848DB119113EF3440C2AD4AB27E8

### 00:34:43 `build/play/20261213-003443-retire-coverage`

`PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-coverage`
(810 s). Ordinary path, no checked/queue switches, no discovery, frames
ahead off. pwsh 71824 (conhost 39988) → py 71660 → Python 71980 →
FirstLight 75052 → lift-image 50600 and conhost 38036. Verified player
path, shared sections and bus 02 by log and nvidia-smi +7 s. Two Chrome
processes on 02 before launch, 66 MiB 0%, both controllers code 0,
latest 153/4101 records 11796/11797 before launch.

408.1 s, 58/58, 32 captures, quit, harness/player/lift 0. CPU load
7/19.1/25% low/mean/high. No runtime faults, cleanup errors, reported
leaks or unpaired F6 (8876 paired). Presentation detached +53 ms,
DestroyWindow true +162 ms. Recorded PIDs gone, 02 idle 47 MiB,
controllers code 0, no new System 153/4101. Run metadata and post-run
host/image/manifest hashes matched above. `player.out.txt` and
`report.json` SHA256:

    9A2DFBFA04F56C38E8F015C0643FBE42D9FE8B7C1D54A7752E406A5F05A2C095
    29EC0866FD64353316DF3CC023AEF8FC009D096B0CB113FF1A854FDC6836967F

`PrintWindow` Python 68308/71364/74612, HWND 43386070 owned by
75052 at 027/029/031. Reviewed `legs.jpg` including all three:
move prompt 024–028, moved past booth to Circle prompt 029–030,
green rack and ESCAPE DOCKS 031–032. LUp 364.46–376.45, Circle+LUp
387.72–399.72 front seconds, neutral right stick and both releases.
Offline `py -c` local fl60-review with retire glob 50288 and
`py <temp>/fl60_cov.py` 71432, `py -c` width/residue cross-check
32312 (30 s each, 0). 337 wave pairs
validated, none new, 337 built at boot, one 0.3 ms creation at
+19.35 s, no movement-window builds.

`play_fl60_legs` seconds 2–11, capture-free. Diagnostic, not a speed arm.

| Hold | harness s | guest n/FPS | p50/p95/p99 ms | shown n/s/FPS |
|---|---|---|---|---|
| Walk |366.53–375.53|158/17.627|57.234/60.398/67.350|126/7.1/17.746|
| Neon |389.78–398.78|72/8.116|114.543/205.725/263.895|56/7.2/7.778|

Spawn Unix 1797140083.8932421, frame origin 1797140084999 ms.
Same complete 250 ms buckets and flip-end denominator as above.

| Hold | [a,b) Unix ms | ends | reads / read looks / programs / batch waits ms per flip | descriptor MB |
|---|---|---:|---|---:|
| Walk |1797140450500–1797140459250|154|26.074/18.152/18.122/5.818|1.403|
| Neon |1797140473750–1797140482500|70|36.641/24.026/34.584/9.122|2.067|

**Applicability.** Every one of 75,798 releases was
`c0054902/0000062f/23000000/00000008/00000000` (header, event,
control, high address, unused high data), select 1 interrupt 3,
four bytes, address mod 8 zero. This matches the exact checked
body, including unused fields. All **191/191** waited releases were
snapshot eligible, mapped, deferred empty, follows, no queued overlap.
189 wave reads-any (2409.1216 ms), two bounded (0.3161 ms).
Nonwaiting: 75,604 eligible, three rights-busy unknown, zero denied
or unsupported. Per-bucket calls/waits/ns reconcile exactly to the
original ReleaseMem retire rows (191/2223/2409437700), no errors.

- Walk: 1131 eligible nonwaiting, zero waited. Draw looks retired
  309 times, 96.0093 ms wait (0.623 ms/flip); oldest 23, 0.0452 ms.
- Neon: 1775 eligible nonwaiting, **91 eligible waited** across all
  35 buckets. All direct host writes against wave reads-any; 980
  waits, **1600.2637 ms = 22.861 ms/flip**. Separate cleanup 16.4785
  and notifications 25.9203 ms. Draw looks 71 retirements, 0.9867 ms
  wait; oldest 92, 0.1268 ms. These scopes are not additive with
  frame times or batch waits.

| Neon next packet | predicted blocker | releases | waits | wait ms | work packets |
|---|---|---:|---:|---:|---:|
| ReleaseMem | eligible release <100 µs |33|443|722.3751|0|
| WaitRegMem target met | eligible release <100 µs |26|128|193.0755|26|
| WaitRegMem target met | eligible release 100–999 µs |32|409|684.8131|32|

**Decision.** High applicability, but zero observed independent work
packets before the next release or target wait. For 45.1% of wait
time another eligible release immediately follows; grouping consecutive
labels could share a drain but cannot erase the first GPU wait. For
54.9% the next packet consumes the released word before the only
dispatch. Today's met result follows ordinary publication. It proves
neither the old word satisfied the mask nor the dispatch is independent.
All predicted next blockers are another reads-any host write within
1 ms *after* retirement, not a measure of slack. Raw guest polling is
unobserved. Do not enable synchronous checked publication as a speed
change or queue speculative success. Reopen overlap only with isolated
submission status, fault-safe ordered publication and evidence of
independent work or shorter actual upstream GPU execution.

**Next target.** Walking read looks cost 18.15 ms/flip with no
ReleaseMem wait. Split `measured/read_kinds.rs` LOOKS into batch,
texture, lone and program look calls/time, then separate `Ordered`
hazards, tracker lock contention, push query and stamp recording on
the same windows. The adjacent 10 s group ending 1797140465442 has
566017 draws, 38362 dispatches, 164 presents and 4998 ms renderer
first-pass looks; that broader timer includes descriptor work. Neon
group ending 1797140485451 has 346539/42467/84 and 3419 ms. Detailed
watch timers were disabled. Do not equate overlapping totals with
recoverable frame time. Preserve same-draw stamp and mutation checks.

### Dec 13 00:45 — retire-looks plan at 8f599853

Test whether walking and neon LOOKS are dominated by batch checks,
tracker lock acquisition, or the destructive query itself. Attribute
only the outer `measured/read_kinds.rs` call using its existing clock
and counts by batch size, texture, lone and program. Under
`PSXRS_DIAG_LOOKS=1` alone sample exclusive substeps in thread-local
`os::watch` instrumentation shared by GPU `Ordered`, the Windows
tracker and push query. Keep thread names, same-clock totals and
sample counts; compare with aligned `frames.csv` and renderer work.
Do not sum parallel workers as frame cost. No new guest operations,
waits or changes to release policy. After explicit lead release,
test nested counting, sample partition and watch behavior, fmt,
Clippy, style, build/relink retaining baseline and warm cache, one
supervised 810 s bus 02 `retire-looks` WATCH run. Verify movement,
hashes, PIDs and health. Commit diagnostics before optimizing.
Choose the largest evidenced safe CPU reduction, test equivalence
including invalidation, errors and epochs, measure CPU cost separately.

### Read-look diagnostic checkpoint `ab9f48ed` (plan `eafc6a42`)

`PSXRS_DIAG_LOOKS=1` only. `read_kinds::outer` keeps the frame
counter's existing outermost rule across reads and looks. Same two
clock reads, same ns as the frame counter. Charge to the finishing
Unix 250 ms bucket via a per-thread Instant/Unix anchor. Each worker
flushes independently outside its timed work. `diag looks ns <ms>
<thread>|<kind> ...` has calls, members, ns, samples, sampled ns,
then ten counts and ten exclusive ns in this order:

1. Ordered hazard checks, deferred handling and forwarding
2. Windows tracker remainder (including layout, scratch, answers)
3. pages mutex acquired immediately
4. pages mutex acquisition after WouldBlock
5. actual backend query with no written pages
6. query returning writes or failure
7. push protection calls
8. wave retirement within a hazard
9. valid members and grouping
10. report recording

Program = `Source::unchanged`, texture = direct `watched_texture`,
lone = `LookBatch::look` fallback (can include textures), batch =
nonempty `LookBatch::batch` by size. A batched texture is not counted
again. One xorshift choice per outer look, roughly 1/64 sampled; no
per-member clocks on the ordinary path. Sampled mutex acquisition
tries first and still takes the same lock. Subtract all nested child
time, including protection from queries and retirement from Ordered.
Uncharged remainder includes wrapper and timer costs. Per-query clocks
perturb small calls; compare sampled vs unsampled, do not extrapolate
raw sampled time by 64. Thread totals explain work, not additive
critical-path latency. Frame rows are since the previous flip rounded
to 0.001 ms; a bucket boundary generally cuts a frame.

**Gates** (Windows lift; no inherited PSXRS variables, Python bytecode
off, shell → cargo, exit 0). Tests added with change, no red claim.
`cargo fmt -p os -p gpu -p cli` 47112/73048 and individual fmt checks
73048 (120 s). 600 s gates:

- `PSXRS_DIAG_LOOKS=1 cargo test --locked -p gpu -p os -p cli --lib
  --bins --quiet -- look watch read_kinds deferred wave_flight`
  69948 → 58356: CLI 48, GPU 51 (1 ignored), OS 3. Nested read/lookup
  suppression, worker isolation, bucket size edges, counts, query
  errors and watch/ordering regressions.
- `cargo test --locked -p cli --test style --quiet` 74968 → 43408
  (2 passed), `cargo clippy --locked --workspace --all-targets --
  -D warnings` 74968 → 51004. Diff check clean.
- `cargo build --release -p cli --locked` 75768 → 66204 (1800 s).
  `target/release/psxrs-build.exe relink --outdir target/packages/fl60
  -o FirstLight --machine` 34088 → 60296 (900 s). Kept pre-diagnostic
  910206F1… in `target/fl60-pre-looks.exe`, checkpoint CLI as
  `target/fl60-looks-A.exe`. 6310 module bins. SHA256 A = player,
  unchanged image, new manifest, unchanged pre-play pipeline cache:

      D5293FBF84A3010F3A46FF800D296CF578D8102C746E62721750CA1753A9F51E
      F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
      48DED89DD064F4F4C0AEC4D1E2CBE6F891E963E6BD946DC69B73C82236405D8E
      12A7320F8F40D70D6BB255A4E467D89C51F3848DB119113EF3440C2AD4AB27E8

### 00:51:57 `build/play/20261213-005157-retire-looks`

`PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --env PSXRS_DIAG_LOOKS=1 --label retire-looks`
(810 s). Frames ahead off, no discovery. pwsh 69196 (conhost 68008)
→ py 21880 → Python 74264 → FirstLight 71200 → lift-image 73176
and conhost 64532. Verified player path, shared sections and PCI bus
02 by player log and nvidia-smi +7 s. Pre-run two Chrome processes,
67 MiB idle, controllers code 0, latest 153/4101 records 11796/11797.

407.6 s, 58/58, 32 captures, quit, harness/player/lift 0. CPU
6/19.1/25% low/mean/high. 8901 paired F6, zero unpaired. No runtime
faults, reported leaks or cleanup errors. Presentation detached +89 ms,
window destroyed +191 ms. Recorded PIDs gone, bus 02 idle 47 MiB,
controllers code 0, no new 153/4101. Metadata and post-run hashes
matched the player, image and manifest above. Player log/report SHA256:

    2CB3297A18AF3F178B9A7059DB3A7B66D3ACA7FAF6DFBA006CB921DBA3078DF0
    0A3E99B67BE502FEC7A90263420CD5617826BCD470771E8C230188E106CD357D

`PrintWindow` Python 6332/51648/69800 HWND 33687168 owned by 71200
at 027/029/031. `legs.jpg` reviewed: move prompt through 028, walked
past booth to Circle prompt 029–030, neon and green rack, ESCAPE
DOCKS 031–032. Neutral right stick, LUp 364.01–375.98, Circle+LUp
387.19–399.18 and both releases. Offline `py -c` local fl60-review
with retire glob 65800, `py <temp>/fl60_looks.py` 40056, `py -`
worker and query count check 74888, 30 s each, exit 0. 337 wave
pairs validated, none new, 337 built at boot, 0.3 ms creation
+19.17 s, no movement-window builds.

| Hold | capture-free s 2–11 | guest n/FPS | p50/p95/p99 ms | shown n/s/FPS |
|---|---|---|---|---|
| Walk |366.08–375.08|157/17.541|57.876/61.588/74.352|126/7.1/17.746|
| Neon |389.25–398.25|72/8.069|114.668/206.904/268.496|55/7.1/7.746|

**Reconciliation.** Spawn Unix 1797141118.2575412 s; frame origin
1797141119346 ms. Whole log 56,045,773 calls, 183,911,785 members,
876,458 samples. 100075.436 ms vs 100105.530 ms over 11336 flip
rows (−0.030%; not exact; rounding alone cannot explain the full
gap, worker tail flush at shutdown not guaranteed). Compare complete
250 ms buckets vs flip ends in the same interval, not complete
interval counts. All 35 buckets present in each hold.

| Hold | Unix ms [a,b) | ends | diagnostic / frames ms | diagnostic / frames ms per flip |
|---|---|---:|---:|---:|
| Walk |1797141484500–1797141493250|154|2855.441/2866.462|18.542/18.613|
| Neon |1797141507750–1797141516500|70|1706.816/1702.317|24.383/24.319|

**Worker attribution.** Calls, members and ns include unsampled
work. No direct texture calls; this does not mean no texture use.

| Hold / worker / path | calls | members | ms/flip | samples | unsampled / sampled mean ns |
|---|---:|---:|---:|---:|---:|
| Walk gpu-looks batch |489456|5923498|10.631|7604|3317/5130|
| Walk gpu-binds lone |1413156|1413156|4.941|22199|531/1028|
| Walk gpu-commands program |462621|462621|2.970|7228|980/1541|
| Neon gpu-looks batch |288725|3765655|14.983|4566|3608/5167|
| Neon gpu-binds lone |647322|647322|5.416|10199|579/1003|
| Neon gpu-commands program |280369|280369|3.984|4347|981/1888|

Batch mean 12.10/13.04 members. Sizes 1, 2–4, 5–8, 9–16, 17–32,
33+: walk calls 3130/82636/81843/260872/58950/2025, neon
1422/40717/39743/161275/44896/672. 9–32 alone costs 8.22/12.72
ms per flip. Adjacent renderer groups ending 1797141499856 and
1797141519889: 563088/348652 first passes, 5078/3436 ms across
163/85 presents, 1777/665 ms bind waits. The first pass includes
descriptor work. The workers overlap: this supports pressure on
the look stage, not a prediction of recoverable frame time.

**Exclusive sampled percentages** (remaining share = wrappers).
Ordered excludes wave retirement; tracker excludes grouping, mutex,
backend and record. Empty and nonempty exclude protection time.

| Hold / path | Ordered | tracker | lock fast / busy | empty / nonempty | protect | retire | group | record |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Walk batch |13.22|26.13|0.78/0.61|32.00/2.08|6.29|6.12|4.97|6.11|
| Walk lone |21.32|25.82|3.85/20.80|16.41/0.05|0|0|0|3.74|
| Walk program |18.82|20.63|2.28/37.89|11.59/0|0|0|0|2.57|
| Neon batch |16.99|27.03|0.82/0.78|31.48/2.40|6.36|0.57|5.42|6.36|
| Neon lone |16.30|26.63|3.89/22.60|18.10/0.11|0.08|0|0|3.92|
| Neon program |40.66|16.21|2.20/24.08|9.62/0|0|0|0|2.12|

Only six/two sampled batch retirements, so that share is noisy.
Median bucket empty query share 34.87/33.93%; program Ordered
10.76/12.01% (neon aggregate skewed). Busy acquisitions batch
782/7604 and 349/4566; lone 2357/22199 and 1124/10199; program
2024/7228 and 1044/4347. Every sampled batch reached both Ordered
and tracker, backend calls matched records. Empty 56440/57444
and 34866/35655; lone 22180/22199 and 10175/10199; program all.
The last push line has 127.2M reports and 296.98M clean stripe
passes. Empty does not imply clean: an armed subset also answers
empty. Query timing includes stripe acquisition. Sampling adds
clocks inside the lock; estimates describe this run, not a speed arm.

**Selection.** Reduce push report work under the pages mutex on
every union. Its mutable hot state, counters and print cadence have
no other consumer. Move them under that existing lock; keep stripe
locks and the exact harvest, report, layout and epoch boundaries.
Measure clean stripes and armed subsets of a partially clean stripe
against the diagnostic checkpoint with profiling off.

`py -` 30272 (30 s, 0) located the whole-run mismatch at shutdown.
Cumulative diagnostic minus frames at the four hold edges: +16.286,
+5.265, +0.099, +4.598 ms; at Unix 1797141523500 **+0.056 ms**.
Final bucket 1797141523750 has only gpu-commands, not gpu-looks
or gpu-binds. Flip ends at Unix 1797141523782 and 1797141523877 ms
account for 48.094 ms of frame LOOKS vs 8.51 ms logged there. Exclude
the partial tail; do not impute missing worker time. Both selected
windows precede it.

### Windows push optimization `09d7abde`

`write_watch_push::State` now lives in `Pages`, exclusively borrowed
by `Pages::report`. All destructive queries and their recordings
were already serialized by this mutex. Removed two redundant mutex
acquisitions and an atomic swap **per union**. Harvest counts exactly
once per report, so the multiple of 200000 gives the same progress
cadence. Harvest directly into existing bounded scratch, converting
page numbers to the same runner addresses in place before recording.
Only the block is shared with host disarming. Stripe locks, hot
streaks, report failure/disable behavior, scratch cap, layout reads,
per-union epoch advancement even on empty and in-flight invalidation
are unchanged. No public release policy changes.

**CPU comparison**, profiling off, no device. `PSXRS_LIFT_BENCH=1
cargo test --release --locked -p cli --bin psxrs-build
batch_cost_when_enabled -- --nocapture` 73864 → 73872 at `1d65d64c`
(benchmark extension only after `ab9f48ed`). Saved A test executable.
B release CPU tests below produced the corresponding B executable.
`PSXRS_LIFT_BENCH=1 target/fl60-looks-bench-{A,B}.exe
batch_cost_when_enabled --nocapture --test-threads=1`, shell 72968
→ 74964/64072/69380/74568, A/B/A/B, all 0, 600 s bound. Each
number median of seven rounds of 64 shuffled draws repeated 128
times (OS 16). Clean summaries vs a partial stripe forcing armed-word
checks for low bindings, synthetic block, no competing worker.

| ns/draw | A1 | B1 | A2 | B2 |
|---|---:|---:|---:|---:|
| clean 1 |104|76|103|76|
| clean 12 |517|363|510|359|
| clean 20 |859|603|844|620|
| partial 1 |120|97|118|100|
| partial 12 |562|446|557|427|
| partial 20 |890|675|907|644|
| OS 12 |2894|2762|2777|3088|
| OS 20 |4949|4605|4608|5124|

12/20 clean push −27–30%, partial −21–29%. OS fallback mixed;
no OS speed claim. Identical 800k progress counts. This measures
CPU cost for empty queries, not real contention, dirty rates or FPS.

**Final gates** (exit 0, no inherited switches). CLI fmt/check
49580 (120 s). 600 s CPU gates:

- `cargo test --locked -p cli --bin psxrs-build --quiet -- watch
  harvest` 72924 → 72836, 48 passed. `cargo test --release --locked
  -p cli --bin psxrs-build -- unions_record_only hot_streaks_follow`
  72412 → 63424, 2 passed. New tests, no red claim: distinct and
  merged union epochs, no scratch carryover, singleton history,
  device writes, mapping invalidation, hot-page state across threads
  and alternating single/batch reports. Existing oversized scratch
  and injected failure assertions retained.
- `cargo test --locked -p os -p gpu -p cli --lib --bins --quiet`
  64912 → 42424 CLI 296, GPU 800 (3 ignored), OS 154 passed. CLI
  fault text from injected errors. `cargo test --locked -p cli
  --test style --quiet` 64912 → 71932, two passed. `cargo clippy
  --locked --workspace --all-targets -- -D warnings` 64912 → 63036.
- `cargo build --release -p cli --locked` 75360 → 70928 (1800 s).
  Saved `target/fl60-looks-B.exe`, SHA256
  `1312F83332D89C2E15631D69079AE81D0C897530702F234834F868C1C76BDFFA`.
  Package remains warm on A, still matches `target/fl60-looks-A.exe`.
  No B relink or comparison run. Next: separately granted matched
  movements, diagnostics off; compare both worker pressure and shown
intervals before attributing a gameplay improvement.

### 01:06 Dec 13 — retained Windows lift A/B plan, 494c29e5

Analysis/preparation until lead releases the gate. Pin A/B, verify
player, headless runner, retained image, manifest and warm caches
around each identical relink. Inspect bus users without disturbing
them. No launch beside an owner's game. Diagnostics off, no discovery
or frames-ahead override. One strict supervised `fl60-watch` B check
on 02, then only if clean, A1/B1/A2/B2 sequentially on 04 per lead
ledger, each 720 s with 810 s outer. Check owned PID tree, bus,
captures, exits, faults and controller health before proceeding;
stop on mismatch/reset/fault and retain evidence. Verify prompt,
translation, Circle, rack and releases. Compare capture-free seconds
2–11 on matched workloads only: guest complete intervals and tails,
shown aggregates, looks, creation, descriptor traffic and concurrent
load. Pair B−A within each round. Do not combine the 02 check with
04 results or infer lock contention directly from timers left off.

#### Retained arm protocol (plan `c96a9e80`)

Lead released after 8505 tests, formatting and workspace Clippy.
Windows lift, Python bytecode off. No inherited PSXRS switches.
`target/fl60-looks-{A,B}.exe relink --outdir target/packages/fl60
-o FirstLight --machine` (900 s) once before each arm. Verify previous
package before relink, next after relink and before launch. Both
`FirstLight.exe` and `FirstLight_data/psxrs-lift-run.exe` must match
the retained executable. SHA256 pins (A/B, A/B manifest, lift-image,
runner.c, pipelines.bin, aggregate cache in order):

    D5293FBF84A3010F3A46FF800D296CF578D8102C746E62721750CA1753A9F51E
    1312F83332D89C2E15631D69079AE81D0C897530702F234834F868C1C76BDFFA
    48DED89DD064F4F4C0AEC4D1E2CBE6F891E963E6BD946DC69B73C82236405D8E
    022c2932a3cff41104494d14985fba588bed680cbfc5979a26feacfefdcf5d0e
    F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560
    3421797648445C6D0216CF34F571D5501904BDC39C203B0B6A7C57F02552584F
    12A7320F8F40D70D6BB255A4E467D89C51F3848DB119113EF3440C2AD4AB27E8
    B916BA510F8810DC724631BB704294100DDAED60F2F2941776CFF2342D942FC7

Aggregate = SHA256 of concatenated filename UTF-8 + raw SHA256
of file bytes, sorted Windows paths under cache, 6311 `.bin` files.
Predicted B manifest by substituting only the runner digest in A.
Before grant: offline pins 74136, 70492→46808. Bus 04 at ~5 GiB,
Explorer 19392, NVIDIA Overlay 27316/5608, WebView2, GitHub Desktop,
SearchApp, shell, input, settings and Claude. WDDM process memory
counters (Explorer 4557 MiB, Overlay 2075 MiB) are not additive.
No game identified; no change to desktop processes.

`PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus BUS --seconds 720 --label looks-ARM` (810 s each).
No discovery, diagnostics or frames-ahead override. Check GPU clients
before launch, then harness bus guard and 4 s progress/fatal guard.
System 153/4101 baseline records 11796/11797. `PrintWindow` on
the player's own HWND at 027/029/031. Paths below relative to
`build/play/20261213-`, supervisor logs in `target/looks-ARM.out`.

#### Blocked — `010916-looks-qual-b` on 02, system idle sleep

01:09:06 shell 70140 → relink 72960 exit 0; cache helpers
69972/71992 (A before, B after). Shell 66624 (+68756 conhost),
preflight 65800 verified B again. Only Chrome 32428/35696 on 02,
67 MiB / 0%. 01:09:16 → py 75256 → Python 72224 → player 62496
→ image 72384 (+72776 conhost). Confirmed paths, bus by log and
nvidia-smi +1.4 s, frames ahead off, run.json hashes as pinned.
3888 modules read, 910 graphics and 337 wave pipelines queued in
420 ms. At +111.8 s CPU 12%, 3181 MiB / 12% GPU, frame 4336.

Accepted presents 4395/4403/4411/4417/4417 at +113.64/113.89/
114.16/114.44/114.72 s. Last frames.csv end 113216.678 ms from
frame origin. System Kernel-Power 42 record **11800** at 01:11:12:
entering sleep, reason System Idle. At 01:11:17 (+120.5 s),
supervisor logged no presentation progress for 4 s; PID 62496
quit pipe deadline exceeded, worker cancelled. Kernel-Power 107
record 11802 reported resume; Kernel-General 1 record 11803
advanced time from 01:11:25.818 to 04:57:24.500 local. Log tail
shows 13558722 ms audio and 13558720 ms event wait spanning
this gap. No Vulkan loss or fatal signature found. Progress stopped
around the sleep transition; no attribution to B.

810 s outer reported timeout, exit 143. No result.json, report.json
or confirmed clean player/image exits. Five decodable 1920×1080
harness captures through 005-start only. No PrintWindow stage,
movement or valid cuts. **No retry and no 04 launches.** Preserved
SHA256 player.out.txt / steps.jsonl / frames.csv / run.json /
target/looks-qual-b.out:

    646B92816946A769AA5016EB3AEB16B505ABEE0423DEA50A23735C22C93ED1C7
    B1511322FFEE3233F8CC64AC60119A542559A20D0104061F29F58A2F091404BA
    8205934811F53E05F5E7878D80160E27BF6D43BBC95EB60E1C3C451F233A2718
    1F7302F3D7B66DC07E1A0E2B84FBDCA91183C1B21E156AB790A27A810E261FC8
    FDB40D12EE30CADE1E272C59068B3589D18A241CA2AAFDE2884A8C0667183927

04:57:43–04:58:08 all recorded run PIDs absent. No new 153/4101,
both NVIDIA controllers code 0, both responsive, idle 94/326 MiB
on 02/04. Offline `py -` timeline 76524 and image decode 76088;
post-stop package check 66788→68740 (30 s, exit 0), full B pins
and cache unchanged. Sleep crossed the report deadline. Release
slots; fresh qualification grant needed with system awake for the
bounded run. No power settings changed.

#### 04:59 Dec 13 — retry1 blocked at session preflight

Lead ledger 110–116, same `c96a9e80` plan with `-retry1` labels.
Require active session and viable owned-window capture before any
arm. Each 810 s arm would include relink through cleanup under a
checked thread-scoped `ES_CONTINUOUS | ES_SYSTEM_REQUIRED` request,
cleared in `finally` and bounded by supervisor thread lifetime.

04:59:18 `quser` showed the supervising session 1 disconnected.
`qwinsta` confirmed session 1 Disc, console 2 Conn, no Active user.
Read-only `py -` 52228 (bytecode off, exit 0) independently found
session 1 WTSConnectState 4 (Disconnected), active console ID 2,
1024×600 metrics, `OpenInputDesktop` with read access failed with
error 5. Cannot establish interactive capture viability. No window
created, no screen capture, input, session or power change.

04:59:29 offline checks 69324→65968 (30 s, 0) matched retained A
and B, installed B player/runner, manifest, image, runner.c and
6311-file cache pins above. Both controllers code 0. Bus 02 94 MiB
0% (Terminal/Chrome), 04 331 MiB 0% (desktop apps/overlay), no
game identified. No FirstLight or lift-image running. No power
request acquired, relink, GPU launch or retry1 run directory.
No performance observations. Resume only after reconnection of the
supervising session and a fresh preflight.

#### 05:51 Dec 13 — retry1 resumed at `71384fd5`, stopped in intro

Session 1 Active rdp-tcp#7. WTS active and input desktop readable.
Hidden/unpainted scratch windows failed the initial capture probe;
after pumping paint messages the owned nonactivating 200×48 probe
gave a nonuniform PID-verified `PrintWindow` (71864 HWND 4128850;
again 31228 HWND 28575146 inside the arm). No screen copy, input or
unlock. Preflight 75524→73648 verified installed B and retained A/B
above. 02 Chrome 32428/35696, 63 MiB 6%; 04 desktop/overlay apps,
783 MiB 7%, no game identified. Both controllers code 0.

One 810 s outer bound for relink through cleanup. pwsh 72836,
thread 69120 `SetThreadExecutionState(0x80000001)` returned
0x80000000 at 05:52:47. In `finally`, same thread cleared with
0x80000000, returned 0x80000001 at +35.77 s. Thread exited. No
display request or power plan change. WTS and desktop checked
while waiting for the capture stages. Python bytecode off.

`target/fl60-looks-B.exe relink --outdir target/packages/fl60
-o FirstLight --machine` 76780 exit 0. Cache checks 15152 / 75248 /
76500 before relink, after and at launch: retained B, host, runner,
manifest, image, runner.c and all 6311 warm cache files as pinned.

`PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --label looks-qual-b-retry1`. Shell above
(+9612 conhost) → py 76996 → Python 71624 → FirstLight 72936 →
lift-image 75944 (+71500 conhost). `build/play/20261213-055256-looks-qual-b-retry1`.
02 confirmed by log and nvidia-smi +1.4 s, no diagnostic switches,
frames ahead off. run.json pinned hashes matched. 3888 modules,
910 graphics and 337 wave pipelines queued in 446 ms, all 337 wave
built at boot. CPU low/mean/high 10/14.7/19%; 02 2440 MiB 9%
at +20.7 s.

**Failed qualification, 1/58.** Accepted presents 488 from status
+19.53 through last status +23.16. Guest interval 3754.286 ms
from +19.518 to +23.272, 268220672 texture bytes, 497.695 ms
reads including 38.995 ms looks, zero modules/pipelines in that
row. One 0.3 ms wave creation at +23.299. Intro shot began +23.41;
front received capture at front +23.34, quit +23.49, capture
completed +23.90. Guard logged four seconds without observed progress
and quit acknowledged at harness +23.97. Reviewed 1920×1080
`game/captures/001-intro.png`: dim First Light title and Cross prompt.
Final front metrics at 24.0 show **520** presents, 521 guest rows.
Progress resumed, but no fresh status reached the guard during
capture. This is not evidence of a continuous four-second GPU hang.
No attribution to the push change; retain the strict stop.

Harness 1, player 0 after quit, 25.3 s, runtime faults empty, lift
status 0, zero reported leaks, F6 363 paired/0 unpaired. Presentation
detached and DestroyWindow succeeded. No movement, owned player
PrintWindow stage or comparison cuts. **No 04 launches or retry.**
SHA256 player.out.txt / report.json / frames.csv / steps.jsonl / intro:

    246CF2D83AD2A77C63B635BDF97B4C7BC30B3CE1EB8F862BCBB5E606AD463296
    4CE3481EA508530A297895EDE6FF47FF5F772EBFECEF931D560DA81466B37222
    4C68B85D19A3D9F792CC06F4881E86E37DF79A0DECDCAA60E825ED0850B172DA
    83D4E89B15B2738D606FEEA9449C704692864F22B3E85C636B09DE245C395F64
    644033559B8893821C55145B92942E3727B402B93533E22012AB591D1C601650

Offline `py -` 44528/58912 status and frame alignment, image review.
Post-run 75032→2308 reverified B and full warm cache. Recorded PIDs
gone, session active, no new System 42/153/4101, controllers code 0,
both GPUs idle 126/815 MiB. Release slots. Next investigate observing
accepted presents through capture without extending the deadline.

#### 05:55 — Windows lift capture boundary plan (`51f3312d`)

Replay retry1 with a fake clock and pipe through `QuietRun.capture`
and the real guard, including a watchdog tick during the shot. In
`scripts/play_supervise.py` and `scripts/play_lift_run.py`, ask once
for synchronous status on the existing command path only in the
last second of the strict presentation budget before a capture.
Bound by remaining time. Never pause the watchdog, count a shot
or guest frame, or renew on a stale or late reply. Keep discovery,
unsupervised runs and movement polling unchanged. Focused Python
tests first: actual commands, timing, stall and failure controls;
full play suite after lead release. No launch, relink or build.

#### 05:58 — capture-boundary correction `034900c4` (plan `d00ea2d4`)

The strict guard now supplies the remaining status budget only
when 0 < time left ≤ 1 s; expired means stop. `QuietRun.capture`
does one synchronous `status` before requesting the shot in that
case, on the existing command thread. Recheck the overall last-second
exclusion after the call. Record the fresh frame for shot metadata;
only the original guard's validated, increasing `accepted_presents`
received before expiry renews its 4 s clock. No guard lock across
the exchange, timer suspension, new reader or movement observer.
Discovery opts out and keeps its existing pipeline rules.

**Replay.** Offline `py -` 51232 (30 s, 0) read saved `steps.jsonl`
action timestamps. Retry1 intro was the sole shot, 0.12 s left.
Neither `005157-retire-looks` nor `003443-retire-coverage` would
trigger at any of 32 shot starts each (minimum 2.79/2.81 s left).
Those are rounded log timestamps, not new game runs. The replay
feeds 474 at 19.27, 488 at 19.53, still 488 at 23.16. At 23.41:

- Before: `capture captures\001-intro.png` → watchdog tick at
  23.54 → `quit`, even in the recovery fixture.
- After: `status` (120 ms budget) → hypothetical 494 at 23.44 →
  `capture captures\001-intro.png` (4 s command cap); tick 23.54
  passes, shot returns 23.97. Deadline 27.44, not 27.97.
- Same guest frame 493 but still 488 presents: `status` → `capture`
  → `quit` during capture, deadline remains 23.53. Missing, invalid,
  stopped, decreasing, timed out or at/after deadline: `status` →
  `quit`, no shot. Already expired: `quit` only. Real watchdog
  thread can quit during a blocked status, and cannot be revived.
  No extra poll with recent progress, ordinary runs or discovery.

**Gates**, `PYTHONDONTWRITEBYTECODE=1`, shell → py, no GPU.
`py -m unittest discover -s scripts -p test_play_supervise.py -k intro`
71124→70816 red (30 s, 1; original missed status; repeated subtests
also exposed fixture shot numbering, reset per case). Without filter
67876→71632 14 passed, final 77132→73156 17 passed (30 s, 0).
After lead release `py -m unittest discover -s scripts -p test_play_*.py`
66696→62556 **137 passed** (60 s, 0). Diff check clean. Retained
A/B, B package host, runner, image, manifest, pipeline and 6311-file
aggregate match prior pins. No Rust build, relink or gameplay.
The player's actual response within 120 ms is unknown. Recommend
fresh strict B qualification on 02 after review, same pins and
power/session controls; do not assume it will clear the intro.

### 06:00 Dec 13 — retry2 at `60a03ee5`: 02 B and 04 A1 clean, 04 B1 device lost

Lead reviewed supervisor, 156 independent play tests. Execute retained
plan `c96a9e80`, exact pins in Retained arm protocol. `PYTHONDONTWRITEBYTECODE=1`,
no inherited PSXRS switches. For each row, one 810 s outer covering:

1. `target/fl60-looks-{B,A,B}.exe relink --outdir target/packages/fl60
   -o FirstLight --machine`, exit 0 each.
2. `PSXRS_FL60_SUPERVISE=1 py scripts/play.py fl60-watch --source
   target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
   --bus BUS --seconds 720 --label looks-ARM-retry2`.

Verified retained executable, packaged host and headless runner,
image, runner.c, manifest, pipeline and aggregate cache (6311 files)
before/after relink, before launch and after run. B→B, B→A, A→B.
run.json host/image/manifest match. Shared switches Vulkan, lift
progress, WHERE=10, bus and frame CSV; frames ahead off, no diagnostics
or discovery. Session 1 rdp-tcp#7 active, WTS and input desktop
checked, nonblank PID-owned 200×48 `PrintWindow` probe each time.
Supervising thread set 0x80000001 (previous 0x80000000) and cleared
in finally with 0x80000000 (previous 0x80000001) on the same thread
each time, including failed B1. No display request or power changes.

`build/play/20261213-HHMMSS-looks-ARM-retry2`, matching supervisor
logs `target/looks-ARM-retry2.out`. PIDs in order:

| ARM / bus / HHMMSS | supervisor (+conhost) / thread | probe / relink | py → Python → player → image (+conhost) | outer s |
|---|---|---|---|---:|
| qual-b / 02 / 060019 |61004 (+70472) / 55208|68248 / 69840|75640→76292→58588→75444 (+76048)|449.61|
| a1 / 04 / 060813 |73320 (+71624) / 60376|76384 / 74392|48936→75960→76412→67176 (+77632)|442.95|
| b1 / 04 / 061555 |74132 (+72356) / 71844|44828 / 64260|58624→74500→65580→67844 (+74100)|38.67|

Cache helpers 65316/75820/76132/70380, 57016/73204/23596/31932,
75264/73200/73588 and post-failure shell 76564→64304. Checks
before advancing: recorded processes gone (65316 reused by a later
py process, also gone), controllers code 0, no new 42/153/4101
through A1. PCI bus confirmed each by log and nvidia-smi +1.4 s.
02 Chrome only; 04 WebView2, NVIDIA Overlay, GitHub Desktop, Search,
Explorer, shell, input, settings and Claude on both starts. No game
beside the player. Start MiB / GPU % 138/0, 1003/0, 1093/7.
Whole-run CPU low/mean/high % 11/21.2/26, 10/20.7/29, 14/15/16.

**Capture boundary.** Offline `py -` 62336: no pre-shot poll
triggered in any arm. Minimum remaining budget at logged shot
actions 2.79/3.10/1.86 s respectively; B1 stopped on a fatal
signature, not the progress timer. All queued 3888 modules read,
910 graphics and 337 wave pipelines (414/417/407 ms); sole in-frame
wave creation each near +19 s (0.3/0.4/0.3 ms).

**Clean runs.** Qual / A1: 406.6/401.6 s, 58/58, 32 game captures
and three PID-owned window captures each; quit, harness/player/lift
0, DestroyWindow succeeded, no runtime faults, leaks or cleanup
errors, F6 paired 8916/9427, unpaired zero. `PrintWindow` helpers
72408/71648/68008 HWND 985708 and 63952/72896/66496 HWND 21367102
at 027/029/031. Offline Python 71060/64312 reviewed logs, cache
pairs (337 validated, none new) and generated legs.jpg. Visually
checked both: 027/028 left-stick prompt at booth, 029/030 translated
view with Circle prompt, 031/032 green canoe rack and ESCAPE DOCKS.
Animation, glare and neon decay vary. Right stick neutral. Front
LUp press→release 363.03→375.01 / 358.65→370.68, Circle+LUp
386.19→398.19 / 381.49→393.48, both released.

Capture-free seconds 2–11 after acknowledgements (`play_fl60_legs`).
Complete guest intervals, front metrics shown counts over their own
span. Zero module/pipeline creation in all four cuts. **Different
buses: these are individual observations, not a pair.**

| Arm / cut s | guest n/FPS | p50/p95/p99 ms | shown n/s/FPS | looks / batch waits ms per flip |
|---|---|---|---|---|
| 02 B walk 365.11–374.11 |161/18.071|55.675/59.066/62.988|129/7.2/17.917|15.163/5.647|
| 02 B neon 388.27–397.27 |73/8.213|114.022/204.425/266.816|56/7.1/7.887|20.386/10.007|
| 04 A1 walk 360.73–369.73 |177/19.759|51.625/55.361/57.675|142/7.1/20.000|20.375/6.685|
| 04 A1 neon 383.56–392.56 |83/9.337|99.730/175.855/236.142|64/7.1/9.014|25.292/10.080|

In row order: submits/flip 2.14/7.79/2.09/7.76; descriptor bytes
per flip 1401064/2045943/1430697/2058712. In-cut CPU/GPU samples
24/36, 23/49, 26/38, 22/49 %. Offline Python 74088: overlapping
renderer groups ending +371.58/401.69/371.51/391.54 s had
10.206/7.011/6.268/6.681 ms bind wait per present. These are wider
groups, not direct lock measurements. No movement observer added.

**B1 stop.** 29.4 s, 1/58. 04 4187 MiB 60% at +20.4 s.
Accepted presents 596 through +23.39. Intro shot requested +23.64,
no capture completed. Guard reported device lost +24.2; capture
and quit pipe closed (109), cleanup quit deadline, harness/player
1/1. `player.out.txt:319–323,997–1001`: Vulkan fence wait −4,
IP unknown 0x201795880 precision 0x10, device write V#1
0x868020000, draw command buffer 6 word 1314 DrawIndex2 not run.
Fatal queue submit −4, submitted owners retained until exit.

Loss ring 9900–9910. 9907 has 68 bindings of 929b8015, 9908
d7fe6238 ×4 (ready **or failed**, not completion proof), 9909/9910
13/5 draw bindings. Offline Python 30164 compared last four against
`20261212-223551-watch-a1` queues 16817–16820, predating the push
change. All 38 printed lane/draw binding rows identical after
stripping whitespace at ends and replacing `pipeline 0x[0-9a-f]+`
with `pipeline` (LF join, SHA256
`dfe0f17b5874702eecfc6946e50fa68e8d031434501a982e4db898beb7524322`).
Recurring signature, not proof of faulting instruction, resource
identity or cause. Different IP and unexecuted word from WATCH.

System 153 records 11851–11853 Video11 GPUID 400 at 06:16:19,
4101 record 11854 driver recovered 06:16:20, Application 1001
12490/12491 LiveKernelEvent 141. At 06:16:39 all owned processes
gone, session active, both 5090s driver 616.92 responsive, controller
codes 0, 02/04 48/1081 MiB at 7% each. B pins and full warm cache
intact. **No retry, A2/B2 not launched. No same-bus delta.**

Preserved SHA256 player.out.txt / report.json in arm order,
then B1 game/lift-run.log, steps.jsonl and frames.csv:

    FEFE24D95FFDE9E6FF34EA08A43B75FDA4CCFCD17F7BD7B5295D97FDCFCDCDA4
    7314F0AC066D35EFDEFB8B53F31F108B22BBD774668E3A52EA9AFAA0C3B6B63D
    7AA324412191AB60211C4474F0C8E0D9B64DB1DA610060C5DBBF51C3DE1F6890
    DB40DC4E202064426C9181DAB7DFAE3775A4AC2B340F4A8B2B54FF8CCCCCFF98
    379FEF500D28072CDABA700ECB42F3EFB32CC0FFA19584E28CF9A4E384F394B6
    157888AB0F897FD596B9A7973FE4680A92D5BA35F444E8C2B9829C3A4F25E4D2
    A5816734601037CA1EF2D94515B0A5C451D0857052DEFE65FDC41921334B1BBC
    366A980D26298217EE0FEED89BB31EC824CB853ABE4624D20F771781188978F6
    52CD00D13F414675DE578C8096FD51C2C9C445062E540E8432C9448D1092FD78

### 06:19 — CPU-only loss audit plan at `3bf37811`

Read retained loss rings, successful boundary traces and prior
FLWIN-BASE/WATCH evidence. Separate reporting range from producers,
GPU IP from guest addresses, fence observations from completion proof.
Trace generations, ranges, overlap, barriers, command/descriptor
ownership and reset on success and failure. Compare retained source
with integrated `966fba64`, including specialization and history.
Analysis only pending CPU release. If an integrated lifetime defect
is proven, first reproduce on CPU and limit changes to owned wave or
command lifetime code; otherwise document the smallest discriminating
experiment. Preserve package and evidence; no GPU, game or relink.

#### 06:22 — supported CPU regression plan

`wave_memory_straddle.rs` in both trees drops a crossing import on
same-low replacement or capacity clear. `shared` is a weak index;
`GuestChunk::drop` destroys the buffer and frees its memory. An
earlier direct descriptor or queued transfer can still name it.
Unlike mapping movement, neither eviction requires retirement. No
evidence yet that B1 evicted anything. Extract the real map update,
test both paths with sole-owner weak witnesses before/after retirement.
Transfer displaced owners to the stream's existing pending list only
while work is live, with no new wait. Finalize straddle lookup before
copy/alias/capacity planning so eviction cannot invalidate the plan.
Files: wave_memory_straddle, wave_lane_places, wave_lane, focused
platform tests. Lead released CPU gates; no device opt-ins.

#### 06:28 — offline audit result (`2bfc8523`, correction `6bfc5cb8`)

**Finding:** a real premature release is possible on both `3bf37811`
and integrated `966fba64`. No evidence of *that release* in either
failed retry. Do not mark the device loss fixed.

**Reporting sites.** `build/play/` 061555 B1 vs 223551 WATCH A1
(`game/lift-run.log`, `player.out.txt`): same command buffer 6
at guest 0x848ed2000, different unexecuted draws (word 1314, 72
indices, VS/PS 8dc6a0300/8dc698e00 vs 3053, 13440 indices,
8db1e3800/8db212400). Same zero-record, zero-stride V#1. The address
36104699904 = 0x868020000 is exactly the end of the first 512 MiB
mapping starting 0x848020000 and the start of the second in the
historical Windows pool layout (`FLWIN.md` A1). It falls inside
191400's observer V#7 [848022000,869e20000). This is a guest address
comparison, not proof of the same live section serial or device VA.
Unknown GPU IPs 0x201795880/0x201756520 (precision 0x10) have no
retained mapping to pipeline code, a guest range or a particular draw.

`bound_buffer::copied` can ask for zero bytes before padding to
a dword. `Ordered::before` calls `device_before` before deferred
landing; `WaveFlight::before_host` checks the stream under lock.
`Writes::reaches` tests any-write (including range cap), bounded
stores and queued labels/copies; zero length probes one byte here,
unlike deferred landing. A hit retires the stream, not just the
overlapping producer. `deferred_carry` labels its error "device
write". Neither loss logged the precise reason. No evidence V#1
itself wrote anything, crossed a map with a nonempty load or was
the lane binding 1 below.

**Successful controls.** Read-only `py -` PID 31972, exit 0. Compare
the longest contiguous suffix of completed `frames.csv` rows ending
at B1 #596 / WATCH A1 #718 against *any* position in each successful
file; exact submits, modules, pipelines and all six read byte counts,
no times. Lengths B1/A1 and first matching end rows (one-based):

| Control | Rows matched | First ends |
|---|---:|---:|
| 060019 B 02 | 6/17 | 586/696 |
| 060813 A1 04 | 6/17 | 564/701 |
| 223956 WATCH boundary | 6/15 | 579/615 |
| 192823 boundary | 6/15 | 535/609 |
| 191751 lane isolate | 4/15 | 561/577 |

For B1 the six-row suffix occurs four times in 060019, eight in
060813. Last rows differ between losses (140256 vs 140800 descriptor
bytes). 223956/192823 report 4790/4727 settlements and 1581/1560
ten-draw shell matches. 191751 settled at least 80569/4244 of the two
programs respectively (`FLWIN-BASE.md`). These controls show repeated
workload coverage. Settlement changes timing; shell detection does
not require those predecessors. Successful exits have no equivalent
loss snapshot, and the failing frame has no completed row.

**Bindings and overlaps.** The matching 38 rows above describe queues
9907–9910 / 16817–16820 (WATCH submission IDs one higher). Only B1
9908 reported ready-or-failed; all four WATCH queues unobserved.
Keys 83a20c3d2dd82d4c / 27da8013070ef88b for 929b8015 ×68 then
d7fe6238 ×4, followed by 13+5 draw bindings. No per-binding generations
in those two runs. Do not transplant 191400's handles or keys
f7ca7bb316573059 / de3413406e9c6c8e into them.

Read-only `py -` PIDs 69420/23776 exit 0, 191400 `player.out.txt`
from submission 7780 through 7791. Extend the earlier 203 scratch
records with **12 direct**: 215 printed lane ranges (133 copy, 70
kept, 12 direct), 64 nonzero stores. None covers 0x868020000.
Intersect each store with every later dispatch's half-open read and
store intervals separately: 18 pairs each, the same pairs. Four
7780 b2/b3 → 7781/82 b3/b4 copies; 14 direct, all through 7784.
These include repeated 12 MiB b5 at 86f378000 and, importantly,
7781 run 1305 be8d8f81 b6 → 7783 run 1307 a16fa93a b0, both
[86ff78100,870078100), **same crossing buffer 0x42281bc1450
+33024** (lines 634/685). This establishes use, not replacement.
The separate 128 KiB range beginning 87007d100 starts beyond it.

7788 run 1312 shows only 8/68 dispatches, ten buffer ranges each,
b6–8 stores. 7789 run 1313 shows all four [2,1,1] dispatches,
six ranges each on scratch 0x42281bc2950. b1 reads 151968, 151968,
148200, 148200 bytes. Four disjoint b5 read/stores of 492 bytes:

    guest half-open            scratch offset
    869217000..8692171ec       22600656
    8692866cc..8692868b8       22753120
    8693be8e8..8693bead4       22912864
    86942b38c..86942b578       23061568

Second/fourth b1 start exactly at the preceding b5 end. No sampled
earlier store reaches the eight kept reads (b0/2/3/4); missing 60
dispatches prohibit a complete proof. Kept slots require the same
open generation and no intervening tracked write; WATCH's continuous
flight guard already covers planning the kept places through recording.

**Ordering and reuse.** `wave_lane_copies` orders shader/transfer
writes before copy-in, fill before copy and transfer before compute;
shader writes before copy-back and transfer writes before subsequent
compute/transfer. Back copies use logical spans, not padded slots.
`wave_lane_record` tracks padded reads and logical stores. Windows
orders each dispatch (`Order::after_lane`, compute write → read/write);
run boundaries use ALL_COMMANDS memory write → read/write and end
shader/transfer → host read. No missing dependency shown by these pairs.

191400 timeline 7788→7789, driver-chain false, 7788 fence
0x42281b93050/81 unobserved, 7789 0x42281b92dd0/81 wait failed.
7790/91 accepted, unobserved 0x42282371610/943 and 0x42282372010/642;
the former /941 and /942 signalled. Draw epochs 942/641, 64 distinct
sets (`FLWIN-BASE.md`); epochs are not fence IDs. `Commands` arms
a generation, retains pending proof, checks handoff and waits before
reuse. Failed readiness cannot prove a generation or joined proxy.
`slots` waits before moving sent to spare, quarantines errors;
descriptor recycle invalidates on partial reset. Lane sets and
scratch reset only at idle (`free_parts`), not on oldest reclaim.
Failed wave waits leave the run sent. A barrier cannot keep a
destroyed buffer alive.

**Integrated comparison.** `c1a86a0c`/`7a87af10` address direct T#
type specialization and unresolved image paths. Neither program is
among the six Mac candidates. Stronger evidence: a deferred image
dispatch closes its run immediately (`run_lane`), a stored image
settles alone. Repeated same-key dispatches in one command buffer
therefore argue against an image path for these variants. The printed
10/6 ranges are buffers; a range dump alone cannot enumerate images.
`S1.md` identifies packed format 9 SNORM and structured UINT16 final
element respectively, already handled by `388ac33b`. `380241a4`
moves proof polling/drop outside the history mutex, not ownership
of imports. No duplicate change. The three corrected production
paths and `render/guest_import.rs` matched integrated before edits.

**Correction and limits.** `follow` settles before removing moved
pieces. With no mapping change, a larger crossing at the same aligned
low or insertion at 64 entries could instead drop the sole strong
`GuestChunk` while an open/sent descriptor or queued transfer held
only a raw `vk::Buffer`. A covering prefetch or draw may mask this.
`6bfc5cb8` imports successfully before displacing anything, then
moves the old entry or map to `WaveStream::pending` under the flight
lock if work remains. A completed concurrent retirement needs no
retention. Oldest-only reclaim and failed waits do not clear pending;
full retirement releases after all waits. Cache capacity unchanged;
displaced owners may temporarily add memory until then. Resolve
crossings before alias and scratch sizing so recording uses that
same map. No additional device wait.

**CPU gates**, no PSXRS switches, 600 s limits. `cargo test --locked
-p gpu --lib wave_memory::straddle --quiet` 74544→77792 red (both
weak witnesses expired before retirement, exit 101); after fix
74968→27224 `cargo fmt -p gpu`, →75940 same tests 2 passed. Sole
owners now survive replacement/turnover and expire on clearing the
simulated pending list. 66056→65572 `cargo fmt -p gpu --check`,
→77492 `cargo test --locked -p cli --test style --quiet` 2 passed,
→62292 `cargo test --locked -p gpu --lib --quiet -- wave_memory
wave_stream wave_run::lane wave_flight wave_order in_flight
descriptor_arena slots::tests fence_state command_chain delayed_inputs`
87 passed including both new tests. 56356→66336 `cargo clippy --locked
-p gpu --all-targets -- -D warnings` clean. All green exits 0.

**Unproven:** no eviction record, no proof this caused the reset,
no post-change gameplay or performance claim. If separately granted,
smallest discriminator: one supervised intro through first title
capture or 60 s, stop on first fault, normal batching; bounded ring
of crossing installs/displacements, old buffer/interval, last use
run, sole-owner flag, retirement and fence generations, plus host
wait reason. Emit on success too. No displacement before a matched
loss excludes this path for that occurrence; a sole-owner displacement
before last use completes demonstrates exposure, not fault attribution.
No launch, relink, package change or evidence cleanup in this audit.

### 06:31 — crossing-intro plan at `1ed97502`

Opt-in `PSXRS_DIAG_CROSSINGS=1` only. Bound detailed history and
keep cumulative coverage, eviction and wait counts. Track import
interval/buffer, strong count, actual recorded direct/transfer use,
run and full-retirement generations, displacement reason, retention
and host hazard reason/outcome. Print on success and failure. Check
begun-but-uncounted work, sent and failed work versus idle; make
absence of coverage distinct from observed zero turnover. No change
to ordering, batching, cache size or waits. Expected files: platform
wave memory/recording/stream/flight, diagnostic module, constants,
focused CPU fixtures. Avoid Mac-owned code.

Analysis and edits only until explicit CPU release. Then targeted
CPU tests, fmt, style, Clippy, release lift build/relink with retained
A/B and warm cache checks. One ledger grant, retry2 preflight,
scoped awake request, supervision and recovery as above, 150 s outer:
`py scripts/play.py fl60-watch @base --bus 02 --seconds 60 --env
PSXRS_DIAG_CROSSINGS=1 --label crossing-intro`. Check capture and
process tree, stop at first fault, preserve evidence. Report whether
turnover occurred while still referenced; if absent, name next test.

#### 06:40 — night checkpoint, plan `3ddc19aa`, code `948b284e`

Windows lift. Owner stopped before release build, relink or launch.
No run active, no power request taken, no new device evidence.
A/B, package, warm cache and previous captures untouched. No push.

Opt-in observer tracks bounded live intervals, actual direct/transfer
uses by buffer and contained address, last run/fence generation,
full retirement, strong counts, turnover/replacement, retention,
remap, gaps and host hazard outcomes. Successful milestones and
drop summaries supplement error reports. Zero uses means missing
coverage; gaps or truncated output limit inference. A last use since
full retirement may already have completed via oldest reclaim.
`command()` sets begun before returning even for transfer-only work;
`send` keeps the run sent before propagating errors. Failed waits
leave that run and all pending owners held. No idle-with-recorded
path found under the flight lock; diagnostic counts that discrepancy.

CPU only, 600 s limits, no PSXRS switches. Initial fmt/test
74624→66308/74180, 65 passed. Final 59032→71268/72088
`cargo fmt -p gpu` then `--check`, →42692 `cargo test --locked
-p gpu --lib --quiet -- wave_crossings wave_memory wave_stream
wave_run::lane wave_flight wave_order wave_gds command_submit` 65
passed including four observer and three ownership fixtures (new
coverage, no red claim). →43076 `cargo test --locked -p cli --test
style --quiet` 2 passed; →73072 `cargo clippy --locked -p gpu
--all-targets -- -D warnings` clean. All exit 0; PIDs gone.

Next after renewed grant: build/relink with pins, then the single
supervised 02 intro above. If covered with no turnover, next compare
full 68+4 store/read and kept-slot histories at the matching draw
boundary, including host wait reason and queue generations.
