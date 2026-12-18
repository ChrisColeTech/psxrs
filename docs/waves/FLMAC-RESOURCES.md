# FLMAC-RESOURCES — First Light Mac lift, recorder attribution

2026-12-13, `flmac-resources`, `/Users/chris/Projects/psxrs-flmac-resources`,
`macos` `b8ce3ccf`. Planning and light read-only analysis only. **Measure before
sharing.** Audit P.1 vs P.2: do repeated, already resolved ordinary images,
views and samplers account for substantial *exposed* recorder work, or are
buffer setup, set updates, pipeline work or other costs larger? Audit review
pass 2 allows pass-level attribution. No optimization or live grant here.

## Evidence and denominator correction

R1 = `/Users/chris/Projects/psxrs-flmac-verify/build/play/20261213-051923-flmac-recorder-map`,
`a11d95f2`, patched MoltenVK, PID 6915. Reused FLMAC-RECORDER-MAP's
8313–8352 moving, capture-free cut (40 intervals, mean 73.431 ms, zero
counted builds), batches 2978–4389 inclusive and its fitted trace minus map
offset −348725151897 ns. Historical diagnostic, not a run of this base.

Read-only `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -` here-docs,
120 s bounds. PID 39214 exit 0: checked v1 header and footer, 947,194 rows,
lost 0. Grouped D by (batch, pass) in file order: 119,370 draws, one producer
fingerprint, 6,608 P/E pairs, 1,412 B, no X in cut. **49,324** guest-present
`6353e48b`, all linked `3e73b99dc184653a`/8837 words. **416** passes contain
it: 376 pure plus 40 mixed. Each mixed pass has 101 draws: two `e14c267c`,
two `341a8a69`, then 97 of interest. Thus 48,948 continuations include 40
switches; **48,908** same-pass immediate predecessor opportunities, not the
49,284 same-family adjacencies ignoring boundaries in the descriptor study.

Recomputed exposure below. PID 39218 exit 1 on a missing XML value after
the census; 39224 exit 0 but negative overlaps (empty intersections not
guarded), discarded. Corrected 39225 exit 0, checked `0 ≤ overlap ≤ span`.
Resolved XML id/refs, matched recorder `0xdeb50c` Encoding render start/end
inside P/E brackets with consistent Metal buffer per batch. Used first
Active start per buffer against the previous player all-depth union end,
internal holes ≥100 µs (1,023 incoming matched holes). Intersected with
union of positive `[next D.ready, D.taken)` across contiguous jobs and the
executing D's `[entered, commands start)` **in its own incoming hole**.
This reproduces 5.132 ms/flip including switches. Values below divide by
all 40 flips; first draws include pass opening and are controls.

| D class | Draws | Pre-command ms/flip | Any overlap | Fully covered | Overlap ms/flip |
|---|---:|---:|---:|---:|---:|
| First in pure pass | 376 | 0.7105 | 7 | 1 | 0.0065 |
| Switch in mixed pass | 40 | 0.0157 | 7 | 7 | 0.0021 |
| Adjacent, pure 128 | 42,799 | 11.0709 | 17,967 | 16,192 | 4.4414 |
| Adjacent, shorter pure | 2,269 | 0.5287 | 1,544 | 1,431 | 0.3377 |
| Adjacent, mixed | 3,840 | 0.9888 | 1,427 | 1,384 | 0.3504 |

Adjacent: **12.5883 elapsed, 5.1295 exposed ms/flip**, 20,938 touched,
19,007 wholly inside. Even 1 ms/flip would require ~1.91 µs per touched
draw averaged over **all** touched draws. Neither interval is a saving.
Within that strict adjacent intersection `cpu.xml` Running points by TID:
recorder `deb50c` **185**, binds `deb50e` 200, looks `deb50d` 197, packet
`deb518` 116. Concurrent workers are not recorder cost. Weight 1,000,000 ns
is nominal sampling period, not duration; no complete scheduling timeline
established. Do not carry the prior 207/184 objects/79 texture/19 descriptor
inclusive sample breakdown onto this denominator. R1's 29.849 ms/flip
player GPU Active union, 0.452 pure-pass GPU ms and 5.797 post-encode gap
ms are different measures (map report §§Device, Ready); no shader timing,
global GPU idleness, commit instant, CPU sleep or causal delay implied.

`git show 7d258992:docs/waves/FLMAC-DESCRIPTOR-PLAN.md` found one matching
stored pipeline, vertex 2 storage, pixel 5 storage + 1 uniform + 5 sampled
images + 3 samplers. Thus at most **244,540 image, 146,724 sampler and
391,264 buffer slot comparisons** on adjacent pairs. `key_parts::kind`
collapses Texture/Target/Stored and Storage/Guest/Gds. No D, A or C records
resolved sampled owners, variants, bindings or offsets. **Zero exact hits
provable offline; actual rate unknown.** Attachment generations aren't
texture generations. No blanket inference from pixel, layout or pass.

## Minimal proposed experiment

Mac-only, one existing recorder-map window and writer. Additional explicit
`PSXRS_DIAG_RECORDER_RESOURCES=counts` or `timed` read once with valid map
settings; absent/invalid stays v1. `counts` has no new clocks. Use a
versioned header for the extension, preserve original D and append **one**
fixed R immediately after each selected D, same batch/pass, join by D
ordinal, never time proximity. Select by the observed 2+14 stage widths,
then check actual kinds and counts; filter guest/linked/length offline.
No shader-specific runtime policy. Count off-shape family D as uncovered.
Bound R by the same reservation and lost footer. R1 full window has 288,379
guest matches (39218 census); one R per such D would be 113.12 MiB including
v1 at 96 bytes/row. Other 2+14 draws unknown; even one per **all** 702,836 D
would be 151.1 MiB. Propose 192 MiB for 16 s, plus one fixed current and
previous snapshot per active recorder, no history vector. Report actual
bytes, peak RSS and loss. No per-draw output, guest data, addresses, raw
owner tokens or pointer-bearing writes published.

* Compare only successful, queued, adjacent D **within a continued pass**
  with identical resolved pipeline allocation and ordered stage/binding/
  type/count layout. Require complete unique slots, not array indexes as
  binding numbers. First draw seeds only. Invalidate on B/P/E, changed
  pipeline/layout, skipped or direct D, X, lost/partial rows, unpaired job,
  nested recording, expiry, or missing predecessor. A switch can seed the
  next pair. No cross-buffer, cross-pass or look-through matches.
* For ordinary `Bound::Texture`, compare full `TextureKey`, `shown_view`
  `ViewKey` (type, format, mapping, aspect, mip/layer ranges and usage),
  descriptor layout and **both** resolved `Arc<Image>` and `Arc<ImageView>`
  allocation identities. Split Kept/New, including New resolving to an
  existing image; conservative candidate requires Kept on both sides and
  each request's kept image equal to its actual resolved owner. Kept can
  be evicted/replaced before recording (`textures::reuse`); this proves
  only repeated live leases, never current cache membership or unchanged
  guest memory. No stamp, validation, lookup, upload release or LRU elision.
  For each `Bound::Sampler` require full effective `SamplerKey::new` with
  device anisotropy limit (float bits) and same resolved `Arc<Sampler>`.
  Report keys-equal/owner-changed separately. No inferred image-sampler
  pairing. Count equal individual slots, all five, all three, all eight,
  streak lengths and distinct retained entries, not allocations saved.
* Classify Target, Stored, StorageImage, Table, feedback, sampled depth,
  parts/shared parts, stores (including Guest.stored), GDS, alias hazards,
  ambiguous owner indexing or unsupported layout separately; reject whole
  pair for sharing. Require explicit disjointness from writable resources
  on both draws; if ranges/alias proof unavailable mark unknown, report
  structural repeats separately. No lease change authorized by equality.
  Record actual buffer variant and final buffer/offset/range changes by
  slot, including Guest import generation/removals and range changes.
  Buffer churn does not disprove sampled repetition. Never equate equal
  descriptors with equal contents or reuse sets, offsets or writes.
* `add.rs:30–41` calls `batch.record` **after** setup, then `record::draw`
  and `batch.hold`; `batch.rs` keeps every prior draw until `end`. Compare
  at successful D after commands, not at setup start. Use ephemeral scalar
  `Arc::as_ptr` equality tokens only while predecessor is necessarily held
  in this open batch and current objects borrowed; no dereference, hashing,
  Arc clone/downgrade or ownership change. Require real `continued` and
  same nonzero batch/pass before reading tokens. `pass.forget` can omit E:
  next `batch.record` emits B before D; reset there too. Clear tokens before
  publishing. Equal Vulkan handles after replacement never suffice.

### File budget under `crates/gpu/src/services`

* `platform/render/recorder_map.rs` gate, bounded map state, start/end
  reset and failure discard; `recorder_map_events.rs` boundary resets and
  versioned serialization. `record.rs` replace existing `map.draw` call
  with wrapper taking objects and continued, retain original D stamp first
  and existing test entry point. `renderer/recorder.rs` needs **no edit**
  if start/end suffice; do not add job fields. No `mod.rs` change: use
  `#[path]` child modules under recorder_map and scoped visibility.
