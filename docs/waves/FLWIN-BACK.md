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

## Results

### Item 1: the cutscene's batch waits were not write-backs (`938420f6`)

**Diagnosis.** A throwaway print of every draw that stores to an image (run `diag-stored`,
180 s, not committed): 887 of them, **every one to the render target at `0x8fe9d0000`**
(480x270, 16_16_16_16 float, tile 14), none to guest memory, so nothing was ever written back.
A store to a render target goes to the device's image there (`bound_texture::stored_image`),
yet `execution.rs` sent every storing draw to `record_stored`: every draw before it finished,
then it, then a second wait. Each cost about 24 ms of the command thread.

The draw trace at 95 s (`PSXRS_DIAG_DRAW_TRACE`, `PSXRS_DIAG_AT=95:1500`) names it: pixel
program `a55dac75` over a 480x270 triangle, no colour output, sampling the target it stores to
and a 480x270 half-float texture. Its listing (program dump, then the module from
`PSXRS_DIAG_SHADER_SPIRV`): per pixel an `image_load_mip` of its own target, a gather, then
`ds_append` on the Global Data Share, two `buffer_store_dwordx3` into an appended list, and the
`image_store`. The translation does `ds_append` as one `OpAtomicIAdd` per invocation (adding 0
where the lane is off, kept in uniform control flow for Metal, docs/waves/M7.md §22).

The batch times showed what that costs on the device: in the base the "alone" batches, each
holding only this draw, took **4,761 to 5,141 ms of device time a 10 s** (410 to 438 batches,
about 12 ms each), on the loading screen as in the cutscene. The GDS buffer was a
`HostBuffer::create` buffer, host-visible coherent memory, which on the RTX 5090 is memory
type 2 in the host's RAM: every one of about 130,000 atomics a draw crossed the bus. The card
has type 4, device-local and host-visible (the resizable window).

**Fix.**
- A draw whose stores all go to render targets is recorded with its batch like any other
  (`DrawRequest::writes_back`; `execution.rs`); only a store to guest memory is still drawn
  alone and written back. The batch's barriers (`Image::attach`, `pass.rs`'s pass break for a
  storage target) order it against the target's other uses, as they already did for a
  dispatch's target stores.
- The GDS buffer takes device-local host-visible memory when the device has it
  (`HostBuffer::device_near`, `gds.rs`). The host's GDS reads and writes are small DMA
  packets and keep their mapping. A device without such a type, and a device whose first
  written type is already device-local (both Mac drivers), get the same type as before.

**Measured on the first runs** (bus 02): the pass's batches fell from 4,761 ms to 28 ms of
device time a 10 s (352 draws, run `gds-1`); the loading screen (40 to 60 s) went from 21.9
fps (`base-1`) to 37.5 fps.

**A/B** (`firstlight-play --seconds 240`, bus 02, interleaved; base `873aa611` host
`2c369b8d…`, change `938420f6` host `f370b0ee…`, each relinked into `games\FirstLightB` just
before its run; CPU load at start, and what other work did to it during the run):

| Run | Host | Load | Cutscene fps, median, p95, p99, worst (ms) | Batch waits a 10 s | Frames > 250 ms |
|---|---|---|---|---|---|
| ab1-base-a | base | 12 % | 12.7, 72.5, 129.6, 251.4, 1,687 | 2.16 s | 20 |
| ab1-c1-a | change | 8 % | 13.7, 61.5, 119.7, 226.1, 1,691 | 0.26 s | 10 |
| ab1-base-b | base | 12 %, 82 to 96 % from 150 s | 9.3, 83.6, 228.0, 618.4, 3,736 | 2.05 s | 77 |
| ab1-c1-b | change | 99 % at start, 35 to 80 % | 16.9, 59.0, 102.8, 238.4, 1,685 | 0.14 s | 35 |

