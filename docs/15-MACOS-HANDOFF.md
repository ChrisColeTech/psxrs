# 15 — macOS port lead handoff (2026-12-09, session close)

> Historical handoff, superseded by `19-MACOS-HANDOFF.md` for current state and
> resume instructions. Branch/worktree paths, blockers and “next session” steps
> below describe the earlier checkpoint, not current allocations.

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

1. **First Light's Metal hang — fixed (M7.md §26, branch `m7d`).** The two lit-character pixel
   programs walk tiled light lists; every float op carried `NoContraction`, which SPIRV-Cross
   emits as calls to `[[clang::optnone]]` helpers (1,152 calls, ~2,200 ops per light), so each
   draw took 330–390 ms and Metal's watchdog killed the device. D5 lets pixel programs' float ops
   contract (as shadPS4 does): 15.5/13.7 ms. Five consecutive `firstlight-soak` runs (187–200 s)
   with no device loss. D4 (buffer bounds), guarded reads and D6 (early depth) landed with it.
2. **First Light's speed.** Title frames 510 ms -> 292 ms (texel cache + kept sampled images;
   texture reads kept across writes that miss them; M7.md §26.5). Left: ~83 ms GPU in draw
   batches, ~55 ms for the 120x68 wave dispatch, ~20 ms of small dispatch waits, ~30 ms texture
   compares, ~100 ms CPU waiting on full batches. Target tens of milliseconds per frame.
   Past the title (M7.md §26.7, `m7d`): the compute ring's read pointer, half-float buffer
   fields, UBNORM, dual-source blending and least-level T#s fixed; the story level runs with no
   refusal at ~650 ms a frame (was ~1 s) after the arm64 FP lane (`04e4529d`) and the kept guest
   sections (`20653364`). On `m7e` (M7.md §27.1) draw buffers are bound from live guest
   memory (no per-draw copies): level ~685 -> ~529 ms. The ~113 small wave-model dispatches
   are now put off and sent together, with their end-of-shader labels and DMA copies made by
   the queue (M7.md §27.3): level 536–578 -> 486–490 ms, now bound by ~350 ms of GPU work.
   The level's black picture is the game's own opaque quad under a lore text crawl after the
   therapy cutscene (§27.3; Options pauses, no skip); no file loading runs meanwhile and a
   movie decodes once a frame. Find what ends the crawl (likely frame-paced: speed).
   On `m7f` (M7.md §28.2) the write watch works on macOS by page protection: texture reads in
   the level 24.5 GB -> 0.7 MB a 10 s, level frame 485.9 -> 437.8 ms, `PSXRS_WATCH_CHECK`
   0 disagreements. §28.3–28.6 then took the stops that followed (a zero-padded copy for a
   fetch past a V#'s records, waits met in queue order, the whole-wave LDS slot, occlusion
   pixel-pipe events). The crawl ends on its own (~129 s); run `oc1` reaches the first
   controllable scene at ~375 s (the pier tutorial, "use right stick") at 459 ms a frame.
   §28.7 merged the render passes of draws sharing attachments (pier 459 -> 379 ms); §28.8
   sends at a buffer's end and lands put-off writes later with their interrupts (374 ms, no
   real gain: the command thread's per-draw CPU, 5.7 s a 10 s, and its label waits, 3.6 s,
   are the cost). The wrapper fix (§28.8) took the buffer-end drain out. §28.9: the pad and the
   keyboard (`key w~20` over the socket, the window's key path) both walk Delsin at the pier
   (`firstlight-walk`). Next: the frame (345-560 ms): the command thread now waits mostly on
   the wave-model compute settles (`dispatches_done` before every non-dispatch packet).
   **Machine safety (M7.md §29.1):** a run froze the owner's Mac (MoltenVK's device-wide
   residency set held every import, ~10 GB, and argument buffers made every submission fault
   `preparedBytes != requiredBytes`). Now only GPU-mapped memory is imported, once per 256 MiB
   cell, and argument buffers are off. Watch `log show` for `preparedBytes` during every GPU
   run; `lift progress host imports` says what is resident.
3. **Second Son — past the SIGBUS (M7.md §27.2, `m7e`).** The class-5 memory HLE holds in-game;
   the `0xc000000` SIGBUS was the main thread entered 16-byte aligned instead of 8 past it
   (the game's `or` on an rbp-relative address split a BVH wrongly). Fixed in both runners; the
   title now reaches the intro text crawl at ~410 ms a frame. Next: that frame's cost, then the
   menu route. Direct-memory *physical sharing* is still unimplemented and still not needed.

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
- **shadPS4 reference:** `/Users/chris/Projects/shadPS4-main` (GPL-2-or-later). Owner,
  2026-12-12: working functionality in a reference is ported properly, GPL code included; a
  port keeps the source's licence obligations (its licence text in `LICENSES/`, credit in the
  README).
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
