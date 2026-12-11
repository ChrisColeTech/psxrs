# W1c — the lane path core (lane C, CPU-only)

Wave doc (docs/16 §6.1, §7 row W1c). Branch `w1c`, base `ebd65d5d` (`macos`), worktree
`/Users/chris/Projects/psxrs-w1c`. No game or window runs; device tests (`PSXRS_VULKAN=1`,
MoltenVK) one at a time. Beside it run W1 (GPU lane, `crates/gpu` image binding) and W3c
(`crates/gpu` program and pipeline caching); this wave's `crates/gpu` changes are new files
plus the few lines that route to them.

**Goal.** A per-invocation compute path for gfx7 dispatches (one GCN lane per host invocation),
with images and direct buffer bindings, behind `PSXRS_DIAG_LANE_PATH`, the wave model
unchanged but for the three GCN-rule fixes the comparison proved (§4, at the lead's word). **Gate** (docs/16 §7): the offline census compiles every program the checked path
takes, plus the image programs, on the lane path, each passing `spirv-val`; a `cargo test`
compares lane and wave outputs on recorded dispatches.

**Hypothesis.** The lane path computes what the wave model computes on real dispatches. Any
output difference on a recorded dispatch that is not a documented wave-model bug disproves it;
each difference is settled as a lane-path bug or a wave-model bug proven against GCN
semantics (D3, `reference-matched` with file:line). **Outcome:** held, with one lane-path
gap. 106 of 107 programs bit-exact once three wave-model bugs were fixed; the remaining one is
L-1, the lane path's same-address store order, moved to W2c (§4).

## 1. What the lane path is, and what it reuses

psxrs's checked path (`shader::compile_dispatch`) already *is* a per-invocation translation:
one SSA value per VGPR per invocation, SGPRs computed alike by every invocation, `EXEC` as
lane predicates over straight-line code with natural loops (`model/program.rs`: `Operation`
guards, `Loop`), reads guarded so a lane that does not run pays nothing
(`backend/spirv/guarded.rs`), and the wave64 cross-lane operations already lowered as §6.1
designs them:

| GCN | lane path (existing emission) |
|---|---|
| `v_readfirstlane_b32` | subgroup ballot + `FindLSB` + shuffle in each 32-lane half; the halves' answers through two `Workgroup` words and a barrier, the low half's first (`backend/spirv/wave_first.rs`) |
| a compare whose mask scalar code reads (ballot) | each half's `OpGroupNonUniformBallot`, the named half read after a barrier (`wave_first.rs` `wave_mask`) |
| `v_readlane_b32` | `OpGroupNonUniformBroadcast` in the half that holds the lane, the other half's word through workgroup memory (`wave_vote.rs` `wave_lane`) |
| a vote over the wave (`s_cbranch_vccz` on a vector compare) | `OpGroupNonUniformAny` per half, exchanged the same way (`wave_vote.rs`) |

Every such exchange is emitted outside any branch (uniform control flow), and a loop around one
turns as often in every invocation of the group: shadPS4's `LowerWave64Pass` rule (design read
only, `ir/passes/lower_wave64_pass.cpp`: lowering only in blocks outside divergent
conditionals and loops). What the checked path lacks is what §3 names: it copies every buffer
in and out per dispatch, refuses any dispatch it cannot prove race-free, and takes no images at
run time on gfx7. W1c keeps the translation and replaces the run:

1. **No proofs.** The lane path binds a dispatch without the checked path's three proofs
   (stores apart from loads, no two invocations storing one byte, accesses provably in range):
   the console's waves race the same way, and the backend already bounds every access by its
   binding's length (D4, `backend/spirv/draw.rs` `bounded`). `DispatchModule::lane_inputs`
   resolves the same words, descriptors and memory the check does, and nothing else.
2. **Direct bindings.** A V#'s range is bound as an offset into the imported guest piece that
   holds it (the wave model's 256 MiB pieces, `platform/wave_memory.rs`, shared with the draws'
   imports), never copied. A range whose offset misses the device's storage-offset alignment
   (16 on MoltenVK) or crosses a piece is copied in and its changed dwords written back, as a
   draw's misaligned buffer is; the count of each kind is reported.
3. **Images** through the image path the draws and the wave model use: each T# resolved by
   `lane_inputs`, bound as the drawn target when one is at its address (`bound::target_read`),
   else texels read from guest memory (`kept::texels_for`), samplers by `samplers::sampler`,
   integer texels and T# shapes by a second compile (`ShaderRegisters::texel_numbers`,
   `image_shapes`) as the wave model does; a stored image that is not a drawn target is written
   back to guest memory after the dispatch.
