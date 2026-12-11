# W2c — the lane path takes every compute program (lane C)

Wave doc (docs/16 §6.1, §7 row W2c). Branch `w2c`, base `34aad05f` (`macos`), worktree
`/Users/chris/Projects/psxrs-w2c`. Beside it runs W3 (lane G, `crates/gpu` submission and
sync); this wave's `crates/gpu` changes are what the lane path's dispatch and the recorder need.

**Goal.** Every compute program of both titles runs on the lane path (`PSXRS_DIAG_LANE_PATH`),
the hot lighting kernels `a2fcc356` (First Light) and `ce1675e0` (Second Son) included, and
same-address stores follow D2 there (L-1, W1c.md §4).

**Gate** (docs/16 §7 W2c, and the brief):

- Census: every First Light and Second Son compute program compiles on the lane path and
  passes `spirv-val`, or is named with its reason.
- Comparison, bit-exact against the wave model, every program (`a2fcc356`, `ce1675e0`,
  `be8d8f81` included), on real recorded inputs where a record exists; counts per title.
- L-1's device test passes and is no longer ignored.
- Device time of `a2fcc356` and `ce1675e0` on the lane path against the wave model, same
  inputs (W2's gate: 3 ms or less).

**Hypothesis.** The lane path reproduces the wave model bit for bit on every program and runs
the hot kernels far faster. Disproved by a mismatch that is not a proven wave-model bug; each
mismatch is settled as W1c settled them (a GCN reference, a device test, the fix on the path
that is wrong).

**Decisions in force.** D1-D6, W-1 to W-3, docs/15, the ledger and M7.md. f64 stays software
binary64 in the wave model (no `shaderFloat64`).

## 1. Sources

No compute dumps survived W1c's clean-up, so this wave records its own: one run of each
title (`firstlight-pier`-style route for First Light, `secondson-load` for Second Son), with
`PSXRS_DIAG_COMPUTE_DUMP` (programs) and `PSXRS_DIAG_COMPUTE_RECORD` (real memory, §3) into
`build/cdump-{fl,ss}` and `build/crec-{fl,ss}` of this worktree, each run only when
`pgrep -fl psxrs-build` shows no player, with the `/usr/bin/log` `preparedBytes`/`GPU Restart`
watch beside it. The games are built into `games/` of this worktree.

**The dumps, kept for W2** (`build/` of this worktree, not committed):

| title | run | programs (`.bin`/`.txt`) | records (`.rec`) |
|---|---|---|---|
| First Light | `firstlight-walk`, 2026-12-10 09:29, 503 s, `build/play/20261210-092937-w2c-fldump` | `build/cdump-fl`: 71 | `build/crec-fl`: 71 (674 MB) |
| Second Son | `secondson-load`, 2026-12-10 09:38, 455 s, `build/play/20261210-093837-w2c-ssdump` | `build/cdump-ss`: 80 | `build/crec-ss`: 80 (760 MB) |

Both runs also set `PSXRS_DIAG_WAVE_TIME=1` (each run's `player.out.txt`). Neither had a GPU
fault (the watch saw no `preparedBytes`/`GPU Restart`); both ended by the route's quit, and
the "failed" verdict of each report is the titles' known runtime faults (First Light's mutex
unlock refusals). A first First Light launch was killed at 7 s by the watch itself, which
matched `log show`'s own logged command line; the watch was fixed and the run made again.

## 2. The five refusals and their lowering

docs/16 §3 names five; reading the translator shows what each really is on gfx7 compute.

| refusal | what the translator lacks | lowering |
|---|---|---|
| format from the V# (`buffer_load_format_*`) | `ShaderRegisters::untyped_formats` is filled only by draws | as the draws do: compile once with the planning format to learn the untyped loads' V#s (`program.untyped`), read each V#'s format at dispatch (`DispatchModule::lane_inputs` reads the same words), compile again for them; the second compile is keyed by the formats, as texel numbers are (`compute_lane.rs`) |
| `v_writelane_b32` (and `v_readlane_b32`) | gfx7's VOP table has no rule for either; gfx10's `lane_slots.rs` has both | route gfx7's opcodes to the same rules: a written lane kept beside its register (spills), a read of a kept lane or of a wave-uniform value its own, any other read lane `n` of the wave (`SubgroupOp::Lane`, `wave_lane`: subgroup broadcast in the half, the other half's word through workgroup memory) |
| a read of another lane in a loop | `check_loop_together`: the loop's condition is not provably the same in the whole group | the loop is made to turn together: its continue condition becomes "any invocation of the group goes round again" (each half's `Any`, met in workgroup memory, D1), and an invocation that left keeps its `active` false for the extra turns, so it writes nothing and its registers keep their values, as an EXEC-cleared lane does on GCN; scalar state follows §2.1 |
| `ds_write_b64` (`a2fcc356`, `ce1675e0`) | gfx7 compute has no data-share rows at all (only gfx7 draws and gfx10 do); `ds_write_b64` is just the first one met | gfx7 compute takes gfx10's data-share rows (`shared_ops.rs`: gfx7 and gfx10 number these rows alike) over the group's `Workgroup` LDS, with `shared.rs`'s barrier rule |
| `v_cvt_f64_i32` | no f64 on the lane path | the census shows no convert-only pair: the one program with f64 (`a8b68717`, both titles) multiplies, fuses and takes reciprocals in binary64 (`v_mul_f64`, `v_fma_f64`, `v_rcp_f64`); it stays on the wave model, named (§6) |