* `objects.rs` bracket allocation and stage calls only for timed probe;
  `sets.rs` observe final buffer infos at the three existing buffer writes,
  and time selected operations. Resolve ordinary owners from draw vectors
  in stage order before attachment suffix; verify cardinalities and reject
  ambiguous mixed paths. Use one recorder-thread local fixed scalar scratch
  armed only inside mapped job, keyed to that job, consumed once at D,
  cleared on all exits; no borrow across driver calls, locks, atomics for
  coordination, new waits, queries, submissions or pass changes.
* New `platform/render/recorder_resources{,_slots,_timing,_rows}.rs` for
  gating, equality, probes and encoding; sibling `tests/recorder_resources*.rs`
  via path. Keep 200/250 wrapped limits: current record/objects/sets/map/
  events 198/190/192/192/183 lines. Delegate hooks to children, reuse row
  and stage bounds; if constants or other files needed, return for scope.
* `git diff 86346ac0 7d258992 -- crates/gpu` isolates scratch: eight files,
  +557/−13. The three production files match this base before that diff.
  Leave `objects.rs` demand loop/imports, `sets.rs` `Writes::new` site,
  `descriptor_writes.rs` and descriptor trials untouched. Scratch swaps in
  `Writes::stage` empty capacity, not live resources; ~0.062 ms/flip is
  synthetic. No branch import, portability/driver changes, Sources/Kept,
  watch, cache, submission, retirement or lifetime edits.

### Timing and output contract

R ten u64 words proposed: status/rejection flags; ordered slot variants
(16 nibbles); Kept and valid masks; key and owner equality masks (image
and view distinct); exact and hazard masks; buffer owner/offset/range/
variant change masks; retained image/view/sampler counts and creation
deltas where directly observable; probe class/slot and selection weight;
start; end. Explicit unavailable bits, no inferred cache hits. Check
packing, version, mask widths and overflow with round trips. No hidden
per-slot timestamps. Counts are exact within coverage.

In timed mode choose **one** bracket per selected job, independently of
outcome, balanced pseudorandom class/slot selection with recorded seed
and known inclusion probabilities, varying phase between runs. Include
empty bracket control. Separate pipeline take, descriptor allocation,
stage fill, individual texture resolution (`textures.image`), sampled
view lookup, owner pushes, sampler get, buffer preparation, `Writes::apply`
and callback's `update_descriptor_sets` itself. Keep setup errors and
missing probes visible. Broad stage/apply spans are cross-checks, not
additive with children; apply minus driver is an estimate with uncertainty,
not pure scratch. Count-only first; drop low-precision subdivisions rather
than time every slot. Exposure of full lookup is only an upper envelope
for sharing: mandatory resolution and bookkeeping remain.

For each measured half-open bracket report raw elapsed ns, intersection
with D preparation, backlog, own incoming gap and their joint intersection,
then inverse-probability weighted totals per flip by exact/partial/miss.
Never multiply setup time by global hit rate. Report raw n, unmatched
duration and flip-block uncertainty; compare empty-bracket distribution
and clock quantization, repeat at lower probe density. Clip and union
before summing; no double counting nested phases. Overlay recorder Running
sample timestamps and stacks by TID separately; split clocks, driver,
waiting evidence and other workers. Require scheduler intervals for exact
on-CPU/off-CPU time; absent those, report samples and unknowns only.

## Proposed checks and decision (future grants only)

1. CPU fixtures: changed key/view/channel/mip/layer/format, sampler bits
   and clamping, replacement with identical handle, same bytes new owner,
   changed buffer offset/range/import, sparse/duplicate slots, every
   exclusion, first/switch/continued, failed fill/retry, nested/direct,
   B without E, reused handle and expiry. Assert unchanged strong/weak
   counts and drops, no stale matches, no disabled probes, byte-identical
   v1, row pairing, lost/footer and failed writer. Synthetic intervals
   include empty, partial, nested, disjoint, wrong batch, late producer,
   ambiguous alignment, concurrent worker and known weighted totals.
   Request serial 600 s gates with `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`,
   no dump/device flags: `cargo test --locked -p gpu --lib recorder_`,
   `cargo test --locked -p gpu`, `cargo fmt --all --check`,
   `cargo clippy --locked -p gpu --all-targets -- -D warnings`.
2. Compare untouched base vs compiled extension **both off** in release,
   rotated paired warm heavy/short/churn synthetic draws, ≥16 rounds;
   inspect generated disabled path and allocation/clock counters. Target
   no new work beyond cached branch, no per-binding TLS when off, no
   extra allocations/clocks/hashing, <1% paired median regression with
   uncertainty reported. Reject measurable regression; inconclusive if
   noisy. Separately compare v1 vs counts vs timed vs empty probe with
   identical map capacity, metadata and profiling. Report row volume,
   RSS, throughput, setup/gap shifts and tails. Reject attribution if
   overhead or changed grouping explains the signal.
3. Only after separate ledger grants: matched warm lift `flmac-ramp`
   following map report's controls, fixed host except intended delta,
   image/manifest/ICD hashes, restored cloned seed, same preload phase,
   pad, landmarks, load, capture exclusions and no builds. No forced
   serial recording. Require ≥30 whole shared intervals per cut; refit
   S/P/E clocks independently, validate held-out order and both offset
   endpoints. Join by PID/TID, Metal buffer/encoder, not handles alone.
   Report total/mapped/unmapped batches, passes, D/R, probes, CPU points,
   active depths, player gaps and other-process coverage. Reject missing
   footer/loss/X, partial edges, ambiguous pairs or unstable joins; require
   ≥95% family adjacency and exposed-time coverage for ranking. Bound
   unknowns by remaining setup, never impute hits. Keep before-ready,
   taken→entered, other-buffer backlog and post-encode gaps separate.
4. Reject P.1 as next sharing target if even the eligible lookup envelope
   plus unknowns cannot reach 2 ms/flip exposed, or mandatory work dominates.
   Require repeatable multi-ms exposure **in plausibly removable work**
   with Running evidence beyond observer variation before proposing a
   separate prototype. Otherwise rank P.2 driver vs assembly, buffers,
   pipeline or unexplained feed; unresolved coverage is inconclusive.
   Any future speed claim requires interleaved unprofiled controls, ≥1
   ms/flip booth wall improvement beyond noise, reduced own-buffer overlap,
   correct pixels, tails, route and G40. No projection to 60 FPS.

## Counts-first implementation — supersedes the proposed timed format

CPU-only grant, `b8ce3ccf` plus working diff. **Only** `record.rs`,
`recorder_map.rs`, `recorder_map_events.rs`, new `recorder_resources.rs`,
`recorder_resources_slots.rs` and `tests/recorder_resources{,_controls}.rs`
under `crates/gpu/src/services/platform/render`. No producer, object
construction, set, timing, TLS, cache, owner, submission or driver changes.
`git diff 86346ac0 7d258992` restricted to these paths is empty. Checked
the isolated demand extraction and `Writes::stage`: same stage walk and
owner vector order. No claim of a combined build; `7d258992` itself lacks
the map. Do not replace this base with that tree.

Only `PSXRS_DIAG_RECORDER_RESOURCES=counts` with a valid
`PSXRS_DIAG_RECORDER_MAP` selects `recorder-map-v2-counts ns`. Both read
at existing window initialization; no map means no second env read and no
new draw callback. With v1 the existing D writer runs, no owner inspection,
snapshot allocation or R. With counts, one boxed predecessor per window,
fixed stack scratch and the same capped row vector. No per-draw allocation,
new clock, lock, or print. After D's end stamp, observe borrowed `DrawObjects`
once on each 2+14 draw. Diagnostics themselves can delay the next draw.

### Decode the implemented R

Immediate D,R with same batch/pass, R only for 2+14. Masks use **positions**
0–1 vertex then 2–15 pixel in actual bound order, not binding numbers.
The comparison checks unique binding numbers within each stage and equality
of ordered `(binding, type)` and live pipeline allocation. `key_parts::stage`
assigns count one outside tables. All ordinary textures use the same
shader-read layout. No hash or Vulkan handle enters resource equality.
Only scalar masks and variant codes leave this extension.

| Word | Meaning |
|---|---|
| 0 | OR: 1 direct/partial/reentrant, 2 special/hazard, 4 unsupported shape/duplicate, 8 inconsistent owners, 16 changed pipeline/layout, 32 compared |
| 1 | Four bits per position, low first: 1 Storage Read, 2 Storage Kept, 3 Guest store, 4 Guest read, 5 Gds, 6 Words, 7 Texture, 8 Target, 9 Stored, 10 Sampler, 11 StorageImage, 12 Table |
| 2–4 | Ordinary texture, verified Kept subset, sampler masks |
| 5 | Same complete texture+shown-view key or effective sampler key |
| 6 | Same live image or sampler allocation |
| 7 | Same live ordinary sampled-view allocation |
| 8 | Exact structural repeat: `5 & 6 & (7 \| 4)` using word indexes |
| 9 | Changed `GuestRange` when both slots Guest, including removal generation |

Require 32 before interpreting equality. 1/4/8 cannot seed; 16 can seed.
Flag 2 permits partial **structural** counts only; exclude if either side
flagged for an ordinary whole-tuple screen. Target/Stored positions consume
views but never get equality bits. They do not shift later ordinary image
indexes. Count retained ordinary entries as two per texture plus one per
sampler, not unique allocations. For all-eight Kept require five ordinary,
both Kept masks covering all five, three samplers and all eight exact.
Separate New and mixed transitions; record run lengths, changed-slot masks
and distributions by family. Unknown alias/disjointness, current cache
generation, target/stored ownership, guest contents, actual final buffer
handle/offset/range and shareability stay **unknown**, even on all-eight.

