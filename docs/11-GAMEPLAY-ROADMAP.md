# 11 — Core gameplay roadmap

Analysis for the owner's request "figure out the core gameplay work that needs to be completed",
2026-12-03, at main `a7ab0c0`. It says what "playable" means, what is missing for it per title,
in what order to do it, with how many agents, and which ledger rows carry it. It does not repeat
docs/09 (speed patches) or docs/10 (host features); it points at their sections. Every claim cites
a doc, a commit or `file:line`; claims marked **checked** were re-verified in source or with a
CPU-only command for this document (no build, no title run, no GPU work).

## 1. Definition: what "playable" means here

**Owner correction, 2026-12-04:** the table below was never signed off. It was the analysis
agent's copy of docs/09 §7.4 (a planning audit's own acceptance design), not the owner's standard.
**The standard is the one the owner set for nxrs:** each title gets past its intro into controllable
gameplay and plays **a few minutes of real movement at 60 fps**, with a correct picture and no crash,
on the real build with the owner's settings. Its sources are nxrs rule zero (2026-11-18) and
"test like the owner plays" (2026-12-02). Not required: 2×600 s sessions,
percentile/rolling-window gates, an audio drift limit, or strict per-action combat proofs. The
table is kept below for history only; it does not govern.

| # | Criterion (superseded, history only) | Source |
|---|---|---|
| D1 | **Titles:** PS4 *Neptunia x Senran Kagura: Ninja Wars* (CUSA29604) and PS5 *Tetris Forever* (PPSA25646), **lift** backend. Two-title acceptance is "not all PS4/PS5 games". Native counts only if a native claim is made | docs/09 §1, §7.4; docs/01 X9 "where supported" |
| D2 | **Controls:** a state-verified active route through the pipe — Neptunia movement, camera, attacks outside the tutorial with hit/HUD progression; Tetris move/rotate/drop/hold with board, line and score progression; game-over ends the sample | docs/09 §7.3, §7.4 |
| D3 | **Physical pad:** a normal-play check shows real button/stick transitions reaching the guest (G5). Pipe tests cannot close it | docs/09 §7.4; ledger G5 |
| D4 | **Rendering:** survey off, zero refused or skipped draws, zero guest faults, device loss or new validation errors; HUD/depth/textures correct at matched checkpoints; known gaps stay named | docs/09 §7.4 |
| D5 | **Speed:** two sessions × 600 s of verified active play at 1920×1080: ≥59.5 fps every rolling 60 s, median ≤16.67 ms, p95 ≤17.5, p99 ≤20, ≤0.1% >33.34 ms, no unexplained >100 ms stall | docs/09 §7.4 |
| D6 | **Audio:** normal rate, no measured underruns, ≤50 ms drift over 600 s, one audible normal-device check | docs/09 §7.4 |
| D7 | **Lifecycle:** quit/fault leaves no owned processes; no handle/thread growth over repeated lifecycles; surface-loss at close explained (G40) | docs/09 §7.4; docs/10 H01 |
| D8 | **Delivery:** normal `play` (not `--test-run`), core F-keys; reports name backend, frame source, dimensions, present mode, route state, accepted presents vs guest flips | AGENTS.md; docs/03 §9; docs/09 §7.3 |

**Where the docs disagree:**

| Topic | Disagreement | Which governs |
|---|---|---|
| FPS goal | docs/08 §4A.4: "the title's own frame rate on console, from a reference capture", to be written in the ledger. docs/09 §1: 60 for both, 30 Hz modes are separate work. **Checked:** no FPS goal is written in docs/05 | Owner decision needed (§6 Q1). Until then docs/09's 60 |
| Native in X9 | docs/01 X9: "same scenario on C-lift and run-in-place where supported". docs/09 §1/§7.1: native never blocks X9 | docs/09 (later, owner-requested); compatible with "where supported" |
| Host before speed | docs/10 §1 para 3: finish the host first. docs/10 §1 para 1 (owner, 2026-12-03): gameplay first, remaining host parity is backlog | The owner correction |
| GPU sharing | docs/08 §4: use both GPUs for correctness runs in parallel. AGENTS.md/docs/04 §2 (2026-12-02): one GPU workload across both cards | AGENTS.md/docs/04 (later, lead correction after the restart) |