4. **Routing.** With `PSXRS_DIAG_LANE_PATH` set, a gfx7 dispatch tries the lane path first; a
   program it refuses goes to the wave model, then the checked path, as today. Unset, nothing
   changes.

Out of scope: making it the default (W2), the five cross-lane refusals of docs/16 §3 (W2c:
`v_writelane_b32`, a read of another lane in a loop, a format from the V#, `ds_write_b64`,
`v_cvt_f64_i32`), performance. f64 stays software binary64 in the wave model (no
`shaderFloat64`).

## 2. The comparison harness

A **record** is one dispatch's inputs: the program (code, group size, `COMPUTE_PGM_RSRC2`, user
data), the groups, and the guest memory it can read, as `(address, bytes)` blobs taken before
it runs. The memory is found without either translator: every V#, T# and S# an instruction
names is a `WordPath` found by reaching definitions (the wave model's `image_paths.rs`,
extended to buffer instructions: `shader::dispatch_reads`), each read as the dispatch would,
and each V#'s range (`records * max(stride, 1)`, capped) and each T#'s surface are recorded,
with every table dword read on the way. So `a2fcc356` and `ce1675e0`, which the lane path still
refuses (W2c), can be recorded now and compared once W2c lands.

- **Synthetic records** (what landed) for the programs `PSXRS_DIAG_COMPUTE_DUMP` wrote
  (`build/cdump-fl`, `build/cdump-ss`): `gpu/tests/support/synthetic_record.rs` puts a made-up
  V#, T# or S# at every path `shader::dispatch_reads` names, each in its own 32 KiB area of a
  2 MiB guest (a user-data V# keeps its dumped stride, swizzle and format words; every other
  V# base is 4 bytes off the device's alignment, so both the direct and the copied binding
  run; a V# behind a pointer, whose real words the dump lacks, gets a stride of 256, so an
  indexed store's lanes don't write over each other's bytes, which would leave whichever the
  device ordered last on both paths), a pointer the path goes through is made to name a table
  area, and every other word is
  a small integer (0-15), so a loop bound read from memory stays small. A real program then
  runs on both paths with no game run.
- **Recording real memory** (`PSXRS_DIAG_COMPUTE_RECORD`) did not land: the synthetic records
  found every difference §4 lists, and `a2fcc356` and `ce1675e0` are refused by the lane path
  until W2c, so their records would compare nothing yet. `dispatch_reads` names every
  descriptor path a recorder needs (71 of 71 First Light programs); §5 says what a recorder
  must keep.
- **The test** (`crates/gpu/tests/lane_records.rs`, opt-in: `PSXRS_VULKAN=1` and
  `PSXRS_LANE_RECORDS=<folder>`, one program with `PSXRS_LANE_RECORD=<hash>`): each record runs
  one group by the wave model (`gpu::execute_wave`) and, from a fresh copy, by the lane path
  (`gpu::execute_lane`), and all 2 MiB are compared. Bit-exact; a program whose difference is
  settled but not fixed here is listed in the test's `SETTLED` with its §4 entry.
  `support/record_probe.rs` bisects a difference: the program cut at an instruction, and four
  VGPRs of every lane stored to a probe buffer.

## 3. Expected files

| file | what |
|---|---|
| `crates/shader/src/model/dispatch_lane.rs` | `DispatchModule::lane_inputs`: words, descriptors, memory, no proofs |
| `crates/shader/src/lane/*.rs`, `wave/descriptor_reads.rs` | `compile_lane`; `dispatch_reads` (descriptor paths, no translation) |
| `crates/shader/tests/lane_census.rs` | opt-in census (`PSXRS_DIAG_CENSUS_DIR`): lane compile + `spirv-val` per program, counts |
| `crates/shader/tests/lane_path.rs`, `support/lane_programs.rs` | unit tests: compile, cross-lane on subgroups, inputs without proofs, reads |
| `crates/gpu/src/services/platform/lane_buffers.rs`, `lane_entry.rs` | direct bindings into imported pieces, copies only where they must be; `gpu::execute_lane` |
| `crates/gpu/src/services/renderer/compute_lane*.rs` | routing behind `PSXRS_DIAG_LANE_PATH`, the run, images, write-back |
| `crates/gpu/tests/lane_path.rs`, `lane_path_images.rs` | device tests: cross-lane, bindings, range, atomics, tables, images |
| `crates/gpu/tests/lane_records.rs`, `support/synthetic_record.rs`, `support/record_probe.rs` | the comparison harness |
| `crates/shader/src/wave/emit/{core,smem,compare}.rs`, `crates/gpu/tests/wave_gcn_rules.rs` | the wave model's fixes W-1 to W-3 and their device tests |

## 4. Results

**Census** (`lane_census.rs`, `PSXRS_DIAG_CENSUS_DIR`, spirv-val on every module):