`Arc::as_ptr` is converted to a local comparison token only. `add.rs`
holds each preceding D in its batch. E/B, failed or missing jobs, direct
and off-width draws break the chain. Comparison requires actual continuation,
immediately preceding R in this batch/pass, queued job and no loss. Seal
clears the predecessor before publication. Discard without E must pass B
before another recorded D. Reject any missing footer, lost rows, X, invalid
pairing or partial boundary in analysis; never bridge holes. No attempt to
reconstruct identities from exported data.

### CPU evidence, 2026-12-13

Sequential 600 s bounds, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`,
no dump or Vulkan opt-ins. Cargo PID, launch load 1/5/15, exit:

| Command | PID | Load | Exit / result |
|---|---:|---|---|
| `cargo test --locked -p gpu --lib recorder_` | 39297 | 2.90/3.65/4.59 | 101, 8/9; direct D poisoned next seed |
| Same after fix | 39752 | 3.48/3.75/4.59 | 0, 9/9 |
| `cargo test --release --locked -p gpu --lib recorder_ -- --nocapture --test-threads=1` | 39781 | 3.31/3.71/4.57 | 0, 10/10 |
| `cargo test --locked -p gpu` | 40244 | 9.94/5.38/5.14 | 0, 8207 passed, 0 failed, 43 ignored |
| `cargo fmt --all --check` | 41902 | 10.81/7.55/6.06 | 1, import/wrapping in slots and controls |
| Same after formatting | 41923 | 12.74/8.31/6.38 | 0 |
| `cargo clippy --locked -p gpu --all-targets -- -D warnings` | 41940 | 14.23/8.89/6.63 | 0 |
| `cargo build --release --locked -p cli --bin psxrs-build` | 42318 | 17.13/9.91/7.05 | 0, 14.01 s |

Full crate: 143 summaries including repeats and guarded returns, library
853/0/3. PIDs absent afterward; `git diff --check` clean. Mach-O arm64
`target/release/psxrs-build` SHA-256
`703a8b64382ae3d3317ddbf55014df22aa549ecbccaf1e037836054548f15a60`.
Lead's docs/14 edit predates this work.

* New CPU differential with real request types and stand-in Arc payloads:
  equal and replaced allocations with identical payloads, changed swizzle,
  negative zero vs clamped anisotropy, Guest removal, no new strong/weak
  references. Pipeline, sparse binding change, duplicate, truncated view
  vector, attachment suffix and mixed Target with subsequent texture
  alignment. Missing pixel, failure, pass, discard without E, direct and
  seal. First run caught a new diagnostic bug: direct draws have no
  end-job, so only queued jobs may set observed. Corrected, same test passed.
* v1 serialized text, identical non-clock D fields, owner closure never
  called in v1 or off-shape, counts pairing and loss between D/R with
  unchanged capacity. Existing five map tests passed. No real Kept image
  exercised by CPU stand-ins. Disabled allocation claim is by path review;
  no allocator interception or baseline executable A/B.
* Release callback control, 3 warm + 18 rotated rounds of 4096 identical
  2+14 synthetic draws per arm, min/upper-middle/max ns/draw: original D
  method 45.77/55.12/91.94, v1 wrapper 45.27/53.21/85.52, counts
  403.33/456.03/766.69. Includes common end-job in this build. No resolved
  v1 penalty in this fixture; not a sub-1% bound or a no-map measurement.
  Difference of middle values × 49,324/40 suggests ~0.50 ms/flip observer
  work for that family alone. Not gameplay timing; never subtract this
  estimate from a measured gap. Check whether grouping or exposure shifts.

### Proposed single counts diagnostic — not run

Request one serial M2 Ultra `lift` grant, no rebuild. Verify host above,
retained `FirstLightClock` v2 `9d43da74…`, manifest `f91cd39a…`, patched
driver `4b720b6d…`, exclusive lock and fresh APFS clone of cache-only
seed `638a9299…` with original inode/hash verified restored on every exit.
Use FLMAC-RECORDER-MAP's observer, single control issuer, in-process
captures and safety procedure. 720 s + 60 s cleanup; own supervisor,
harness, player including existing writer, and one attached trace only.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 \
  --source /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --exe "$PWD/target/release/psxrs-build" --label flmac-resources \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env 'PSXRS_DIAG_RECORDER_MAP=344:16:192:{run}/recorder.map' \
  --env PSXRS_DIAG_RECORDER_RESOURCES=counts \
  --env 'PSXRS_DIAG_DRAW_RECORD={run}/pixel-metadata'
```