## 2. Where the two titles stand (main `a7ab0c0`)

| | Neptunia (PS4) | Tetris (PS5) |
|---|---|---|
| Reaches | free combat outside the tutorial: movement, camera, sword hits observed (X9-CONTROLS.md:280–296) | Time Warp Score Attack, active falling pieces (ledger P01 row) |
| Last FPS, active | 14.96 tutorial (P03, ledger); 14.89 manually observed combat span (X9-CONTROLS) | 56.90 (P01), 55.43 (P03), 56.76 (P02 pair) |
| Not measured since | P04 `d81acbe` (reads −78%), P05 `7db2489` (overlap): **no title FPS** (ledger P05 acceptance) | P04, P05 (P05's PS5 path stays synchronous, docs/09 P05 row) |
| Gap to 60 | ~4× (docs/09 §2.4) | ~1.5–2 ms/frame |
| Refusals on route | none found (X9-CONTROLS.md:333) | none (ledger P01–P03) |
| Static missing imports (**checked**, `psxrs-build bringup`, release host) | 248 of 571 pairs, incl. `sceGnmMapComputeQueue`, `sceGnmDingDong`, `sceGnmInsertWaitFlipDone`, 96 GnmDriver NIDs, `sceKernelVirtualQuery` | 224 of 475, incl. 171 `libSceAgc` (draw/dispatch-indirect, CondExec, DmaData) and `sceAgcDriverSubmitAcb` |
| Audio library | `libSceAudioOut` (5 imports); no Ngs2/AvPlayer in the package manifest (**checked**) | `libSceAudioOut` (5); no AudioOut2/Ajm (**checked**) — W-AUDIO5 is not needed for Tetris |

A refused draw **stops the run** unless the developer survey env is set (**checked**,
`crates/gpu/src/services/submission.rs:52-62`). So every static gap above is a stop, not a glitch,
the moment a route reaches it. Today's routes reach none; longer play is untested (item C4).

## 3. Inventory: what is incomplete for §1

Sizes: **S** ≤ half day, **M** 1–2 days, **L** 3–5 days, for one agent. "GPU" = needs a lead grant.

### 3.1 Speed (D5)

| ID | Item | State and evidence | Done when | Size | GPU | Files |
|---|---|---|---|---|---|---|
| **S1** | Post-P05 baseline and profile (the stopped X9-PROFILE) | Opened `b70da77`, stopped `a7ab0c0` before any run. Allocation row W-BATCH still says "next X9 slice: profile remaining host cost and verify active combat". docs/08 §2.3: the profile must come before the fix | Per title: FPS over a state-verified active window (accepted presents); per-frame split guest/lift, HLE+transport, submit phases (reads, prep, batches, waits), present; `PSXRS_LIFT_SAMPLE` on Neptunia's flip thread; P05 1-slot vs 2-slot 120-frame A/B (docs/09 §7.2.4). Output: Neptunia's ranked next-patch list | S (≤4 runs ≤12 min, existing packages, host-only) | yes | none (records only) |
| **S2** | P06 PS5 counted-clear batching | Not in source: clears still run alone (**checked** `crates/gpu/src/services/renderer/gfx10/htile.rs:22,90`) | docs/09 P06 row acceptance (12→1 clear submit, exact counts, 0 pixel diffs) + Tetris A/B | M | yes (device fixture, one Tetris A/B) | `renderer/gfx10/htile.rs`, `renderer/{mod,samples,record}.rs` |
| **S3** | P07a present ownership (= docs/10 H01) | In flight: `wave-x9-present` (`psxrs-x9-present`), 2 commits on `2fbd5e6` (fixture port `97a97bb`) + `fe98465` (transfer-only views) staged; `9ab9c8d`, `2655cca`, fixture reply fix, G40 ordering log, G34 check, P07b left (X9-PRESENT.md §Plan 1–6). **Checked:** main still has one `drawn` semaphore (`present/swapchain.rs:42-64,195`) | X9-PRESENT acceptance: 1,000 presents incl. resize/minimize/close, 0 `00067`, 0 new VUID; close-order log shows G40's cause | M (remaining) | yes (one fixture) | per X9-PRESENT.md "Expected files" |
| **S4** | P07b one-submit present | Not started; second commit of X9-PRESENT | copy+blit 2→1 submit, captures byte-equal (docs/09 P07 row) | S | with S3's fixture | `present/from_target.rs`, `present/mod.rs` |
| **S5** | P08a resolved import handles | Not in source: every call builds owned `(module, nid)` keys (**checked** `crates/os/src/registry.rs:70-79`) | docs/09 P08 row: 0 semantic differences across both `Args` adapters; `PSXRS_LIFT_BENCH` round trip measured before/after | S | no (bench is CPU); title effect folds into S7 | `os/src/registry.rs`, `build/src/cli/lift_run/lift_protocol/{slot_workers,serve}.rs` |
| **S6** | P08b dispatch | Conditional on S1's ≤20 s sample (docs/09 P08 row) | as docs/09 | M | sample only | translator `emit_flow.rs`, `emit_table.rs`, `runner.rs` |
| **S7a–d** | **From S1 (2026-12-03, HARNESS-LANE.md `1264795`):** Neptunia combat 14.1–14.8 fps, ~67 ms/frame on thread 1 (submit 35.4 = reads 16.5 + recording 5.5 + other draw 6.8 + GPU waits 5.1; equeue wait 10.8; game code 10.6; import transport 10.0 = 3,130 × 3.2 µs; other 3.5). Tetris 57.9 fps, paced by its submit thread (building 5.8, device 7.65, present 1.07). Items: **S7a** mutex fast path in the image (≤6.4 ms, lane 2); **S7b** identify and remove the exposed equeue/GPU waits (≤16 ms, lane 2 diagnoses, gpu fix lane 1); **S7c** submit reads phase (≤16.5 ms, lane 1); **S7d** per-draw CPU work, 296 draws (≤12 ms, lane 1). All four together still leave ~20 ms, so Neptunia needs nearly all of them | each with its matched A/B | M each | per A/B | as listed |
| **Lift speed (audit-exec, LIFT-SPEED.md `8daf7a39`)** | Game code is slow per instruction, not in a few hot spots. Eager flags make up 25–30% of hot statements; every memory access is bounds-checked against values re-read from `volatile` state; each call syncs all registers plus 4 MXCSR accesses; vector registers live in memory; the build uses conservative `-O2`. One 8-instruction loop compiles to 182 host instructions (64 with lazy flags). Plan: E3 (flag liveness by hand) and E1 (`-O3 -march=x86-64-v3`) first, then the trace check inline, MXCSR once per thread, translator flag liveness (with an exact mode), a fixed guest window. Estimate: thread 1 from 14.2 to about 6–8 ms/frame | 60 fps Neptunia | L | per console | translator, runner |
| **Neptunia frame shape (lane 1 ranking, 2026-12-04, `61039edd`)** | Serial per frame: about 14.2 ms of game code on thread 1, then about 11.9 ms waiting for its own buffer (interpreter 11.6 ms). Combat median 26.3–27.7 ms. Two tracks: (1) cut the interpreter (lane 1: one batched look per draw, the narrower recipe; target about 22 ms); (2) make the lifted game code faster (audit-exec deep dive, LIFT-SPEED.md). 60 fps needs both | — | — | — | — |
| **Execution mode (owner, 2026-12-04)** | Stop speed A/Bs on small cuts and build the audit changes. Assignments: lane 1 F1, lane 2 F6 and F1's os side, audit-exec F2/F3 and F8, lane 3 F9 (shader/pipeline at create time plus a persistent cache, aimed at Neptunia's attack-triggered stalls). GPU runs only for correctness (F2 watch-check, F6 zero refusals, device suite) and one play run per title after the big pieces land | — | — | — | — |
| **A1–A3 (owner-approved 2026-12-04, docs/12)** | **A1 = F1:** asynchronous GPU command thread, one frame in flight (lane 1 leads, lane 2 does the os side). **A2 = F2:** fault-based write tracking with a shared dirty bitmap. **A3 = F3:** guest memory as a section shared with the player (both A2 and A3 go to the audit-exec agent, `wave-audit-exec`, with F8 shader ops alongside). Owner: "plan it then build it"; no benchmark gate | both titles at 60 | L each | A/B | per plan |
| **S8a–c** | **Tetris residual (lane 1, `e2b4fd3`, 2026-12-04):** median 17.0–17.7 ms comes from the submit thread's own work, about 17.8 ms/frame, not pacing. `sceAgcDriverSubmitDcb` 15.0 ms (draw building 6.6, device 7.3 with two GPU waits of 0.77 and 0.68, flips 0.96); import transport about 1.7 ms (about 570 AGC calls). **S8a** AGC register-patch/state calls answered in the runner (≤1.7 ms, lane 2); **S8b** no CPU wait for the last batch before present (≤0.68 ms, lane 1); **S8c** sampler on draw building if still short (lane 1) | Tetris §7.4 | S–M | A/B | runner; present |
| **S7** | Neptunia patches from S1 | Unknown until S1. docs/09 §2.4: 22 ms residual is unattributed; P01–P06 are mostly PS5 or already merged. The known queue does not close a 4× gap | Each patch: component count removed + matched A/B ≤3% rule (docs/09 §7.2) | M each, count open | yes per patch A/B | decided by S1 |

