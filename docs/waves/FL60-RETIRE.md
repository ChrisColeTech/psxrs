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
