# L1-GFX7 — gfx7 compute the way shadPS4 runs it, as the default

Wave doc (docs/14 "In flight", owner decision 2026-12-10). Branch `l1`, base `aba9722d`
(`macos`), worktree `/Users/chris/Projects/psxrs-l1`. The ledger calls this wave L1-GFX7:
`docs/waves/L1.md` is the Windows wave W-L1 (lifted integer core) and stays as it is.

**Goal.** First Light's in-game compute GPU time at the pier falls from 182 ms a frame (D2,
wave model) to **30 ms a frame or less**, pictures as good as today's or better, with the lane
path as the default for gfx7 compute.

**Gate.** Compute ≤ 30 ms a frame at the pier (Metal System Trace, D2's method); both titles
reach their stops (`firstlight-walk`'s pier, `secondson-load`'s tutorial); captures no worse
than the wave model's (capture `013`, Fetch's face; no new black or garbage regions), each
looked at beside the A run. A/B against `PSXRS_DIAG_WAVE_MODEL=1`, interleaved within one
GPU-lock hold. Plus the commit gates of the brief.

**Hypothesis.** The lane path's cost is the exactness machinery and the host round trip, not
per-invocation translation. Removing both brings `a2fcc356` and the ~180 small dispatches to
shadPS4's cost. Disproved if, with every barrier the machinery adds gone and no host wait per
dispatch, compute at the pier stays above 30 ms.

## 1. shadPS4's design (study only; GPL, no code copied)

Paths are under `/Users/chris/Projects/shadPS4-main/src/`. The pass order is
`shader_recompiler/recompiler.cpp:141-235`: decode, CFG, translate each block, SSA rewrite,
constant propagation, readlane elimination, resource discovery and patching, structurization
(`BuildASL`, :218-221), barrier insertion, `LowerWave64Pass` (:227), DCE.