No pixel selector, `.drec`, serializing options or new timers. Only after
031 reply/file, verified forward pad, progress and PID/parent/path, once:

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s --output "$RUN/recorder.trace" --no-prompt
```

180 s outer including finalize, skip if late. Same FLMAC-CAPTURE progress
and close deadlines, socket quit, G40, verify all PIDs gone. Stop on
unexpected failure, hang, device loss, reset or freeze; no retry. Record
load/RSS, warnings, faults, cache integrity, route, tails, exits and
restoration. After exit use FLMAC-RECORDER-MAP's exact serial TOC/GPU/
encoder/CPU exports (180 s each) and read-only Python (120 s each).
Re-establish clocks and coverage as above, no reused historical offset.
Report missing R by family, special/invalid pairs, both-side Kept and
partial/exact masks, Guest changes and run lengths, with and without
strict gap × backlog intersection. A matched setup interval is still
only an envelope. Low repeat exposure can rule out the proposal; high
exposure warrants cost attribution, never a sharing or speed verdict.

## Live counts — `6f423f8f`, 2026-12-13

**95.70% of adjacent booth pairs repeated all five ordinary Kept image/view
allocations and all three samplers exactly.** The other 4.30% changed the
same two image/view slots together with one vertex Guest range. Low
repetition is ruled out here. **No same-run Metal/CPU trace**: the observer
skipped late attachment. This is a host-backlog result only. Neither the
old 5.1295 ms overlap nor its Running samples transfer to these repeats.

### Ownership, controls and recovery

`build/play/20261213-163655-flmac-resources`, exact `flmac-ramp` lift
command above, 720 s + 60 s cleanup. Supervisor **42495 exit 0**, harness
**42499 exit 1**, verified child **42500 exit 0** (PID, parent and full
command at startup and before the attach decision). Single control issuer
was the harness. Load 1/5/15 at launch 2.15/5.36/5.79, at 031
6.30/5.35/5.55. Harness 27/26/23% near +345/355/365 s. Player RSS
6,722,048/6,758,048 KiB and CPU 382/398% at observer +352.64/357.67;
sampled peak 7,264,608 KiB. No safety stop, reset, device loss or relaunch.

* Before launch and after restoration checked `703a8b64…15a60` host
  (actual `game/lift-run.log:1` agrees), `9d43da74…` image and `f91cd39a…`
  manifest against FLMAC-CLOCK-STOP, `ca22418e…` ICD and `4b720b6d…` dylib
  against FLMAC-STEADY. M2 Ultra, 1.4.2 psxrs, concurrent dispatch and
  chain render on. No `.drec`. Verified free before/under atomic
  `psxrs/build/gpu.lock`. `clonefile` cache only, `renamex_np(RENAME_SWAP)`
  and reverse in finally. Sorted relative paths + NUL + binary SHA-256s:
  original, clone, active and restored all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** restored, used clone **34521137** retained
  separately at `build/flmac-resources`. Independent PID and lock checks clear.
* 136/136 steps, 88 in-process 1920×1080 PNGs, 485 metrics, 1837 status
  replies, 803 mac-ctl events. Status requests retained harness 2 s timeout;
  observer checked complete replies independently (2.65 s inter-reply
  watchdog outside capture, 10.5 s capture watchdog, 60 s no-present).
  Intro 001 explicit no-retained-frame at +27.61; responsive half-second
  checks frame 460 → 461 at +31.65; built-in recovery completed +32.11
  (4.5 s). No external capture request. 89 capture enqueues/dequeues/
  writes, 88 replies + one error reply. Two harness `started` notes name
  the same child. No second launch or profiler attempt.
* **Attachment limitation:** I used observer +352 s as a conservative
  latest-start guard for fitting a six-second recording plus startup in
  the fixed map. 031 completed +354.625794 spawn s (+354.943 observer s),
  valid file, forward pad and frames progressing (7786 CSV, 7776 status).
  Skipped per late-attach rule; no xctrace PID, TOC or exports. In hindsight
  the map sealed at +362.379 spawn s; some overlap might have been possible.
  This absolute guard was more restrictive than checking the remaining
  map coverage at the landmark. **Zero GPU buffers or CPU samples joined**;
  no trace epoch fit, Running time, scheduling attribution, own incoming
  GPU gap, GPU Active union or commit latency available. No retry.
* Quit ID 2022 all four events. Last status flips/GNM/accepted
  9997/20452/9997, 10007 CSV rows. `DONE` RIP/source/kind
  `7fff000000000127/140a69250/3`, backend status 0, zero reported leak
  counters. Worker stop and surface destruction Unix 1797198311.773;
  front socket quit 495.49 → acknowledged detach 495.80 → shell closed
  495.80. G40 true in report and independent `play_close.summary`.
  Player gone +498.381, harness done +568.495 observer s.
* **Strict failure**: 14 primitive-restart warnings and the recovered
  intro capture error; zero skipped draws. Silent audio device 2 false,
  10 underruns. Whole-run p50/95/99/max 39.865/84.106/116.318/13035.078
  ms, 160 >100 ms. CSV:463 long intro interval includes 142 pipelines,
  10836.527 pipeline ms. The asynchronous 70,920,416-byte preload took
  **112268 ms** vs R1's 136 ms; not one frame and not an overhead A/B.
  5324 modules read, 1269 graphics/430 wave queued in 112496 ms, one new
  verified graphics key +40.514 s. 1269 worker builds, none at draw,
  45 wave creates at dispatch (4130.4 ms), none in map, zero translations.
  No `VK_INCOMPLETE`. Verified both stores' lengths, versions, payloads,
  names and kinds 3–5 keys; final kinds 5322/2/1538/1269/437. Saved
  71,257,954 bytes, wrapper length, digest and Vulkan header/UUID checked;
  file SHA-256 `f289b32a5eb6dc112a8d23339755b34c03b00778a83ebc7d0e720e060a5dcab1`.

### Refit and coverage

Read-only `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`,
120 s each, exit 0: 42436/42467/42483 preflight tree and key format,
42697 map census, 42704 integrity/tails, 42720 clocks and adjacency
(discard its booth totals: initial batch floor 5100 omitted the beginning),
42724 corrected interval join with both bounds asserted, 42727 recovery,
42745 wave/control checks, 42757 G40. No trace files synthesized.

* `recorder.map` 138,780,810 bytes, SHA-256
  `f72794263a14ccf9b32ae43207e5a4aec5fafa751ad9daa3e65be0d1277d85af`.
  v2-counts header, 1,218,949 rows, footer agrees, lost 0, X 0.
  D 695776, R 278168, A 104254, C 48252, B 8386, S 8387, P/E 37863
  each. Exclude 22 leading batch-zero D and orphan E, trailing open pass.
  One producer fingerprint; all D guest-present, ordered stamps, no
  overlapping jobs. Every R immediately follows its own D; all and only
  `6353e48b`/`3e73b99dc184653a`/8837. 2291 seeds, 275877 comparisons
  exactly matching same-family adjacency in pass, 263987 all-eight
  (95.69%), 11890 six-slot. No missing family R, special, mismatch,
  partial-job or changed-pipeline flags. Checked exact mask formula.
* Fit **host only**: spawn Unix 1797197815.768456, CSV origin +2.374544 s.
  Interpolate `S.unix − midpoint − spawn` between adjacent S, not prior
  trace offset. Range +2378731709…2378743896 ns, bracket median/max
  42/13292 ns, max odd held-out interpolation residual 5869 ns.
  Anchors span +346.379380…362.378740. Sheet 3 shows officer → booth →
  light, guest forward +353.233…365.244. 031 reply to 033 request
  +354.625794…361.131269: 90 whole intervals, seven overlapping 032
  removed. **83** remaining (7787–7827, 7835–7876), no counted builds,
  71.534 ms mean / 13.979 FPS, p50/95/max 71.835/76.591/79.957 ms.
* Keep complete batches from first D entry through last E wholly in
  `[354.649129,357.612022)` or `[358.110549,361.084972)` spawn s:
  4450–5914 and 6163–7697. 3000 batches, 14081 closed passes, 252394 D,
  no extra whole D at cut edges. ±1 ms identical; ±2 ms changes total D
  to 252338–252446 but **no family count changes**. 104154 family draws
  across 860 passes, all in 128-draw buffers, 694 pure family buffers.

### What repeated, and when

All R `0x6aaa777774444444`: ordered positions 0–6 Guest read (first
two vertex), 7–11 ordinary Kept texture (`0xf80`), 12–14 sampler (`0x7000`),
15 Words. These are positions, not binding numbers. For 103294 adjacent
pairs, 507584/516470 image-view slots exact, 309882/309882 samplers exact.
**98851** `0x7f80` exact and no observed Guest range change. **4443**
`0x7d00`: image positions 7 and 9 change key, image and view allocations
together, Guest change mask `0x2` (vertex position 1), samplers stable.
Example `recorder.map:631772–631775`. First/second segment exact vs partial
47304/2132 and 51547/2311. 5303 exact-tuple runs including 734 singletons,
median 14, mean 19.64, max 113 draws. No evidence that the Words buffer
or actual descriptor offsets repeat. Same Kept object is not a current
cache-generation, disjointness, stamp or safe-sharing proof.

Union positive `[next ready, taken)` per queued job as in R1, also
restrict queued jobs to the executing draw's batch. Intersect each D
`[entered, commands start)` with those unions, divide by **83**. The
same-batch column is **not** filtered by GPU gaps.

| Class | D | Elapsed ms/flip | Any queued | Same batch queued | Touched / fully covered |
|---|---:|---:|---:|---:|---:|
| Seed | 860 | 0.486 | 0.482 | 0.482 | 860 / 829 |
| All eight | 98851 | 11.925 | 8.042 | 7.989 | 69905 / 61982 |
| Six | 4443 | 0.576 | 0.385 | 0.384 | 3150 / 2777 |
| All families incl. openings | 252394 | 32.753 | 24.952 | 24.295 | — |

All-eight preparation median/p95 7.667/20.916 µs, six 8.417/22.167.
Family ready→taken 62.792/430.750 µs. All-eight taken→entered 0.099
ms/flip, commands 1.006. These elapsed spans include descheduling.
CSV batch waits 13.443 ms/flip. Nearby 140-flip group
`player.out.txt:2390–2395` reports 1843 ms batch waits, 3860 ms gaps
before full batches (27.57 ms/flip), 1302 ms texture phase for 1590031
uses and only 13+14+3 ms releasing textures/views/samplers (0.214 ms/flip
for **all** draws). Neither aggregate waits nor gap counters identify the
executing CPU, an idle device or the cause of an individual gap.

### Decision

**Measure the repeat path's cost, do not implement sharing yet.** Release
alone is small. Even at 1191 exact repeats/flip, a 1 ms gain needs ~840 ns
per exact draw, or ~1187 ns per same-batch-backlogged touched exact draw
before any GPU-gap restriction. The 7.989 ms is an upper envelope over
all setup with that backlog, not a resource cost or speedup forecast.

Request separately a sparse, controlled attribution experiment on these
actual slot shapes: one sampled bracket per selected job, alternating
mandatory `Textures::image` vs sampled-view/sampler resolution and owner
collection, descriptor update and empty control. Preserve all lookups and
leases. Pair with a **new** synchronized profile; budget the fixed map
window for observed intro slippage and attach by verified landmark with
enough remaining common coverage, not an early absolute observer cutoff.
Require ≥30 shared flips and robust same-buffer GPU/Running joins before
ranking. If the repeat-specific removable envelope plus uncertainty falls
below 2 ms/flip, reject lease sharing; if dominated by mandatory work,
target that measured path separately. No speed or ownership verdict here.

## Timed preparation — external observer first (`9d31140d`)

**Replace the observer-age cutoff.** Read-only replay before code,
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`, exit 0: 42866
origins/rates, 42873 six-second stress, 42874 revised decision. No launch.
R1 and counts map origins from S were respectively CSV epoch +4.049–4.106
and +4.188–4.200 ms. Use CSV Unix origin with ±25 ms slack, not profiler
or supervisor spawn. `c` = elapsed since CSV epoch at 031 reply. Online
bracket the flushed successful capture event by previous empty read and
current read (monotonic and Unix pairs), include poll lag and clock error
using earlier c for start, later c for end. Reject clock jumps, missing
CSV/landmark or stale observations. `d` = maximum delay from earliest
reply observation bound to proposed launch including PID recheck. Recompute
immediately before attachment. Require existing safety checks, confirmed
031 file/reply, recent connected forward guest pad, advancing status,
present and CSV, no recovery, live verified PID/parent/command, one attempt.

From 031 reply to first common trace data: STEADY 2.403 s and R1 3.186 s
(trace epoch after 2.008/2.751 s plus first player data ~0.395/0.435 s).
Use **3.50 s plus d** as startup allowance. Two samples, not a guarantee.
032 was finished by +3.491 and 033 requested after +6.505. Forecast only
the interior after 032, allowing [3.60,6.30] relative to 031. Six seconds
truncated conservatively at +5.95 predicts only 28 R1 flips. Propose
**one 8 s** trace instead. Window **342:24:240**, no waits for activation.

```
L = max(3.60, 342.025 - c, d + 3.50)
U = min(6.30, 365.975 - c, 7.95)
p = max(0.075, nearest-rank p95 of full CSV intervals in prior 3 s)
n = max(0, floor((U-L)/p) - 1)
```

Require ≥30 recent intervals and **n ≥30**, reserving boundary alignment.
At launch use conservative bounds as above; for replay c from result
spawn + exact capture reply − CSV origin and d=100 ms. R1 c=345.9777,
p=78.762 ms, n=33, actual CSV 8314–8349 **36** whole inside forecast;
counts c=352.2513, p=75 ms, n=35, actual 7837–7873 **37**. Both admit.
Only R1 has actual trace data. At 250 ms lag still 31/33; 4 s startup
would reject both (26/28). Synthetic c=337/338.4/359.8/361/367 s at
80 ms predicts 14/32/31/16/0: reject, admit, admit, reject, reject.
95 ms at c=350 rejects (27). Never substitute predictions for post-run
≥30 actual capture-free, build-free moving intervals inside all streams.

