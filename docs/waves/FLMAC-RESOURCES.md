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