Loading screen (40 to 60 s): 21.6 and 21.5 fps (base) against 46.0 (c1-a) and 27.9 (c1-b,
starved: its frames over 250 ms before 55 s are the load's). The second pair is not clean on
either side: another agent's build took the machine to 82 to 99 % (base-b from 150 s, c1-b
from its start). Stalls, ms (base-a, base-b; c1-a): start-up at about 5 s 1,816, 1,702;
1,716. Loading at about 65.2 s 1,111, 1,215; 1,139. Shot change at about 80.5 s 1,687, 1,757;
1,691 (c1-b's route ran late under load, so its stalls are at other times). The stalls are
not this item's: they hold no storing draw.

**The deferred write-back of item 1 was not built.** First Light makes no store to guest
memory on this route (0 of 887 in 180 s), so read-arming the runner's pages would guard
nothing the run does: owned ranges 0, read faults 0. What remains true is recorded under
Unproven in the report: a title that does store to guest memory from a draw still waits for it.
A second diagnostic run (`dtimes`, 200 s) also printed every draw store to guest memory and
every lane image write-back: 0 and 1 (a 1920x1080 image at `0x8fd9e0000`, 5.3 ms, once).

### Item 2: the shot-change burst was one program copying the same bytes (`f4d07271`)

**Diagnosis.** `PSXRS_DIAG_DISPATCH_TIMES=1` with a throwaway print of each lane program's
ranges and places (run `dtimes`, 516,000 dispatches timed alone): 65.7 µs a dispatch on
average, led by `debc4670` (113,547 dispatches, 58 µs each; ten small ranges copied) and
`10c775d9` (63,294, 118 µs each). Timing alone adds a submission's own cost, so two
experiments named the piece instead:
- `PSXRS_DIAG_LANE_IN_PLACE=1` (run `dtimes-inplace`): `debc4670` 2,750 µs a dispatch bound in
  place against 56 µs copied; host memory read across the bus is the cost the copies avoid.
- One copy command per guest buffer instead of one per span (built, run `dtimes-grouped`,
  then reverted): `debc4670` 55.7 against 58.1 µs, no change. The command count is not it.

A throwaway count of lane dispatches by program a half second (run `counts`) named the burst:
from 78.5 to 80.1 s, 5,400 dispatches, almost all `10c775d9` at one to five groups; the
cutscene runs it about 2,400 times a second. A print of its ranges (run `ranges`): in each run
of about 110 dispatches, every one binds the same five read-only ranges (`0x90bc7fb80`,
`…b88` and `…b90`, each `0x3f8c0` bytes, one buffer at 8-byte steps; `0x90c1a22e8` and
`0x90c1a2cc0`, `0x120` each), copied in from host memory at every dispatch: about 780 KiB a
dispatch, the same bytes each time.

**Fix.** A read-only range an earlier dispatch of the open run copied is bound in that
dispatch's slot (`wave_lane_kept.rs`, `Place::Kept`): no copy, no fill. It is stale, and copied
again, once anything recorded since the stream's last retirement may write any of its bytes
(`Writes::touch`: lane stores whether copied or in place, queued labels and copies,
wave-model dispatches) or the dispatch stores the range itself. Why that is enough: nothing
else runs between two commands of one command buffer; a host write over what the open run
reads already sends and retires the run first (`Writes::before_write`); a run begun after it
(`WaveStream::opened`) keeps nothing, and the slots are reset only with nothing in flight
(`LaneParts::reset` clears them too). The run a dispatch records into is begun before its
ranges are placed (`open_run`), so a copy is kept under the run that makes it.

**Measured** (first run, `k1-1` against `ab1-c1-a`): cutscene 13.7 to 19.8 fps, median 61.5 to
43.7 ms, p95 119.7 to 89.2, p99 226.1 to 155.3, worst 1,691 to 1,067; the shot change's stall
1,691 to 733 ms; wave runs' device time 2.8 to 3.6 s a 10 s down to 1.1 to 2.5, the command
thread's waits for them 2.3 to 0.6 to 1.3 s. Sheet read: title, boat cutscene, Shane's face
whole and lit, the pier with Fetch, textures present.

**A/B** (`firstlight-play --seconds 240`, bus 02, interleaved; `938420f6` host `f370b0ee…`
against `f4d07271` host `53d3a3ec…`):

| Run | Host | Load | Cutscene fps, median, p95, p99, worst (ms) | Shot change | Frames > 250 ms |
|---|---|---|---|---|---|
| ab2-c1-a | item 1 | 2 %, 9 to 21 % | 14.7, 59.0, 111.3, 216.8, 1,624 | 80.18 s: 1,624 | 12 |
| ab2-k2-a | item 2 | 4 %, 50 to 77 % | 16.1, 54.0, 118.6, 183.0, 1,209 | 79.78 s: 857 | 10 |
| ab2-c1-b | item 1 | 7 %, 13 to 18 % | 14.8, 58.1, 113.2, 220.0, 1,650 | 80.43 s: 1,650 | 12 |
| ab2-k2-b | item 2 | 2 %, 15 to 87 % | 18.7, 48.2, 101.2, 172.6, 1,023 | 81.75 s: 803 | 20 |
| k1-1 | item 2 | 2 %, 16 to 42 % | 19.8, 43.7, 89.2, 155.3, 1,067 | 78.73 s: 733 | 8 |

Both item-2 runs of the pair ran beside another agent's build (50 to 87 %), the item-1 runs
on a quiet machine. Each side had one long frame late in the route where the guest submitted
nothing (28 ms of reads in a 7,084 ms frame at 181.3 s in ab2-k2-b, with audio-out and sleep
imports stretched at 87 % load; 9,669 ms at 230.9 s in ab2-c1-b): seen on both hosts, not
this change's. Sheets of ab2-k2-b and ab1-base-a read side by side: the same scenes, Shane's
face whole and lit, the boat, the pier and Fetch, the torch's flash; nothing missing or black
that the base draws.

**Tests.** `lane_kept` (6): the open run's copy of a read-only range is found again; another
run, a stored range, a store recorded over any of its bytes, a queued copy, a dispatch that
may write anything, and another padding all find none; a reset lets all go. Device test
`lane_kept_device` (bus 02): two dispatches copy a word of one range to two places, the second
binds the first one's slot (one reuse counted); a dispatch then stores 99 over the range
through another V#, and the next copy reads 99; the words land 7, 7, 99. With `Writes::touch`
taken out of `Kept::find` the test fails (two reuses, the stale copy bound). `lane_path`,
`lane_aliases`, `lane_path_images` and `lane_lowering` pass on bus 02, the first two also with
`PSXRS_DIAG_LANE_IN_PLACE=1`.

### Item 3: start-up and loading, measured

Fine timers (`PSXRS_LIFT_PROGRESS=2`, run `fine`): the start-up frame (2.6 to 4.8 s, 1,634 ms)
holds 419 ms of the command thread's reads (268 MB of new textures, 173 ms of it reading
guest memory); the rest is time the guest submits nothing while its loader thread reads and
parses `heroine.xpps` and `brent.xpps`. In the first 10 s the recorder spent 759 ms making
textures and 1,366 ms in submissions, the command thread 1,945 ms waiting for the recorder.
The loading frame (1,123 ms at 65.5 s) holds 677 ms of reads (214 MB of new textures; its
itemised guest reads are 66 ms, the rest is making them), after 1.9 s in which the guest's own
loader parses `st1_siblings_a10#tandem#0.xpps` and its thread 20 sleeps.