### 3.2 Rendering and shader coverage (D4)

| ID | Item | State and evidence | Done when | Size | GPU | Files |
|---|---|---|---|---|---|---|
| **R1** | Per-title shader exposure | 1,375 of 1,615 PS4 programs compile across five titles (`docs/waves/evidence/x7-shader-coverage.txt`); **no per-title split exists** — Neptunia carries 591 distinct programs (X7.md:331). PS5: 67 of 128, the 61 refused are compute, unused on the route (ledger W-BUFFERS). Untracked | Refused-program list for Neptunia's 591 (and Tetris's 128) by first blocker, with the run-time program hashes the active routes load | S | no (`PSXRS_SHADER_CENSUS` opt-in test, dumps read-only) | none (report only) |
| **R2** | Implement Neptunia's refused programs that R1 ranks | Top blockers overall: `image_sample_cd` 33, `v_bfe_u32` reg 22, `v_readfirstlane_b32` 21, `v_interp_mov_f32` 14, `image_store` 13 (evidence file) | Neptunia's refused count → 0 or each remaining one named with why it cannot be reached | M–L (depends on R1) | device op tests | `crates/shader/src/translate/*` |
| **R3v** | G28–G31 vertex rules (restart index, instance step rates, past-stride, channel selects) | Not in source: no restart/step-rate handling (**checked**, no match in `gpu`/`shader`) | Each rule implemented or refused by name when a draw uses it (refusal must not reach the routes) | M | device tests | `shader/src/translate/vertex_input.rs`, `gpu` draw state |
| **R4** | G35 sRGB display buffers (PS5) | Open; no console comparison for Tetris colour (ledger W-AGC) | Display-format path decided from AGC registers; Tetris capture compared to a reference capture | S | one capture | `gpu/src/services/gfx10*.rs`, `present/mod.rs:164` |

