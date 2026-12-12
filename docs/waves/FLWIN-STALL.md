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

(Filled in as items land.)