**As built**, beside the table:

- **Formats.** `compile_lane` compiles a program with untyped loads for the planning format;
  `run_lane` reads each load's V# word 3 (`UntypedFormat::of_gfx7`) and asks for a compile for
  those formats (`Lane::Again(LaneFor { numbers, formats })`), keyed by them. A gfx7 dispatch
  now also takes the sub-dword formats (`narrow_load.rs`, 8- and 16-bit fields; First Light's
  `046e8c53` reads 16_16_16_16 float); the packed ones (10_11_11, 2_10_10_10) still refuse,
  and such a dispatch runs on the wave model.
- **Lanes.** The VOP2 forms' lane select is a scalar source (decoded as one on both paths
  now; it was read as a VGPR number). `v_writelane_b32` in a gfx7 dispatch is also a register
  write: lane `n` takes the scalar where its wave ran the instruction, the others keep theirs.
- **`s_barrier`** had no rule in a gfx7 dispatch; it is gfx10's (`shared.rs` `signal`).
- **Loops turn together** in gfx7 dispatches only; gfx10's keep their refusal.
- **A loop body translated again** (`iterate/snapshot.rs`) now also cuts back the guarded
  reads and appends it made: stale guards named reused ids, and the module failed `spirv-val`
  (a word as a branch condition; First Light `5b1e2375`).

### 2.1 Scalar state in a loop that turns together

On GCN a wave leaves a loop when its scalar condition (or `EXEC`) says so; other waves of the
group run their own number of turns. On the device, a loop that holds a cross-half exchange
must turn as often in every invocation of the group. A turn a wave would not have run must
change nothing: its vector writes are already guarded by `active` (false for every lane of a
wave that left), and a scalar register the body writes is carried as a loop variable whose
next value is selected by the wave's own "goes round again" bit, so it keeps the value the
wave left with. Any write the translator cannot guard this way (a memory store of a scalar
value is guarded by `active` like any store) is refused by name.

## 3. The real-memory recorder (W1c.md §5)

`PSXRS_DIAG_COMPUTE_RECORD=<folder>` (`renderer/compute_record.rs`, diagnostic): at a chosen
dispatch of each program (its first, and again at the 16th, 256th and 4096th, each replacing
the last, so the kept record is from the busiest scene the run reached), after the put-off
wave dispatches settle, it writes `<hash>.rec`: the dispatch's words (code, group, RSRC2, the
sixteen user words, the group count), and the guest bytes it can read: every dword
`shader::dispatch_reads` follows to reach a descriptor, each V#'s range
(`num_records * max(stride, 1)`), and each T#'s surface (`texture_span`), each at its guest
address. A drawn target's device image is not in guest memory on gfx7 (docs/16 §5.2), so a
record holds what guest memory held there; both paths read the same bytes.

