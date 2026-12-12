# W-FLWIN round 4, stall: inFAMOUS First Light's stutter on Windows

Worktree `D:\Projects\psxrs-flstall`, branch `wave-flstall` from `gameplay-60fps` at `b9c885d8`.
Title CUSA00575, `lift` backend, build `D:\Projects\psxrs\games\FirstLightB` (a copy of the
First Light build), RTX 5090 on PCI bus 02 (it drives the monitor). The draw wave
(`docs/waves/FLWIN-DRAW.md`) runs beside this one on bus 04 with `games\FirstLight`. The ledger
row is W-FLWIN in `docs/05-LEDGER.md`; round 3 is `docs/waves/FLWIN-SPEED.md`.

Owner (2026-12-11): "fix the stuttering and get us to as close to 60fps as possible".

## What a first run on this base shows

Run `stall-diag1` (`firstlight-play --bus 02 --seconds 100`, `PSXRS_DIAG_IMPORTS=1`), times from
the run's start:

- **1.58 to 3.67 s (frame of 2,119 ms):** 4.6 GB in 256 MiB pieces, imported by the **lane
  path's** `WaveMemory::sync` (`wave_lane.rs`), not by the wave model: the lane path syncs the
  whole page table before every dispatch, though lane modules bind only their ranges.
  `a8b68717` first dispatches at 7.2 s (its refusal line follows the 425.87 import).
- **3.8 to 7.27 s (frame of 2,431 ms):** the draw path's 640 MiB import (1.3 s), then cells
  at another view (`0x388…`), 128 MiB then 384 MiB at one pointer (one span growing), and
  `a8b68717`'s first wave dispatch. About 1.4 s between 5.2 and 6.6 s is not an import.
- **65.4 s (frame of 1,921 ms ending 66.5 s):** one 2.5 GiB draw import at `0x387c0810000`,
  a pointer whose first cell was imported at 7.2 s.
- **80.1 to 81.9 s:** frames of 605 and 1,822 ms with batch waits of 24 ms; not named.

The lane path's pieces (`0x37e…`) and the draw path's imports (`0x387…`, `0x388…`) are of two
different views of the same sections (`wave_views.rs` maps anywhere, `host_spans.rs` in its
window), so `render::shared` never finds the other's import: the device imports the same
memory twice.

## Plan, in order; each item measured alone

1. **B1 at start-up.**
   - (a) The lane path imports only the grid pieces its ranges reach (`WaveMemory::reach`),
     and syncs the page table only for a wave-model dispatch. A piece whose section moved is
     still dropped at the next sync or reach. Files: `platform/wave_memory*.rs`,
     `platform/wave_lane*.rs`.
   - (b) `a8b68717` on the lane path, so the wave model (which must map all memory) does not
     run. The program does binary64 arithmetic (`v_cvt_f64_i32`, `v_mul_f64`, `v_fma_f64`,
     `v_rcp_f64`; docs/waves/W2c.md §6.3). On a device with `shaderFloat64` (the RTX 5090
     has it; neither Mac driver does) the lane path translates the `v_*_f64` forms to SPIR-V
     `double`, each pair's words bitcast to and from it; without it the opcode is refused by
     name as before, so macOS is unchanged. Files: `crates/shader` (IR, translator, SPIR-V
     backend), the device's feature list, and the compile's switch.
   - (c) Both paths map a section once, in one window, so a cell imported by either is the
     other's (`shared`). Files: `platform/host_spans*.rs`, `platform/wave_views.rs`.
2. **B1 at 6.7 s and loading.** A draw range over several cells binds through the cells'
   existing imports, never a new import of memory already imported: a sparse buffer whose
   pages are bound to the cells' imported memory where the device allows it, else the
   current single import. Files: `platform/render/guest_import.rs`, a new
   `platform/render/guest_sparse.rs`, the device's sparse-binding queue flag.
3. **The stall at about 81.5 s.** Non-invasive cdb samples of the command and recorder
   threads across it (`cdb -pv -p <pid>`), named, then fixed.
4. **Cutscene batch waits.** docs/20 §8.1's deferred write-back: a draw that stores to an
   image is submitted without the wait and the image kept on the device; the guest range is
   remembered, and the write watch's device-write report (FLWIN-PIC) plus a fault-in on a
   guest read copies it back after the device finished. A draw that samples the image reads
   the kept image. Files: the renderer's image, target, texel and write-back files.

**What would disprove item 1(b):** `a8b68717`'s binary64 results on the lane path differing
from the wave model's in the device test. Then the program stays on the wave model, and the
wave model's sync imports only the pieces its dispatch's descriptors reach instead.

