# W1c — the lane path core (lane C, CPU-only)

Wave doc (docs/16 §6.1, §7 row W1c). Branch `w1c`, base `ebd65d5d` (`macos`), worktree
`/Users/chris/Projects/psxrs-w1c`. No game or window runs; device tests (`PSXRS_VULKAN=1`,
MoltenVK) one at a time. Beside it run W1 (GPU lane, `crates/gpu` image binding) and W3c
(`crates/gpu` program and pipeline caching); this wave's `crates/gpu` changes are new files
plus the few lines that route to them.

**Goal.** A per-invocation compute path for gfx7 dispatches (one GCN lane per host invocation),
with images and direct buffer bindings, behind `PSXRS_DIAG_LANE_PATH`, the wave model
unchanged. **Gate** (docs/16 §7): the offline census compiles every program the checked path
takes, plus the image programs, on the lane path, each passing `spirv-val`; a `cargo test`
compares lane and wave outputs on recorded dispatches.

**Hypothesis.** The lane path computes what the wave model computes on real dispatches. Any
output difference on a recorded dispatch that is not a documented wave-model bug disproves it;
each difference is settled as a lane-path bug or a wave-model bug proven against GCN
semantics (D3, `reference-matched` with file:line).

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

- **Writing records:** `PSXRS_DIAG_COMPUTE_RECORD=<folder>` (diagnostic, never for play) in
  `renderer/compute_record.rs`, beside `PSXRS_DIAG_COMPUTE_DUMP`: the first dispatch of each
  program, or of the hashes `PSXRS_DIAG_COMPUTE_RECORD_HASHES` lists, after every put-off wave
  dispatch has settled. A game run is needed to write them (§5).
- **Synthetic records** for the dumped programs we already have (`build/cdump-fl`, First
  Light's 69 from `fl1`): `shader`'s record builder puts a made-up V#, T# or S# at every path
  the program names (small linear buffers and 2D images of known words) and small integers
  everywhere else a table word is read, so a real program runs on both paths with no game run.
- **The test** (`crates/gpu/tests/lane_records.rs`, opt-in: `PSXRS_VULKAN=1` and
  `PSXRS_LANE_RECORDS=<folder>`): each record's memory is laid into a sparse guest of page-aligned
  sections at its real addresses, run once by the wave model (`gpu::execute_wave`) and once,
  from a fresh copy, by the lane path (`gpu::execute_lane`), and every byte of every section
  compared. Bit-exact; a tolerance only where §4 names and justifies it.

## 3. Expected files

| file | what |
|---|---|
| `crates/shader/src/model/dispatch_lane.rs` | `DispatchModule::lane_inputs`: words, descriptors, memory, no proofs |
| `crates/shader/src/lane/*.rs` | `compile_lane`, `dispatch_reads` (descriptor paths for records), the synthetic record builder |
| `crates/shader/tests/lane_census.rs` | opt-in census (`PSXRS_DIAG_CENSUS_DIR`): lane compile + `spirv-val` per program, counts |
| `crates/shader/tests/lane_*.rs` | unit tests: compile, cross-lane, images, reads |
| `crates/gpu/src/services/platform/lane_run.rs` | the lane run: direct bindings into imported pieces, copies only where they must be |
| `crates/gpu/src/services/renderer/compute_lane*.rs` | routing behind `PSXRS_DIAG_LANE_PATH`, images, write-back |
| `crates/gpu/src/services/renderer/compute_record.rs` | `PSXRS_DIAG_COMPUTE_RECORD` |
| `crates/gpu/tests/lane_*.rs`, `tests/support/record_memory.rs` | device tests, the comparison harness |

## 4. Results

(Filled in as the wave lands.)

## 5. What a game run must record (for the lead to schedule on lane G)

(Filled in with the exact command once the switch lands.)