| topic | what shadPS4 does | where |
|---|---|---|
| SGPRs, scalar ops | Every SGPR is a per-invocation SSA variable (`GetScalarRegister`/`SetScalarRegister` rewritten to values). Scalar ALU is ordinary per-invocation arithmetic; nothing is shared between lanes. SCC is a per-invocation `U1`; `s_and_saveexec` sets SCC from the lane's own EXEC bit. | `ir/passes/ssa_rewrite_pass.cpp:240-292`; `frontend/translate/scalar_alu.cpp:626-642` |
| EXEC, divergence | EXEC is a per-invocation `U1` (`SetExec`/`GetExec`). An EXEC scope (`s_and_saveexec`/`s_andn2_b64 exec`/`v_cmpx` … `s_cbranch_execz`/`s_mov_b64 exec`) becomes its own CFG block entered on `Execnz`; scalar, flow and lane-read instructions inside it are left outside (`IgnoresExecMask`). Structurization then makes real `if`s and loops; each invocation takes its own way. | `frontend/control_flow_graph.cpp:49-73`, `:166-275`; `frontend/structured_control_flow.cpp`; `ir/ir_emitter.cpp:183-204` |
| VCC, lane masks | A vector compare writes `Ballot(result)` (a `u64`) to VCC or an SGPR pair; a lane reading a mask bit uses `InverseBallot` (its own bit). `s_cbranch_vccz`/`vccnz` test the lane's **own** VCC bit, not the wave's. `InverseBallotEliminationPass` folds ballot→inverse-ballot back to the `U1`. | `frontend/translate/vector_alu.cpp:1250-1390`, `:572-576`; `ir/ir_emitter.cpp:193-196`; `ir/passes/inverse_ballot_elimination_pass.cpp:61-` |
| `v_readfirstlane` | `OpGroupNonUniformBroadcastFirst` over the subgroup. | `frontend/translate/data_share.cpp:106-109`; `backend/spirv/emit_spirv_warp.cpp:38-40` |
| `v_readlane` | `OpGroupNonUniformBroadcast(value, lane)`; `ReadLaneEliminationPass` forwards a `writelane` chain. | `data_share.cpp:111-116`; `emit_spirv_warp.cpp:55-57`; `ir/passes/readlane_elimination_pass.cpp` |
| `v_writelane` | an IR `WriteLane` whose only consumer is a `readlane` of the same lane (elimination pass); the SPIR-V emission of a leftover one returns 0. | `data_share.cpp:118-124`; `emit_spirv_warp.cpp:59-61` |
| `ds_swizzle_b32` | quad mode: `QuadBroadcast` or `Shuffle` in the quad; bit mode: `ShuffleXor` or `Shuffle` with and/or/xor masks inside 32 lanes. | `data_share.cpp:331-362` |
| `ds_bpermute`, DPP | none: gfx7 has neither (GCN3+); shadPS4 has no rule. | — |
| ballot, `v_mbcnt` | `Ballot` → `OpGroupNonUniformBallot`, the first two words as a `u64`; `v_mbcnt` → `MaskedBitCount`; `ds_append` → GDS atomic. | `emit_spirv_warp.cpp:63-66`; `vector_alu.cpp:757-761`; `data_share.cpp:364-378` |
| wave64 vs subgroup 32 | It asks for `requiredSubgroupSize = 64` where the device allows it. Otherwise `LowerWave64Pass` lowers **only** ballots that are unpacked, `readlane` with an immediate lane, `mbcnt`, elect and the wave id, and only in blocks outside divergent `if`s and outside every loop: each subgroup writes its word to a scratch array, a workgroup barrier, a read, a second barrier. In any other block the instruction keeps its 32-lane meaning and a warning is logged. Apple's subgroups are 32. | `video_core/renderer_vulkan/vk_compute_pipeline.cpp:24-30`; `ir/passes/lower_wave64_pass.cpp:38-85`, `:104-243` (warning :124) |
| LDS | `ds_read`/`ds_write`/`ds_*` atomics → `Workgroup` arrays (`LoadShared`/`WriteShared`), per lane, no ordering. Barriers are inserted between write-then-read in a block (subgroup barriers for groups of one wave), and after divergent `if`s, deferred out of divergent loops. Large LDS goes to a storage buffer. | `data_share.cpp:228-270`; `ir/passes/shared_memory_barrier_pass.cpp:28-63`, `:126-187`; `shared_memory_to_storage_pass.cpp` |
| atomics, stores | per lane, in device order; no same-address ordering within a wave. | `frontend/translate/vector_memory.cpp`; `backend/spirv/emit_spirv_atomic.cpp` |
| buffer descriptors | V#s found by tracking each load to user data (`ResourceDiscoverPass`, `FlattenExtendedUserdataPass` for pointer chains); each becomes a storage-buffer binding. At dispatch the CPU reads each V#, asks the buffer cache for `(buffer, offset)`, binds at the offset aligned down to the device's alignment and passes the remainder as a push-constant offset the shader adds. | `ir/passes/resource_discover_pass.cpp`, `flatten_extended_userdata_pass.cpp`; `video_core/renderer_vulkan/vk_rasterizer.cpp:788-889` (adjust :874-878) |
| image descriptors | T#s likewise; at dispatch the texture cache finds the image (`FindImage`); a guest write marks the image `CpuDirty` by page protection and only then is it re-uploaded; GPU writes mark `GpuModified`. | `vk_rasterizer.cpp:940-1030`; `video_core/texture_cache/texture_cache.cpp:112`, `:193-214`, `:733-813` |
| per-dispatch CPU | `DispatchDirect`: look up the pipeline (program hash, then a linear search over its permutations by `StageSpecialization`: buffer stride/format bits, image type/format/integer), bind resources, record `bindPipeline` and `dispatch` into the open command buffer. No submit, no wait; `FlushPeriodically` submits now and then. A new permutation compiles synchronously. | `vk_rasterizer.cpp:325-357`; `video_core/renderer_vulkan/vk_pipeline_cache.cpp:676-683`, `:718-763`; `shader_recompiler/specialization.h:26-60`, `:82-92` |
| f64 | lowered to f32 when the device has no `shaderFloat64`. | `recompiler.cpp:172-174`; `ir/passes/lower_fp64_to_fp32.cpp` |

**The Metal fork.** `/Users/chris/Projects/PS4Recomp/3rdparty/gcn-recompiler` (GPL too) is
shadPS4's recompiler fixed at subgroup 32 (`src/api/gcn_recompiler.cpp:338`). It goes further
than shadPS4: `predicate_wave64_pass.cpp` runs EXEC-divergent regions that need the whole wave
in predicated mode, every invocation of the group running them with workgroup votes
(`:4-29`), which is the kind of exactness the owner's decision drops. L1-GFX7 follows upstream
shadPS4, not the fork's predication.

## 2. Where psxrs's lane path differs, and what each costs