### 3.3 Controls and acceptance harness (D2, D3, D8)

| ID | Item | State and evidence | Done when | Size | GPU | Files |
|---|---|---|---|---|---|---|
| **C1** | Tetris strict active route (G41 + sustained) | Last hard drop sees +8 cells; route verifies 8/9 (ledger G41, X9-CONTROLS.md:317). No sustained placement policy (docs/10 H11) | Single-drop cause named and fixed (input repeat vs capture latency); sustained placement/hold/line/score route that avoids top-out; game-over ends the sample | M | one route run | `scripts/play_controls.py`, `play_board.py`, `scenarios.toml` |
| **C2** | Neptunia strict combat route | Observation-only mode; flags correctly false (X9-CONTROLS.md:242–335) | Calibrated encounter/HUD checkpoints from existing captures; strict verdict true on a granted run | M | one route run | `scripts/play_observe.py`, `play_controls.py`, external references |
| **C3** | Report fields for acceptance | PS5 submit counter reads 0 (docs/09 §2.4 E-T row; X9-HOST-CONTROLS: "AGC submission counts remain open"); rolling-60 s / p95 / p99 / >33 ms stats not in reports (docs/09 §7.4) | Report has every §7.3 field; percentile and rolling-window verdict computed from per-frame rows | S–M | no | `scripts/play_report.py`, `play_progress.py`; counter in `build/src/cli/lift_run/gfx10_times.rs` |
| **C4** | Route breadth | Routes stop at Neptunia's first battle and Tetris's first Time Warp mode; static gaps in §2 sit beyond them | One longer normal-play pass per title (Neptunia: second battle, a save, a menu round trip; Tetris: two other modes) records the first stop, if any, as a ledger issue row | S each | yes | none |
| **C5** | G5 physical pad | Code exists and is wired in normal play (**checked** `front/src/services/session.rs:54-55`; `input/src/services/monitor/{sony,xinput}_pads.rs`); transitions never observed | Owner (or someone at the machine) presses every button/stick for ~2 min in normal play; F5 diagnostics show physical source state and the guest reacts | S | owner's own play session | none unless it fails |

