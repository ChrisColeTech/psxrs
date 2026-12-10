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

(Filled in as the work lands.)