The lane path (`shader::compile_lane` = the checked translation, run by
`renderer/compute_lane*.rs`). Costs: D2's in-game trace (lead's message, 2026-12-10, traces in
`psxrs-d2/build/d2/`), the record harness (`gpu/tests/lane_real_records.rs`, First Light,
whole dispatch, this worktree, `scratchpad/l1/base-fl-times.txt`), and the source.

| # | psxrs lane path | shadPS4 | cost (measured / read) | L1 |
|---|---|---|---|---|
| H1 | every dispatch submitted and waited for alone (`Compute::run_images` → `Commands::run`) | recorded into the open command buffer, no wait | in-game: ~181 lane dispatches a frame, frames 1.3-10 s, GPU 5% busy (D2) | record into the wave runner's batch; images alone (as the wave model) |
| H2 | a shader module, pipeline, layout and descriptor pool **created per dispatch** (`Objects::create` in `run_images`) | pipeline cached per program and permutation | MoltenVK SPIR-V→MSL per dispatch (read) | pipeline per module key, kept |
| H3 | a misaligned or cross-piece V# copied in on the CPU and its changed dwords written back after the wait | bound at the aligned-down offset plus a shader offset | a host round trip per such dispatch | copied on the device in the stream (copy in, dispatch, copy out) |
| H4 | the module compiled for each T#'s **whole words** in a table (`LaneFor::tables`), so a new texture address is a new compile | permutation by image type/format only | a compile per new address (read) | key on the T# type only, which is all the compile reads |
| H5 | the module key holds the program's code (`Vec<u8>`) and is cloned and hashed per dispatch | program hash | small | kept for now (the wave model's key too) |
| D1 | loops that hold a cross-lane read, a VCC vote or an ordered store **turn together**: a workgroup vote (`simd_any` + `Workgroup` slots + two barriers) each turn (`translate/shared_loops.rs`, `group_vote.rs`) | loops diverge per invocation | `a2fcc356`: 10-16 group barriers per light-loop turn (D2, MSL lines 3050, 3700, 4529) | only a loop with an `s_barrier` turns together |
| D2 | cross-half exchange (`wave_first.rs`, `wave_vote.rs`: `readfirstlane`, ballot words, `readlane`, VCC vote) everywhere, two barriers each | only outside divergent ifs and loops (`lower_wave64_pass.cpp:73`); elsewhere the subgroup's own answer | 75 `threadgroup_barrier`s in `a2fcc356` | exchange outside loops only; in a loop the subgroup's own answer, `reference-matched` |
| D3 | same-address stores ordered (L-1, `store_order.rs`): 31 shuffles per store not proven apart, a group barrier between halves | device order | per store | removed, `reference-matched` |
| D4 | `buffer_atomic_add` with return ordered (`atomic_order.rs`): sums over the subgroup, a barrier between halves | per-lane atomics | per atomic | removed, `reference-matched` |
| D5 | LDS stores ordered as buffer stores (`ordered_shared_store`) | per lane | per store | removed, `reference-matched` |
| D6 | `s_cbranch_vccz/vccnz` in a wave of 64: the wave's vote (`AnyInWave`) | the lane's own bit | a vote is a subgroup op (cheap) plus D2's exchange | the subgroup's vote; the exchange as D2 |
| D7 | if-converted bodies: every lane computes both sides of each EXEC scope; reads guarded by real branches (`backend/spirv/guarded.rs`) | real structured branches | ALU only (reads skip); not measured yet | kept unless measured to matter |
| D8 | mask pairs keep each lane's bit in both words (`translate/masks/pair_word.rs`) | `u64` ballot | no barrier (read) | kept |

## 3. Plan

1. **Shader (D1-D6).** A loop turns together only for a group barrier (`s_barrier`). Cross-half
   exchanges are emitted only outside loops; a value inside a loop takes its subgroup's own
   answer: `readfirstlane` the subgroup's first active lane, a mask word the subgroup's ballot
   in its own half (the other half 0), `readlane` the subgroup's lane `n mod 32`, a VCC vote the
   subgroup's `Any`. Store, atomic and LDS ordering are removed. Each is recorded below as
   `reference-matched` with shadPS4's file:line.
2. **Device (H1-H4).** A lane dispatch is recorded into the wave runner's command buffer: its
   pipeline kept per module, a descriptor set per dispatch from a pool reset at settle, buffers
   bound in place in the imported pieces, a misaligned or cross-piece range copied on the device
   before and after, the word block in a host ring; a barrier after each, as wave dispatches
   have. Stored ranges are told to the write watch at settle. A dispatch with images runs
   alone, as the wave model's do. T# tables keyed by type only.