### 3.4 Audio (D6)

| ID | Item | State and evidence | Done when | Size | GPU | Files |
|---|---|---|---|---|---|---|
| **A1** | Underrun and queue metrics | waveOut sink is device-paced, has no underrun/starvation counter (**checked** `os/src/services/platform/audio.rs:1-3,93-130`). docs/10 H07a names it | Per-port underrun count, queue depth and drift written to metrics/report; fake-clock test | S | no | `os/src/audio_out/*`, `os/src/services/platform/audio.rs`, metrics adapter |
| **A2** | Audible check | "Nobody listened" (X8.md:95, :322); owner heard Neptunia "at full speed" (ledger W-X8); Tetris never heard | One normal-device listen per title alongside C5; A1 shows 0 underruns at the measured FPS | S | owner session | none |

### 3.5 Lifecycle and HLE correctness (D4, D7)

| ID | Item | State | Done when | Size | Files |
|---|---|---|---|---|---|
| **L1** | G40 surface loss at close | open; S3 carries it | S3's ordered close log + no error over the fixture | (in S3) | (S3) |
| **L2** | G34 stop panel | stop panel through the swapchain merged `f7d92db` (2026-12-01), *before* G34 was filed (`e0adbf2`); PS5 path unverified | X9-PRESENT step 4 settles it by source | (in S3) | (S3) |
| **L3** | G22, G24, G36 | 30 s guest-call limit, address-0 mapping, `atexit`/`DT_FINI` — none seen on the routes | fix when C4 or a run reaches one; until then remain rows | — | `os` |

### 3.6 Not core for §1 (stay on their rows)

R3/N01 native (docs/09 §6.4: never blocks X9); L4 web (on request, docs/01); PS5 libraries
W-PSML/W-NP5/W-DIALOG5/W-AUDIO5 (Tetris imports none, **checked**); new PS4 titles / DUMPS census
(docs/08 §4C — coverage, not two-title acceptance); docs/10 H05b, H06b (beyond C5), H07b, H08,
H09, H12; G15 NaN bits, G25 background-window present, G39 one-off stall (record if it recurs).