**Exclusions:** no lifter or translator output change that forces a game rebuild (the shader
translator runs at run time); macOS behaviour unchanged (CI's macos job stays green); no GPL
code copied (rps5e, rpcsx and PS4Recomp are read for design only); First Light only.

## Measurement

- Host: `cargo build --release -p cli` here, then `target\release\psxrs-build.exe relink
  --outdir D:\Projects\psxrs\games\FirstLightB -o FirstLight --machine`.
- Runs from `D:\Projects\psxrs`: `py scripts/play.py firstlight-play --exe
  games/FirstLightB/FirstLight.exe --bus 02 --seconds 240`, twice after each item,
  interleaved with the item before (A, B, A, B) where a speed claim is made; the machine
  load (the harness's 10 s column, the draw wave's runs on bus 04) is recorded.
- Stalls: every frame over 250 ms from `frames.csv` with its end time; after items 1 and 2
  none after the first frame at 3.4 s, 6.7 s and 66 s. Imports with `PSXRS_DIAG_IMPORTS=1`
  on a diagnostic run (not timed).
- Cutscene (60 to 175 s): fps, median, p95, p99, worst, and batch waits a 10 s from
  `frames.csv` (`batch_waits_ms`); target under 0.5 s a 10 s, no frame over 250 ms.
- Picture: the run's sheets read against the base's: faces whole, textures present, no stale
  images.
- Gates at each commit: `cargo fmt -p <crate> --check` per changed crate, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo test -p cli
  --test style`; `cargo test --workspace` before the report. No gate beside a game run.
- Device tests opt-in on bus 02 (`PSXRS_VULKAN=1`, `PSXRS_GPU_BUS=02`).
- Final: `games\FirstLightB` relinked to the last commit; run folders deleted.

## Results

### Item 1: B1 at start-up (`234d4335`, `07a84b4c`)

- **(a) Reach-only lane imports.** `WaveMemory::follow` now only removes moved pieces and
  cuts the live sections; `reach` imports the grid pieces a lane range, label, copy or GDS
  transfer touches. The wave model's `sync` still imports every piece. Diagnostic run
  stall-diag2: the 1.58 to 3.67 s burst of 78 imports became seven lane pieces between 1.6
  and 3.3 s, the frame ending 1.86 s 323 ms.
- **(b) `a8b68717` on the lane path.** It needs `v_cvt_f64_i32`, `v_mul_f64`, `v_fma_f64`,
  `v_rcp_f64` and `v_cvt_f32_f64`. On a device with `shaderFloat64` (now turned on when
  present) the lane translator emits `ValueKind::Double` and the backend SPIR-V `double`
  (`backend/spirv/doubles.rs`, `NoContraction` on each result); without it the form is
  refused by name (`no binary64 on this device (shaderFloat64)`), so both Mac drivers keep
  the wave model. Device test `gpu/tests/lane_f64.rs` on bus 02: every add, multiply, fma,
  reciprocal and conversion of 64 lanes equals the host's `f64`. The wave model's own results
  differ from the host's in 65 of them, which the test prints and does not hold against the
  lane path: 63 are `v_cvt_f64_f32` of a 32-bit subnormal, which the device flushes as GCN's
  default float mode does and the wave model widens exactly, and two are `v_fma_f64`
  (lanes 18 and 54) where the wave model's software fma is wrong (a side finding). The game
  log has no lane refusal any more.
- **(c) One view per section.** The lane pieces and the draws' spans were two views of each
  section (`0x37e…` and `0x387…` in stall-diag1). `guest_import_placed.rs` maps a section
  once, in one window, and finds it again by `CompareObjectHandles` on a kept handle (never by
  address alone: two test fixtures at one guest address are two sections).

### Item 2: B1 at 6.7 s and loading (`07a84b4c`, `a67586f7`)

- **Disproved: a sparse buffer over the cells.** `vkGetPhysicalDeviceExternalBufferProperties`
  calls a sparse buffer importable from host memory, but its memory requirements allow only
  type 1 (device-local), and host-pointer imports only types 2 and 3: the cells cannot be
  bound under it. Dropped before commit.
- **What is built instead.** `shared` finds any live import that holds a span (the same one or
  a larger one) and binds it at an offset. A worker imports every piece ahead in 32 MiB steps
  25 ms apart, then each run of neighbouring pieces whole (`guest_prefetch.rs`). Imports stall
  the game's threads per byte pinned (about 2.5 GB/s; frames stretched while the worker ran
  back to back), and an import of pages already pinned is quick (the 4.6 GB run, its pages
  pinned, in 0.15 s), so the steps spread the pinning and later imports of the same memory,
  the 640 MiB and 2.5 GiB ranges among them, are covered or quick. The worker yields to an
  import a draw or dispatch makes (the driver let it starve a 116 MiB draw import for 1.6 s).
  stall-pre4: after 10.4 s no import at all in the 100 s run (before: 2.5 GiB at 65 s and
  cells at 62 and 80 s). Device test `render/tests/guest_import_cover.rs`: a range over two
  cells inside an imported run binds it at its offset with no new import, and the device reads
  the bytes either side of the boundary.
- What stays at 3.2 to 5 s and 65 s is not imports: the frames carry 117 to 268 MB of new
  textures and the draws' reads (below).

### Item 3: the stall at about 81.5 s (`9d07b844`, `20c1e3e7`)

Named with half-second fine timers (`PSXRS_LIFT_PROGRESS=2`, a throwaway 500 ms interval, run
stall-fine1); cdb samples suspend the process for about 2.5 s each and were only good for
naming threads. The 1,820 ms frame at a cutscene shot change holds:

- a burst of about 3,600 compute dispatches in 61 wave runs, 847 ms of device time, waited
  for through 48 label landings (`PSXRS_DIAG_RETIRES=1`: label landing and host read are the
  causes; no dispatch alone took over 4 ms with `PSXRS_DIAG_DISPATCH_TIMES=1`);
- 677 ms of the recorder's textures phase (24,930 texture uses);
- 301 ms of draw bindings and 256 ms of dispatches on the command thread.

It is not imports (none after 10 s), not shader compilation (warm module store, 0 modules),
and not one large texture (no `Textures::images` call over 5 ms there). Two changes landed:
a large tiled level is detiled on up to eight threads (a 174 MB texture's whole upload call
277 ms, the detile of a 134 MB one was 184 ms alone), and texture uploads are sent and not
waited for (each submission waits on the device for the stream's last, so an upload waited
for was a wait for the whole compute burst). A lane dispatch now settles only when a piece
moves (none did in these runs). The burst's device time is the floor of this frame.

### Runs: base against the last host

`firstlight-play --seconds 240` on bus 02, interleaved, base `b9c885d8` (ab-1, ab-3), last host
`20c1e3e7` (ab-2, ab-4, ab-6) and item 1 alone `234d4335` (ab-5); each host relinked into
`games\FirstLightB` just before its run. Machine load at each start: 20, 24, 20, 49, 8 and
100 % (the draw wave's build ran through ab-6, whose pier is not comparable). A base run and a
last-host run use two translator versions, so each of ab-1 to ab-4 started with an empty
module store; ab-5 and ab-6 read a warm one.

Frames over 500 ms, end time (s) and length (ms), before 130 s:

| Run | Host | Start-up | 6.7 s | Loading | Cutscene shot | Frames over 250 ms |
|---|---|---|---|---|---|---|
| ab-1 | base | 3.44: 2,003 | 6.96: 2,399 | 66.31: 1,919 | 82.35: 2,120 | 31 |
| ab-3 | base | 3.49: 2,012 | 7.22: 2,529 | 66.35: 2,140 | 82.42: 2,143 | 54 (pier) |
| ab-2 | last | 5.21: 1,954 | none | 65.54: 1,556 | 81.38: 2,093 | 22 |
| ab-4 | last | 5.15: 1,951 | none | 65.56: 1,584 | 81.44: 2,048 | 21 |
| ab-6 | last | 5.00: 1,767 | none | 65.34: 1,106 | 80.51: 1,666 | 23 |
| ab-5 | item 1 | 5.31: 2,178 | none | 67.04: 2,151 | 82.75: 2,020 | 37 |

Cutscene (60 to 175 s): fps, median, p95, p99, worst (ms); renderer batch waits and the alone
batches' waits a 10 s, from the progress lines:

| Run | Host | fps | median | p95 | p99 | worst | batch waits | alone |
|---|---|---|---|---|---|---|---|---|
| ab-1 | base | 11.6 | 80.7 | 147.9 | 267.5 | 2,120 | 2.00 s | 1.70 s |
| ab-3 | base | 12.3 | 77.1 | 138.1 | 254.5 | 2,143 | 2.03 s | 1.89 s |
| ab-2 | last | 12.0 | 78.4 | 135.5 | 258.2 | 2,093 | 2.05 s | 1.77 s |
| ab-4 | last | 11.9 | 81.8 | 132.2 | 254.5 | 2,048 | 1.99 s | 1.69 s |

The two start-up stalls (2.0 s at 3.4 s and 2.4 to 2.5 s at 7 s) are one of 1.8 to 1.95 s at
5 s; the loading stall is 1.1 to 1.6 s against 1.9 to 2.1; the shot change is unchanged within
noise except ab-6 (1.67 s); frames over 250 ms 21 to 23 against 31. The cutscene's batch
waits are unchanged: they are item 4's. Sheets of ab-3 and ab-4 read side by side: the title,
Shane at 125 s, Fetch's face at 146 s, the pier and the boat; faces whole, textures present.
The brief's bar (no frame over 250 ms after those points) is not met.

### Item 4: cutscene write-back: not built

See the report's Unproven: a draw that stores to an image is still drawn alone and read back.
