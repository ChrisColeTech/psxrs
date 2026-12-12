# W-FLWIN round 5, write-back: inFAMOUS First Light's cutscene and loading stutter on Windows

Worktree `D:\Projects\psxrs-flback`, branch `wave-flback` from `gameplay-60fps` at `873aa611`.
Title CUSA00575, `lift` backend, build `D:\Projects\psxrs\games\FirstLightB` (a copy of the
First Light build, `FirstLight.exe`), RTX 5090 on PCI bus 02 (it drives the monitor: stop at the
first hang or device loss, no retry). The draw wave (`docs/waves/FLWIN-DRAW.md`) runs beside
this one on bus 04 with `games\FirstLight`. The ledger row is W-FLWIN in `docs/05-LEDGER.md`;
round 4 is `docs/waves/FLWIN-STALL.md`.

Owner (2026-12-11): "fix the stuttering and get us to as close to 60fps as possible".

## State at the base (round 4, bus 02, `firstlight-play` 240 s)

- Boat cutscene, 60 to 175 s: 12 fps, median about 80 ms, p95 about 135 ms.
- Batch waits about 2.0 s a 10 s: draws whose pixel program stores to an image. Each is drawn
  alone (`record_stored`: every draw before it finished, then it, then its image read back
  with one more submission and wait) and its texels written to guest memory at once
  (`renderer/execution.rs`), about 12 ms each.
- Stalls: start-up 1.8 to 1.95 s at about 5 s; loading 1.1 to 1.6 s at about 65.5 s; a shot
  change 1.7 to 2.1 s at about 81.5 s, holding a compute burst of about 3,600 dispatches in 61
  wave runs (847 ms of device time), each with its scratch copies.

## Plan, in order; each item measured alone

### 1. Deferred image write-back

A draw that stores to an image (not a render target: a store there already stays on the
device) is recorded into the open batch like any draw. After it, the same command buffer
copies its image to a host-visible staging buffer, and the batch is sent, not waited for. The
image is kept on the device by its guest address (`held.stored`, the map dispatch stores use);
the texels reach guest memory only when something other than the device's own use of that
image needs the range:

- **The guest CPU.** The range's pages are **owned**: the host makes them no-access in the
  runner (not read-only, so a guest write faults too and is never lost or overwritten by a
  later write-back) and marks them in a new bitmap of the tracking block. The runner's handler,
  on any access to an owned page, posts the page in a request ring in the block's header,
  signals the host's event and waits for the page's owned bit to clear (posting again after a
  timeout). A host thread takes the request, waits for the batch (`Done`), tiles the staging
  bytes into guest memory as the T# lays them out, tells the watch the device wrote the range,
  and gives the pages back (read-write, plain, not owned) under their stripe locks; the guest's
  access then runs again on the written bytes. Owned pages are never plain, so no look arms
  them; a look reports them written (the device wrote them).
- **The host.** `Access::read` and `Access::write` (the run's `GuestAccess`) write back
  anything owned in their range first; one atomic load when nothing is owned. A `MAP`,
  `UNMAP` or `PROTECT` writes back what it reaches before the runner changes the pages.
- **The device through guest memory.** A draw's or dispatch's import of a guest range
  (`platform/render/guest_import.rs`, the lane path's `WaveMemory::reach`) writes back what
  it reaches first; the wave model, which maps all memory, writes back everything owned.
- **A draw that samples the image** binds the device's image (`Bound::Stored`) while the range
  is still owned and the T# reads it as it was stored (`StoredImage::refuses`): no read, no
  wait, no write-back. Once written back (or never ownable), it reads guest memory as before.
- **A later store to the same image** while it is owned starts from the device's image instead
  of guest memory, and its write-back replaces the earlier one.

Pages that are not plain (read-only to the guest, not committed, or a run without the
tracking block) cannot be owned: such a store is written back at once, as now. macOS keeps the
current path (its single-process tracker is untouched; `os::watch` without a registered owner
answers "not owned").

Files: `crates/os/src/graphics_host/watch.rs` (the owner interface beside `DeviceMemory`);
`lift_protocol/guest_device.rs`, a new `guest_owned*.rs` beside it, `write_watch_harvest.rs`,
`write_watch_moved.rs`, `guest_access.rs`; `constants/track.rs`, `lift/runner_c/track.rs`
and the block (`services/platform/tracking.rs`); in the renderer `execution.rs`,
`platform/render/stored_record.rs`, `stored_read.rs`, `stored_images.rs` or a new
`stored_owned.rs`, `guest_import.rs`; the texture binding (`bound_texture.rs`, the draw
wave's: one branch, named under Built).

**What would disprove it:** read faults on owned pages so frequent that write-back costs more
than the waits it saves. They are counted (`lift owned:` line: owned, written back by fault, by
host access, by device import, superseded) and reported either way.

### 2. The shot-change compute burst

Per-dispatch device time of the small dispatches in the burst at about 81.5 s
(`PSXRS_DIAG_DISPATCH_TIMES=1`, `PSXRS_DIAG_LANE_TIMES=1`), separated into the scratch copies
in and out and the program itself. Then cut the copies: batch them across the dispatches of one
wave run, or keep a range device-local across dispatches while the write watch says no CPU
write changed it. Files: `platform/wave_lane*.rs`, `wave_memory*.rs`.

### 3. Start-up pinning and loading

Start the paced import worker (`guest_prefetch.rs`) before the first frame where the memory
is known, and measure the textures the loading stall at about 65.5 s uploads
(`texture_uploads.rs`).

## Exclusions

No lifter or translator change that forces a game rebuild (the runner is relinked, not
rebuilt); macOS behaviour unchanged (CI's macos job stays green); no GPL code copied (rps5e's
`crates/ps5gpu/src/memory/region.rs` and rpcsx's `rpcsx/gpu/Cache.cpp` read for design only);
First Light only.

## Measurement

- Host: `cargo build --release -p cli` here, then `target\release\psxrs-build.exe relink
  --outdir D:\Projects\psxrs\games\FirstLightB -o FirstLight --machine`.
- Runs from this worktree (folders in its `build/play/`): `py scripts/play.py firstlight-play
  --exe D:/Projects/psxrs/games/FirstLightB/FirstLight.exe --source
  D:/Projects/psxrs/games/FirstLightB/FirstLight_data --bus 02 --seconds 240`, base and change
  interleaved (A, B, A, B), each host relinked into `games\FirstLightB` just before its run;
  the CPU load at each start recorded.
- Stalls: every frame over 250 ms in `frames.csv`, with its end time; the stalls at about 5,
  65.5 and 81.5 s with before and after ms.
- Cutscene (60 to 175 s): fps, median, p95, p99, worst, batch waits a 10 s (`batch_waits_ms`);
  target under 0.5 s a 10 s.
- Read-fault count from the run's `lift owned:` lines.
- Picture: the run's sheets read against the base's: faces whole, textures present, no stale
  or black images, especially where a stored image is later sampled.
- Device tests opt-in on bus 02 (`PSXRS_VULKAN=1`, `PSXRS_GPU_BUS=02`); the lane tests
  (`lane_path`, `lane_aliases`) with and without `PSXRS_DIAG_LANE_IN_PLACE=1`. The runner's
  owned pages under the opt-in runner probe (`PSXRS_LIFT_PROBE=1`) and the layout check
  (`lift/tests/runner_track.rs`).
- Gates at each commit: `cargo fmt -p <crate> --check` per changed crate, `cargo clippy
  --workspace --all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo test -p cli
  --test style`; `cargo test --workspace` before the report. No gate beside a game run.
- Final: `games\FirstLightB` relinked to the last commit; run folders deleted.
