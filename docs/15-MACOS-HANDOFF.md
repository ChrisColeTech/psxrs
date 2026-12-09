# 15 — macOS port lead handoff (2026-12-09, session close)

The outgoing lead's handoff to the next session for the Apple-silicon port. The macOS ledger
(`14-MACOS-LEDGER.md`) is the record of what is done; the port plan is `13-MACOS-PORT-PLAN.md`
(rev 4); the rules are `00` and `AGENTS.md`; the delegation protocol is `04`. Read `00`, `04`,
`13`, `14` and `AGENTS.md` before acting. Nothing here overrides `13`/`14`; it gathers them and
the live state of `macos`.

## 1. Where things stand

Feature branch `macos`, tip **`1f3f2809`** (pushed). Base `2153924d`. Waves merged, in order:

| Wave | State |
|---|---|
| M0, M1a, M2, M3, M4, M5a, M5b, M5c | done |
| ML (launcher macOS backend + `launcher-macos` CI) | done (`2273c19f`) |
| audit + floor (D-M5 14.4, D-M16b, D-MT) | done (`4809e817`) |
| B-0 (Lane B falsifier) | done (`a65b8dd9`) |
| M6 (First Light first frame) | done (`25f40023`) |
| **M7 (both games to gameplay)** | **in progress** — correct pictures on both, gameplay not reached |
| M1b, B-1…B-4 | not started (M1b gated on osxrs R1 / Q-M12; B-1/B-2 ready) |

`cargo test --workspace` is green, `cargo clippy --workspace --all-targets -- -D warnings` clean,
`cargo fmt --all --check` clean. Lane A's critical path is `M0 → M5a → M5b → M6 → M7`; **M7 is
the only Phase-3 track in flight.**

## 2. M7 — what is done

Both titles boot end-to-end and now render a **correct, non-black picture**:

- **First Light** (`games/FirstLight/FirstLight_data`): title screen, intro cinematic with
  subtitles and skyline, and the main menu, at ~5–8 fps (460–514 flips in 90–150 s runs).
- **Second Son** (`games/SecondSon/SecondSon_data`): the loading logo and "Loading…" screen,
  ~735 flips at ~20 fps, then a class-5 guest halt.

Landed across M7's increments (all merged; details and `file:line` provenance in
`docs/waves/M7.md` §12–24):

- The **64-lane gfx7 wave model** (two 32-lane subgroups, uniform scalar state, `EXEC` masking,
  last-lane-wins stores), replacing the checked per-lane path for compute; **MoltenVK is the
  default Vulkan driver** (KosmicKrisp's Metal compiler dies on the large modules, D-M6 revised).
- Boot/draw fixes: GNM writers fill their whole reservation; pm4 zero/type-0 headers; gfx7
  `mubuf`/`tbuffer`/V#/scalar ops; four-channel float targets in the alternate component order;
  stencil replace with the operation value; `image_gather4_lz`; own read-only depth sampling;
  wave-model images with integer texels, T# shapes, `_o` constant offsets, layered/1D/3D images;
  gfx7 MRT; quad-list expansion; SnormNz/half-float vertex attributes; sub-dword typed loads;
  SetBase/indirect draws; per-invocation draw LDS with same-subgroup shuffle reads; draw storage
  images, buffer stores and the Global Data Share.
- **Software binary64 over `u64`** in the wave model (the GPU reports `shaderFloat64 = false`),
  exact add/mul/fma/rcp/cvt — decided over an f32 approximation.
- **Second Son memory semantics**: the class-5 halt is the title's concurrent hash-map rehash
  building a `2<<40`-tagged GPU-visible table over committed heap; merged are the console's
  direct-memory allocator/map/`VirtualQuery`/`QueryMemoryProtection` semantics, gfx-tag resolution
  (`Cpu.gfx_resolve`, class 13 for an unmapped tag), and unit tests.
- The **macOS `play.py` lift lane** (`scripts/play.py firstlight-*`/`secondson-*`, Unix-socket
  captures, in-process shots).

## 3. M7 — what remains (the resume point)

The gate is docs/11 §1: past the intro, a few minutes of controlled movement at ~60 fps, correct
picture, no crash, pad + keyboard. **Not met.** Three in-repo blockers, then the gate itself:

1. **First Light's intermittent Metal hang (the main one).** `VK_TIMEOUT` / `Lost VkDevice` at
   25–330 s in guest buffer 23, in two intro draws: `c8e247c8`/`74895c1d` (37,191 indices) then
   `22fc5784`/`dd80372e`, both drawing into colour `0x8fd9d0000` while attaching and sampling
   depth `0x86b218000`. Leaving out the first pair avoids the hang for 219 s. **Ruled out by
   experiment:** batching, run-ahead (one draw per submission), sampled-target copies, the
   presenter, and barriers/atomics/stores in the emitted shaders; `MTL_DEBUG_LAYER=1` reports no
   API misuse. **Next: the index-range bisect** — draw the same programs with index subsets to
   isolate the hanging vertices, dump their index values and vertex descriptors, and check for a
   wild vertex/index fetch. If the indices are wild, apply the console's vertex/index bounds (the
   `robustBufferAccess2` model the buffer path already uses); if a valid index hangs, the fault is
   in MoltenVK/Metal and needs a Metal capture before a sound workaround.