| title | programs dumped | checked path takes | lane path compiles | pass spirv-val | with images (lane) |
|---|---|---|---|---|---|
| First Light (`build/cdump-fl`) | 71 | 43 | 43 | 43 | 4 (1) |
| Second Son (`build/cdump-ss`, run `w1c-ssdump`) | 87 | 64 | 64 | 64 | 4 (2) |

First Light's image programs: `be8d8f81` compiles; `a2fcc356` (18 images, `ds_write_b64`),
`a8b68717` (`v_cvt_f64_i32`) and `6b44ae93` (a format from the V#) are W2c's refusals. Second
Son's: `64ad2129` and `c6e8de8c` compile; `ce1675e0` (18 images, `ds_write_b64`) and
`a8b68717` are W2c's. Every descriptor of all 158 programs has a path (`dispatch_reads`). Every
program the checked path takes compiles on the lane path, and nothing else does: the lane
path's compile is the checked translation's.

**Bugs found and fixed on the way** (both in the checked translation, so in the checked path
too):

1. `v_readfirstlane_b32` on gfx7 wrote its result to the VGPR of its VDST number: the gfx7
   decoder leaves the SGPR destination as `Operand::Vgpr`, which the wave model maps back
   (`wave/emit/lanes.rs` `scalar_destination`) and the translator did not. GCN: VOP1
   `V_READFIRSTLANE_B32` writes an SGPR (Sea Islands ISA, VOP1 opcode 2). Fixed in
   `translate/vector.rs` (`scalar_written`); `lane_path.rs`'s cross-lane program reads it.
2. The gfx7 compute binary held all sixteen `COMPUTE_USER_DATA` words whatever
   `COMPUTE_PGM_RSRC2.USER_SGPR` said, and the translator puts the group numbers after
   `user_sgprs.len()`. A program of 14 user SGPRs that loads `tgid_x` (42 of the 43 First Light
   programs have fewer than 16 user SGPRs and a group number) read user word 14 as its group
   number. GCN: the group numbers follow
   the `USER_SGPR` user registers (Sea Islands ISA, "Initial Compute State"; the wave model
   reads the count from RSRC2, `wave/entry.rs`). Fixed in `renderer/compute.rs`.

**Comparison** (`crates/gpu/tests/lane_records.rs`, one group of each program the lane path
compiles, over its synthetic record; every word of the 2 MiB compared; every program wrote):

| title | compared | bit-exact before the fixes | bit-exact now | settled, open |
|---|---|---|---|---|
| First Light | 43 | 33 | 42 | `be8d8f81` (L-1) |
| Second Son | 64 | 35 | 64 | none |

No float tolerance is used anywhere: every match is bit-exact. Of the 37 that differed, 36 were
the wave model's (W-1 to W-3, now fixed in it) or the harness's (a stride-0 table V#, below),
and one is the lane path's (L-1, moved to W2c).

**Differences settled as the wave model's, fixed in it** (each proven by a probe: the program
cut where the two first part, the inputs of that instruction bit-equal on both; then the wave
model with the GCN rule in place of its own gives bit-equal outputs). Each fix is its own
commit with a device test in `gpu/tests/wave_gcn_rules.rs` that fails without it. The wave
model stays the fallback after W2, so these are live fixes, not harness notes.

- **W-1, float contraction.** The wave model emits `OpFMul`/`OpFAdd`/`OpFSub` with no
  `NoContraction`, so the device may fuse one VALU instruction's product into the next one's
  sum, or into the `x * 2π` before `Sin`. GCN rounds every VALU result to f32 when it writes
  the VGPR (each `v_mul_f32`, `v_add_f32`, `v_mad_f32` is its own rounding; Sea Islands ISA,
  VOP2/VOP3), which the checked emission keeps (`backend/spirv/arithmetic.rs` `rounds_alone`,
  D5). Seen as 3-6 ulp after `v_sin_f32` in `686b0dc1` (inputs equal), a 3-ulp word in
  `1b099ef1` and `e2569330`. Fixed: `wave/emit/core.rs` decorates every float multiply, add
  and subtract `NoContraction`.
- **W-2, `s_buffer_load` range.** The wave model reads a scalar buffer dword as 0 at or past
  `num_records` bytes, ignoring the stride (`wave/emit/smem.rs`). The console bounds it by
  `stride * num_records` (or `num_records` without a stride): reference-matched, rps5e
  `ps5gpu/src/shader/memory.rs:2250-2290` (as `model/dispatch_records.rs:17-21` cites it),
  shadPS4 `video_core/amdgpu/resource.h:102-104` with
  `frontend/translate/scalar_memory.cpp:63-87` (the load reads the V#'s whole size). Second
  Son's particle emitters read their count from a V# of stride 16 and 6 records at byte 16:
  the wave model takes 0 and emits nothing, the lane path 4 particles (23 Second Son
  programs, and `58652d72`, `9c58aa06`). Fixed: `wave/emit/smem.rs` uses `buffer.rs`'s size.
- **W-3, a lane mask in a shared SGPR.** Since `f2323e1d` the wave model keeps each half's
  SGPRs in workgroup words (`wave/emit/setup.rs`, `enter.rs` `half_sgprs`) when they fit. A
  VOPC/VOP3 compare or carry whose mask no scalar instruction reads (`facts.full` false)
  keeps "only this lane's bit, in its own copy" (`wave/emit/compare.rs` `write_masks`); with
  shared SGPRs every lane of the half stores its own one-bit word to the same word, and the
  last store wins. GCN writes the whole 64-bit mask, a bit per lane, into the SGPR pair
  (Sea Islands ISA, VOPC: "the result ... one bit per thread", inactive threads 0); a later
  VOP3 `v_cndmask_b32` reads its own lane's bit of it. Proven in `2d82d7b0` (First Light's
  noise, 4-D simplex corner ranks): at `0x364` `v_cmp_gt_f32 s[18:19], v14, v38`, probed
  equal on both paths (lane 1: 0.282 > -0.0326, true), then `0x3b4`
  `v_cndmask_b32 v6, 1, 0, s[18:19]` gives the lane path 0 and the wave model 1 for lanes 1
  and 2. The same noise code is in 7 more First Light programs and 4 Second Son ones. Fixed:
  `wave/emit/compare.rs` stores the half's ballot word to an SGPR the half shares (VCC and
  EXEC stay each lane's own). This is a regression live on `macos` since `f2323e1d`, a
  suspect for W1's face fault (now W2's).