The comparison (`gpu/tests/lane_records.rs`) runs a real record over a guest made of its
blobs (sections at their own addresses), one group by the wave model and by the lane path,
and compares every byte of every blob. A record exists for every program the runs reached;
programs without one use W1c's synthetic record.

## 4. L-1: same-address stores on the lane path

D2: the last active lane of the wave, in lane order, wins. The lane path stores in device
order. Choice by D3 (the console's rule, the wave model's `order.rs`), cheapest first:

1. **Disjoint by proof.** A store whose byte address is an injective function of the lane
   inside its wave (the checked path's `thread_address.rs` form: thread number times a factor
   at least the access's width, plus a wave-uniform offset) needs no ordering. Image stores at
   coordinates made the same way likewise.
2. **Ordered.** Otherwise, inside a half a lane drops its store when a higher active lane of
   the half stores at the same key (a ballot, and the wave model's `keeps` check: one shuffle
   when the keys rise, a 31-step scan when they don't); across halves the low half's keys are
   published to workgroup memory and a low lane drops its store when an active high lane has
   its key, which needs one exchange (two barriers), so only in uniform flow (outside loops or
   in loops that turn together). A store with no such place goes to the wave model, by name.

**As built** (`translate/store_order.rs`, buffer dword stores through `store_dwords`, which
the formatted stores use too): a store whose address is the thread's x, y, z numbers times
constants plus a part the group shares, with each factor stepping over the smaller ones'
reach, needs nothing. Any other store in a gfx7 dispatch of waves of 64 keys each lane by its
first byte (a lane that doesn't store: a key past any binding), reads the 31 higher lanes'
keys of its subgroup by shuffle, and keeps its store only when none matches; then the low half
stores, the group meets at a barrier (`UniformMemory`), and the high half stores. A group of
32 or fewer has no barrier. The reads and barrier make the loops around the store turn
together. LDS stores are not ordered yet (the wave model orders them): §6 says whether any
program needs it.

The cost on `a2fcc356` is measured with and without (§6).

## 5. Expected files

| file | what |
|---|---|
| `crates/shader/src/translate/{quad,vector,vector_tables,coverage}.rs` | gfx7 compute data-share rows, `v_readlane`/`v_writelane`, the f64 convert pair |
| `crates/shader/src/translate/{shared_loops,iterate}.rs`, backend loops | loops that turn together |
| `crates/shader/src/translate/typed.rs`, `lane/*.rs`, `model/dispatch_lane.rs` | untyped formats from the V# |
| `crates/shader/src/backend/spirv/*` | the group vote, ordered stores |
| `crates/gpu/src/services/renderer/compute_record.rs`, `compute_lane*.rs` | recorder; formats compile |
| `crates/gpu/tests/lane_records.rs`, `support/real_record.rs` | comparison on real records, timing |
| `crates/shader/tests/lane_census.rs`, `lane_path.rs`; `crates/gpu/tests/lane_path.rs` | census, unit and device tests |

## 6. Results

### 6.1 Differences settled

Each was settled as W1c settled W-1 to W-3: the GCN rule, a device test, the fix on the
path that was wrong.

- **W-4, SNORM_NZ in the wave model** (`ef3d6ddd`). The wave model's typed loads read number
  format 6 (SNORM_NZ, Sea Islands' `SNORM_OGL`) as SNORM, `max(-1, s / (2^(n-1) - 1))`. The
  rule decided in M7.md (§ of the 16_16_16_16 vertex attribute, the narrow loads) is
  `(2s + 1) / (2^n - 1)`: reference-matched, shadPS4 `shader_recompiler/ir/reinterpret.h:
  81-86` (`Sint16ToSnormNz`) and `video_core/amdgpu/pixel_format.h:296-308`; the fetch path
  (`renderer/attributes.rs`) and the lane path (`translate/narrow_load.rs`) compute it so.
  Seen in First Light's `bdb8b51b` (16_16_16_16 SNORM_NZ, V# word 3 `0x000663ac`): 192 words
  differed once the lane path took sub-dword formats in a dispatch. Fixed:
  `wave/emit/packed.rs` `snorm_nz`, the same integer `2s + 1`, conversion and division as
  the lane path. Device test: `gpu/tests/lane_lowering.rs`
  `a_snorm_nz_element_reads_gcns_fields_on_both_paths` (both paths bit for bit alike, and
  within 1e-6 of `(2s + 1) / 65535` per field). The wave model's typed *stores* still write
  number format 6 as SNORM; no program of either title stores in it (Unproven).
- **Atomic adds' order** (`be8d8f81`, `ef3d6ddd`). W1c filed `be8d8f81`'s 28 words under L-1;
  with stores ordered they remained. They are its appends: `buffer_atomic_add` with `glc`
  gives each lane a slot, and the wave model applies a wave's lanes in lane order (lane `l`
  finds the counter plus the lower lanes' adds), the device in its own. The lane path now
  does the same (`translate/atomic_order.rs`, §4).
- **The VOP2 lane select** (`a134712c`). `v_readlane_b32`/`v_writelane_b32` in VOP2 form
  name their lane in VSRC1, a scalar source (Sea Islands ISA; LLVM encodes
  `v_readlane_b32 s6, v0, 37` as `00 4b 0d 02`, VSRC1 = 0xa5, the inline 37); the gfx7
  decoder read it as a VGPR number, for both paths. Device test `vop2_lane_reads_and_writes_
  match_gcn_and_the_wave_model`.
- **`6b44ae93`, a 1D texture.** Its real T# is type 8 (1D) and `image_sample_lz` reads one
  coordinate (`v10`). The device entry `execute_wave` compiled once, as a plane; it now
  compiles again for the T#s' texel numbers and shapes as the renderer's dispatch does
  (`platform/vulkan.rs`, `compute_wave::texel_numbers`). Bit-exact on its real record.

### 6.2 What the hot pair needed

`a2fcc356` and `ce1675e0` are compiled from the T#s of their own dispatch:

- **T#s from the dispatch** (`renderer/compute_lane_for.rs`). `LaneFor` gains `tables`: a
  planning compile takes images as 2D (`assume_2d_images`) to learn where the T#s are, the
  run reads each table T#'s words from guest memory, and the module is compiled for them
  (`ShaderRegisters::tables`), then for their texel numbers: at most three compiles
  (`COMPILES`). A planning compile its 2D images refuse falls back to no T# assumed
  (`unassumed`, for T#s in user data: `6b44ae93`). A T# whose words can't be read is a
  refusal by name, no longer dropped.
- **A mask pair whose low word was replaced** (`translate/masks/pair_word.rs`). `a2fcc356`
  saves M0 in `s18` (0x0a24), then its loop at 0x14f8 reads `s[18:19]` as its exit mask
  (`s_andn2_b64 s[4:5], s[18:19], exec`). GCN reads bit `l` of the pair: of the M0 word for
  lanes 0-31, of `s19` for 32-63, and `s19` still holds the high half of the EXEC saved at
  0x0774, each lane's own bit. In a gfx7 wave-64 compute program a mask written to a pair
  now keeps its lane bit in the high register too, the read combines the two, and a loop
  that turns such a pair from word to mask carries it as that mask (`iterate.rs`).
- **T# paths by control flow** (`wave::image_paths`, `translate/descriptors.rs`). The
  if-converted register file named the T# at 0x1c94 `s12 -> dword 132 -> dword 136`: the
  `s_load_dwordx8 s[8:15]` at 0x1c2c is on the other side of the VCC branch at 0x07f4, the
  only way to 0x1c7c, where `s[12:13]` is still the user pointer. A gfx7 compute program's
  image T# is now named by the wave model's reaching definitions (`image_paths.rs`) where
  every way gives one path (`s12 -> dword 136`).
- **An empty V#** (`platform/lane_buffers.rs`): a V# of no records was read for 0 bytes at
  its address, which the record (rightly) doesn't hold; nothing is read now.

### 6.3 Census

Offline (`shader/tests/lane_census.rs`, `PSXRS_DIAG_CENSUS_DIR=build/cdump-{fl,ss}`): First
Light 69 of 71 compile and pass `spirv-val`, Second Son 78 of 80. Named:

- `a2fcc356`, `ce1675e0`: offline the T# at `s12 -> dword 8` isn't supplied; compiled from
  their dispatch's T#s they compile and run (§6.4). Not run through `spirv-val` offline.
- `a8b68717` (both titles): f64 arithmetic (`v_cvt_f64_i32`, `v_mul_f64`, `v_fma_f64`,
  `v_rcp_f64`); stays on the wave model, about 0.77 ms a dispatch, one a frame.
- `929b8015` (both titles): compiles, but its real V# is data format 9 (2_10_10_10), number
  format 1, which the lane path's untyped loads don't translate: refused at dispatch.

### 6.4 Comparison on real records

`gpu/tests/lane_real_records.rs`, every group of the recorded dispatch
(`PSXRS_LANE_GROUPS=all`), records `build/crec-{fl,ss}` (§1), every guest word compared:

| title | records | bit-exact | differ | not run |
|---|---|---|---|---|
| First Light | 71 | 58 | 11 | 2 (`929b8015`, `a8b68717`) |
| Second Son | 80 | 68 | 10 | 2 (`929b8015`, `a8b68717`) |

(First Light's 58 counts `6b44ae93`, run after the sweep with the planning fallback.)
`be8d8f81` and `bdb8b51b` are bit-exact. **Open, not settled** (words differing):

- First Light: `a2fcc356` (440433), `9c61aa85` (131875), `acc84892` (2235), `df95c20b`
  (672), `d7fe6238` (62), `5b1e2375` (50), `d083385c` (24), `1418d3f2` (20), `ed937c25`
  (20), `7b4afea6` (10), `9d7fe9cd` (3).
- Second Son: `2c6b674a` (110673), `6eb40b6d` (8451), `ce1675e0` (7951), `aa2fefea`
  (7138), `58652d72` (2997), `9c58aa06` (432), `d7fe6238` (71), `5b1e2375` (32),
  `3ea96db0` (8), `5f24b523` (8).

All were exact on one group of a synthetic record; they part on real data or on more than
one wave. What is known so far:

- `a2fcc356`, `ce1675e0`: one group is bit-exact; on the whole dispatch one 16-bit list
  entry per tile differs (entry 2 of each 0x100-byte tile list: 2 against 3, and 0x17
  against 0x1f), the same in every tile. The lists are filled from LDS lists built by
  `ds_add_rtn_u32` appends (0x03e0-0x0620), which the lane path doesn't order (§4 covers
  buffer atomics only).
- `df95c20b`: slot indices differ by 32 (`0x00080020` against `0x00080040`): `atomic_order`
  orders a wave's two halves with a group barrier, so in a group of several waves every
  wave's low half adds before any high half; the wave model allocates wave by wave. A
  wave's slots must be contiguous: its low half's leader should add the whole wave's total.
- `7b4afea6`, `d083385c`, `9d7fe9cd` (and words of `1418d3f2`, `ed937c25`): floats of the
  opposite sign, magnitude equal. Not yet traced.
- `5b1e2375`: the lane path leaves the high 16 bits of a word 0. Not yet traced.

### 6.5 Device time of the hot pair

Same record, same device, whole dispatch (120×68 groups), three runs each, the device's
timestamps (`LaneBound.gpu`, `gpu::take_batch_times`):

| program | lane path | wave model | one group, lane / wave |
|---|---|---|---|
| `a2fcc356` | 67.4, 67.6, 69.1 ms | 36.9, 37.5, 38.2 ms | 22.1 / 27.1 ms |
| `ce1675e0` | 66.5, 67.3, 65.9 ms | 38.9, 44.1, 42.2 ms | 22.2 / 24.5 ms |

W2's 3 ms gate is not met: the lane path is slower than the wave model here. The one-group
time (about 22 ms) is mostly the dispatch's 18 images; what the ordering (§4: 31 shuffles a
store not proven apart, a group barrier between halves) costs of the rest isn't measured.

### 6.6 Outcome

The hypothesis is disproved for now: the lane path runs every program but `a8b68717` and
`929b8015`, the hot pair included, but 21 programs differ on real records and the hot pair
is about 1.7 times slower than the wave model.