3. **Default.** gfx7 compute goes to the lane path; a program it refuses goes to the wave model
   with its reason printed once. `PSXRS_DIAG_WAVE_MODEL=1` forces the wave model for A/B.
4. **CPU per dispatch.** Measured after 1-3 with `batch times` and a time profile; brought to
   shadPS4's shape (pipeline lookup, descriptor reads, record).

## 4. Expected files

| file | what |
|---|---|
| `crates/shader/src/translate/{shared_loops,shared,dpp,store_order,atomic_order,buffer_atomic,buffer_stores}.rs`, `kept_words/vcc_branches.rs` | D1, D3-D6 |
| `crates/shader/src/backend/spirv/{wave_first,wave_vote,lanes}.rs` | D2 |
| `crates/gpu/src/services/platform/wave_lane.rs` (new), `wave_run.rs`, `lane_buffers.rs` | H1-H3 |
| `crates/gpu/src/services/renderer/compute_lane*.rs`, `compute_state.rs` | H4, routing, default |
| `crates/shader/tests/lane_path.rs`, `crates/gpu/tests/lane_path.rs`, `lane_lowering.rs` | tests whose meaning changes (§6) |

## 5. `reference-matched` approximations

Each is a place where psxrs now does what shadPS4 does rather than what the console does. The
wave model (`PSXRS_DIAG_WAVE_MODEL=1`, and the fallback) keeps the console's rule in each case.