**A difference the harness made.** With no dumped words, a V# behind a pointer had a stride of
0, so every lane of an `idxen` store wrote the same bytes and whichever the device ordered last
stayed, on either path (`2d82d7b0`'s output, after W-3). Such V#s now get a stride of 256 (§2).

**A difference settled as the lane path's, moved to W2c (L-1).** `be8d8f81` (First Light's
particle compaction) stores each particle to record `v29`: its own index for a particle that
stays, a slot from `buffer_atomic_add` on a counter for one that moves. In the synthetic record
the counter starts at a small integer, so a moved particle's slot collides with a staying one's
index: two lanes of one `buffer_store_dwordx4` write the same 16 bytes. D2 (the console, and
the wave model's `wave/emit/order.rs`): the last active lane in lane order wins. The lane path
stores in device order. Proven by probe (at `0x320` the data `v[12:15]`, the index `v29` and
EXEC bit-equal on both; at `0x328` dword 3 of records 7 and 9-12 differs) and by
`gpu/tests/lane_path.rs` `the_last_active_lane_wins_a_same_address_store`: `wave_programs`'
`SAME_ADDRESS` on the lane path leaves `[1, 0, ..]`, GCN and the wave model `[63, 39, ..]`.
The test is `#[ignore]`d with that reason until W2c; run it with `--ignored`. It showed only
through the synthetic counter: with the game's counter (past the staying particles) the slots
don't collide. Hand-off to W2c: D2 must hold on the lane path. Either prove a program's
same-address stores disjoint, or order them through a subgroup step (a lane drops its store
when a higher active lane of its wave stores there; the low half before the high), choosing by
D3, with the cost measured.

## 5. What a game run must record (for the lead to schedule on lane G)

**Census inputs (done in this wave, under the lead's grant).** The Second Son dumps from
before were lost, and the game's shaders are compressed in its files, so no offline census was
possible. One run wrote them:

    psxrs-build build /Users/chris/games/inFAMOUS-Second-Son/CUSA00223 \
        --outdir games/SecondSon -o SecondSon --priority below
    scripts/play.py secondson-load --exe target/release/psxrs-build \
        --env PSXRS_DIAG_COMPUTE_DUMP=<worktree>/build/cdump-ss --label w1c-ssdump

**Real-memory records (for W2/W2c).** A recorder for `a2fcc356` and `ce1675e0` must keep, at
the first dispatch of the program after every put-off wave dispatch has settled: the dump's
words (program, group, RSRC2, the sixteen user words) and the dispatch's group count; every
dword `shader::dispatch_reads` reads on the way to each descriptor (the tables); each V#'s
range (`num_records * max(stride, 1)`, or `num_records` bytes); and each T#'s surface
(`gfx10::dispatch_images::texture_span`), at their guest addresses. `synthetic_record.rs`'s
`Record` (user words plus guest words by address) is the shape the comparison test already
reads.
