# 17 — macOS handoff (2026-12-10)

> Historical pre-R18 checkpoint, superseded by `19-MACOS-HANDOFF.md`. The old `r1`
> worktree has been removed; its unproven branch is preserved. Do not use the paths,
> “now” measurements or next-step allocations below as current instructions.

The macOS port's state at the end of 2026-12-10, for whoever picks it up next. It follows
`docs/15-MACOS-HANDOFF.md` and `docs/16-MACOS-M7-DIAGNOSIS.md`; the running record is
`docs/14-MACOS-LEDGER.md`, and each wave's evidence is in `docs/waves/`.

## 1. Goal and where it stands

**Goal** (docs/11 §1): both inFAMOUS titles — First Light (CUSA00575) and Second Son (CUSA00223) —
at controllable gameplay, about 60 fps, with correct pictures, on the lift backend, MoltenVK.

**Now, First Light at the pier** (`scripts/play.py firstlight-walk`, frames 380–400 s):

| | start of 2026-12-10 | now (`macos` `909c2744`) |
|---|---|---|
| frame median / p95 | ~290–347 / ~300+ ms | **172 / 190 ms** (~6 fps) |
| GPU busy a frame | 212 ms | 52 ms (29% of the frame) |
| compute a frame | 182 ms | 32 ms |
| vertex a frame | 29 ms | 11 ms |
| pictures | faces black/purple | faces render; see §5 |

**The frame is now CPU-bound.** The GPU is idle 71% of the time; the 16.7 ms target is reached
only by cutting CPU time and the CPU–GPU turn-taking (§4).

Second Son was last run before the L1 merge; run `secondson-load` once on `909c2744` to confirm
nothing regressed there (§6).

## 2. What changed today (merged into `macos`, in order)

| merge | wave | what |
|---|---|---|
| `7eeb0b59` | W3c | persistent shader module store, saved pipeline cache, preloaded pipelines: no compiles in the frame on a warm start |
| `d246509f` | W1 | stencil-plane T# binds the stencil aspect (correct, but not the face fault) |
| `d5ad01af` | W1c | lane path (per-invocation compute) behind a switch; wave-model bugs W-1..W-3 (W-3, lane masks, was the likely face fault) |
| `a8c2daf9` | W2c | lane path compiles the hot kernels from dispatch T#s; W-4 (SNORM_NZ) |
| `983f091c` | S1 | wave-model bugs W-5 (VOP3 abs/neg dropped on `v_mov`/`v_cndmask`, 84 programs), W-6, W-7; lane-path format fixes |
| `adfe817f` | D2 | GPU time breakdown at the pier (diagnosis only; device-image compute records) |
| `f38ee3a6` | D3 | draw cost breakdown: vertex time was NoContraction's optnone helpers (diagnosis only) |
| `74d1cd43` | F1 | per-op float rounding from MoltenVK safe math + `fma(l,r,-0.0)` products instead of NoContraction (KosmicKrisp keeps the decoration) |
| `909c2744` | L1-GFX7 | **gfx7 compute runs on the shadPS4-style lane path by default**; W3's no-wait command stream; buffers bound in place. The wave model is only a fallback for programs refused by name (First Light: `a8b68717`, f64) |

Owner decision (2026-12-10): gfx7 compute follows shadPS4's per-invocation design (study only;
shadPS4 and PS4Recomp's fork are GPL, psxrs is MIT — never copy code).

## 3. Not merged

- **R1 (`psxrs-r1` / `r1`, local only, ends `ee1cc529`)**: draw-side CPU work (a pass-reason
  counter, batch timestamps off by default, part copies shared across batches, describe fixes).
  **No gain proven**: CPU drawing measured 54.5 ms base against 55.8 after step 1 (noise); the
  step 2 trace is invalid because another heavy program (NFSMWRecomp, ~660% CPU plus the GPU)
  ran beside it. It is not merged and does not include `909c2744` (L1). Its numbers, D4's leads
  and next steps are in `docs/waves/R1-DRAW.md` on that branch. Merge only after it is brought up
  to date with `macos` and an A/B at the pier, on a quiet machine, shows a gain. Before merging,
  check its guarded-read change (signal mask no longer saved; the fault handler unblocks its own
  signal), which has no direct test, and its unchecked device-test failures (`depth_ranges` x2,
  `barriers::a_draw_samples_its_own_depth_only_read_only`, `stored_srgb`, `batch_timing`) against
  base. Its idea for copy-split passes: put part copies in a command buffer ahead of the batch.
- **W3's branch** is folded into L1 and deleted.
- `m7b-bisect-wip` is an old unmerged bisect harness.

## 4. Next steps, ranked by measured or bounded gain

All numbers are First Light at the pier. Measure each step with the method in §7 before and after.