Density cross-check (read-only PID 44880 exit 0): 215/222 complete
intervals inside CSV +344.025…359.975 in the two records. Use the higher
expected timed rows/full interval, 5914.514, divided by the recent mean
period, floored at 79476.28 rows/s. At prior means 72.975/71.793 ms,
including the 25% reserve, ~2.432M/2.472M rows. Both still admit.

**External decision for the supervisor** (no harness edit). Poll complete
flushed lines, taking paired Unix/monotonic times just before each read.
`early` is the last such read without the 031 completion; `late` the
first with it, widened to include read completion. `now` is fresh after
ownership/file recheck. Reject stale pad, ceased advance, late release,
missed poll, time jump or any failed safety check first. `periods` are
seconds, consecutive whole completed intervals ending in the last three
seconds before the event, using the live CSV. Do not wait for a better
forecast. Freeze the decision inputs in the observer log. No trace on
failure, and no second decision.

```python
def admit(early, late, now, csv_unix, periods):
    # Tuples are (unix, monotonic); time.monotonic uses the observer's clock.
    if len(periods) < 30 or min(periods) <= 0:
        return False
    if not early[1] <= late[1] <= now[1]:
        return False
    if any(abs((u - early[0]) - (m - early[1])) > .005 for u, m in [late, now]):
        return False
    p = max(.075, sorted(periods)[math.ceil(.95 * len(periods)) - 1])
    lag = now[1] - early[1]
    left = max(3.60, 342.025 - (early[0] - csv_unix), lag + 3.50)
    right = min(6.30, 365.975 - (late[0] - csv_unix), 7.95)
    rate = max(79476.28, 5914.514 * len(periods) / sum(periods))
    return math.floor((right - left) / p) - 1 >= 30 and 30 * rate <= 2621440
```

Final combined predicate replay, read-only 44915 exit 0: with a simulated
poll bracket −50/+10 ms around the logged reply, both recordings admit
at 100 and 250 ms total lag, both reject at 750 ms. Synthetic 40 ms poll
width and 100 ms lag reproduced all five early/late outcomes above.
95 ms period rejected for coverage and 60 ms for capacity.

### Implemented timed mode

Mac `PSXRS_DIAG_RECORDER_RESOURCES=timed` with a valid map selects
`recorder-map-v3-timed ns`. Only `platform/render` changes:
`recorder_map{,_events}.rs`, `recorder_resources.rs`, new
`recorder_resources_{timing,measure}.rs`, `objects.rs`, `sets.rs`,
`tests/recorder_resources_controls.rs` and new
`tests/recorder_resources_timing.rs`. No `record.rs` edit needed.
One seed per timed window from a randomized hasher. At recorder entry
increment a one-based serial for **every mapped queued job**, then take
the low byte of `DefaultHasher` over `write_u64(seed)` followed by
`write_u64(serial)` before seeing the request or its result. Replay with
the same toolchain. Bytes 32–255 are unsampled; 0–31 each choose one
specific occurrence. No dependence on slot value or predecessor hit.

Ordinary stage fill uses a statically dispatched no-op; Mac checks the
existing configuration once per build, with no configuration initialization,
allocation, TLS access or extra clocks when timed mode is off. No per-slot
TLS fetches. A timed 2+14 job takes its single armed choice before both
stages. An eligible callback records two elapsed ns readings from the
map origin and publishes only scalar timestamps after the end reading.
No TLS borrow spans an operation. Missing operations are explicit; failed
jobs still emit X, outstanding choices clear at job end. B/E may occur
between filling and D, so resetting adjacency there does not destroy a
pending timing. No new waits, retained owners, driver requests or guest
reads. Existing binding order, fallible returns and fresh writes remain.

`git diff 86346ac0 7d258992 -- crates/gpu/src/services/platform/render/{objects,sets}.rs`
piped to `git apply --check -` passed against this working diff. The stage
dispatch replaces only the post-allocation loop; the checked demand and
`Writes::new`/`Writes::stage` seams are separate. Current 188/199 lines;
isolated scratch deltas +10/+1 fit 198/200. No descriptor scratch, Windows
specific files, Sources/Kept, watch, submission or retirement edits. This
is a textual compatibility check, not a combined or Windows build.

### Decode and estimate

v1 and counts-only keep their headers and rows. In v3, selected 2+14 D
has adjacent R then **one T** in the same pass/batch. The previous R's
optional T is transparent to adjacency. T payload is
`[serial, seed, ticket, part, ordinal, numerator, denominator, start, end, valid]`.
Probability **1/256 per occurrence**, 1/8 per job for selection. Ordinal
is zero-based within operation kind in vertex then pixel fill order,
not binding number. `valid=0` means selected but missing, never zero cost.

| Ticket | Part | Measured operation |
|---|---:|---|
| 0–4 | 1 | Existing `Phase::Textures` wrapper including mandatory `Textures::image` |
| 5–9 | 2 | `shown_view` + `sampled_view`, including resolution/returned owner |
| 10–14 | 3 | Push existing view and image owners together, including vector growth |
| 15–17 | 4 | `held.samplers.get`, including effective key and returned owner |
| 18–20 | 5 | Push existing sampler owner |
| 21–22 | 6 | Vertex/pixel `update_descriptor_sets` call alone inside sealed callback |
| 23–29 | 7 | Guest buffer resolution only, excluding subsequent pushes |
| 30, 31 | 0 | Empty clock pair immediately before first image / first update respectively |

Match only actual R variants, never infer unsupported ordinals. Owner pushes
do not time the Arc operations inside mandatory lookup or later destruction.
Driver update excludes pointer assembly, pool allocation and info fill.
No timing for Words, pipeline take, other setup or missing variants; leave
unmeasured residuals unknown. For each class, same R cohort and interval
mask, **sum observed clipped ns ×256 / selected flip count** for total
work per flip over its occurrences. Do not multiply again by slot count.
For per-draw estimates divide weighted sum by all eligible draws. Report
empty tickets separately, per-point quantization and distribution; show
raw and sensitivity to per-occurrence empty cost, not an automatic credit.
Report missing, off-shape, sampled and matched counts; reject missing
expected operations in the ordinary 2+14 cohort. Validate monotonic
containment `entered ≤ start ≤ end ≤ commands start`, serial replay,
admission, no overflows and D/R/T order. Mark partial edges unknown.

For each sampled interval intersect with proven backlog and separately
the executing buffer's incoming all-depth GPU gap using **new** calibration.
Also give the whole D envelope, allowing direct counts vs timed comparison.
No sum of overlapping job, worker, clock and driver spans. Report adjacent
flip block uncertainty, totals with/without large outliers, empty-control
and alignment sensitivity. Nominally at 1191 all-eight pairs/flip ×30,
~140 observations per ticket **before** overlap restrictions. Running
samples are independent points, potentially very few in short brackets;
do not turn profiler weights into CPU durations. Reject attribution if
grouping, observer cost, tails, missing coverage or uncertainty swamp the
effect. Keep the 2 ms/flip removable-work screen and later 1 ms/flip wall
gate separate. No cache or sharing decision from lookup times alone.

### CPU gates — 2026-12-13

Sequential, 600 s each, `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`,
no device/dump flags. Cargo PID / launch load 1,5,15 / result:

* `cargo test --locked -p gpu --lib recorder_` 42932 / 2.69,2.45,3.00 /
  0, 13/13. Added release-only dispatch control next.
* `cargo test --release --locked -p gpu --lib recorder_ -- --nocapture --test-threads=1`
  42960 / 3.48,2.77,3.09 / 0, 15/15.
* `cargo test --locked -p gpu` 42975 / 3.77,2.87,3.11 / 0,
  8267 passed, 0 failed, 43 ignored across 143 summaries with repeats
  and guards, library 857/0/3.
* `cargo fmt --all --check` 44660 / 9.79,5.47,4.13 / 1, one import
  order corrected; 44712 / 11.61,6.41,4.52 / 0.
* `cargo clippy --locked -p gpu --all-targets -- -D warnings` 44732 /
  11.71,6.71,4.66 / 0.
* `cargo build --release --locked -p cli --bin psxrs-build` 44883 /
  10.81,7.07,4.87 / 0, 13.62 s. Mach-O arm64 release SHA-256
  `594e6225b79e73a8f023166454baad4a7dab79199737e007e4a1647bd97f49e6`.
  PIDs gone. Existing ledger edit belongs to lead.

New diagnostic, no pre-existing product failure. Exhausted 256 tickets,
checked operation count/order vs no-op, selected ordinal containment and
both empty controls, missing/abandoned/error and nested access, unchanged
stand-in owner counts, reproducible schedule independent of earlier results,
v3 R equality to counts, loss precisely at T. Prior v1 and counts controls
still pass. Release 3 warm + 18 rotated 8192-draw stand-in callback rounds,
21513/172032 sampled. Min/upper-middle/max ns/draw static 4.76/5.16/5.43,
off gate 4.75/5.17/5.43, sparse with selection and collection
26.76/29.03/30.93. Empty stage arguments at the off gate; identical
black-box operation walk. Separate map callback upper middles D/v1/counts
56.60/55.06/421.40 ns. These controls do not measure real object creation,
per-binding code generation effects, a driver call or gameplay overhead.

### Proposed timed grant only — not run