The paced import worker (`guest_prefetch.rs`) was switched off in one throwaway run
(`noahead`): the recorder's submissions in the first 10 s fell from 1,366 to 252 ms and its
drain waits from 1,945 to 728 ms, but the start-up frame stayed (1,562 against 1,634 ms) and
the loading frame grew from 1,123 to 1,594 ms (the draw imported 2.5 GB itself). The worker
stays as it is: started earlier it would only move its pinning into the same frames, which are
the guest's own loading and the textures' creation, not imports. Not changed this round.

## Side findings

- **`fragmentStoresAndAtomics` is never turned on** (`device_extensions.rs::features`), yet
  pixel programs store to images and buffers and append to the GDS (`a55dac75`). The
  validation layer names it (`VUID-RuntimeSpirv-NonWritable-06340`) on the device test above;
  the RTX 5090 runs the stores anyway. Turning it on when supported changes the Mac's device
  creation too, so it is left for the lead.
- **The `wave_gds` device tests fail** on this machine at their fixture
  (`runner.memory.sync`: `MapViewOfFile3: The handle is invalid`): the fixture's memory is not
  a section since round 4's one-view-per-section change. Before any GDS buffer is made; not
  this wave's change, not fixed.
- **A base run hung** (`base-1`, 96 s, before any change): guest threads waiting on conditions,
  no driver reset, the GPU healthy after; the harness ended the player. Not seen again.

## Gates and final state

- At `938420f6` and at `f4d07271`: `cargo fmt -p gpu --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo test -p gpu`, `cargo test -p cli --test style`: pass.
- `cargo test --workspace` at `f4d07271` (with `PSXRS_SPIRV_VAL` at msys64's `spirv-val`):
  7,844 passed, 0 failed, 43 ignored.
- Device tests on bus 02: `stored_target_batch`, `lane_kept_device`, `lane_path`,
  `lane_aliases`, `lane_path_images`, `lane_lowering` (and the first two lane suites with
  `PSXRS_DIAG_LANE_IN_PLACE=1`): pass.
- `games\FirstLightB` relinked with the host built from `f4d07271` (`FirstLight.exe` SHA-256
  `385ca10d62b722b2…`). Every run folder of this wave was deleted after its numbers were taken.

## Where it stands (bus 02, `firstlight-play` 240 s)

| Window | base `873aa611` | this wave `f4d07271` |
|---|---|---|
| boat cutscene (60 to 175 s) | 12.7 fps, median 72.5, p95 129.6, batch waits 2.16 s a 10 s | 16.1 to 19.8 fps, median 43.7 to 54.0, p95 89.2 to 118.6, batch waits 0.15 to 0.24 s |
| loading screen (40 to 60 s) | 21.5 to 21.6 fps | 46.0 fps (item 1 alone, quiet machine) |
| shot change at about 80 s | 1,687 to 1,757 ms | 733 to 857 ms |
| loading at about 65 s | 1,111 to 1,215 ms | 1,067 to 1,209 ms |
| start-up at about 5 s | 1,702 to 1,816 ms | 1,623 to 1,764 ms |