| # | What | psxrs | shadPS4 |
|---|---|---|---|
| R1 | Two lanes of one wave store the same bytes | each lane's own store in device order: whichever lands last wins, not the last active lane (`translate/store_order.rs`, `buffer_stores.rs`, `narrow_store.rs`) | `frontend/translate/vector_memory.cpp` buffer stores, one `OpStore` per invocation |
| R2 | LDS stores at one dword | as R1 (`store_order.rs::shared_store`) | `data_share.cpp:228-270` |
| R3 | Buffer atomics | each lane's own atomic in device order; a wave's returns are no longer one block in lane order (S1's D3 not kept; `buffer_atomic.rs`) | `backend/spirv/emit_spirv_atomic.cpp`, one atomic per invocation |
| R4 | A loop in a gfx7 dispatch | diverges per invocation: no group vote to make it turn together, except around an `s_barrier` (`translate/shared_loops.rs`, `kept_words/vcc_branches.rs`, `dpp.rs`) | `control_flow_graph.cpp:166-275`, structured loops per invocation |
| R5 | A cross-half exchange (readfirstlane, ballot word, readlane, VCC vote of a wave of 64) inside such a loop | the subgroup's own answer (32 lanes), no workgroup exchange (`backend/spirv/wave_first.rs`, `wave_vote.rs`, `lanes.rs`) | `lower_wave64_pass.cpp:38-85,118-127`: exchanged only in uniform blocks outside loops, else the 32-lane meaning with a warning (`:124`) |
| R6 | LDS lockstep barrier inside a gfx7 loop | none (`translate/shared.rs::before_shared`) | `shared_memory_barrier_pass.cpp:101-123` defers barriers out of divergent loops |
| R7 | Descriptors (V#, T#, S#, the word block) | read by the CPU without waiting for the dispatches in flight, except where a run's write plan says it may write (W3's `wave_flight.rs`; the lane path's plan is its stored bindings, `wave_lane_record.rs`) | `vk_rasterizer.cpp:788-889`, descriptors read by the CPU at record time, no wait |
| R8 | Pipeline permutations from a T# in a table | keyed by its type field only (`compute_lane_for.rs::image_tables`) | `specialization.h:26-60` |
| R9 | A buffer off the device's storage alignment (16 bytes here) | bound in place aligned down, the bytes moved told to the module by a word per buffer (`ResourcePlan::offsets`, `backend/spirv/draw_offsets.rs`; a formatted load's start word, `wave_lane_places.rs`) | `vk_rasterizer.cpp:872-879` and `spirv_emit_context.cpp:259`, the adjust in push constants |

Still copied (`platform/wave_lane_copies.rs`), into a scratch slot before the dispatch and back
after it in queue order: an empty range (it reads zeros), a raw buffer whose base isn't a whole
dword past the alignment, and a range across two imported pieces. A stored copied range is
copied back whole, so a direct binding of the same bytes stored by the same dispatch loses its
write there (the CPU path wrote back only changed dwords).

## 6. Tests changed knowingly

| Test | Was | Now |
|---|---|---|
| `shader` `lane_lowering::same_address_stores_are_ordered_and_stores_apart_by_proof_are_not` | two group barriers, each same-address store twice | renamed `same_address_stores_are_each_lanes_own_with_no_barrier`: three stores, no barrier (R1) |
| `gpu` `lane_path::the_last_active_lane_wins_a_same_address_store` | words 63 and 39 | renamed `a_same_address_store_keeps_one_active_lanes_word`: word 0 an odd lane, word 1 a lane below 40, the rest exact (R1) |
| `gpu` `lane_lowering::a_waves_appends_take_one_block_on_both_paths` (S1) | a block per wave on both paths | renamed `..._in_the_wave_model_and_own_slots_on_the_lane_path`: the lane path's 256 slots are 0..256 in some order (R3) |
| `gpu` `lane_path::a_buffer_off_the_devices_alignment_is_copied` | 1 direct, 1 copied | renamed `..._is_bound_aligned_down_in_place`: 2 direct, 0 copied (R9); `a_load_past_the_buffers_range_reads_zero` also at +4 and +12; `atomic_adds_land_in_place_and_through_a_copy` renamed `..._aligned_or_not` |

## 7. Results

First Light `firstlight-walk`, the lane path (default) against `PSXRS_DIAG_WAVE_MODEL=1`, one
after the other within one GPU-lock hold (`scratchpad/l1/ab.sh`). Frames from `frames.csv`
380-400 s in (the pier proper, gameplay); compute from a 6 s Metal System Trace started 385 s in,
the union of the process's compute intervals (`gpu_busy.py`) times the trace window's median
frame.

| run | binary | frame median / p95 (ms) | compute (ms/frame) | ALL GPU (ms/frame) | `wave dispatches` GPU per 10 s |
|---|---|---|---|---|---|
| `l1-lane-2` | `6b5612a2` (before F1) | 269 / 444 | (trace missed: wrong pid) | | 3.7 s |
| `l1-wave-2` | `6b5612a2` | 336 / 367 | 191.6 | 223.6 | 5.8 s |
| `l1-lane-3` | `1f99bf78` (F1 merged) | **172 / 190** | **32.4** | 52.3 | 1.7 s |
| `l1-wave-3` | `1f99bf78` | 280 / 297 | 160.7 | 179.4 | 5.5 s |

With F1 the lane path's compute is 32.4 ms a frame against the gate's 30, and the device is busy
29% of the frame (52 of 172 ms), so the frame is now the CPU's: `batch_waits_ms` 81 a frame,
`reads_ms` 49. The lead accepted 32.4 ms. CPU per dispatch is left to a later wave.

Of the lane run's compute intervals (`gpu_hist.py`, depth 0), ~2.3 a frame take 3-30 ms (11.8
ms/frame together), and ~680 a frame take under 100 µs (10.2 ms/frame together).

**The freeze.** From `06dc6690` until `6b5612a2`, the lane run stopped on the cutscene's last
shot. Bisected with game runs: `0e5f3a39` and `1475ddce` reach the pier, `06dc6690` doesn't.
That commit moved lane stores out of the queued labels and copies into the write plan's ranges,
and `executor/wait_order.rs` then met a `WAIT_REG_MEM` from memory as it was while a run in
flight still wrote the word. `queued_word` now answers that such a word can't be read in order.

**Retirements** (`PSXRS_DIAG_RETIRES=1`, the run's last count): in `l1-lane-1`, before
the read plans, host writes caused 19929 of 29500 (68%); in `l1-lane-3` none do. What's
left: runs all in flight, label landing, lane parts full, host read, lane alone (a dispatch
with images, before and after), wave alone.

**Second Son** was not run: the lead narrowed this wave to First Light and checks Second Son
after the merge.

**Fallback.** The lane path refused, in First Light, only `a8b68717` (`v_cvt_f64_i32`: no
translation), logged once; it runs in the wave model.

**Pictures.** Every capture of `l1-lane-2`/`-3` was compared with its wave run. Fetch's face
(lane-3 006 and 010; lane-2 006) is whole. The pier and the walk show no new black or garbage
regions. The green squares in a cutscene shot are the wave model's too (`l1-wave-1` 012). The
lane run moves through the cutscenes ~20-40 s sooner, so the same capture number is a later
moment, and the walk's captures are taken from other places on the pier.