One M2 Ultra warm `lift` allocation, 720 s + 60 s cleanup. No rebuild.
Check release hash above, same `9d43da74…` v2 image, `f91cd39a…` manifest,
`ca22418e…` ICD and `4b720b6d…` driver. Verify free before/under exclusive
`psxrs/build/gpu.lock`; clone only original `638a9299…b536` seed via APFS
to new `build/flmac-resources-timed`, verify before and after exchange,
restore original inode/hash on every exit, keep used clone separate.
Own supervisor, one harness/control issuer, player/writer and at most one
profiler. Same FLMAC-CAPTURE independent status, capture recovery, progress,
fault and close deadlines as counts. No inherited pixel selector, serial
diagnostics, manual capture retry, relaunch or extra profiler. Record
times, PIDs, load, RSS, route, warnings, tails, G40, all exits. Stop on
unsafe ambiguity, unexpected failure, hang, loss, reset or freeze. Socket
quit via harness, verify PIDs gone and restoration before serial exports.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 \
  --source /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --exe "$PWD/target/release/psxrs-build" --label flmac-resources-timed \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env 'PSXRS_DIAG_RECORDER_MAP=342:24:240:{run}/recorder.map' \
  --env PSXRS_DIAG_RECORDER_RESOURCES=timed \
  --env 'PSXRS_DIAG_DRAW_RECORD={run}/pixel-metadata'
```

Use `admit` above after verified 031, not absolute observer time. `RUN`
is the fresh absolute run path. 180 s outer including profiler finalize.
After exit, serial 180 s each, verify run 1 TOC and schemas before tables;
read-only `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -` analysis
120 s each. Refit P/E to recorder Encoding and hold out odd batches;
require unique mapping at both clock bounds, ≥95% family adjacency and
exposure coverage, ≥30 actually shared whole moving capture-free intervals
with no counted builds. Report every missing/unmapped cohort. No retry.

```sh
T="$RUN/recorder.trace"
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 8s --output "$T" --no-prompt
xcrun xctrace export --input "$T" --toc --output "$RUN/toc.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-gpu-intervals"]' --output "$RUN/gpu.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="metal-application-encoders-list"]' --output "$RUN/encoders.xml"
xcrun xctrace export --input "$T" --xpath '/trace-toc/run[@number="1"]/data/table[@schema="time-profile"]' --output "$RUN/cpu.xml"
```

240 MiB = 2,621,440 rows at 96 bytes, 109,227/s. Add R where missing
and expected one T per eight 2+14 jobs: R1/counts 79,476/78,358 rows/s.
Reserve 25% over the higher estimate → 2,384,289 rows; reject projections
over cap (synthetic 90k/s → 2.70M). Re-evaluate against observed flip rate
and historical rows/flip before attach. The map isn't live-readable;
growth can exceed estimates. Require intact footer, zero loss and full
actual coverage. Late/missing evidence means skip, no retry.

## Timed live attempt — `4ab35b9f`, 2026-12-13 — stopped, no attribution

**Frame 6342 stalled before the timed window.** The UI kept answering.
The supervisor stopped at the prescribed capture-recovery deadline; the
player acknowledged socket quit but aborted at the presentation close
deadline. **G40 false.** No relaunch, profiler, exports or map file. Do
not treat this as a sample of zero resource cost or repeat the speed run.

### Single launch and restoration

`build/play/20261213-171659-flmac-resources-timed`, exact warm M2 Ultra
`lift` command in “Proposed timed grant only”, 720 s + 60 s cleanup.
`run.json` confirms `342:24:240`, `timed`, metadata without pixel selector.
Verified host `594e6225…f49e6` (also `game/lift-run.log:1`), lift image
`9d43da74…`, manifest `f91cd39a…`, ICD `ca22418e…` and driver `4b720b6d…`
by full SHA-256 before and after. `player.out.txt:354,369` M2 Ultra,
MoltenVK 1.4.2 psxrs, concurrent dispatch and chain render on.

* Free PID and lock checks before and under atomic `psxrs/build/gpu.lock`.
  APFS `clonefile` cache only, `renamex_np(RENAME_SWAP)`, reverse in
  finally. Original, clone, active seed and restored sorted tree hashes
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** restored, `pipelines.bin` `cfacb28a…2628`.
  Verified 8553 seed records. Used clone `build/flmac-resources-timed`
  inode **34579974** kept separate. Only `pipelines.bin` differs, same
  70,920,472 bytes, valid payload digest, file SHA-256
  `a88bde4f782686bd3e59fda025eadd595db9a0aa7301effaa0d4410900330e80`.
  No successful close-time save line; do not promote the clone.
* Supervisor **44971 exit 1** (`present deadline`), harness **44975**
  interrupted once by that supervisor (SIGINT → `KeyboardInterrupt`,
  completed failed report, exit 1 by `play_result.exit_code`; the wait
  result was not printed). Verified player **44976 exit −6 / SIGABRT**
  from `result.json`, parent, full executable, source and test root
  confirmed at both startup notes. No manual status, capture or quit
  issuer. Load at launch 2.48/4.08/4.14; observer +242/302/342 s player
  RSS KiB 7246848/7251344/7251344, CPU 388/23/24%, load 4.64/4.38/4.26,
  2.81/3.94/4.10 and 2.25/3.66/3.99. Restored and unlocked by +374.721 s;
  independent `ps` found all three gone, lock absent, tree reverified.
* Read-only `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`,
  120 s bounds, 45110 status/clock/G40/trees, 45118 clone differential,
  45126 wrapper digest, exits 0. No hang sample or live debugger authorized.

### Last progress and close evidence

`result.json` 24/136 steps, 364.9 s, image unchanged, 341 metrics, 1219
status replies. Ten 1920×1080 in-process PNGs. Sheet 1: 009–010 at the
flashlight/right-stick prompt, before movement. 010 completed +251.520
spawn s. Fourteen primitive-restart warnings, no skipped draws reported,
silent device 2 six underruns. Preload 70,920,416 bytes in 250 ms,
5324 modules read, 1268 graphics and 430 wave queued in 1117 ms. No new
graphics key; one dispatch create +17.562 s, 1.2 ms (`player.out.txt:439`).

1. Spawn Unix 1797200220.131249, CSV shift +1.894751 s. `frames.csv:6344`
   last end +256.364699 s, interval 38.918 ms, batch waits 7.787 ms.
   Last 100 rows zero counted modules/pipelines. Last completed progress
   group `player.out.txt:1648–1653` 251 flips, median 39.7 ms, p95 42.0.
   It predates the stall. Neither those GPU gaps nor elapsed host counters
   identify what failed to advance.
2. `steps.jsonl:1107–1108` advances 6341 → 6342, GNM 12792 → 12794.
   **219** status replies +256.59…344.49 s keep frame/game flips/accepted
   presents at 6342 and GNM 12794. Last reply still lifecycle running,
   runtime thread true, FPS 0. Thus progress stopped **before** capture
   011 and at least 85 s before any job could be timed (delay 342 s
   from in-process window origin). This excludes the active bracket,
   row collection and profiler as triggers of that initial stall; it
   does not isolate general codegen, a queue wait or device behavior.
3. `player.out.txt:1690–1696` 011 ID 1125 dequeued, path → host for
   ~3.001 s → feedback, error reply and written; no PNG. `game/run.log:1173`
   no retained game frame, +284.65 spawn s. 120 responsive recovery
   status replies without advance. No replacement capture. Harness released
   Circle/Cross/Options, then socket quit once at the 60 s recovery limit.
   `Host::last_frame` (`gpu/src/services/host.rs:91–96`) can return None
   at presenter acquisition or `last_surface`; timing suggests contention,
   not proof of the holder.
4. `player.out.txt:1697–1703` quit ID 1249 enqueue/dequeue and written;
   reply text interleaves with runtime output. Harness records `quitting`.
   DONE RIP/source/kind `14018de50/140480f97/4`, backend status 0,
   zero reported leak counts. `game/run.log:1301–1302` front socket quit
   344.31 → fatal 364.32 **waiting on presentation close worker**. No
   worker stop, detach or shell close. G40 failed in report and independent
   `play_close.summary`. DONE does not establish command-worker exit.

### Coverage, falsifier and next action

031 never occurred. The validated predicate had **no input**, not a
rejection on lag or capacity. No trace PID, no S/P/E calibration, no
D/R/T or footer, zero shared intervals versus ≥30 required. All timed
classes, empty controls, inclusion/containment checks, coverage fractions,
uncertainty, Running samples and strict own-gap × same-batch backlog are
**unavailable**. The earlier counts-only 95.70% structural repeat result
stands separately. **Sharing is neither justified nor falsified by this
attempt.** No comparison against the 2 ms screen is possible.

**Prioritize the pre-quit plateau and close-worker boundary over another
resource run.** This is the audit S/Q symptom pattern, not proof of K's
cause. `build/src/cli/play/{run/host.rs:44–54,closing.rs:13–48}` puts
the reported wait after panel stop and before confirmed detach, rather
than the runtime-after-detach path. `cli/lift_run/graphics.rs:73–81` orders
stop callback, closing flag, queue stop then host close. Queue stop can
wait for the active worker (`gpu/src/services/command_thread.rs:167–185`);
host close also checks renderer lines before the first presenter stop
marker (`host.rs:112–121`, `close_gate.rs:86–98`). Absence of that marker
does not prove a particular join or driver wait.

Recommend a separate, coordinated CPU grant for bounded nonblocking
entry/return markers at those boundaries and deterministic held-active-job
vs held-presenter controls. Record last completed and outstanding command
and wait identity without taking the contested locks. If queue stop
returns, reject active-join as the close blocker; if presenter stop is
reached, distinguish drain from detach. Require independently authorized
stall-time stacks before attributing the original pre-quit failure. Keep
the safety deadline, retirement and lease rules. No further run here.

## Observed timing — `3b999dbe`, 2026-12-13, separate post-review grant

**Reject batch-local sampled lease sharing as the multi-ms recorder
experiment.** Even giving it *all* repeated view/sampler lookup and owner
push time, including clock costs, yields an estimated **0.452 ms/flip**
in the strict intersection (five-flip block 95% range **0.375–0.525**).
Owner pushes alone: **0.188**. Mandatory texture resolution is much
larger (**2.066**, range **1.454–2.752**), with a long tail and independent
evidence of mutex contention. Sharing cannot claim that work. Next measure
the shared texture map's acquisition and hold separately, not another
descriptor scratch or lease change.

### Launch, controls and safety

`build/play/20261213-180312-flmac-resources-observed`. One warm Mac M2
Ultra `lift` run under docs/14 after the separate close-progress review.
Exact “Proposed timed grant only” commands, changing label to
`flmac-resources-observed`, adding
`--env 'PSXRS_DIAG_CLOSE_PROGRESS={run}/close.progress'` and using the
lead-verified host. No rebuild. 720 s + 60 s cleanup, one control issuer,
no recovery, conditional stack sample, relaunch, loss, reset or freeze.

* Supervisor **50294 exit 0**, harness **50298 exit 1**, player **50299
  exit 0**, path/parent/command checked at startup and immediately before
  attachment. Launch load 1.55/2.93/3.97; 031 load 5.59/4.28/4.18.
  Harness 23/24/25% near +346/356/366 s. Player at observer +351.76/
  356.79 s: 394/402% CPU, 7585504/7633632 KiB RSS, peak 9436448 KiB.
* 031 reply +347.355955 spawn s, file present, forward pad, fresh CSV
  8240 and accepted 8230. Actual `admit` Unix bracket
  1797203340.221977…340.232635, decision 1797203340.238290, CSV epoch
  1797202994.387. 42 recent full periods, p floored to 75 ms, 16.31 ms
  lag, [3.60,6.30] s, **35** forecast, 2531283.22 reserved forecast rows
  vs 2621440 cap. One conditional 8 s Metal System Trace + Time Profiler
  **50414 exit 0** +347.603…389.722 observer s including finalize, within
  180 s. No other profiler.
* Checked free before and under `psxrs/build/gpu.lock`. APFS cache-only
  `clonefile` and `renamex_np(RENAME_SWAP)` reversed in finally. Original,
  clone, active seed and restored sorted tree all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475**, wrapper SHA-256 `cfacb28a…2628` independently
  rechecked. Used clone `build/flmac-resources-observed` inode **34710926**
  retained separately. Player absent by +492.693, harness done +563.006,
  restored and unlocked +564.797. All owned PIDs independently absent
  and lock gone before export.
* Before/after full hashes matched: host
  `7b56f21fe9be7ab6baa5fe46df65d2ed67c6797a30e147e268c4c9a82727887a`
  also in `game/lift-run.log:1`, `FirstLightClock` v2 image `9d43da74…`,
  manifest `f91cd39a…`, ICD `ca22418e…`, dylib `4b720b6d…`. Patched
  MoltenVK 1.4.2 psxrs on M2 Ultra, concurrent dispatch and chain render.
  `run.json` confirms timed, map `342:24:240`, close observer, unselected
  pixel metadata, no `.drec`. 8553 starting records, 70,920,416-byte
  preload 135 ms, 5324 modules read and 1268 graphics/430 wave queued
  in 1128 ms. 155 translated, 1316 graphics worker builds, none at draw,
  48 new graphics keys (+420.420…475.631), one wave create at dispatch
  (+17.031, 1.2 ms). Final kinds 5477/2/1568/1316/430. Record lengths,
  versions, names, payloads, keys for 3–5 checked. Saved 72,369,292 bytes,
  wrapper length, digest and Vulkan header/UUID verified, file SHA-256
  `6e5808a09097fd92ab122bca37ebb2cccd055d6fbd2561a58de1a84129e04fc6`.
* 136/136 steps, 485 metrics, 1822 statuses, 88 in-process 1920×1080 PNGs.
  **Strict failure solely 14 restart warnings**. Zero skipped draws.
  Silent device 2 false, 11 underruns. 9993 CSV rows, p50/95/99/max
  39.419/98.599/140.972/826.737 ms, 479 >100 ms. Last status
  flips/GNM/accepted 9980/21910/9980. Quit 2006 written text interleaved
  with DONE (`player.out.txt:3720–3726`), reply `quitting`, backend 0,
  no reported leak counters. Worker stop/detach Unix 1797203484.879.
  Front socket quit 491.86 → acknowledged detach and shell closed 492.14.
  **G40 true** in report and independent `play_close.summary`.
* `close.progress` PID matched, contiguous 0–4762, monotone reads,
  serials and masks, maximum sample gap 110.459 ms, bracket 10 µs, no
  fault bit. Longest repeated positive returned serial 715.331 ms.
  Index 4760 joining non-frame 53889 with 53890 enqueued, masks
  207/127/0. 4761–4762 returned 53889, joined, detached and entered
  cache save (463/895/1855). Stream ends there; save confirmed separately
  by `player.out.txt:3733`. No sustained command plateau.

### Calibration and evidence accounting

Serial exports after exit (180 s each): controller 50499, run 1 TOC
50500 confirmed attached PID and all schemas, GPU 50501, encoders 50505,
CPU 50506, all exit 0 and gone. Read-only
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -`, 120 s each:
50516 integrity, 50546 ticket replay, 50547 calibration, 50553 joint
bounds and GPU, 50560 interval/stack/estimate, 50581 mutex paths, 50586
endpoint and tail checks, 50591 controls, 50594 prior-cut comparison, 50603 totals check,
exit 0. 50551 exit 1 deliberately stopped on an even-only endpoint
mismatch below. First interval script had a syntax error before PID
printing; corrected offline. No repeated live runs or exports.

