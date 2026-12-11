# W-GTA6 plan, 2026-12-08: what the research found and how we patch the rest

Written at the owner's direction ("pause and do deep research ... see if there is any code there we
can port ... write up a plan to patch the missing features ... realign the docs and the roadmap").
Part of the W-GTA6 row (docs/waves/GTA6.md is the log; this is the plan). No new ledger row.

## 1. Where GTA VI stands (main `f0bcf3cf`, 2026-12-08)

- **Standard:** past the intro, minutes of real movement at a steady **30 fps** (the title's own
  cap; 60 is a later enhancement), a correct picture, no crash. Not reached: no run has got
  to player control. Runs end between 411 s and 700 s of the route on a refusal.
- **Frame rate where it runs:** the loading screen holds 29.9 fps (p11, 300 to 380 s). The 3.5 s
  freeze is gone (a lifted `pcmpistri` cost 3.2 us, now 11.6 ns, a relink). Three loading-phase
  pauses stay open (13.6 s at load start, two under 1 s); none came near the title's own progress
  watchdog (`f_14847c190`, traps after about 30 s without progress; if it ever fires we patch that
  one trap per title, the owner's call).
- **Shader coverage** (`gfx10_scan_dumps`, GTA VI's 18,340 programs): graphics passing `spirv-val`
  5,196 (was 2,574 at the start of the shader batches), compute with a dispatch check 1,020 (was
  673). 0 rejected modules. These counts are on the shader branch tip, not all merged.
- **Texture table, kept:** the 131,072-entry bindless table first-uses in 60 ms (was 18 s).
- **The list.** The diagnostic mode (`PSXRS_DIAG_SKIP_REFUSED_DISPATCHES=1`, picture invalid)
  skips refused draws and dispatches and logs each once. Run `p25diag` reached 652 s and logged
  **657 refusal lines** (a program with several user-word variants counts once per variant):
  `D:\Projects\psxrs-gta6-picture\build\p25diag-refusals.txt`, counts in `p25diag-totals.txt`.

| Group in the 657 | Lines | Examples |
|---|---|---|
| Dispatch programs that don't compile | 480 | `image_sample_lz` resource descriptor 118, `s_ff1_i32_b32` 93, `v_readlane_b32` 40, `s_cbranch_vccz` 22, `s_sub_u32` (a lane mask read as an integer) 19, `image_sample_l` 12, `image_gather4_l` 12, a shader resource at a user SGPR 31, a constant-buffer V# 6 |
| Dispatch check refusals | about 70 | same-place stores, overlapping bindings, coordinate or record ranges, unmapped scalar loads |
| Draws | about 75 | context register set to a value 21, colour format 5 type 7 with DCC 19, a depth surface read with nothing drawn there 14, DCC keys not a clear 7, a vertex-fetch V# 8, depth+stencil 4, HTILE 2 |
| Dispatches binding an image they can't | 8 | |

Many lines are one cause under many hashes. (The first version of this plan said the log cut
its error text; that was the lead's own `cut -c1-420` when reading it, not the log. The real
gaps were that draw lines carried no user words and no line carried the PM4 word; fixed in
`5b742e44`. The WP2 classification below was made from the whole text.)

## 2. Why it has been one stop at a time

1. **The dispatch check is a static proof system.** A dispatch copies each binding's guest memory
   into its own buffer, runs, waits and writes back only the changed dwords
   (`gfx10/dispatch/device.rs`); a typed approval (`CheckedDispatch`) exists only if every access is
   proved in range and no store can meet another thread's load or store
   (`shader/src/model/dispatch_*.rs`, 2,189 lines). Every new access shape needs a new proof, so
   the family is open-ended: each stop is a new shape.
2. **Lane reasoning is a stack of local rules** (scalar_seen, wave-follow, kept words, truth
   tables, single exit, thread-private LDS, vote combines). Each was proved on one shape; the next
   program has the next shape.
3. **The loop was one run per stop** (about 7 minutes). The diagnostic mode now lists everything
   in one run.
4. **Gates on the agent's branch did not guarantee gates on the merged tree.** Twice a clean
   branch failed after merging; today the D16 batch fails two of its own refusal tests (section 7).

## 3. What the research found

Licences first: **AnyPS5 is GPL-2.0-only; larp (the Xbox project) is GPL-3.0-or-later; psxrs is
MIT.** Nothing from either can be pasted or ported as code. docs/02 §2.8 already says references
are read for facts and designs and we write our own. Everything below is a design or a fact to
re-derive and prove in our own code. I read AnyPS5's architecture notes, debt files, commit
history and file layout, and larp's module comments; I did not read their function bodies
line by line, so each item says "verify in its first step".

### 3.1 AnyPS5 upstream (`ef79ae8df3`, Dec 8; we pulled 3,431 commits, 91 of them in `core/shader`)

- **No static proof system.** Buffer and image descriptor fields are read **at run time** in the
  shader (the "registration form"), descriptor heaps keep every element with null placeholders,
  and out-of-range is the hardware rule (OOB reads 0, stores dropped), emitted per access or by
  robustness. Guest memory reaches the GPU **in place** through `VK_EXT_external_memory_host`
  windows (copies only where the driver reads imports slowly: NVIDIA Windows draw inputs).
  Ordering comes from **write-range tracking** (`DrawWriteRanges`, `DispatchWriteRanges`): work
  that reads a pending write drains first. Aliased bindings are the same memory; unordered
  same-place stores are as unordered as on the console.
- **Resource tables (SRT walker, `Optimization/SrtWalker`):** the IR subgraph that computes a
  descriptor becomes a small **tape** (adds, shifts, selects, 64-bit ops, `Read`,
  `ReadConstBuffer`) evaluated at draw or dispatch time against guest memory, with write-generation
  stamps so a tape result is reused until its memory changes. This is the general form of our
  `DrawValues` and `BuiltResource`, and covers a descriptor read through a pointer chain.
- **Gather with a level** (`image_gather4_l`): corrected by the picture agent's read (WP5 spec in
  docs/waves/RDNA.md): AnyPS5 emulates it **in the module**: the level is computed from the
  S#/T# words, four `OpImageFetch` at that level, hardware gather as the fallback. The renderer
  binds nothing new (the inputs are descriptor words our modules are already keyed by). The
  sampler specialization (`GatherLodBase`) only serves a level uniform over the draw.
- **Implicit-LOD in compute:** `SPV_KHR_compute_shader_derivatives` (derivative group by four
  consecutive lanes, commit `1ef97e517c`).
- **Narrow waves:** a wave-32 host running wave-64 code broadcasts `v_readfirstlane` through
  workgroup memory with a budget (`7a54c85c64`, `c958c5ad48`, `134e1c8243`), and proves half-wave
  scan masks per loop edge (`5dda6fab53`, `c866aca03f`).
- **Bindless heap** for compute and graphics image tables (`dce0ae4bf0`, `342ecfd6d7`,
  `4698c9b557`): our kept table already covers this.
- **Image forms:** image atomics on 8- and 16-bit texels (`9fbb3cd47e`), 3D stores through 2D T#s
  (`bea4ceb060`), 8_SINT storage through an R8_UINT view (`264ffde450`), `image_store_pck`.
- **Pipeline journal:** pipelines replayed at start (we have a pipeline cache).
- **LDS larger than the device limit:** served from a storage buffer.
- **Their own debts** (docs/dev/debt): HTILE over unproven tiles, multisampled depth sampling,
  wide DCC register clears still refuse there too. So the depth/HTILE group is hard for everyone.

### 3.2 larp (an Xbox Series title on Windows; `crates/larp-shader`, 51,000 lines)

It translates the console's own **GFX10 code** (in the shader container) to DXIL, with the same
wave-64-on-a-wave-32-host problem we have. Designs worth re-deriving:

- **Structurisation without EXEC** (`structure.rs`): lane masks become per-lane booleans; a
  wave-wide branch on a mask (`execz`, `vccz`, SCC of a mask op) becomes a branch on the lane's
  own bit, because compiled code only skips work lanes outside the mask would not change; a
  path-sensitive pass proves at each vector instruction that EXEC holds, else a per-lane guard.
  The single general mechanism behind most of our lane rules.
- **Whole-wave sections** (`emit/wave.rs`): code between `s_or_saveexec -1` and the restore runs in
  every lane; it is **simulated on the console's lanes with symbolic values** and the result is
  lowered to one reduction or prefix over the active lanes. "No instruction sequence is matched."
  Our reductions are pattern rules.
- **Wave-64 on 32 lanes** (`emit/alike.rs`): which values are the same in every lane of the
  console wave and which blocks the whole wave runs together, as a **greatest fixed point**;
  used to decide where barriers and halves may exchange. Only for programs named in a table.
- **Scalarised light loops** (`emit/own_bits.rs`): a wave OR that steers a loop over each lane's
  own bits is proved not to need the exchange.
- **Spilled user data** (`spill.rs`): a compute program with more user data than registers keeps
  the rest in a table whose address is in user dwords 0 and 1; entry N (16 and up) is at byte
  `4 * (N - 16)`. Probably what our "descriptor needs more than the 0 words available" is.
- **Typed 16-bit accesses** (`emit/halves.rs`), loops that count to a literal (`counted.rs`),
  first-lane reads of values made of scalars (`emit/made.rs`).
- **Per-program rules by hash** (`emit/by_hash.rs`): replaced code and lowering rules for single
  programs, each with a written justification; "the title is never updated, a rule is for good".
  This is the precedent for our own long-tail table (WP9). Our GTA VI dump is one fixed version.

## 4. Decisions (my recommendation; the first two change architecture, so each starts as a spike)

- **D1, dispatch memory model.** Today: copy in per binding, static proof, diff write-back. Move
  to **clustered bindings** (bindings whose memory overlaps share one staged buffer, so aliasing is
  real), accept **unordered same-place stores** (the console is unordered too), and emit the
  V#'s range rule **per access at run time** (inside = access, else 0 or dropped). Keep the
  static proof only as a fast path. This removes about 70 check refusals and the proof family.
  Risk: write-back diff and ordering against other work; spike first, behind the existing check.
  **D1 design note (2026-12-08, after the live stop c7982181 showed the limit is real).**
  The refusal is deterministic: the program loads and stores through `s[0:3]` at addresses it
  reads from shared memory (`ds_read_b32`); `ThreadAddresses` only expresses a sum of thread
  numbers times dispatch words (`dispatch_races.rs:118-128`), so a data-dependent address is
  refused whatever memory holds. The model has three independent changes, each shippable alone:
  1. **Inline range semantics for an access the proof cannot place.** The binding is still the
     whole V# range, copied in as now. The module emits the V#'s range rule at that access
     (`dispatch_records.rs` already has the rules: check kind, stride, records, `idxen`): inside
     the range the access happens, outside a load gives 0 and a store is dropped. Nothing outside
     the binding can be touched, by construction instead of by proof. Accesses the proof can
     place keep their static proof and need no inline check.
  2. **Same-place stores are accepted.** Two threads storing to one place is as unordered on the
     console; the diff write-back takes whichever the device left. Log it once per program
     (the assumption: the title does not depend on which thread wins, or it stores equal values).
  3. **Overlapping bindings share one staged buffer** (a cluster; each binding is an offset and
     range into it), so aliasing is real and the diff is taken once per cluster.
  What stays refused: an `idxen` access under range checks 2 and 3 (nothing says what the
  console does), a load of a place another **group** stores in the same dispatch without an
  atomic (undefined on the console too), and anything whose cluster would reach memory the check
  did not approve. Order of work: (1) first, on c7982181; (2) with the tests that now expect
  refusal rewritten to prove the new behaviour; (3) last. Proof for each: the interpreter's
  definition of the V# rules over many worlds including out-of-range lanes, and a device test on
  bus 02 with deliberately out-of-range data-dependent addresses (loads read 0, stores do not
  land, memory next to the binding unchanged).
- **D2, lane model.** Keep the rules we have, but add (a) the **whole-wave symbolic simulation**
  for reductions (replacing pattern rules) and (b) the **waterfall-idiom recognition** (WP1).
  A rewrite to per-lane booleans is not recommended now: 5,000 programs already pass on the
  present model, and a rewrite would cost every proof we have. Revisit if WP1 to WP3 stall.
- **D3, patch policy.** A per-program table by hash with a written justification and a test
  (replaced code, lowering rule), as larp does, for programs only one needs. Anything many
  programs need is a rule of the translation. The watchdog trap is the first entry if it fires.
- **D4, process.** Two agents at most, one per GPU, each on whole work packages; the diagnostic
  list is the work queue and is regenerated after each package; a package merges only after the
  full workspace gates on the **merged** tree. **Owner, 2026-12-08: `main` takes GTA VI in one
  merge when it is playable**, not each change; `gameplay-60fps` carries the work meanwhile
  (`main` stayed at `2153924d`), and a Tetris and Neptunia regression pass (relink and run)
  precedes that merge, since the shared shader, lane and renderer rules went in without one.

## 5. Gap map: group, evidence, reference, work package

| Group (lines) | Reference | Package |
|---|---|---|
| `s_ff1_i32_b32` 93, `s_sub_u32`/`s_sub_i32` of a mask 28, "a waterfall loop whose lanes that remain aren't EXEC" | compilers emit a **waterfall loop** to index a descriptor with a lane-varying value; AnyPS5 and SPIR-V serve this with **non-uniform indexing**; larp `wave.rs` simulation | WP1 |
| `image_sample_lz`/`_l`/`image` resource descriptor 133, user-SGPR resources 31, constant-buffer V# 6, vertex-fetch V# 8 | AnyPS5 SRT tape; larp `spill.rs` (spilled user data) | WP2 |
| `v_readlane` 40, `v_readfirstlane` 9, `v_writelane` 7, vcc votes 26, `s_cbranch_*` | larp `wave.rs`, `alike.rs`, `own_bits.rs`, `made.rs`; AnyPS5 narrow-wave exchange | WP3 |
| about 70 dispatch check refusals | AnyPS5 imports, write ranges, run-time range | WP4 (D1) |
| `image_gather4_l` 12, `image_sample_l` 12, implicit LOD in compute | AnyPS5 gather specialization; compute derivatives | WP5 |
| draws: colour format 5/7 with DCC 19, depth surface 14, DCC keys 7, context registers 21, HTILE | AnyPS5 `DepthSurface.cpp`, `State.cpp` (and its own debt) | WP6 |
| `buffer_store_format_x` 10, SOP1/VOP forms, D16 (done on the shader branch) | reference-matched table (ledger G53) | WP7 |
| stalls (13.6 s, 571 ms, 777 ms), gameplay frame times | profile first | WP8 |
| the long tail after WP1 to WP7 | larp `by_hash.rs` | WP9 |

## 6. Work packages

Each: the first step is a **measurement or a read** that confirms the cause, then a proof, then
the gates on the merged tree, then a regenerated diagnostic list. The metric is the list: lines
remaining per group.

- **WP0 (first, small). Done for the log (`5b742e44`):** every refusal line carries the program
  hash, address, user words, PM4 word and buffer and the whole reason. Still open: get the
  shader branch green on the merged tree (section 7).
- **WP1, waterfall idiom (largest: with the classification below, the 84 texture-description
  cases, the `s_ff1`/`s_sub` lane-mask lines and the lane-read lines are all this idiom, about
  200 lines).** Recognise the loop structurally
  (`readfirstlane` of the index, compare, `saveexec`, body, `xor exec`, branch back) and lower
  the body once with a **non-uniform** descriptor index (`NonUniformEXT`; descriptor indexing is
  already on where tables are). Proof: interpreter equivalence of the idiom over lane worlds
  (one lane, all lanes, several distinct indices) and a device test. Verify first: the loop's
  exit and EXEC-restore forms in the failing programs.
- **WP2, descriptor evaluator (smaller than first thought: after the classification below only
  the 43 "shader resource at user SGPR" lines, 8 programs, a V# loaded at an offset that is
  itself a user word, and the 13 constant-buffer V# vertex-fetch lines remain; the rest of the
  descriptor lines are WP1).** Establish for each of the 133 + 31 + 14 lines which of three
  cases it is: (a) a spilled user-data table (read at `4 * (N - 16)`), (b) a pointer chain to a
  descriptor (needs guest reads in the evaluator), (c) a descriptor built in registers. Then
  extend `DrawValues`/`BuiltResource` into a tape with guest reads and write-generation stamps.
  **WP2 step 1, result (picture agent, run p26diag at `5b742e44`, 732 s, the log is whole now;
  read-only on `shader/`).** Method: the program listings of the 101 programs behind the
  descriptor lines (`gfx10_inspect_dumps`, `PSXRS_GFX10_TITLE`, `PSXRS_GFX10_ONLY` = the
  hashes), and for each failing instruction the writers of the descriptor's first SGPR before
  it (a linear scan of the listing, so "several writers" is a hint of merged control flow, not
  proof). Lines: `build/p26diag-refusals.txt`, `build/p26diag-desc.txt` (not in git). The
  evaluator (`translate/descriptors.rs`, `built.rs`) already serves (a) user words as a
  pointer to a table with constant offsets, (b) chains of such hops, and (c) V#s built in
  registers from draw-known values, so **no refusal of this run is a plain (a), (b) or (c)**:
  1. **`image_sample*` "resource descriptor" (84 distinct program/byte/register cases, 190 lines
     with repeats; `image_sample_lz` far most, `_l` and `image_sample` a few)**: all are the **sampler or
     T# register written on several paths** (class (e), new: a phi of loads, 40 cases, every load
     at a constant offset: `s_buffer_load_dwordx4 s[40:43], s[56:59], 0x410` against `0x4b0`
     or `s_load_dwordx4 s[4:5], 0xa0`, chosen by a scalar branch whose condition I did not trace) or **loaded with an offset in a register** (class (d), 39 cases:
     `s_buffer_load_dwordx8 s[16:23], s[12:15], s1`, `..., s59`, `..., vcc_lo`: an indexed
     table, the index a computed scalar), plus 5 with `v_readlane_b32`/`v_readfirstlane_b32`
     feeding it (class (d), a waterfall's index). Every one of the 84 programs also has
     `s_ff1`, so the waterfall is in the same shader; the Select the evaluator builds for the
     phi fails `draw_known` through its condition (`built.rs:56`). Examples (hash, byte,
     register, reason): `4bab1656`, `0x5314`, s16, "Sgpr(16) does not hold 8 consecutive
     draw-call words (word 0x14c5); and word 0 ... depends on more than the draw's words"
     (writers `s_buffer_load_dwordx8 s[16:23], s[72:75], s59 offset:0x88` and `..., s[12:15],
     s1`); `ab14db17`, `0x89c4`, s40 (sampler `s_buffer_load_dwordx4 s[40:43], s[56:59],
     0x410` / `0x400`, `s_load_dwordx4 s[4:5], 0xa0`: (e)); `be28cf0f`, `0x950c`, s40
     (`v_readlane_b32 s40, v40, 28`: (d)).
  2. **"shader resource at user SGPR" (43 lines, 8 programs; s8 40 lines, s4 2, s0 1)**: a V#
     the program loads with an **offset that is a user word**: `87eb6180` (user words
     `[0141acd0, 10, 4c2498a0, 10, 20, 1, 1494, 1493]`, dispatch `[0,0,0]`/`[0,1,1]`) does
     `s_buffer_load_dwordx4 s[8:11], s[20:23], s7` (s7 = 0x1493, a user word: an **index into
     a table read at a draw-known dynamic offset**) and then `buffer_load_dwordx3 v[1:3], v1,
     s[8:11]`; WordPath hops carry only constant offsets, so the evaluator falls to "the user
     SGPR runs out". Class (a)/(b) with a **user-word offset**: the cheapest of the lot, a
     `PointerWord`/`TableWord` whose offset is itself a draw word.
  3. **"constant buffer whose V# isn't draw words" (13 lines, 7 programs, all vertex fetch)**:
     by code (`built.rs:43-49`: `draw_known` accepts a `BufferWord` only of a `Buffer`, not of a
     `BuiltBuffer`) the V# of that cbuffer was itself built in registers (class (c) feeding a
     class (a) read). Not yet confirmed on a listing. Example: vertex `856c889c`, value 517;
     user words vertex `[0141acd0, 10, 07dc6110, 10, 4c3af590, 10, 4c3af298, 10, 48d21343,
     07c59080, 0...]`.
  4. **Vertex-fetch "V# [00000000 ...]: format 0" (5 lines, 7 programs)**: the V# is all
     zeros when read: guest memory the skipped work would have written (a consequence of the
     diagnostic), e.g. vertex `79189540` (user words `[.., 4c3ae1a0, 10, 48c18000, 03651080, 0,
     00043080, ...]`). Not a descriptor class; re-check once the dispatch refusals shrink.
  Next for WP2 then: (i) a hop whose offset is a draw word (item 2, 8 programs, 43 lines);
  (ii) `draw_known` through a `BuiltBuffer` (item 3); (iii) the phi/Select with a lane-derived
  condition, which is **WP1's waterfall and WP3's lane work, not a descriptor-evaluator
  problem**: items 1's 84 cases need the whole-wave view, since each wave's lanes pick
  different entries; the draw can only bind them as an array indexed per lane.