## 4. Gaps no row or plan tracks

1. **No FPS goal per title** in the ledger (docs/08 §4A.4 asked for it; **checked** absent). → Q1.
2. **No title FPS after P04/P05.** Two merged performance patches have no gameplay number; S1.
3. **Per-title shader exposure** (R1): the 240 refusals are counted across five titles, never for
   Neptunia; a refusal stops the run (`submission.rs:52-62`), so this is a stop risk, not polish.
4. **Static import gaps past the routes** (§2), incl. Neptunia's compute-queue pair, the exact
   pair that stopped AnyPS5 on inFAMOUS (docs/01 §0.1). C4 finds out whether play reaches them.
5. **Audio has no underrun measure** (A1), so D6 cannot be measured today.
6. **Neptunia's 4× has no plan past the known patches** (S7): docs/09's queue is mostly PS5/merged.
7. **Ledger staleness** (for the lead to reconcile, not new work): G20 is fixed in source
   (**checked** `build/src/lift/runner_transport_c.rs:74-75` answers `ERROR` on halt; tests
   `lift/tests/runner_halt.rs`), G21 merged as `112a4e1`, yet both read "open". The allocation
   header still says "Win32 host parity". The gate worktree `psxrs-x6` named in docs/08 §5 was
   removed in the 2026-12-03 cleanup; the lead must name where the heavy gate now runs.

## 5. Order, concurrency and tracking

### 5.1 Dependencies

```text
S1 profile ──> S7 Neptunia patches ──> Neptunia acceptance (D1-D8)
S3 P07a ──> S4 P07b ──> S2 P06 ──> Tetris A/B ──┐
C1 + C3 (CPU) ──────────────────────────────────┼─> Tetris acceptance (first full §7.4 pass)
A1 + C5 nxrs input parity (CPU) ────────────────┘
R1 (CPU) ──> R2 (if Neptunia is exposed) ──> C4 route breadth
S5 (CPU) ──> folds into S1's re-run or S7's A/B;  S6 only if S1's sample says ≥5% dispatch
```

Tetris is ~2 ms from the speed bar and has the fewest open criteria, so it is the **first title
to close fully**; Neptunia runs in parallel but depends on S1 for what to build.

### 5.2 Agents and the machine

Three agents, plus the lead holding the GPU queue. Three because there are exactly three disjoint
file sets with work ready now; a fourth would share `gpu/` or `scripts/` with one of them, and only
one of the three needs the GPU regularly (AGENTS.md machine rules; docs/04 §2). Five agents on one
GPU queue (`b70da77`) left four waiting on grants.

| Lane | Agent | Items, in order | Owns | GPU use |
|---|---|---|---|---|
| **1 Present/renderer** | the X9-PRESENT agent (existing worktree) | S3 → S4 → S2 → R4 | `gpu/src/services/platform/present/*`, `resources/{commands,image_allocation}.rs`, `front` closing/message loop, then `renderer/gfx10/htile.rs`, `renderer/{mod,samples,record}.rs` | fixture after S3/S4; P06 device test + Tetris A/B |
| **2 Runtime/OS/input (CPU)** | fresh | R1 (report) → S5 → A1 → C5 (nxrs input parity) → R2 if R1 says so | `os/src/registry.rs`, `lift_protocol/{serve,slot_workers}.rs`, `os/src/audio_out*`, `os/.../platform/audio.rs`, `crates/input`, the pad HLE, then `shader/` | none until R2's device op tests |
| **3 Harness** | fresh | S1 (profile runs, first GPU grant) → C3 → C1 → C2 → C4 | `scripts/play*.py`, `scenarios.toml`; `gfx10_times.rs` only after lane 1 releases gfx10 files (or lane 1 adds the counter) | S1 runs; one route run each for C1, C2; C4 |
| **Lead** | — | grants, gates, merges, ledger, issue list | ledger | holds the single GPU slot's queue; runs no games while agents work (docs/04 §2) |