* `recorder.map` 209521247 bytes, SHA-256
  `bd85a4c5b1bf07a51ef80956e0990cd062bac1bfc117f45312b74ec4e77b5234`.
  v3 header, **1871480** rows, footer agrees, lost 0, X 0. 1031431 D,
  414757 R, 52084 T, 159594 A, 71581 C, 59037 P and E each, 11980 S,
  11979 B. Exclude leading batch 0 (43 D and unmatched E), trailing open
  11979/1. One producer fingerprint, every D guest-present and monotonic
  in job order, previous commands ended before next taken. R iff guest
  `6353e48b` linked `3e73b99dc184653a`/8837; adjacent comparison flags
  agree, all exact-mask formulas checked. Replayed SipHash-1-3 with
  DefaultHasher's zero keys over little-endian seed `10632076930156415821`
  and one-based queued serial. **No** missing/extra or wrong ticket,
  part/ordinal, probability, invalid, out-of-order or out-of-D bracket.
  Selection 12.558%, 9674 equal timestamps retained, not dropped.
* Spawn Unix 1797202992.876622, CSV shift +1.510378 s. Sheet 3: officer,
  booth, light; guest forward +345.907…357.917. 031 reply to 033 request
  +347.355955…353.938352 s: 93 whole intervals, 52 within nominal trace,
  46 after common stream start, six overlapping 032 removed. **8295–8334**
  (40), trace `[0.867833,3.859072)` s, zero counted builds. Mean
  74.781 ms, 13.372 FPS, p50/95/max 73.550/78.106/110.485 ms; no tail
  trimming. TOC epoch 1797203342.951, duration 8.989453 s. Encoding,
  player Active and CPU start 0.380487/0.382082/0.381904, all past 8.97 s.
  XML references resolved, 57496 encoder, 79598 GPU, 34536 CPU rows.
* New fit: interpolate adjacent S Unix-minus-midpoint to search ±1.5 ms;
  require equal ordered recorder `0xf1685e` BeginRendering Encoding counts
  per Metal buffer. Intersect start−P and end−E bracket constraints, no
  fitting to GPU times. 1598 unique ≥3-pass interior sequences. 801 even
  batches give trace minus map ns `[−348561007334,−348561006042]`;
  797 odd held out admit the midpoint **−348561006688** with joint bounds
  `[−348561007333,−348561006042]`. The even-only left endpoint misses
  batches 4837/4951 by **1 ns** (56 non-family draws, no R/T); disclosed,
  not rounded away. At both common endpoints all 1496/1496 uniquely match;
  no competing ordered match within ±2 µs of midpoint. S projection
  359.689–361.355 µs later; cut brackets median/max 42/375 ns.
* Batches 3954–5449: 6855/6855 render passes, 129222/129222 D, **54243
  R, 6784 T**, 100% family adjacency and exposure mapped at both common
  bounds. Recorder activity inside buffer limits, midpoint minimum margins
  2.313/11.895 µs. All 8951 C calls overlap exactly one same-buffer blit
  at midpoint (4812 blits, 1–6 each). 160 packet-thread image blits plus
  dispatch, clear, fill, update, non-pass transfers and outside counter
  work are not mapped to D. All 27325 in-cut player Active rows joined
  to application labels by PID + Metal command buffer and encoder IDs;
  **5806** outside the matched recorder buffers. All matched buffers
  have Active work. Other processes/unattributed rows never fill in a
  player ID. Player union depth zero **26.326**, all depths **30.581**
  ms/flip, other/unassigned adds 0.287 in player holes. BeginRendering
  18.634, dispatch 7.087, copy-image 4.199 all-depth unions overlap.
  BeginRendering in the 384 pure 128-draw family buffers only 0.522.