- **WP3, lane reductions and votes.** Whole-wave simulation of `or_saveexec` sections with
  symbolic lane values lowered to one reduction; `alike`-style fixed point for wave 64 on 32
  lanes where barriers and halves may exchange. Subsumes today's DPP/readlane pattern rules.
- **WP4, dispatch model (D1 spike).** Design note, then a spike: clustered staging, unordered
  same-place stores, run-time range per access. Success: the 70 check refusals clear with the
  device tests we have still green, and no dispatch writes memory outside its bindings.
- **WP5, image forms.** Gather with a level emulated in the module (shader agent; spec in
  RDNA.md); `SPV_KHR_compute_shader_derivatives` for implicit LOD in compute (the module's
  capability, extension and execution mode: shader agent; the device feature and the by-name
  refusal when absent: picture agent); `image_sample_l`. Device tests per form.
- **WP6, draw side (picture agent's).** HTILE/depth order, colour format 5/7 with DCC, context
  register set to a value, vertex-fetch V#. Read AnyPS5's debt first: some of these refuse there.
- **WP7, forms and formats.** `buffer_store_format_x` through a V# not in user data, SOP1 0x3b,
  the open census items, the reference-matched rows into G53.
- **WP8, stalls and gameplay.** Profile the three loading pauses; then, once in control, the
  movement route and fps over minutes.
- **WP9, long tail by hash** with justification and test, and the watchdog trap if needed.

Order: WP0, then WP1 and WP2 in parallel (shader agent, picture agent); WP3 after WP1; WP4 as a
design note meanwhile; WP5 to WP7 as the list shows; WP8 when a run first reaches control.

### 6.1 The list after WP1's first steps (run p28diag, picture agent, 2026-12-08)

Tree: `wave-gta6-picture` at the merge of `gameplay-60fps` `6fd754ee` (the shader branch's
waterfall in an else arm, the lowest-set-lane idiom `2f7ce886`, D16 formats, `c8673b3f`), host
rebuilt, package relinked, full route with `PSXRS_DIAG_SKIP_REFUSED_DISPATCHES=1` (pictures and
frame times invalid). **The run is shorter than p26diag: frames stopped at 587 s (frame 16806,
GPU idle, the game's threads still answering imports) and the player quit at 617 s; p26diag ran
732 s.** So the last ~115 s of the route are missing from this list. The stop came at the end of
a burst of draw refusals (surfaces `0x10c8280000`...) and dispatch refusals (PM4 buffers
`0x104b8c0880`, `0x104b8e0080`); no refusal line is the stop (diagnostic mode skips them). It
is not yet known whether skipping a dispatch left a wait that nothing releases (likely, in this
mode) or a regression of ours; the production run of job 3 tells.

Counts (first-meeting lines; a program is counted once, by its first refusal):

| | p25diag | p26diag | p28diag |
|---|---|---|---|
| refusal lines | 657 | 892 (879 classed) | 755 |
| dispatch programs not compiling | 277 | 305 | 283 |
| dispatch programs refused by the check | - | 47 | 50 |
| draw lines | - | 84 | 55 |

(The "480 dispatch programs" quoted at p25diag counted lines, not programs; by distinct hash it
was 277.) 333 programs are in both p26 and p28, 26 only in p26 (route cut), 8 only in p28.

Distinct dispatch programs by whole reason (p26 -> p28; a program that moved on to a later
refusal counts under its new reason):

| Reason group | p26 | p28 | Note |
|---|---|---|---|
| `image_sample_lz`/`_l`/`image_sample` T# or sampler register (phi of loads, indexed table) | 84 | 72 | 70 of them unchanged; 14 left the list (route cut or compiled); the phi-sample is the shader agent's next step |
| lane mask read as an integer (`s_bcnt1`, `s_sub`, `v_bcnt`, `s_cmp`) | 42 | 16 | WP1 fell: 18 moved to `v_readfirstlane` may differ, 9 to the V# group below |
| `v_readlane_b32`, lane written in another block | 34 | 36 | unchanged (34 of 34 stay) |
| formatted load V# "not the same for a whole draw" | 1 | **26** | **new**: the programs that got past the waterfall now stop on the V# the loop chooses per lane (16 from `s_ff1`/xor-Sgpr, 9 from lane-mask) |
| `v_readfirstlane_b32`, value may differ between lanes | 6 | 26 | 18 moved here from lane-mask; same family, the waterfall's index |
| `s_ff1`, xor of a waterfall's leftover Sgpr | 22 | 2 | **fell** (16 now stop on the V# group, 1 on `buffer_store_format_x`) |
| `s_bfm_b64` and other opcodes without a rule | 19 | 10 | 7 moved to lane-mask, 2 to readfirstlane |
| `buffer_load_format_d16_hi_x`/`_d16_x` | 12 | 5 | 6 moved on to `buffer_store_format_d16_xyzw` |
| `buffer_store_format_d16_xyzw`, no rule for a store of 4 channels | 1 | 7 | the D16 loads compile now; the stores are next |
| `buffer_store_format_x`, no rule | 8 | 9 | |
| `s_cbranch_vccz`/`vccnz` lane-varying | 6 | 6 | |
| `v_writelane_b32` | 12 | 12 | |
| reads a Vgpr nothing has written | 11 | 11 | |
| loop variable (lane may not have run a write) | 7 | 9 | |
| VCC vote or group barrier in a loop that turns unevenly | 6 | 6 | |
| shader resource at user SGPR (V# offset a user word) | 5 | 1 | fell: now reaches `image_gather4_l` (3) |
| constant buffer V# not draw words | 4 | 4 | |
| `image_gather4_l` from a level Vulkan can't choose | 1 | 4 | 3 arrived from the user-SGPR group |
| SPIR-V backend, `COMPUTE_PGM_RSRC2`, `s_load` descriptor, scalar load of unmapped memory | 9, 6, 4, 2 | 9, 6, 4, 3 | |
| `v_add_f16` no rule | 0 | 1 | new (14 lines) |
| dispatch checks (range, stores overlap, address needs more than words, image-store coordinate, V# built in registers, bindless table) | about 47 | about 50 | the shader agent's WP4 |

In lines (a program is met at many dispatches): the V# group is 1 -> 77, `buffer_store_format_d16_xyzw`
51 -> 135, `s_ff1`/waterfall leftovers 68 -> 4, lane-mask 70 -> 18, user SGPR 39 -> 2,
`image_sample*` descriptor 133 -> 86, D16 loads 133 -> 35.

**What fell:** the waterfall's lane-mask lines (`s_ff1`, `s_sub`, `v_bcnt`: 64 lines, 20 programs
off the first position), the user-SGPR group, the context-register-set-to-a-value draw lines
(22 -> 2) and the colour target with DCC lines (18 -> 0: my WP6 work, `a53e36a1`). **What
grew:** only by programs moving to their next refusal (the V# group, readfirstlane, the D16
store). **What is new:** the 9 "depth bias in units other than the depth format's" draws (the
route reached a draw with a bias the old route did not) and `v_add_f16`.

**The 25 depth-surface lines and the 6 DCC-key lines.** Depth surface held / nothing drawn: 25
-> 27 lines in two forms: 12 "no HTILE" (25 before) and 15 "its HTILE words are not one value"
(0 before, all one surface `0x105ef60000`, words `0xffffffff` against `0`: a surface the title
drew or wrote partly, new in this route). The "no HTILE" surfaces are the same ones as before:
`0x10c8280000` (8 -> 5 lines), `0x10ca280000` (5 -> 4), `0x10c5680000` (1 -> 1),
`0xfbe3210000` (1 -> 1); three p26 surfaces (`0x10c8680000`, `0x10c8480000`, `0x10c7a80000`,
10 lines) are absent, but they come after the point where this run stopped, so that is not
evidence. DCC keys all `0x10`: 6 -> 4, the same targets. **They did not fall with the shader
refusals, so they are not consequences of the skipped dispatches: they are the picture side's**
(a draw-side class, built under job 2 below). Open problems found while writing this

- The D16 batch (`c8673b3f`, gameplay-60fps would be `ac0ab995`) **fails two of its own tests**
  on the merged tree and on the shader branch tip: `gfx10_image_order`
  `a_load_of_the_image_just_stored_to_is_refused` and `memory_order`
  `it_is_refused_on_gfx10_too`. They expect "a load after a store" to be refused; that commit
  orders such a load after the store with a non-group barrier instead. Either the tests are
  stale (then rewrite them to prove the new behaviour) or the loosening is wrong. It rests on our
  own assumption (a thread that loads what it stored reads its own store; a scalar load after a
  vector store is not ordered). Not merged until resolved.
- GitHub started no CI run for the push of `7e5e400a`; `main` stays at `f0bcf3cf` until one runs.
- The keep-awake script was broken for weeks (fixed); the harness deadline did not fire across a
  sleep (open).
- Rule slips by agents (`sed`, a Python delete, heredocs, `git checkout`) are recorded in
  docs/waves/GTA6.md; briefs now name them.

### 6.2 The list after the shader agent's D1 steps (run p35diag, picture agent, 2026-12-07)

Tree: `wave-gta6-picture` merged with `gameplay-60fps` `506fee94` (the D1 steps, the `44c73da7`
`s_bcnt1`/`mbcnt` rules), host rebuilt, package relinked, full route with
`PSXRS_DIAG_SKIP_REFUSED_DISPATCHES=1` (pictures and frame times invalid), bus 04. **Frames ran to
689 s (frame 19623; p28diag stopped at 587 s, frame 16806), then stopped as in p28diag (GPU idle,
skipping left a wait nothing releases, the usual diagnostic-mode end); the harness quit at 712 s
and the lift peer exited with `0xc0000005` after the 20-second presentation-close deadline.** The
route is 100 s longer than p28diag, so the counts below are over more of the game, not less. Lines
are the first-meeting `SKIPPED (diagnostic` lines of `player.out.txt` (same method as 6.1; the
p28 count is 753 by this method against 755 quoted in 6.1).

| | p26diag | p28diag | p35diag |
|---|---|---|---|
| refusal lines | 892 | 753 | **575** |
| dispatch lines / draw lines | 795 / 84 | 698 / 55 | 506 / 69 |
| dispatch programs not compiling (lines) | 305 (711) | 283 (612) | **155 (437)** |
| dispatch programs refused by the check (lines) | 45 (74) | 47 (74) | 40 (55) |

"Dispatch check" refusals by family (lines / programs):

| Family | p26diag | p28diag | p35diag |
|---|---|---|---|
| address of a load/store "needs more than the dispatch's words" | 18 / 11 | 19 / 12 | **7 / 6** (all image-store coordinates) |
| "stores may meet" (two threads, overlapping bindings, load/store of the same memory, tables) | 14 / 12 | 15 / 13 | **10 / 10** |
| range / out-of-range | 32 / 20 | 29 / 19 | 27 / 21 |
| a V# the dispatch builds in registers | 10 lines | 10 lines | 10 lines |
| bindless table | 1 / 1 | 1 / 1 | 1 / 1 |

So D1 steps 1-2 removed the "needs more than the words" family for loads and stores (p28: 5 load,
8 store and 6 image-store lines; p35: 0 load, 0 store, 7 image-store) but the image-store
coordinate form stays, and the stores-may-meet family only fell 15 -> 10 and the range family
29 -> 27.

Dispatch programs not compiling, by first refusal (p28diag -> p35diag):

| Reason | p28 | p35 |
|---|---|---|
| `buffer_store_format_x`: format 5 has no rule for a store of 1 channel (V# `00000000, 00005204`, plus 4 more with `0000b204`/`0000d204`) | 7 | **40** |
| `v_readfirstlane_b32`: value may differ between lanes | 26 | 26 |
| `v_writelane_b32` in a block the wave may not run | 12 | 10 |
| SPIR-V backend: a `PointerWord` live with no emission | 7 | 7 |
| `buffer_store_format_d16_xyzw`: no rule for 4 channels | 7 | 7 |
| `COMPUTE_PGM_RSRC2` (scratch, traps, LDS) | 6 | 6 |
| constant buffer V# not draw words | 4 | 6 |
| `SOPP` opcode unsupported | 5 | 5 |
| `image_gather4_l` from a level Vulkan can't choose | 4 | 4 |
| `buffer_load_format_d16_x` upper half (references disagree) | - | 3 |
| `s_cbranch_vccz` on a lane-varying VCC | 6 | 5 |
| `s_bcnt1_i32_b64` (lane mask as integer) | 5 | 3 |
| `image_sample_lz`/`_l` T# or sampler register | 67 | **2** |
| `v_readlane_b32` lane written in another block | 36 | **1** (`187d4a91`, lane 3) |
| the V# of a formatted load not the same for a whole draw | 26 | **0** |
| a Vgpr nothing has written (`v_and_b32`) | 11 | 2 |

What fell: the three biggest p28 groups (the phi-sample 67 -> 2, `v_readlane` 36 -> 0, the V# of
a formatted load 26 -> 0, so 128 programs). What grew: `buffer_store_format_x` 7 -> 40 (programs
that got past the loads now stop on the store, the next rule for the shader agent: format 5 is
`8_UINT` (one byte per thread, a masked update of the dword that holds it; corrected by the
shader agent 2026-12-07), V# words `00000000, 00005204`).

Draw lines (69; p28 had 55): the depth-surface and DCC-key lines (HTILE words not one value 15,
no HTILE 8, DCC keys all `0xff` 4) are **0** in p35diag: this route does not meet them, which is
not proof the surfaces are right (the production run tells). The draw refusals now are
`v_readfirstlane_b32` in the vertex fetch 18, `v_mov_b32` reading a Vgpr nothing wrote 6,
vertex-fetch V# format no rule 8, "a pixel program that runs without colour: context register
set" 5 (new), a draw with a context register set to a value 2, a colour target format 1, a
subgroup vote in a pixel program 1.

## 8. Docs realigned with this plan

- docs/waves/GTA6.md: pointer at the top to this plan.
- docs/11-GAMEPLAY-ROADMAP.md: §7 records GTA VI as the active title, its 30 fps standard and
  that Neptunia and Tetris reached 60 (ledger X9-NEP).
- docs/05-LEDGER.md: the W-GTA6 row names this plan; G53 holds the reference-matched rules.