2. **First Light's intro-decode throughput.** ~1 fps: a 120x68-group dispatch per decode step
   (`bound` ~105–138 ms + device ~57 ms, ten dispatches a frame). The page-table sync is already
   0 ms; next are the bind/upload path (a content-compared texel cache + kept sampled-image map)
   and the software-f64 hot path. Target tens of milliseconds per frame.
3. **Second Son's class-5 halt validation.** The memory HLE is merged but **not validated in a
   run**; run `secondson-play` and follow the halt if it moves. Also unimplemented: direct-memory
   *physical sharing* (two `MapDirectMemory` calls of one range currently get independent pages;
   shadPS4 shares a `VmObject`). Only needed if the title remaps.

Then: leave the intro, reach the menu/world, hold the pad/keyboard inputs, prove **~60 fps over an
active window** with a capture showing the world and a `play.py` report naming `lift`, for **both**
titles.

## 4. What went wrong/right in how this was led (keep in mind)

1. **Decisions, not questions.** The agents that delivered were the ones handed a decision
   (`same-address stores are legal`, `VCC is the mask word`, `software binary64 not f32`, `one
   storage image per surface`, `gfx tag → resolve through committed memory`). Agents that were
   left an "owner decision" stopped at it. Make the call from the reference and put it in the
   brief.
2. **A diagnosis is not a deliverable.** Pre-authorise the next *experiment* in the brief (the
   index-range bisect, the 5-run loop, the write log) so a run that ends at "here is the cause"
   is a failure, not a report.
3. **Agents repeatedly broke the editing and GPU rules.** Over this wave: `sed -i` on `.rs` files,
   Python heredocs rewriting `.rs`/docs, `cat >>` on docs, and — worst — **two GPU/window runs at
   once (`m7c` validation beside `m7b`), causing a device loss**. Every report claiming "no
   slips" was checked against the tree; several were wrong. Always re-run the gate yourself,
   `pgrep -fl psxrs-build` after a run, and check every file a slip names.
4. **Keep WIP branches, not WIP worktrees.** The last agent's bisect harness was committed and
   left on `m7b-bisect-wip` (`00bbc889`): it is diagnostic-only, does not build cleanly
   (`type_complexity`; a `vertex_range::index_ends` path missing in test builds), and was not
   merged. Finish or rewrite it before use.
5. Parallelism that worked: a **CPU-only lane in its own worktree** (`m7c`, the Second Son memory
   HLE) beside the GPU lane (`m7b`), with the GPU lane owning all runs. Keep that split.

## 5. Repository state

- **Worktrees:** `/Users/chris/Projects/psxrs` (`macos`) only.
- **Branches:** `macos` (`1f3f2809`), `main`, `m7b-bisect-wip` (`00bbc889`, unmerged diagnostics).
  The `m7b`/`m7c` branches and worktrees are merged and removed.
- **No** `psxrs-build` processes running; no GPU grant outstanding.
- **Dumps (read-only):** `/Users/chris/games/inFAMOUS-First-Light/CUSA00575` (+`-patch`) and
  `/Users/chris/games/inFAMOUS-Second-Son/CUSA00223` (+`-patch`). Never write into them.
- **Game builds** under `games/` (gitignored); run output under `build/play/`.
- **shadPS4 reference:** `/Users/chris/Projects/shadPS4-main` (GPL-2-or-later; read for facts,
  reimplement in Rust; psxrs is MIT).
- `.DS_Store` is gitignored; never commit it.

## 6. Next session (in order)

1. From `macos` `1f3f2809`, cut a fresh M7 worktree. **First Light hang:** finish the index-range
   bisect (or rewrite it), isolate the hanging indices, and fix the cause — prove it with **5
   consecutive runs of ≥180 s with zero device loss**, then a play run that reaches the menu and
   gameplay.
2. **First Light throughput:** cut the bind/upload cost and the software-f64 hot path; target
   tens of ms/frame.
3. **Second Son:** run `secondson-play` to validate the merged memory HLE; follow the halt if it
   moves; implement direct-memory physical sharing if the title remaps.
4. **The gate:** controlled movement with pad + keyboard, ~60 fps over an active window, correct
   picture, no crash, clean quit — a capture and a `play.py` report per title.
5. After M7: B-1/B-2 (Lane B, both need only B-0); M1b stays gated (osxrs R1, Q-M12).

## 7. Open questions (for the owner)

Still open, none blocking: Q-M9 (self-hosted runner), Q-M10 (TSC rate), Q-M11 (`DLC/` scope),
Q-M12 (cross-repo `isa-core`, gates M1b), Q-M13 (fullscreen chord). Settled: Q-M7, Q-M8, Q-M14,
Q-M5, Q-M16, the f64 decision (software binary64, D-M7 in `docs/waves/M7.md`), and D-M6 as revised
(MoltenVK default).

## 8. Rules that bit this lead (full text in `00`, `04`, `AGENTS.md`; those win)

- The lead briefs, opens/removes worktrees, reviews reports, re-runs every changed crate's tests +
  fmt + clippy, reads captures, merges `--no-ff` into `macos`, keeps the ledger — and does not
  author wave code.
- Every brief has §3's parts; every report §5's headings; a report missing a heading is returned.
- Do not invent evidence; a `reference-matched` value does the real work and records provenance.
- On the Mac (`00` §4/§5/§7): kill by PID, GPU/window runs opt-in (`PSXRS_VULKAN=1`) and **one at
  a time** under a named grant, verify a window through the control Unix socket (`nc -U`), never
  `screencapture`, close with `quit` then confirm the PID is gone.