1. **CPU–GPU turn-taking (~76 ms a frame of waits).** Each batch waits about as long as its own
   device time, so the CPU and GPU take turns instead of overlapping. Read from L1's `l1-lane-3`
   log (not yet traced). Leads in code:
   - only one frame is let ahead (`AHEAD = 1`, `crates/gpu` `graphics/queue.rs`): flip and
     `sceGnmSubmitDone` are held while more than one frame is queued;
   - 6 batch slots; with all in flight the recorder waits for the oldest (`flight.rs`);
   - the command thread blocks when more than 640 draws are queued (`recorder.rs`);
   - retirements per 10 s: all runs in flight ~160, label landing ~110, lane parts full ~110,
     host read ~50, lane alone ~50, wave alone ~50 (`PSXRS_DIAG_RETIRES`).
2. **The command thread (~100 ms a frame, never idle).** Packet runs ~61 ms, wave settles ~29,
   DMA ~14, bindings ~6.5 (from the same log). Describe is 24.7 ms and the recorder 29 ms
   (D3: MoltenVK encoding 12.7, descriptors 9.4). shadPS4 keeps passes open, uses push
   descriptors and samples bound targets through a feedback-loop layout (D3.md §shadPS4).
3. **The game's own CPU (lifted code, HLE, spin/nap):** not measured since the GPU stopped being
   the limit. Take one pier trace first.
4. **GPU, once the CPU is down:** `a2fcc356` (tiled lighting) is ~30 ms and latency-bound at ~12%
   occupancy — register pressure (D2.md Q2); copy-split passes ~7.6 ms; pass merging ~3 ms
   (D3.md routes 5–6).

## 5. Known picture faults

- Pink-white hair streaks with tile-sized block edges on Fetch's hair (both compute paths).
- White halo outlines on object edges at the pier (both paths).
- Green squares in one cutscene shot (both paths; `l1-wave-1` capture 012).
- 8 of S1's 19 real-record compute mismatches are unsettled (`docs/waves/S1.md`); they compare
  the wave model with the lane path, which is now the default.

## 6. How to verify

- Gates: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets --locked -- -D
  warnings` and the same with `--target x86_64-pc-windows-msvc`; `PSXRS_SPIRV_VAL=$(brew
  --prefix)/bin/spirv-val cargo test --workspace --locked --no-fail-fast` (5667/0 at `909c2744`).
- Game: `scripts/play.py firstlight-walk` (and `secondson-load`), builds in a worktree's `games/`,
  dumps read-only under `/Users/chris/games/`. Compare captures by eye; timings name the load.
- A speed claim is an A/B in one sitting under matched load (base then new, interleaved).

## 7. Measurement method that worked

- GPU: Metal System Trace (`xcrun xctrace`) at the pier, 380–400 s; per-encoder intervals
  summed to within 1% of GPU busy (D2.md).
- One recording with System Trace + Metal Application + GPU + Time Profiler gives thread states
  and GPU intervals together — the way to get the flip-to-flip critical path.
- Compute in isolation: `PSXRS_DIAG_RECORD_DEVICE` records with device images (depth, G-buffer);
  records without them are zeros and give meaningless timings. `gpu/tests/diag_hot_pair.rs` runs
  one record on one path; `PSXRS_DIAG_D2_DIGEST` compares outputs byte for byte.
- MSL dumps: `MVK_CONFIG_SHADER_DUMP_DIR`.

## 8. Lessons (what cost the most time today)

- **Measure the key number before building on a prediction.** docs/16 predicted the hot kernel at
  132 ms and its fix at 1–3 ms; two waves were built before anyone timed it (53 ms, and the first
  timing used blank input). The real wins came only after measuring: D2, D3, then F1 and L1.
- **Find the dominant cost first.** Removing CPU waits (W3) could not help while the GPU was the
  limit; now the reverse holds.
- **Exactness has a price on Metal.** The faithful wave-64 model and NoContraction were each
  correct and each several times slower than the approach shadPS4 and PS4Recomp use.
- **One agent per area.** Overlapping agents and a shared single GPU caused idle waiting, a
  watchdog killing another agent's runs (its log predicate matched its own command), and removed
  locks. The GPU lock (`mkdir build/gpu.lock && ( run ; rmdir … )`) covers timed runs only; the
  log watch must filter `AND NOT process == "log"`.

## 9. Machine rules (unchanged; full text in `AGENTS.md`)

Dumps read-only; kill by PID only; capture through the control socket, never `screencapture`;
watch `/usr/bin/log` for `preparedBytes`/`GPU Restart` from psxrs-build during game runs (the
2026-12-10 host freeze, fixed in `0487ccfe`); never commit `.DS_Store`; Edit/Write only, no
scripted file rewrites; commits as `ChrisColeTech <chris@chriscole.tech>` with the model's
`Co-Authored-By` trailer; wave branches merge `--no-ff` into `macos`, which is pushed; `main` is
untouched.