### From queued work to exposed intervals

Use all-depth player Active union, internal holes ≥100 µs. **2301**
holes (41.172 ms/flip), 1054 ending at first Active of a matched buffer
(25.987); all 1054 have an unambiguous starting buffer. 743 before
128-draw buffers (21.777), 317 before pure family buffers (10.877).
Remaining 1247 holes, 15.185 ms/flip, excluded from attribution. This is
player inactivity, not proof of a globally idle GPU or a delayed commit.
CSV batch waits 10.995 ms/flip are separate host timers. Nearby progress
groups `player.out.txt:2348–2353,2421–2426` report 26.47/29.79 ms/flip
gaps before full batches, GPU state 6.8/7.8 of 15, not this cut.

Union positive `[next D.ready, D.taken)` per waiting job as before. Of
matched holes, 19.151 ms/flip overlap such backlog anywhere, **13.578**
when the waiting job is in the buffer ending the hole. **Strict** below
also requires the executing D to belong to that same buffer and clips
to its own preparation or measured bracket. No ready stamp by itself
counts as enqueue. Times are elapsed ms per all 40 flips, not CPU time.

| D cohort | n | T | Entered→commands | With same-batch backlog | Strict | Strict touch / whole |
|---|---:|---:|---:|---:|---:|---:|
| Other families | 74979 | — | 23.789 | 20.450 | 5.003 | 19267 / 17322 |
| Seed incl. 40 switches | 464 | 64 | 0.772 | 0.771 | 0.010 | 15 / 3 |
| All eight | 51400 | 6417 | 12.080 | 9.718 | **4.480** | 20019 / 18442 |
| Six | 2379 | 303 | 0.647 | 0.528 | 0.259 | 1078 / 1009 |

Every family draw in this cut: seven Guest reads, five verified Kept
textures and three samplers, one Words; no unsupported flags. 51400/53779
adjacent pairs (95.58%) all-eight, remaining 2379 same two image changes
and vertex Guest change as counts. Unknown final buffer descriptors, guest
alias and current cache-generation status remain unknown. At both common
bounds all-eight strict setup is 4.478–4.483 ms/flip. The **4.480** is
an exact overlap at midpoint for all setup, not a lease budget.

### Randomized estimate and controls

For each occurrence sum clipped T ns ×256 / 40 / 1e6 (inverse inclusion,
no extra slot multiplier). Raw all-eight figures. Positive strict n
excludes zero-length points only from the touch count; zeros remain in
the estimate. Last column: 2.5–97.5 percentiles of 5000 circular
moving-block resamples of eight five-flip blocks, seed 50299, assigned
by bracket start. These approximate cut/selection uncertainty, not
cross-run confidence or deterministic maxima.

| Part | n / strict positive | p50 / p95 ns | Elapsed | Backlog | Strict | Strict block range |
|---|---:|---:|---:|---:|---:|---:|
| Image resolution incl. phase wrapper | 964 / 338 | 375 / 3584 | 5.134 | 4.064 | **2.066** | 1.454–2.752 |
| View lookup | 956 / 311 | 42 / 167 | 0.543 | 0.440 | 0.177 | 0.143–0.211 |
| Image + view pushes | 1005 / 303 | 42 / 166 | 0.334 | 0.273 | 0.141 | — |
| Sampler get | 618 / 226 | 42 / 84 | 0.240 | 0.195 | 0.088 | 0.071–0.104 |
| Sampler push | 612 / 165 | 41 / 42 | 0.109 | 0.090 | 0.046 | — |
| Both push classes | 1617 / 468 | — | 0.443 | 0.363 | 0.188 | 0.150–0.226 |
| All view/sampler/push work | 3191 / 1005 | — | 1.226 | 0.998 | **0.452** | 0.375–0.525 |
| Driver updates alone | 419 / 162 | 166 / 250 | 0.370 | 0.300 | 0.138 | 0.103–0.177 |
| Guest resolution | 1421 / 385 | 41 / 42 | 0.280 | 0.218 | 0.108 | 0.086–0.130 |
| Empty before image | 220 / 39 | 41 / 42 | 0.033 | 0.025 | 0.010 | — |
| Empty before update | 202 / 40 | 41 / 42 | 0.037 | 0.028 | 0.011 | — |

* The measured nonempty classes estimate 7.010 elapsed, 2.765 strict.
  The ~1.716 strict residual is unassigned, **not** an estimate of
  missing owner costs. Includes preflight, pipeline, allocation, Words,
  descriptor assembly, other setup and estimation/observer error.
  Driver-only strict vertex/pixel 0.029/0.109; descriptor update dominance
  not supported. Partial-pair strict image 0.052, view/sampler/push 0.027,
  driver 0.015. No positive seed T intersections; sparse, not proof of zero.
* **Generous gross screen:** even including seeds, changed slots and
  partials in the family, all view/sampler/push work is 1.353 elapsed
  (1.224–1.498) and **0.480 strict** (0.399–0.554). The measured stages
  include required lookups and capture overhead; a candidate cannot
  assume they disappear. Nearby release counts for *all* draws cost
  (12+14+4)/144 = 0.208 and (13+14+3)/127 = 0.236 ms/flip. Even adding
  the larger contextual figure in full to the 0.554 high estimate gives
  ~0.79, well below the 2 ms screen. Different windows: illustrative,
  not a bound on true wall benefit. The measured ceiling applies to
  the specified work only, not every possible redesign.
* Empty controls had 100/220 and 65/202 zeros. Many short operations
  are one clock tick. Subtracting 42 or 84 ns from each positive clipped
  point (floor zero) as sensitivity gives 0.184/0.098 for all-eight
  view/sampler/push vs 0.452 raw; for pushes alone 0.063/0.036. Do not
  credit these as precise corrections. At offset endpoints the gross
  0.452 changes by <0.001; shrinking every queue bound inward 10 µs at
  both ends gives 0.404. Dropping the five largest gives 0.434. Other
  process overlap affects at most 373 sampled ns of this class at midpoint.
* Mandatory image includes the existing phase timer, upload bookkeeping,
  checked cache reuse, locking, stamp/LRU update and owner acquisition.
  **Not removable by sharing.** Of 338 positive strict samples, 36 ≥1 µs
  account for 1.371 ms/flip and 15 ≥5 µs for 1.011. Drop five largest:
  1.610; cap at elapsed p99: 1.955; queue contraction: 1.783. Do not
  promote a 2.066 estimate to 2 ms available savings.
* Selected vs unselected exact preparation means 10108 vs 9300 ns,
  medians 7875 vs 7083; empty-arm mean 10004. Difference scaled by
  selected count ~0.130 ms/flip, **not** a measured off-mode delta.
  Matching after 032 to before 033 in counts: 42 flips, 70.820 ms,
  129881 D and 51547 exact, 12.181 ms/flip exact preparation vs here
  40, 74.781, 129222 D, 51400 exact and 12.080. Similar repetition and
  grouping but unequal per-flip work, preload, pose, load and profiling.
  No wall gain or attribution of the full difference to observation.

### Running evidence and decision

11641 Running points in cut, 1922 recorder. Inside strict exact D setup:
recorder **152**, binds 179, looks 174, packet 110. Concurrency, not
additive time. Recorder exact samples 152–165 at clock bounds, 124 under
objects at midpoint; 46 `mach_absolute_time` leaves, 26 `kept_image`
stacks, 13 of the latter at `__psynch_mutexwait` (13 at both endpoints).
Across the cut, 58 recorder mutex-wait leaves under `kept_image` plus
one `pthread_mutex_lock`, and 19 mutex-wait/lock leaves under the looks
thread's texture index. **Only four** recorder points directly inside
any measured T at midpoint (two image, two view), just one strict, itself
a clock leaf, zero or one across alignment bounds. Time Profiler records
Running samples only, nominal 1 ms weights, no context-switch timeline.
No conversion of point counts to wait durations or on-CPU milliseconds.
No evidence that the two threads contended with each other at a particular
sample or that an idle interval would collapse by the full overlap.

**Highest-value next experiment:** distinguish contention at the shared
texture-map mutex from work under it and existing phase accounting.
`platform/render/textures.rs:95–106,152–188` calls `reuse` on Kept hits;
`texture_room.rs:12–31` and `Textures::index` use the same map on looks.
Request separate scope coordinated with Windows. First a CPU differential
using the observed five-Kept pattern, 95.58% repeats, competing index
reader vs single thread, and replacement/eviction controls. Then only
with fresh grants, randomize a single bracket among lock acquisition,
locked lookup/update, outside-lock bookkeeping and an empty control;
compare tail contribution on the same strict joins with Running stacks.
If acquisition is small or clocks explain the tail, reject contention
as next target. If it dominates, test reducing repeated lock handoffs
while preserving per-use identity, stamp, LRU, errors, visibility to
readers and release semantics. No lease shortcut, skipped checks, host
wait removal or automatic rerun justified.