**GPU queue (one workload across both cards, in this order):** (1) S1 — runs now, nothing blocks
it; (2) S3/S4 fixture; (3) C1 Tetris route; (4) S2 device + Tetris A/B; (5) Tetris §7.4
2×600 s; (6) S7 A/Bs, C2, C4 Neptunia; (7) Neptunia §7.4; then GTA VI (§6.4). **Heavy gate:** one at a time, lead-assigned; lanes 2 and 3
run targeted crate tests / `py` tests only and queue for the workspace gate at merge.

Lanes never share files: lane 1 is `gpu`/`front`; lane 2 is `os`/`build lift_protocol`/`shader`;
lane 3 is `scripts`. The one crossing (PS5 submit counter in `gfx10_times.rs`) is assigned above.

### 5.3 Tracking (existing rows only; no new wave rows)

| Item | Reopens / continues row | Closes issue ids |
|---|---|---|
| S1, S5, S6, S7 | W-BATCH (its release condition already names the profile and active combat) | — |
| S2, S3, S4 | W-X9 (docs/09 P06/P07 sub-lines; X9-PRESENT wave doc) | G33, G40; G34 via W-PLAYER |
| R1, R2 | W-X7 (shader coverage); compute stays W-BUFFERS | — |
| R3v | W-X9 (or W-READS/W-STREAMS lineage, which filed them) | G28, G29, G30, G31 |
| R4 | W-AGC | G35 |
| C1, C2, C3 | W-HOST (docs/10 H10/H11) | G41 |
| C4 | W-BRINGUP (PS4) / W-TETRIS (PS5); stops become G rows | — |
| C5, A1, A2 | W-X8 | G5 |
| Title acceptance | W-X9 closes when both titles pass §1 | — |
| Ledger hygiene (§4.7) | issue list | G20, G21 (already fixed) |

Each item's wave doc stays the existing one where it exists (X9-PRESENT, X9-CONTROLS,
X9-HOST-SCENARIOS, X8, X7); the row's status line names the item ID from this document.

## 6. Owner decisions (2026-12-03)

1. **FPS goal: 60 for both titles** ("all the games play at 60fps"). docs/09's 60 governs; the
   docs/08 §4A.4 console-rate wording is superseded.
2. **Controls are unattended:** no owner pad or listening session. C5 becomes **input parity with
   nxrs**: `crates/input` was ported from nxrs `eef2eed` (PROVENANCE.tsv rows 2–9, 15, 28);
   census nxrs's current `src/os/src/input/*` and `src/front/src/keys.rs`, port what differs
   (pads, mapping, hot-plug, layout), and prove each pad path with recorded HID/XInput reports
   driven through the real parsers to the guest pad state. A2 becomes A1's measured metrics plus
   a captured audio-output check, not a listen. G5 closes on that evidence.
3. **Automated tests block user input:** every harness run uses test-run mode, where only the
   control pipe reaches the game (**checked** `front/src/constants/test_run.rs` `INPUT`). The
   harness refuses to start a title any other way.
4. **Scope:** these two titles first; **GTA VI (PS5) next**, after both pass §1.

## 7. Update, 2026-12-08

- **GTA VI is the active title.** Both first titles reached the standard (ledger X9-NEP: Neptunia
  and Tetris at 60), and the owner then pointed the work at GTA VI (2026-12-05).
- **Its standard is 30 fps,** the title's own cap (60 is a later enhancement); the rest of §1 is
  unchanged: past the intro, minutes of real movement, a correct picture, no crash.
- **Where it is and how it gets there:** docs/waves/GTA6-PLAN.md (work packages WP0 to WP9, the
  diagnostic refusal list as the work queue, two agents at most). The §5.2 rules on agents and
  the machine still hold; the gates run on the merged tree.
