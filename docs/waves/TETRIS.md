# W-TETRIS - PS5 bring-up on Tetris Forever

Wave agent doc (docs/04 sections 3-5). Branch `wave-bringup5`, worktree
`D:\Projects\psxrs-bringup5`, base `71ea603` (the same commit as `main`).

Source, read-only: `E:\Games\PS5\PS5JBPINAS-PPSA25646_TetrisForever-A0107-V0107` (folder;
PPSA25646, 01.007.000). It is the PS5 test title in place of GTA VI (owner, 2026-12-01: "we
still need to continue the ps5 path, but we dont need to spend 3-4 hours building a single
game").

## Goal of the first slice

1. A fresh static diff; the well-defined non-AGC missing functions implemented as one batch.
2. A lift build, with its times and sizes.
3. A traced run to the title's first libSceAgc / libSceAgcDriver call, or to a stop that is a
   subsystem, with the HLE-sized and loader-sized stops on the way fixed.
4. What the title's graphics need, so W-AGC and W-RDNA can be scoped into small slices.

What would disprove the approach: a stop before the first AGC call that is neither an HLE
function nor a loader rule (a subsystem, or a translator fault). It is named with evidence and
not worked around. No AGC function is written in this slice, and the translator, the generated
C's header, the lift runner and `crates/gpu` belong to other waves.

## Expected files

- `docs/waves/TETRIS.md`, and `docs/waves/evidence/tetris-*.txt`.
- `crates/os/src/ps5_*.rs` (and their submodules) with `crates/os/tests/ps5_*_queries.rs`;
  `crates/os/data/ps5_nid_names.tsv` for the title's new names.
- `crates/loader`, only if the run stops in it.

## State at the end of the first slice (2026-12-01, 09:37; build 2 and run 1 are below)

Items 1 and 4 are done. Item 2 (the build) was refused for two instructions the translator did
not lower; the lead took the fix to W-LIFT4, and item 3 (the run) follows the build. **Nothing
has been compiled or run yet: what is said below about calls, their order and the first stop
was read from the title's files.** Numbers: `evidence/tetris-static-20261201.txt`.

## Second slice: plan (2026-12-01, 09:55)

1. **M1.** `Args::protect_memory` and `Args::memory_protection`, and one record of the
   protection the guest asked for (GPU bits included), kept by each backend
   (`os/src/args/protections.rs`). Lift: a `PROTECT` request in the runner. Native:
   `VirtualProtect` over the guest's own ranges only. Then `sceKernelMprotect`
   (`os/src/startup_memory/protect.rs`). Files: those, `os/src/args.rs`, `ps5_args.rs`,
   `lift_protocol/{context,guest_access,protect}.rs`, `lift/runner_transport_c.rs`,
   `runtime_native/.../execution_{protect,dynamic,call_args}.rs`, and tests
   (`lift_protect.rs` with a guest program, the compiled runner, `os`, `runtime_native`).
2. The build, then runs until the first AGC call or a stop that is a subsystem.
3. Section 4's order corrected from the run.

Disproved if the references give a protected page an owner that still writes it: that would be
reported, and the check kept.

## Second slice: M1, memory protection (`e1b0e54`)

**What a call does.** The start is rounded down and the end up to 16 KiB pages. Every mapped
page in between takes the protection, whatever mappings it belongs to. Pages that are not
mapped are skipped; a range with none of them mapped is 0. A zero length is 0. Bits outside
`0x3f7` are dropped, and a range that wraps is EINVAL. Where the references differ:

| Case | rps5e (PS5 13.60), AnyPS5, AnyPS5-ps4 | shadPS4Plus (PS4) | Used |
|---|---|---|---|
| Other bits | dropped (`0x3f7` kept) | EINVAL | dropped: the PS4 build of AnyPS5 does the same |
| Zero length at an unaligned address | 0, nothing changes | one page is protected | 0 |

**The GPU's bits.** The host reaches GPU memory through the same pages as the CPU. As in
rps5e and shadPS4Plus, a page is therefore readable if the CPU or the GPU may read it, and
writable if either may write it. **A page the GPU may write and the CPU may not (`0x21`) can
still be written by guest code and by the host; it is not enforced.** Neither of this title's
two ranges is like that. The protection the guest asked for is recorded in full
(`os::Protections`): set by a mapping or a protect call and removed by an unmap.
`Args::memory_protection` answers what a query would report, adding each write bit's read bit
(`0x12` is reported as `0x13`). No registered import answers a protection query yet, and this
title imports none. `is_mapped` (`QUERY`) still says a protected page is mapped, even one with
no access. Not recorded: the protection a module's segments were loaded with, until a call
changes it. Not modelled: direct memory hides the execute bit from queries (shadPS4Plus).

**Lift.** `PROTECT` changes the committed pages with `VirtualProtect`. It never uses an
executable protection: `WriteProcessMemory` writes through `PAGE_EXECUTE_READ`, so the host's
check would not hold there. Guest code is never run from these pages. An image linked before
`PROTECT` answers `ERROR`, and the call fails by name. **A title needs a relink for this.**

**Native.** Only the guest's own ranges change (module segments and its mappings). A range
that includes memory of the host, which shares the process, is refused and nothing changes.
**That includes the guest's thread stacks and TLS, which are host memory there.** Once a page
has been protected, the host checks the pages before each access. A raw copy to a read-only
page would otherwise fault inside the handler that runs imports. A guest fault is reported by
the existing trap, which names its address.

**A console service that writes such a page:** none was found. The likeliest one here writes
only where the title allows it: `sceAgcCreateShader` (rps5e `agc/shader.rs:106-152,183-217`)
relocates the shader object, which stays writable (`0x12`), and never writes the code
(`0x11`). AnyPS5's GPU tests expect a change to a read-only page to be refused
(`libSceAgcDriver/tests/BdaResources.cpp:4276`). Read: the protect and query calls, this
function, and text searches of rps5e and AnyPS5 for read-only and protected pages (not every
service). The host's check is unchanged.

| Test | Shows | On the old code (scratch copy of `1df1bfa`) |
|---|---|---|
| `build/tests/lift_protect.rs` | the real `lift-run`: the call protects one whole page, a host write to the page before it works, and one to the page itself ends the run by name with its address | fails: `Unimplemented libkernel:vSMAm3cxYTY:sceKernelMprotect` |
| `lift::runner` `protect` (opt-in, `PSXRS_LIFT_PROBE`: it compiles the generated runner) | the real runner: a hole is skipped and stays unmapped, a protected page can be read, and a guest write to it ends the process with `c0000005`, `access=1 ... guest=<address>` | fails: `PROTECT` answers `ERROR` |
| `os/tests/protect_queries.rs` (3) | rounding, GPU bits, the answers above; a backend's refusal is never a success | not run there (its types are new) |
| `os` `args::protections` (3) | the record, the reported bits, the page access | not run there (new code) |
| `runtime_native` `execution_protect` (2) | two mappings and the hole between them, the host's refused write by name, the host's memory refused | not run there (new code) |

The native guest fault was not run: the native tests check the pages and the host's access,
not a guest write that stops a run.

## W-TETRIS-FPS: why gameplay runs at about 9 FPS (2026-12-01, branch `wave-tetris-fps`)

Worktree `D:\Projects\psxrs-tetrisfps`, base main `c4b9732`. Package `tetris-fixed`, read-only,
as in runs 32 to 37. The X9 line is "first controllable gameplay at the FPS goal"; run 37
reached gameplay at about 9 FPS (its `metrics` say 7.8 to 7.9 at the end, with a build beside
it).

### Plan (written before the code)

1. **What prints for a PS5 title now** (read from `c4b9732`). `lift progress graphics` counts
   flips (through `present_rendered`) and their frame times, but no submits: a PS5 buffer goes
   through `AgcQueue::submit`, not `GraphicsHost::submit`. The renderer's phases print, but a
   PS5 draw never enters "programs" or "reads", because `draw_gfx10` builds its request
   without them. Batches, batch times, new targets and draw buffers print. The `measured`
   lines are PS4 only. The import line gives each guest thread's calls and host time, which
   includes `sceAgcDriverSubmitDcb`.
2. **What is added, as its own commit** (`services/gfx10_times.rs`, its hooks in
   `services/gfx10.rs`, `gfx10/device.rs`, `renderer/gfx10.rs`, `gfx10/stage.rs` and
   `gfx10/code.rs`, and one line in `graphics_rate.rs`): for each interval, the PS5 buffers
   and their time, and inside them the draws (building the request, of which compiling the
   programs and reading their code; then the device), the waits on memory, the safe-buffer
   waits, the flips, and the rest. Only counting; nothing that is drawn changes.
3. **Measure:** one quiet run to gameplay (run 37's route, presses held 0.3 s), then 60 s of
   gameplay with no input, then `quit`, with `PSXRS_LIFT_PROGRESS=1` and nothing else.
4. **Fix the biggest exact cause**, with tests, without changing a picture: checked against
   run 37's captures, and against the 300 scenes if a PS4 path changes.
5. **Measure again** the same way.

**Read from the code, not yet measured:** each PS5 draw compiles both its programs again
(`gfx10/stage.rs`, no kept modules as the PS4 has since W-BATCH), reads its code 256 bytes at
a time, and is submitted and waited for alone (`RenderDevice::draw`). Any of these could be
the cause; the run decides which.

### The timing (`bf94c09`, on main as `475073a`)

`lift progress gfx10: <n> buffers <ms>, with <n> draws <ms> (building <ms>, with <n> module
lookups, <n> compiles and <n> code reads; the device <ms>), <n> waits on memory, <n>
safe-buffer waits and <n> flips`. Each part's time includes the parts inside it, and a draw
includes its wait for the renderer's lock. Gate on tree `eff5b9b`: fmt exit 0 with no output,
clippy exit 0, 1,859 workspace tests.

### Run 38: the baseline (2026-12-02, 00:03 to 00:11)

Host `m-624c8cb7` (release from `bf94c09`), `tetris-fixed` (`90ef55dc...`, the same after),
quiet, `PSXRS_LIFT_PROGRESS=1` and nothing else, GPU 1 free at two checks 34 s apart, the
graphics line and nvidia-smi on bus 04 within 10 s.

- **Run 38 itself** (00:03:09) was quit by my own watcher after 13 s, with nothing pressed: it
  was given launcher 0, and its rule "a child of the launcher" matched System and Idle. A slip.
- **Run 38b** (00:03:38) took run 37's route with presses of 0.3 s, each seen the first time:
  Cross on the title, Square, Cross on Tetris Time Warp, Cross on PLAY GAME, Cross on Time
  Warp's title, Cross on SINGLE PLAYER, Cross on TIME WARP SCORE ATTACK, Cross on START.
  Gameplay from 00:11:08 (`captures\090.png`: the board, an I piece, LINES 0, TIME 00:00:00).
  At 00:11:23 the watcher quit it, because another agent's nxrs build started
  (`nxrs.exe --select-title "SENRAN KAGURA 2" --build`). So there are 15 s of gameplay, not
  60, and the last interval may have had that build beside it. The watcher now looks only at
  processes on bus 04 (the lead's rule).

| 10 s interval | Flips | Frame median | Buffers | Draws | Building | Compiles | The device | GPU |
|---|---|---|---|---|---|---|---|---|
| menus and library, 6 clean intervals | 105 to 113 | 88.9 to 93.8 ms | 7.45 to 7.66 s | 2,835 to 3,098 | 4.0 to 4.2 s | 0.67 to 0.74 s (about 5,100) | 2.30 to 2.39 s | 0.18 s |
| gameplay, from 00:11:13 (**not clean**) | 71 | 144.2 ms | 8.60 s | 1,846 | 5.14 s | 0.44 s | 2.17 s | 0.09 s |

Waits on memory took 0 ms, safe-buffer waits 0 ms and flips 0.03 to 0.05 s. Code reads took
0.02 to 0.03 s. In the device's 2.3 s, the renderer's phases give textures 0.94 to 1.25 s,
batches 0.42 to 0.70 s (all "alone", one draw each, GPU 0.09 to 0.18 s), draws 0.06 to 0.09 s
and pipelines 0.01 s.

**Verdict: the host's CPU on the thread that submits is the limit.** That thread spends 75 to
85% of each interval inside AGC buffers; the GPU is busy for 1 to 2% of it, and there are no
waits on memory. **Compiling is about 7%, so it isn't the biggest cause.** The biggest part is
building outside its compiles, about 3.4 s of 10 s. By the code, building reads every V#
buffer whole (stride times records) and every texture whole from guest memory for every draw;
the device's textures phase then compares the texture's bytes with the kept image.

### Kept modules (`ab0c3ee`)

A PS5 module is kept by its **whole compile input**, the `ShaderBinary` given to
`shader::compile` (code, user words, tables, fetch shapes, every register field), and compiled
from that key alone (`gfx10/modules.rs`), so a kept module is the one a compile would make.
The code is still read and compared in full on every draw. A refused program keeps nothing.
A draw's report (`depth_log`) compiles for itself. Tests (`gfx10/tests/modules.rs`, new code,
so nothing older can fail them): the same input gives the kept module, which is the one a
compile makes; one byte of code, one user word and one register field each give another
module, the one their own input compiles to; a refusal is refused again in the same words;
past the limit the oldest is compiled again. Gate on tree `1b5d419`: fmt exit 0 with no
output, clippy exit 0, 1,863 workspace tests. **Not yet run on a device or in the title.**

### What building reads (this commit)

`lift progress gfx10 reads: <n> buffers <MB> <ms>, <n> textures ..., <n> formatted loads ...,
<n> index lists ...`, each inside building's time. The next GPU turn splits building's 3.4 s
with it. The lead's decision: the fix routes the gfx10 path through the PS4's existing pieces
(the read pool, the once-per-draw stream share, (f) for textures from W-TEXREADS and the used
vertex range from W-STREAMS) once they have merged, and builds no new mechanism. Gate on tree
`08a9640` (`208c731`): fmt exit 0 with no output, clippy exit 0, 1,863 workspace tests.

### Run 39: kept modules, and what building reads (2026-12-02, 00:29 to 00:38)

Host `m-25dce79e` (release from `208c731`), the same package (hash the same after), quiet,
`PSXRS_LIFT_PROGRESS=1` only. GPU 1 free at 00:28:33 and 00:29:06; the graphics line and
nvidia-smi on bus 04 at 00:29:16. The watcher looked only at bus 04 and saw nothing. Run 37's
route, presses of 0.3 s, each seen the first time (`run.log`: 280.0 to 438.7 s). Gameplay from
00:36:42 (`captures\087.png`); `final.png` at 00:37:55 shows the game's clock at 00:00:24 with
an S piece falling and a Z landed. `quit` at 528.9 s; the player and both children ended.
Nothing else ran on the GPU, and no build ran beside it.

| 10 s interval | Flips | Frame median | Buffers | Building | Texture reads | The device |
|---|---|---|---|---|---|---|
| title screen, run 38b (6) | 105 to 113 | 88.9 to 93.8 ms | 7.45 to 7.66 s | 4.0 to 4.2 s (compiles 0.67 to 0.74 s) | not measured | 2.30 to 2.39 s |
| title screen, run 39 (8) | 112 to 127 | 78.4 to 88.7 ms | 7.22 to 7.73 s | 3.64 to 3.83 s (compiles 0) | not split | |
| **gameplay, run 39 (6)** | 108 to 109 | 90.9 to 92.3 ms | 7.56 to 7.62 s | 3.81 to 3.93 s | 1,744 to 1,837 reads, 10.8 to 11.3 GB, 3.03 to 3.12 s | 2.58 to 2.67 s |

- **Kept modules:** after the first minutes there are no compiles (0 to 37 an interval), and
  about 6,000 lookups take 25 to 30 ms. The title screen went from about 109 to about 117
  flips in 10 s, about 7%, which is about the compile time that went.
- **Gameplay runs at about 10.8 FPS** (frame median 91 to 92 ms), with about 31.5 draws a
  frame. The submit thread spends 7.6 s of each 10 s in buffers; the GPU 0.16 s.
- **What building reads in gameplay:** textures 11.2 GB in 10 s (about 6.3 MB a read, 1,800
  reads), 3.03 to 3.07 s; buffers 116 to 122 MB, 26 ms; formatted loads 196 to 218 MB, 33 ms;
  index lists 1 MB, 6 ms. **So whole-texture reads are about 80% of building and 40% of
  each interval.** The device's textures phase (comparing those bytes with the kept image) is
  another 0.96 to 0.98 s, and batches (each draw alone) 0.75 to 0.78 s, of which GPU 0.16 s.
- **The biggest exact cause is reading and comparing every texture whole, for every draw:**
  about 4.0 s of 10 s. Buffers, formatted loads and indices together are under 0.07 s, so the
  stream pieces (W-STREAMS) would change little for this title.

### PS5 textures through the kept-texture compare (`d7cb015`, after merging main `3b7f90a`)

The lead lifted READS.md's condition 2 for gfx10. A PS5 texture in memory now goes through
`texture_reads::texture_bytes` with the device's read-only `kept_texture` lookup, as a PS4
draw's does since W-TEXREADS, and still through the checked memory, so every target and HTILE
refusal is as before. Every byte is read and compared on every use. A draw's report
(`depth_log`) and the scene tests read every texture as new. The new device test
`gfx10_linear::a_change_in_any_block_of_a_kept_texture_is_seen` draws a 512 KB texture (two
256 KB blocks) unchanged, then with its second block changed, then with its first rows
changed, and checks every pixel. Gate on tree `09e5449`: fmt exit 0 with no output, clippy
exit 0, 1,895 workspace tests. The merge `35142b2` (tree `7e79f23`): the same, 1,894.

### Repeats of texture reads (`8f05ec0`)

`lift progress gfx10 textures: <n> reads, <n> of them again in the same draw and <n> again in
another draw of the same buffer` (a range is an address and a length). Only counting. The
lead's reading of the cases: a range read twice in one draw may be read once (the stream
argument from W-READS); a range kept from one draw to another is READS.md's rejected (a); and
(g) isn't safe yet. Gate on tree `ae36a96`: fmt exit 0 with no output, clippy exit 0, 1,896.

### The device suite on `8f05ec0` (2026-12-02, 01:00 to 01:09)

Tree `ae36a96`, `PSXRS_VULKAN=1`, the validation layer from `vksdk-x`, `--no-fail-fast
--nocapture`: exit 0, all 58 programs ran, 727 tests passed, none failed or was ignored. The
only kind of validation message was `04441` (156 times), and all 96 device names printed were
on PCI bus 04. A first try at 00:38 stopped inside its 31st program (`gfx10_formats`) with exit
code 1 and no result line, at the same moment as every other shell of this session's; it isn't
counted (383 passed and none failed before it).

### Run 40: kept textures (2026-12-02, 01:10 to 01:15)

Host `m-699e7211` (release from `8f05ec0`), the same package (hash the same after), quiet,
`PSXRS_LIFT_PROGRESS=1` only. GPU 1 free at 01:09:28 and 01:10:00. **Slip:** the graphics line
and nvidia-smi were read at 01:11:42, about 100 s after the start, not within 30 s; both showed
bus 04. The watcher saw nothing. Run 37's route, every press of 0.3 s seen the first time; the
title screen came at about 100 s instead of 260. Gameplay from 01:13:47 ("GO!",
`captures\043.png`), 70 s with no input, `quit` at 294 s.

| Gameplay, 10 s intervals | Flips | Frame median | Buffers | Building | Texture reads | Device | Batches |
|---|---|---|---|---|---|---|---|
| run 39 (6) | 108 to 109 | 90.9 to 92.3 ms | 7.56 to 7.62 s | 3.81 to 3.93 s | 10.8 to 11.3 GB, 3.03 to 3.12 s | 2.58 to 2.67 s (textures phase 0.96 to 0.98 s) | 0.75 to 0.78 s |
| **run 40 (5)** | **151 to 165** | **60.3 to 65.8 ms** | 6.54 to 6.78 s | 4.10 to 4.27 s | 16.0 to 17.5 GB, 3.04 to 3.19 s | 2.31 to 2.41 s (textures phase 1 ms) | 1.05 to 1.13 s |

- **Gameplay is about 16 FPS** (frame median 60 to 66 ms), from about 10.8. Every byte of every
  texture is still read; the draw uses the kept image, and the second compare is gone.
- **Repeats:** none in the same draw; 1,782 to 1,906 of about 2,800 reads (about 65%) are of a
  range that an earlier draw of the same buffer read. A frame has about 17.7 texture reads of
  about 6 distinct ranges. So reading a range once per draw would save nothing here, and the
  repeats are all of the kind READS.md rejected.
- **Next biggest:** the batches, about 1.1 s (each of about 32 draws a frame alone; GPU 0.23 s,
  the CPU waiting 1.04 to 1.11 s).

**The lead's decision on the repeats:** reads aren't kept from one draw for another; the 65%
stay as they are.

### Batching PS5 draws that don't count (built after merging main `cd3e43f`)

What the plan below says, built as it says: `htile::Cleared::draw` records a draw with no HTILE
use; a test and a clear stay alone. `gfx10/effects.rs` finishes the open batch before a release
(end of pipe), a wait or safe-buffer wait (wait) and a flip (target shown); a write finishes
nothing. `device::finished` finishes it at every buffer's end, also after a stop, and names both
errors when both fail. The device test `gfx10_batches` (one test, because the batch counts are
the process's) checks each kind by its batches and pixels; on the old code its first case ends
two "alone" batches instead of one "target shown" batch of two draws. The merge `fabbe67` alone
fails the style test (`renderer/mod.rs` at 203 lines); this commit brings it back to 200.

**The device suite on exactly `774f101`'s tree** (`6f6922d`, 2026-12-02, 01:28 to 01:37; GPU 1
free at 01:27:59 and 01:28:32): exit 0, all 60 programs ran, 741 tests passed, none failed or
was ignored. The only kind of validation message was `04441` (160 times), and all 98 device
names printed were on PCI bus 04. Every gfx10 pixel test now runs batched, and passes.

**The package was lost.** `tetris-fixed` was in the `psxrs-bringup5` worktree, which was
removed at about 01:30 (the lead's clean-up), with run 37's captures. Run 41's first start
(01:38:24) ended at once, nothing drawn: its manifest wasn't there. The lead's decision: rebuild
it from main into `D:\Projects\psxrs\target\packages\tetris`, its fixed home. Its hash will
differ from `90ef55dc...`.

**The rebuild** (01:40 to 01:47, 7 min 28 s): a copy of the release `psxrs-build` from
`774f101` (`09dd014c...`; its translator and lift code are main `288885b`'s), `build <E: dump,
read-only> --backend lift --outdir D:\Projects\psxrs\target\packages\tetris --priority below
--machine`, default jobs. `@result ok`, 155 objects, 155 cache misses. `lift-image.exe` is
288,050,688 bytes, sha256 `fe72b5f9c77ae2e059c1efab228acf6907a2cf695f7f5ebb06878bd51794e3d3`;
`manifest.json` `5b6bd896...`. **Not the same package as runs 32 to 40.**

### Run 41b: batching (2026-12-02, 01:48 to 01:55)

Host `m-09dd014c` (`774f101`), the rebuilt package. GPU 1: the check at 01:47:45 named a
`python.exe` that was gone a minute later; free at 01:48:16 and 01:48:48. The graphics line said
bus 04 at 01:49:15, 23 s after the start; nvidia-smi showed the player on bus 04 and, for its
window, on the display card. The watcher saw nothing. Run 37's route; one Cross landed while a
menu changed and was sent again (START took two). Gameplay from about 01:53:30, 70 s with no
input, then `quit`.

- **Gameplay: 138 to 153 flips in 10 s, frame median 64.4 to 70.8 ms, about 15 FPS: the same
  as run 40, within noise.** Buffers 6.52 to 6.61 s; building 4.10 to 4.32 s; texture reads
  2.96 to 3.22 s.
- **Why batching changed nothing here:** "batches ended by: about 150 target shown (one draw
  each), about 4,500 alone (about 4,700 draws)". About 31 of each frame's 32 draws test or
  clear a depth surface with HTILE, so the HTILE rule keeps them alone; only the draw before
  each flip joins a batch. The waits for alone batches stay at about 1.0 s in 10 s, with the
  GPU busy 0.22 s.
- So the batching is correct (the suite, the pixels) and is the base for titles whose draws
  don't use HTILE, but Tetris's next gain needs tests on HTILE in batches, which is the HTILE
  rule's own question (`renderer/gfx10/htile.rs`): the lead's call.

### Batching PS5 draws that don't count (the plan)

The lead's decision (after run 40): PS5 draws that need neither the HTILE rule nor the counting
rule go into W-BATCH's batches, with the same flush rules, barrier tests and recording checks
as the PS4's (BATCH.md). In `htile::Cleared::draw`: a draw with no HTILE use is recorded
(`RenderDevice::record`); a test on a surface with HTILE stays alone (`draw`); a clear stays
alone and counted (`draw_counting`). Each command that the CPU could act on (a write, a
release, a wait, a safe-buffer wait, a flip), the end of each buffer and every stop finish
what is open first, so "whatever the CPU can see after a draw comes after it" (the module
note in `services/gfx10.rs`) still holds. Showing a target already flushes
(`pictures::present`). Tests, one for each kind: a recorded draw shares a batch, a test on
HTILE and a counted clear are each alone, each point and the buffer's end flush before they
act, and a frame drawn batched has the same pixels as one drawn a draw at a time.

## W-HTILE: tests on a surface with HTILE in batches (2026-12-02, branch `wave-htile`)

Worktree `D:\Projects\psxrs-htile`, base main `268da05`. Run 41b: about 31 of each frame's 32
draws test or clear a depth surface with HTILE, each alone; the waits for them are about 1.0 s
in 10 s, with the GPU busy 0.22 s.

### Study: can a test be checked when it is recorded? (read from `268da05`, before any code)

**What the check's answer depends on** (`htile::Cleared::check`): only three things, and none
of them is on the host's GPU.

1. The surface's record in `Cleared`: the point of its last full clear and the HTILE bytes
   read around it. Only a counted clear changes it (`Cleared::add`), after `draw_counting` has
   finished it and its count is read.
2. The draw's point (`Gfx10Queue::points`), which only a command other than a draw, a filler
   or an ordering packet moves (`gfx10.rs`, `act`).
3. The guest's HTILE bytes, read at the check. **Our draws never write guest memory**: the
   host's depth image is separate, and a packet that would write the depth, stencil or HTILE
   range is refused before it writes (`Rendered::check_memory`). So only a guest CPU thread
   can change them.

The check runs at the same place in the command stream whether the draw is then recorded or
drawn alone, so with the same inputs it gives the same answer. Batching changes only when the
host's GPU runs the draw, and that GPU reads its own depth image, never guest HTILE.

**What could make the answer at record time differ from one at execution time, inside one
batch, and why each can't change what is drawn:**

- **Another draw in the batch writing that surface.** Its depth goes to the host's image,
  which a later test in the batch reads after a barrier: W-BATCH puts one between any two
  draws to the same target, and the PS4's batched depth tests rely on it (BATCH.md's table).
  Drawn alone, the same draws give the same image in the same order. No draw writes guest
  HTILE, so no draw can change a later check's bytes either. A draw that samples the surface
  is refused (its memory is in a target), batched or not.
- **A clear of that surface in the same batch.** It can't happen, and it must not: a clear's
  count is known only after its batch has finished, and `covers` and `add` need it before
  the next test is checked. So **a clear stays counted and alone**: `draw_counting` finishes
  the open batch first (tests before it run before it, as in the stream), and the clear's
  record exists before the next draw is checked. A batch therefore never holds a clear.
- **A clear of the surface that covers less** (a scissor, a smaller viewport) isn't recorded,
  and is still drawn alone and counted. The record stays as it was, as now.
- **A point inside the batch.** A release, a wait, a safe-buffer wait and a flip finish the
  open batch before they act (`effects.rs`), and so does the buffer's end, also after a stop
  (`device::finished`). A write finishes nothing, but it moves the point, so any later test
  against the same clear is refused, as now; the tests before it were checked before it ran.
  **A batch never outlives the submit call** that recorded it.
- **A guest CPU write to HTILE between the check and the host's draw.** The guest can't learn
  how far the host's GPU is except at a point, and every point the CPU can wait on finishes
  the batch first. The one that doesn't, a write, has the same order on a console: a
  `WRITE_DATA` doesn't wait for earlier draws, so a console's draw can read HTILE after the
  CPU sees the label. So the window that batching lengthens is open gap 3 above (a CPU write
  after a test's comparison, before its draw has finished), within the same submit call, and
  nothing synchronised can see it. A CPU write that comes before a later test in the batch is
  found by that test's own check, which compares all of HTILE as now.
- **A refusal in the middle of a batch.** The refused draw records nothing; the buffer's end
  finishes the draws checked before it, and then the stop is returned, so they are drawn as
  they are today (where each was drawn before the next was checked).
- **A device error** in a batched test is returned when the batch finishes, at the next point
  or the buffer's end, as for any recorded draw (W-BATCH).

**Exact under these conditions** (all hold on `268da05`; the build keeps them and tests them):
(1) a counted clear finishes the open batch, is alone, and has finished, with its HTILE read
after, before the next draw is checked; (2) a release, wait, safe-buffer wait, flip, the
buffer's end and every stop finish the open batch; a write moves the point; (3) no draw and no
packet writes guest depth, stencil or HTILE; (4) a test is checked in full before it is
recorded, and a refused one records nothing; (5) two draws to the same target in one batch
have a barrier between them. **Answer: yes.** A test is recorded into the open batch after its
check; clears stay alone and counted. The open gaps 1 to 3 above stay as they are.

**What the build changes:** in `Cleared::draw`, `Use::Tests` records (`device.record`) instead
of `device.draw`; the module note and BATCH.md's PS5 row say so. Tests that fail on the old
code: `gfx10_batches` counts a clear then two tests as one "alone" batch and one "target
shown" batch of two; a clear between tests and each point between tests end the batch; a test
refused after a recorded test still leaves that test's pixels drawn at the buffer's end; every
pixel is compared with the draw-at-a-time result.

**The lead approved the study** and asked for a test for each condition. Built as described
(`a40de7b`). `gfx10_htile_batches` has the cases: two tests share a batch, and the second reads
the first one's depth write (0.125 green, 0.375 red); a clear between tests ends the batch (4
"alone" batches of 5 draws); each point between tests (a write, a release, a met wait, a
safe-buffer wait, a flip) ends the batch with its own reason, or not at all for a write, and the
test after it is refused while the first is still drawn (a later flip shows it); a guest CPU
write to HTILE after the first test's check, while that test is only recorded (the test title's
memory writes it before the fourth read of HTILE), refuses the second test ("which something
wrote after its last full clear"), and the first is still drawn at the buffer's end.
`RenderDevice::draw` is now used only by the device's own unit tests (`#[cfg(test)]`).
`quiet_play.py` gained `--send` (one command to an unused test run) and `--watch`
(`quiet_gpu.py`: stop when anything that isn't ours uses bus 04), `b74c53a` and `95c19f9`.

- **Gate:** tree `f3930e63` (`a40de7b`) and tree `0fd77670` (`95c19f9`, which changes only
  `scripts/`): fmt exit 0 with no output, clippy exit 0, 1,911 workspace tests, none failed.
- **Device suite** (02:25:45 to 02:35:21; GPU 1 free at 02:24:59 and 02:25:37), on `95c19f9`,
  whose `crates/` are byte-for-byte `a40de7b`'s (`git diff a40de7b 95c19f9` lists only
  `scripts/`): `PSXRS_VULKAN=1`, the `vksdk-x` validation layer, `--no-fail-fast --nocapture`:
  exit 0, 1,911 passed, none failed or ignored; all 109 device names on PCI bus 04. Messages:
  `04441` 182 times, and **`VUID-vkQueueSubmit-pSignalSemaphores-00067` 4 times, all in
  `present_in_window`** (the swapchain's acquire semaphore reused for another image index; no
  PS5 batch is involved, and it isn't in the earlier suites' notes, so it may be new with this
  layer or that test). Not traced.
- **The old rule fails the new tests:** with only `record` put back to `draw` (uncommitted,
  restored after), `gfx10_batches` fails with `[("alone", 3, 3)]` where `[("target shown", 1,
  1), ("alone", 2, 2)]` is wanted, and `gfx10_htile_batches` with `[("alone", 4, 4)]` where
  `[("target shown", 1, 2), ("alone", 2, 2)]` is wanted. **Slip:** that one-line revert was
  made with `sed`, not the editor tools; it was never committed, and `git checkout -- crates`
  restored the files (`git status` clean after).

### Run 42: HTILE tests in batches (2026-12-02, 02:36:54 to 02:42:31)

Host `psxrs-build.exe` release from `a40de7b` (sha256 `0805af73...`), package
`D:\Projects\psxrs\target\packages\tetris` (`lift-image.exe` `fe72b5f9...`, manifest
`5b6bd896...`, the same after). Quiet, `PSXRS_LIFT_PROGRESS=1` only, `quiet_play.py --watch`
(nothing that wasn't ours was seen on bus 04). GPU 1 free at 02:36:17 and 02:36:54; the graphics
line said PCI bus 04 and nvidia-smi listed the player on bus 04 at 02:37:03, 9 s after the start.
Run 37's route, each press of 0.3 s seen the first time (`run.log`: 8 presses, 112.9 to 244.0
s, nothing else): Cross, Square, Cross, Cross on PLAY GAME, Cross, SINGLE PLAYER, TIME WARP
SCORE ATTACK, START. Gameplay from about 02:41:05 (`captures\050.png`: the board, an O piece,
TIME 00:00:03); `final-gameplay.png` at 02:42:25 shows TIME 00:00:43 with pieces landed. Then
`quit`; the player exited with code 0.

| Gameplay, 10 s intervals | Flips | Frame median | Buffers | Building | The device | Batches ended | Waits |
|---|---|---|---|---|---|---|---|
| run 41b | 138 to 153 | 64.4 to 70.8 ms | 6.52 to 6.61 s | 4.10 to 4.32 s | | about 150 target shown (1 draw each), about 4,500 alone | about 1.0 s, GPU 0.22 s |
| **run 42 (7)** | **173 to 178** | **56.2 to 57.7 ms** | 6.49 to 6.57 s | 4.43 to 4.50 s | 1.64 to 1.70 s | 173 to 178 target shown (20 to 21 draws each), 2,076 to 2,136 alone (1 each) | 0.57 to 0.59 s (target shown 0.24, alone 0.34), GPU 0.26 s |

- **Gameplay is about 17.5 FPS** (frame median 56 to 58 ms), from about 15. Each frame's 33
  draws are now one batch of about 21, finished at the flip, and **12 alone: the counted
  clears**, which stay alone by the study's condition (1). Waits fell from about 1.0 s to
  about 0.58 s in 10 s.
- **Next biggest:** building, about 4.45 s of 10 s, of which texture reads are 3.33 to 3.35 s
  (18.3 GB in 10 s, every byte of every texture read on every use; the lead kept that rule
  after run 40). The 12 alone clears a frame cost about 0.34 s of waits.

## W-AGC: A6, textures in guest memory (started 2026-12-01, 13:13)

Base `610bbab`, branch `wave-a6`, with main merged up to `b821eb6` (`88a461f`). **The title ran
three times, headless** (below). Runs 24 and 25 had neither change, and stop where run 23 did:
the draw that tests depth on a surface with HTILE at `0x888938000`. Run 26 had both, and stops
at the same draw for another reason, before it reaches the HTILE check. So the title has used
neither change yet, and there is no new picture.

**Device tests** (GPU 1; the only message ID is `04441`, as in A5):

- The textures (`54e8936`, on main as `3ab2407`): 12 of 12 pass on that exact commit, without
  and with the validation layer.
- The HTILE check and the same-submit rule: 9 of 9 pass on exactly `d31d01e`, with the layer and
  without it, none skipped. The first run that was meant to be without it had it on (the
  settings of the run before were still set), so it was repeated. The loader's list of the
  layers that it added shows that the layer wasn't there. A game build ran beside them. The
  tests check exact pixels, not time.

The HTILE check (`842f1ca`), the rule (`d31d01e`) and the frame option (`b309290`) are on main
as `314493b`, after these tests. Some of the files in `842f1ca` and `b309290` now belong to
other waves. The lead has passed on what W-BATCH must keep: `draw_counting` counts one
finished draw and no other, the HTILE reads of the PS5 stay in order around it, and other
draws make no query.

**The package is now W-REBUILD's `D:\Projects\psxrs-x78\target\rebuild\tetris-relinked`** (the
lead's decision), read-only: never changed, relinked or rebuilt, and hashed before and after
each run. Its image's sha256 is `7fb6f32f...0983d`, the same as in its manifest. It speaks
protocol 1, as the host does, and its `CODE` is 2. `tetris-lift-2` lacks several fixes that it
has (REBUILD.md), and isn't run for a comparison unless the lead says so. **Every dump address
comes from a run's own draw report.**

### State after run 37 (2026-12-01, 22:22): gameplay

**The paragraphs above stop at run 26.** Since then the title draws real pictures. With the depth
clamp and the new package it reaches its first menu (run 33), and with three save-data fixes it
reaches gameplay: Tetris Time Warp's Score Attack, with a piece that falls by itself (run 37,
below). **That is the X9 gameplay line, except for speed,** which is its own next item. Runs 27
to 31 used `tetris-relinked`, and 32 to 37 `tetris-fixed`. Other builds ran beside some of them,
so no speed is reported.

| Run | What it was | What it showed |
|---|---|---|
| 27 | headless, 90 s | No stop (the last counter line had 578 flips). The first pictures: an eclipse, DIGITAL ECLIPSE, Gold Master Series, the Tetris logo and legal text |
| 28 | headless, 117 s | Stopped after 1,677 flips, 28,792 draws and 3,623 `htile_tests`. The photosensitivity warning starts at about flip 620 and is clear at 760. Quotes follow |
| 29 | quiet, with a window, 80 s | No stop, and nobody used the window. After the first frame, a capture is 1920 x 1080 |
| 30 | headless, flips 1181 to 1667, every 9th | The same stop, after 1,676 flips. The title's logo fades in |
| 31 | headless, flips 1660 to 1674 | The same stop, after 1,675 flips and 3,619 `htile_tests`. **"PRESS ✕ TO PLAY"** is in flip 1674 |
| 32 | headless, run 31's tool, **only the package changed** (`tetris-fixed`), flips 1660 to 1681 | The same stop, after 1,682 flips and 3,636 `htile_tests`. The same screens, about 7 flips later |
| 33 | quiet, with a window, tool `a6-AC005CFA` (from `7d60f6a`, with the clamp), `tetris-fixed` | **Past the old stop, to the full title screen, and one Cross: the first menu, "PLAY TETRIS!"** No stop, refusal or fault |
| 34 | the same, tool `a6-AC005CFA` | Cross, the menu, Square: stopped at `sceSaveDataCreateTransactionResource`, which psxrs didn't have |
| 35 | the same, tool `a6-86637954` (`3047320`, the save-data batch) | Square: the save directory was made and mounted read-only, then a stop of psxrs's own, `sceSaveDataSaveIconByPath` on a read-only mount, which was wrong |
| 36 | the same, tool `a6-D438AB7D` (`a612014`: the icon fix and the card by PCI bus) | The first Square did nothing; the second made the save and its icon, then stopped at `sceSaveDataUmount2` mode 0x1 |
| 37 | the same, tool `a6-897C288A` (`bd6d4d2`: the unmount fix) | **Square, the game library, Tetris Time Warp, its menus, and gameplay: a piece falls by itself.** No stop, refusal or fault |

Run 27 used tool `a6-1E3901CE`, runs 28 to 30 `a6-7E1D36A3`, and run 31 `a6-F94724A7` (tree
`55e258e`). Nothing was pressed in those runs.

- **The stop** is a refused buffer, at word 1585: depth control `0x7007f6` (always passes, writes
  depth) with depths from -1 to 1, which the first rule below refused. The depth clamp allows
  it. The title hasn't run with that.
- **The four draws there** have vertex program `3e825686` and pixel program `449c9551`:
  1. `0x7007f6`: always, writes depth, target mask 0.
  2. `0x7007e2`: greater or equal, no depth write.
  3. `0x7007b2`: less or equal, no depth write.
  4. `0x7007b0`: no depth test. It copies to a display buffer, with another matrix.

  Every vertex has z = 0 and w = 1. Draws 1 to 3 have the same matrix. Then come the flip and
  the release, with no dispatch. **That they are a depth mask is an inference.** They ran in run
  33, whose title screen looks right, but no picture was compared with a console.
- **z in the draw log:** in runs 28 and 31, every logged draw with depths from -1 to 1 has z = 0
  at every vertex. Run 28's 3,623 such draws all came after a clear to 1.0. So for those draws,
  rounding and values next to 1.0 change nothing, and there was no NaN. A refused buffer's
  report now has every draw's z and the start of its matrix buffer (`72c423a`).
- **The movie:** nine flips of run 27 match frames of `digital_eclipse.webm` (211 frames) at
  flip - 31, and three of run 28 at flip - 32. So the order of the planes and the picture's
  orientation are right. BT.601 limited range is the closest. That is strong evidence, and not
  proof. Why run 28 is one flip later isn't known. **No picture was compared with a console.**
- **Frame dumps were not opaque.** The Gold Master frame looked wrong only because the viewer
  used the PNG's alpha. The window ignores alpha (run 29). Dumps are opaque since `1dffc37`.
- **The shapes near the end** (run 31) are an animation. Its line starts about 480 pixels long at
  flip 1670.
- **Run 32 against run 31** (alpha ignored, ImageMagick): the same flip numbers differ in
  366,000 to 422,000 pixels, because the same moments come about 7 flips later. Seven flips
  apart, 1660 and 1667 differ only in the logo's fade, by at most 8 of 255. From 1670 and 1677
  on, the logo is the same, and 16,000 to 20,000 pixels differ: the tumbling shapes are turned
  otherwise, the line is a little longer, and the text fades a little differently. So the line
  starts the same. Whether the shapes' turn is random or comes from the lifter fix isn't
  known. All 3,636 draws from -1 to 1 have z = 0 and no NaN, as all 3,619 of run 31's do, and
  neither log has a fault. **A difference alone doesn't show its cause.**

### Runs 34 to 37: through the save data to gameplay (2026-12-01, 20:12 to 22:22)

Quiet runs with a window (`scripts/quiet_play.py`, no timed presses, a capture every 5 s), each
on `tetris-fixed`, with every press sent through the control pipe only after `status` said that
nobody had used the window. In every run, `run.log` has only these presses, and the saves are
below the run's own folder (`run<N>\savedata\10000000\PPSA25646\savedata0`).

**The route that reaches gameplay (run 37):**

1. The title screen with "PRESS ✕ TO PLAY" (`run37\captures\053.png`), then Cross.
2. The menu, "PLAY TETRIS!", then Square, which "jumps right into a game". The title makes its
   save directory, mounts it read-only, sets its icon from `/app0/sce_sys/save_data.png`
   (527,521 bytes), and unmounts with mode 1.
3. The GAME LIBRARY, sorted by platform, with "Tetris Time Warp, Original, 2024" first
   (`062.png`), then Cross, then the game's page (`068.png`), then Cross on PLAY GAME.
4. Tetris Time Warp boots: its legal screen, then its own "PRESS ✕ TO PLAY"
   (`run37-after-play.png`), then Cross, then GAME SELECT, with SINGLE PLAYER first.
5. Cross, then SINGLE PLAYER GAME TYPE (`090.png`), with TIME WARP SCORE ATTACK first. Cross,
   then its setup (`094.png`: START, level 1, music A), then Cross on START.
6. The board with "3, 2, GO!" (`run37-after-start.png`), then the first piece.

**Gameplay** (`run37-gameplay.png`, from `101.png` and `107.png`): at 22:20:49 a cyan I piece is
at the top of the board, with its ghost at the bottom, HOLD, NEXT (S, L, T), LINES 0, LEVEL 1,
SCORE 0 and TIME 00:00:00. After 30 s with no input it is halfway down, and the game's own clock
says 00:00:09. A build ran beside it, so **that isn't a speed**: the speed is the next item, as
its own wave, measured cleanly.

**Hold a press for 0.3 s.** The game draws about 9 frames a second here, about 0.11 s each, so a
press of 0.1 s can fall between two frames and never be seen. That fits run 36's first Square and
the first Cross on Time Warp's title. Every press of 0.3 s was seen.

**The three save-data fixes,** each gated, with tests that fail on the old code:

- **`3047320`:** the four calls of the 14 imported ones that psxrs didn't have:
  `sceSaveDataCreateTransactionResource` and `sceSaveDataDeleteTransactionResource` (a number from
  1, live until it is deleted), `sceSaveDataPrepare` (it needs a live resource and a mount) and
  `sceSaveDataSaveIconByPath` (the file copied to the mount's `sce_sys/icon0.png`), in
  `os/src/save_data/transactions.rs`, with what rps5e and AnyPS5 agree on. Where they disagree or
  check nothing, the call stops by name. Nothing commits or rolls back: no such call is imported.
- **`a44c0ac`:** the icon is written on a read-only mount too. Both references write it whatever
  the mount. The read-only stop in `3047320` was invented, from `sceSaveDataSaveIcon`'s rule.
- **`5ac12b4`:** `sceSaveDataUmount2` with mode 1 alone is a plain unmount (rps5e backs up only for
  bit 16, AnyPS5 only for 0x10000). A backup still stops by name, and so does any other bit.

**The card.** The host took Vulkan's device 1, which by about 20:15 had become the card that
drives the display (W-BATTLE2 found it). **Runs 34 and 35 may have drawn on it,** so their timings
don't count; their results stand. From run 36 the host picks the second discrete GPU by PCI
address (`a612014`), and each run's `graphics:` line and nvidia-smi showed bus 04. The player
also appears on the display card's bus, for the window on that card's screen, and the work is on
bus 04 (the lead).

**Two slips in the GPU check:**

- **Run 35** started while the check said "GPU 1 has 151 MiB in use": desktop programs at idle,
  with no game, player or test. That was judged right afterwards, and became the rule: only games,
  players, emulators and processes from `D:\Projects`, `target`, `cargo`, `psxrs` or `lift-image`
  count. It should have been asked first.
- **Run 37's first start** logged GPU 1's processes and threw the check's answer away. The owner's
  shadPS4 game was there. The watcher (`owner-watch.ps1`, a look every 30 s) quit the run through
  the pipe 8 s after its start, with nothing pressed, but those 8 s were on the card the owner was
  playing on. The start now goes ahead only on the check's "free", and the owner's idle launcher
  doesn't count, though a child of it does.

### Run 33: the first menu (2026-12-01, 19:14 to 19:19)

A quiet run with a window (`scripts/quiet_play.py`, no timed presses, a capture every 5 s),
with the depth clamp and the new package. **The title went past the old stop** (frame 1,902 at
19:16:30, against about 1,682) **to its full title screen** (`captures\042.png`): the logo, the
line, the shapes, a "03" badge, "PRESS ✕ TO PLAY" and the legal text. That screen has the
four draws of the old stop, so the mask has run. That it looks as on a console wasn't compared.

- **One Cross** through the control pipe (`press Cross~0.1`, at 226.1 s, frame 3,113), with
  `test_run_used 0` and `focused 0` before and after, and `input_events 1`.
- **The first menu** came straight after (`045.png` to `047.png`): "PLAY TETRIS!" and its
  welcome text, CHAPTER 1 THE PERFECT GAME (EXPLORED: 0%) selected, then TETRIS BREAKS FREE,
  TETRIS MANIA, THE NEXT PIECE and A TETRIS WORLD, with OPTIONS and PLAY GAMES at the top. On
  the left, a green Tetris animation in the style of a text screen, which fades by 047.
  Nothing more was pressed: the run stops at the first menu.
- **The end:** `quit` through the pipe at 269.5 s, sent only with `test_run_used 0`. The shell
  closed, and no psxrs or lift-image process was left. `quiet_play.py` said "LEFT RUNNING", and
  that is only because the player stopped answering while it quit. `run.log` has one input, the
  Cross, and no other command but `status` and `quit`. The window took no focus.
- The logs have no stop, refusal or fault. The title bar's 9.9 to 12 FPS isn't a measurement:
  other builds may have run beside it.

### The depth clamp (replaces the first rule for depths from -1 to 1, below)

`VK_EXT_depth_clamp_control` clamps depth to a range of its own, which is ZMIN and ZMAX
(`0xb4` and `0xb5`, required to be 0 and 1), as on the console. **The rule** (`gfx10/range.rs`):
a range of exactly -1 to 1 from a clip space of -w to w, on a surface with HTILE, with any
compare and with or without a depth write. Both extensions must be on. It never uses the
viewport's clamp instead. A program that reads or exports depth still stops by name, and so do
all the clipping bits, depth bias and the bit that turns the clamp off (`0x3`, bit 16; rps5e
`state.rs:1073`). `Raster::depth_clamp` holds the range's bits. It is `None` for every PS4 draw,
every ordinary 0 to 1 draw and every clear, and their pipelines get nothing more.

**What Vulkan says** (Khronos v1.4.309; `vulkan_core.h` header version 309, sha256
`39f358bb...7b4c`). ash 0.38.0 doesn't have the extension, so `platform/depth_clamp.rs` has
its structures, and tests check their layouts.

- "Depth Clamping and Range Adjustment" (`fragops.adoc`): the range of one's own replaces the
  viewport's, and the comparison and the depth write both use the clamped depth.
- "Primitive Clipping" (`vertexpostproc.adoc`): the near limit is -w with `negativeOneToOne`, and
  `depthClipEnable` alone controls clipping when its structure is there. Issue 3 of the
  extension says to use `VK_EXT_depth_clip_enable` for that.
- The values it takes: VUIDs 00999, 09648 and 09649 of `VkDepthClampRangeEXT`, and 09646 of the
  pipeline's structure.
- **`depth_clamp_zero_one` doesn't do this:** with a float depth format and the unrestricted
  range on, it leaves z as it is.
- **Equal depths in two different draws aren't promised** ("Invariance Rules"): rule 4 is about
  the same pipeline, and rule 2 only says that write masks have no side effects. With the same z
  at every corner and w = 1, as here, there is nothing to interpolate. A device test checks
  this sequence exactly. Sloped depths stay open, as below.

**Why every depth on such a surface is from 0 to 1** (the lead's review), and the code for it:

1. **A device without the clamp:** `range` (`gfx10/range.rs`) refuses the draw without both
   extensions, and `create` (`platform/render/pipeline.rs`) refuses any draw with its own clamp.
   **That is a narrower path on such a device than before:** every draw from -1 to 1 stops
   there, also the less-or-equal tests without a write that the first rule allowed.
2. **An ordinary draw whose depths are outside 0 to 1:** `range` refuses it if it tests or
   writes depth. Inside 0 to 1, also reversed, it is clamped to its own range. Only a draw with
   no depth surface has its range clamped, and that draw writes no depth.
3. **Clears:** `depth` (`gfx10/depth.rs`) refuses a value outside 0 to 1, and NaN.
4. **What was there before:** a depth image is never filled from guest memory. `check`
   (`gfx10/build.rs`) refuses a test on a target that nothing was drawn into.
   `Rendered::check` (`model/gfx10/surfaces.rs`) refuses another layout, HTILE's address
   included, and an overlap. **`Cleared::check` (`gfx10/htile.rs`) needs a full clear,** counted
   in samples over the whole surface. That is why HTILE is still needed. A new image is cleared
   only inside its first draw's render area (`platform/render/record.rs`), which is the smaller
   of its colour and depth targets. The rest could hold anything, also NaN. An ordinary test
   on a surface without HTILE could already read that (from the code, and not tested). It is
   ledger item G19, and W-BATCH will fix it. No rule here relies on those zeros.
5. **NaN stays open, for the old rule and the new one.** After a full clear, the old rule
   refused a test of depths below 0 once something else had written depth. **The new one allows
   that: a test after a depth write or a partial clear, also one by a rectangle with NaN as its
   z.** On physical device 1, that clear left the earlier value (0.25). Another device may not.

So `htile.rs` no longer records which draws wrote depth (`drawn`, `writes` and `check_depths`).
They only kept depths outside 0 to 1 away, and the clamp does that for every draw. **The full
clear, same submit and unchanged HTILE checks didn't change.** Their gaps are below.

**HTILE after a depth write.** A console's HTILE would change, and psxrs never writes guest
HTILE. Its copy in memory stays the same, so the check passes. Later tests in the same submit
use the device's image, which has the new depth. Anything that reads HTILE from memory would
see old bytes:

| Reader | What happens |
|---|---|
| Dispatch, DMA and copy packets | not built: stop by name |
| Textures, buffers, tables and programs | refused (`services/gfx10/checked.rs`) |
| Waits and other commands that use memory | refused (`check_memory`) |
| A flip of that memory | refused (`check_display`) |
| A test in a later submit | refused (the same-submit rule) |
| Another way to submit | only `sceAgcDriverSubmitDcb` reaches the queue. `sceAgcDriverAgrSubmitDcb` stops by name |
| A buffer over a target that is new in the same draw | can't change a later test, which needs a full clear first |
| **The game's own CPU reads** | **open** |

A new packet must use the checked memory too (`checked.rs` says so).

**Device tests** (GPU 1): `gfx10_depth_clamp` has every compare, with and without a depth write,
at nine z values. It compares every pixel's colour, and its stored depth with a second draw that
passes only where the depth is exactly the expected one. `draws_that_differ_only_in_their_depth_
clamp_have_their_own_pipelines` draws in both orders, with the pipelines kept, and
`each_state_has_a_key_of_its_own` has three such cases, one with the other sign of zero. With
the clamp off in a scratch copy, the first two fail. **The mask sequence passes without the
clamp too:** its draws have the same z, so it checks the sequence and not the clamp. Its
texture, left edges and z values are made up. Its depth controls, blends and mask are the
title's.

**The run of the whole suite on `f0a11ef`** (which still allowed a surface without HTILE, so it
isn't the final tree) had 320 passed, none failed, with validation, and only `04441`. Its tests
ran from 18:30:36 to 18:35:23. **W-BATCH's run used GPU 1 at the same time** (from 18:27:39, and
stopped by about 18:35:08 at the latest). Seen together at 18:30:41: W-BATCH's `gfx10_formats`
and this suite's `gpu`. The tests compare results, not time, and no time of it is used. One
look at GPU 1 can miss a run between its programs. So two looks, 30 s apart, come straight
before each run, and the order the lead gives is the real protection.

**Open:** rounding of sloped depths (at most 3.6e-8 here, which isn't a bound), values next to
0, NaN, other devices, and what a console shows, also sRGB or unorm.

### A pixel program that a draw without colour leaves out

> **Superseded (2026-12-06, W-GTA6 picture, lead's decision).** With no colour written and none
> of `PIXEL_RUNS` (`0x207c7`: kill, depth/stencil/coverage export, exec-on-noop) in
> `DB_SHADER_CONTROL`, the hardware never launches the pixel wave, so the program is left out
> whatever its code does: skipping it is the console's behaviour, not an approximation
> (AnyPS5 `State.cpp:3071-3083` `PixelProgramSkipped`, rps5e `pipeline/provider.rs:6312`). The
> lane proof below (`code::effect`'s lane cases, `unfollowed`, `Masks`,
> `only_exports_colour`, `tests/lanes.rs`) is removed; `tests/without_colour.rs` covers the
> rule. It was too strict for GTA VI's `0f67c104` (loops, `s_wqm_b64`, control `0x10`). The
> text below is the history.

Draw 1 above writes depth with target mask 0, and its pixel program uses `s_wqm_b64`. Its lanes
can decide which pixels are drawn, so such a program is left out only if it can't clear any
(`stage.rs`, `code.rs`). If `code::effect` can't tell, the translation decides, and **only if all
of this holds** (`67c4f2f`, `3b6c83c`):

- `DB_SHADER_CONTROL` is exactly `0x10`, and `0x1c4` is 0. The translation only exports colour.
- **The instructions themselves prove EXEC at each export** (`Masks`): `s_mov_b64 vcc, exec` comes
  first, nothing else writes either half of VCC, and EXEC is only written by
  `s_wqm_b64 exec, exec`, once it is saved, and by `s_mov_b64 exec, vcc`. Every export has the
  valid-mask bit, and there is at least one. The translation's own lanes don't cover helper
  lanes, so they aren't relied on.
- There is no jump and no `v_readfirstlane_b32`. The loaded-value fix that the second needs
  (`bc6c5c6`) is on main now. **The refusal stays** until the merged rule has been checked
  against this check. Any other lane rule that W-SHADERS reports as wrong is refused the same
  way.

W-SHADERS read this `code.rs` and found `Masks` and `unfollowed` enough for the `s_wqm` gap. It
didn't check the rest. The real 116 bytes of `449c9551` are left out, with made-up registers, a
made-up texture and a depth clear. The draw log still says "no pixel program" for such a draw;
saying "bound and left out" is for later. **Open:** the derivatives of helper lanes. Nothing
that uses a sampled value is taken as proven. Of the flush events, AnyPS5 calls 7, 15 and 16
partial flushes, and gives 7 and 15 the packets `0x407` and `0x40f`
(`libSceAgc/tests/Commands.cpp:1344-1354`). The line for event 16's packet wasn't seen, so
**which stages 15 and 16 flush is unproven.**

### The new package, with the fixed float compares

The old packages hold the lifter fault that `3d6d142` and `300c771` fix: the compiler could
change a compare's flags before they were read. **Anything odd in the runs above may come from
it, and nothing here shows that it does.** `target\tetris-fixed` was built from main `8d8f6a2`.
Its image is `90ef55dc...bd598`, its manifest `7b548a63...aab3`, `PROTOCOL` 1 and `CODE` 2. All
155 units were compiled again, with no unlifted target, and `E:` was there in all 67 samples.
Compared with W-REBUILD's last rebuild, all 155 generated C files, both modules, and the
imports, exports, functions and instructions are the same. The only changes in the header are
the two fixes. `runner.c` is `tetris-relinked`'s.

**The object scan:** in the old package, 5 compares in 3 functions have the fault
(`f_140124a40` three times, `f_140242b50` and `f_1400c3230`), and in the new one none has.

**Why the new objects have fewer compares in their code** (found before run 32). In the game's
own functions, the old ones have 4,861 compares and 324 calls of the helper (5,185), and the new
ones 3,552 and 1,593 (5,145). A call to another function shows only as a relocation in an
unlinked object. So 1,269 of the 1,309 missing compares became calls. **The other 40, in 39
functions of 16 units, are the compiler's tail merging:** each of those functions has the same
number of compares and calls in the optimised IR with both headers, and with
`-enable-tail-merge=0` the new header has all 40 again.

- **Each way into a call:** for all 39 functions, the sets of arguments on every way into a call
  are the same with merging on and off. In 38, the ways into each merged call bring
  different ones, such as (3, 2) and (3, 1) in `f_140587500`. `f_1400dad70`'s two had the same
  arguments (25 calls became 24), so that comparison says nothing there. One of its calls has
  two ways in, and both reach all its argument setup. That it is the merged one wasn't shown.
- **Nothing was removed as unreachable:** with a `volatile` marker of its own before and after
  each use, all 5,178 uses in the 84 units are still there, with each header. The markers
  change the optimising, and may stop the compiler from working back from something undefined,
  so they don't prove it for the build without them.
- **Against the C, the same with both headers:** 14 functions have 24 fewer. In the two that were
  traced (`f_1402438d0` and `f_140243b00`), `SimplifyCFGPass` hoists the same use from both
  sides of a branch. Seven have 31 more. 30 of them are the C's ordinary float compares, and
  the last, in `f_1409fd4d0`, is a copy that is already in the IR. Which pass made it isn't
  known.
- **The 97 synthetic functions** (638 uses; `translator/tests/compare_flags`) have 635 compares
  and 3 calls with the old helper, and 626 and 12 with the new one. All 97 are right on the
  CPU with the new helper, and 44 are wrong with the old one. **No function of the title was
  run against its original code.** The check of the ways in compares the registers and the
  constants set for each call, and doesn't follow memory, computed values or the flags after
  the call.
- **The lead records this as "explained, with limits"**, and not as proven for every function.
  It is enough for run 32.
- **A possible speed item, not measured:** more uses are now calls. The old objects keep 31
  copies of the helper, and the new ones 50. Forcing the helper to be inlined (a scratch header
  and three units) made all 689 uses compares, with no call and no fault. Neptunia's copies and
  calls weren't counted.

### Stops, and the thread's own number

A call of a function that isn't registered never returns success, with or without
`PSXRS_X5_CONTINUE=1`: the registry returns an error, the runner faults, the child is ended, and
the log says "lift guest stopped at". The shortcut in `self_id.rs` answers only `libkernel`'s
`scePthreadSelf`.

### What each draw reads from guest memory (for W-READS)

**The PS5 path reads each draw's inputs in full, the same way as the PS4's:**

- Each buffer that the program reads dwords from, whole (`Sources::buffer`), and each texture in
  memory, whole (`Sources::in_memory`, `gfx10/resources.rs`). The device keeps the texture's
  image, and compares all its bytes on every use.
- The draw's own indices, and not the whole index buffer (`resources::indices`).
- **More than that, on every draw:** the program's code (`code::read`), read piece by piece.
  And for every test on a surface with HTILE, all of its HTILE (`Cleared::check`).

Everything that the draw reads goes through the checked memory, except HTILE's own comparison.
A design that remembers what was read must keep that check, the order of the HTILE reads, and
the rule that every test compares all of HTILE. No time was measured here.

### Runs 24 and 25 (headless, `tetris-relinked`, tool `a6-17343C4B`, GPU 1)

Run 24 saved nothing. Run 25 saved submits 30 to 33 with run 24's addresses, and its own stop
report has the same ones. Both ended by themselves (47 s and 20 s) with no process left, no
fault, refusal or `lift transfer stopped` line, and the package unchanged.

| | Run 24 | Run 25 | Run 23 (`tetris-lift-2`) |
|---|---|---|---|
| `manuals` opened | 7.1 s | 1.7 s | 2.4 s |
| `_read`, first 10 s (main thread) | 2,025 calls, 7,216 ms | 3,899 calls, 330 ms | 3,332 calls, 346 ms |
| Imports, first 10 s | 35,048 | 51,763 | 51,160 |
| Submits / finished / draws / flips / labels | 34 / 33 / 509 / 33 / 33 | the same | 41 / 40 / 614 / 40 / 40 |

**Run 24's slower loading fits the file cache:** the same files took 0.08 ms a call in run 25.
Both stop in submit 33 (counted from 0). The first frame's draws weren't logged one by one, so
their addresses weren't compared. The 8 saved flips of run 25 have one hash, and none was
looked at.

### Run 26 (headless, `tetris-relinked`, tool `a6-A868025D` with every change of A6)

**It gets past A5's stop, and stops at another check of the same draw** (word 1395): "a depth
test with depths from -1 to 1". 33 submits, 32 finished, 494 draws, 32 flips and labels, and
**`htile_tests` 0**. The draw's viewport is checked before its HTILE, so neither the HTILE
check nor the textures have been used by the title yet. No frame was saved: the first to
save was flip 33, and the last flip was 31. The run ended by itself after 21 s, with no fault,
no process left and the package unchanged. A game build ran beside it, so no speed is
reported. All of `gpu`'s tests pass on `88a461f` with validation on (171 passed, 42 test
programs). No test said that it was skipped, but the ones that need PS4 titles' files can
return without saying so.

**Why it stops.** The title clips depth from -w to w (clip control bit 19 is off), with a
z scale of 1 and an offset of 0. So its window depth is z/w, from -1 to 1, and the console
clamps it to 0 to 1 (registers `0xb4` and `0xb5`, required here). Both references make the
same range (AnyPS5 `State.cpp:2042`, and rps5e passes it on, `state.rs:994`). Vulkan takes a
viewport's range outside 0 to 1 only with `VK_EXT_depth_range_unrestricted`. Physical device
1 has it. It is now on, and the next section is the rule that uses it.

### Depths from -1 to 1: the first rule (runs 27 to 31 used it; the depth clamp above replaces it)

**This section is as it was before run 27,** and the depth clamp's section says what holds now.

**The rule** (`gfx10/range.rs`). The viewport's range goes to the device as it is only when it
is exactly -1 to 1 from a clip space of -w to w, the test is less or equal, depth isn't
written, and the surface has HTILE. That is narrower than the proposal. Any other range outside
0 to 1 stops by name. The stored depths are from 0 to 1, so a depth below 0 passes, clamped to
0 or not.

1. **Clipping.** The program's position reaches Vulkan unchanged (`interface.rs:109`, with no
   rewrite). `depth_clip_control` makes clip space -w to w when bit 19 of `PA_CL_CLIP_CNTL`
   (`0x204`) is off. The pipeline always clamps depth, and sets clipping apart from that with
   `VK_EXT_depth_clip_enable`: **it is on for every gfx10 draw.** It is on for this draw on the
   console too: its register is 0. Bit 16 turns clipping off (rps5e `state.rs:855,899`, AnyPS5
   `State.cpp:329`), and 26 and 27 turn it off at the near and far planes (rps5e `:1059`,
   AnyPS5 `:328`). Any bit but 19 stops by name, and so do other values than 0 and 1 in the
   clamp registers (`0xb4`, `0xb5`) and any change to `DB_RENDER_OVERRIDE` (`0x3`), whose bit
   16 turns the clamp off (rps5e `:1073`).
2. **The window depth is z/w:** `(max - min) / 2 * z/w + (max + min) / 2`, where 1 and 0 add no
   rounding. Other ranges would round, so they aren't allowed. **Rounding** is below.
3. **The stored range is enforced.** Clears outside 0 to 1, or to NaN, stop by name. Vulkan
   doesn't say what its clamp makes of NaN, so any draw that writes depth, or a clear that
   isn't full, is recorded before it is drawn (`htile.rs`). This test then stops by name
   until the next full clear. Full clears are only known with HTILE, so it needs HTILE. A draw
   whose program exports depth stops by name (the decoder has no such export, and `0x1c4`
   and `0x203` must say there is none), and so does one whose program reads its depth (bit 10
   of `0x1b3`). So do depth bias (bits 11 to 13 of `0x205`) and its values (`0x2e0` was tested).
4. **The PS4:** its viewport code isn't changed, and it clamps to 0 to 1. A test checks that
   with the extension on. W-BATCH has been told to pass a viewport's depths on unchanged.
5. **Without the extension** it stops by name, which is tested with the flag off. The flag comes
   from the device's extension list, and the extension, which has no feature, is turned on
   exactly when it is set. If the list can't be read, the extension counts as unsupported and
   one line in the log has the error (the lead's decision: PS4 titles don't need it). Device
   creation reads the list for nothing else. A test gives the function that decides a real
   Vulkan error. The flag reaches a draw through `services/gfx10/device.rs`. The only files
   changed outside this wave's are `context.rs` and `device_features.rs`, which the lead
   approved, and the new `platform/tests/device_features.rs`, which tests the second.

**Device tests** (`gfx10_depth_range`, 6, and `gfx10_ps4_depth_range`, 1). On tree `ee9b129`,
with the validation layer (this commit differs from that tree only in this file and in what
happens when the list of extensions can't be read, with its test): they,
`gfx10_htile`, `gfx10_htile_points` and `gfx10_textured` pass, 24 tests with the shared modules'
own, none skipped. The only message ID is `04441`. A game build ran beside them. The tests
compare every pixel, except the sloped rounding test, which measures chosen ones:

- **Both planes are cut exactly.** The triangles cross both, with z/w from -2 to 2, four pairs
  of w (one is 5 to 0.5), both directions and three stored depths. The nearest pixel centres
  are 1/32 of a depth unit apart, half of that on each side of a plane. Whole triangles
  are kept at exactly -1 and 1, and not at the next value outside.
- **With clipping off** (a scratch copy of that tree, where only `depth_clip_enable` is
  `false`), exactly those two tests fail, the first at pixel 0, outside the near plane.
- **On the old code** (a scratch copy of `88a461f` with the new tests), all six fail with the
  stop of run 26. They were run without validation, as was the copy with clipping off.
- **A clear with NaN as its z** didn't count as full on this device, so the test after it
  stopped. That doesn't show what another device does.

**Rounding, measured on physical device 1 only:**

- With the same z/w at every corner and w of 0.5, 1 or 4, the depth is exactly z/w for the 6
  stored depths tried (1e-6 to just under 1). The same value passes, and the next one up doesn't.
- With slopes, 4 pixels were measured in each of 3 cases. From -1 to 1, with w of 1, or of 1
  and 3, they were exact. From 0.1 to 0.9, with w from 5 to 0.5, they were up to 3.6e-8 from the
  exact value. That includes rounding of the corners' own z. **It is not a bound.**

**Open:**

- **A sloped depth that is nearly equal to the stored one can pass on one and fail on the
  other.** No console was measured. The values next to 0 weren't either: a device may make
  those 0. This draw's surface was cleared to 1.0 in submit 33. Its constants (run 25's dump),
  read in the same row order as draw 15's, give z as it is and w = 1. **Its vertices weren't
  saved, so their z isn't known.** The draw log of the next run has their buffers. If every z
  is the same and not next to 1.0, rounding can't change a result. If not, it stays open.
- What the console does with NaN as a vertex's z in the test.
- For later: `VK_EXT_depth_clamp_control`, which physical device 1 also has, could clamp to
  ZMIN and ZMAX as the console does, so the other cases might not need to stop. Not looked into.

### What the dump shows

**The planes are one flat frame, and no picture.** All three are 0 in submits 30 to 32. In
submit 33, the one that stops, plane 0 is 16 in 1280 x 720 pixels and the other two are 128 in
640 x 360. The rest of each row is 0. So the title wrote them after submit 32 was saved and
before submit 33 was. 16, 128 and 128 is black in limited-range YUV. That and the size fit
`digital_eclipse.webm`, but **don't prove that it is a movie.** Only one submit has data, so
nothing about motion is shown. In colour (both orders of planes 1 and 2, BT.601 and BT.709,
limited and full range), the area is (0, 0, 0) or (16, 16, 16). A flat frame can't show which
is right. The pictures are in `target\tetris-run\run25-look`.

**The row pitches are 1,536, 768 and 768 bytes.** The data's edges give them (their multiples
fit too). The title's own allocator agrees. Its mark (fifteen `af` bytes, then `f0`) is at the
end of each plane, `0x10e000`, `0x43800` and `0x43800` bytes after its start: the padded pitch
times 720, 360 and 360.

**The HTILE's size fits the title's allocation.** The same mark is at `0x8889d8000`, where the
computed range ends. Just before the range starts is the number `0xa0026`. If its low bits are
flags, that is a block of `0xa0000` + `0x20` bytes. That doesn't prove the hardware's layout or
alignment. All of the range is 0 in all four submits. With 64 KiB on each side, none of
it changed.

**What the packets show.** The four saved submits have no dispatch, DMA, copy, fill or
`WRITE_DATA` packet. The rest was checked in submit 33 only. There, only the tables of draw 2
(word `0xa2`: render control 3, clear depth 1.0) and of the test (word `0x573`) name this
HTILE. Between those two there are only state changes and draws. The only wait is at word 2, before any draw. The flush, the
cache acquires, the flip and the release come after the test. **Not known:** anything before
submit 30, or between the dumps; what made the HTILE 0; and whether CPU code ever clears it. One
search of the generated code looked for the size rule's rounding (`0x3ff`, `0x1ff`) where the
frame loop's functions are (`chunk_00010.c`). It found six lines, all other uses. So where the
size comes from isn't known, **and the search doesn't show that no CPU code clears the HTILE.** Of the AGC functions that the game's code is known to
reach (a lower bound), none is a dispatch or DMA.

### Known so far

- **The pixel program** `b34eec4f` was looked up again, with `E:` checked before and after. Of
  45 files (`.shader`, `.ags` and `eboot.bin`), only `video.shader` has it (footer at `0x9024`,
  `0xbc` bytes of code). That doesn't show that the draw plays a movie.
- **What keeps a frame's memory from being reused too early** (generated code, not seen in a
  run): frame start (`0x1400b1eb0`, `chunk_00009.c:6657`) picks a 32-byte slot by the frame
  index (`+0xd4b50`) and loops until that slot's label is 2, then stores 0. **That covers
  memory used once per frame slot. It doesn't show that the planes are used that way.** Their
  addresses were the same in runs 22 and 23, so they may be one set that another thread fills.
  Here a draw has finished when its submit returns, so a plane is only read during that call. A
  console's GPU may read it later. **What keeps a plane from changing while it is read is not
  known.** The code that writes the planes wasn't traced.
- **Saved but not looked at:** run 25's constants, V# table, attribute words and indices. The
  vertices weren't saved.

### Built

- **The dump** (`51e5d21`): a range that can't be read gets a `.unreadable` file with the error,
  and the run goes on. A range may be up to `0x200000` bytes, so it can hold a whole plane. For
  the HTILE, also save at least 64 KiB on each side of its `0xa0000` bytes.
- **Linear textures from memory:** 2D, one level, one layer, formats 1 (R8 unorm) and 56. R8
  takes only the selects R, 0 and 1. A row is padded to 256 bytes, and word 4 must be 0. Both
  references say so (rps5e `tiling_layout.rs:143-168`, AnyPS5 `TextureTiling.cpp:26-28,
  166-200`), and the title's data fits it (above). The PS4's texture code reads them as its
  general linear mode, which has the same rows, and its cache compares all the bytes on each
  use. Its address-only match with targets isn't used. A write during a read isn't detected.
- **Overlaps:** a texture uses a target's image only if it is exactly that colour target. Any
  other overlap with a target, its stencil or its HTILE stops by name, also when the target is
  new in the same draw. HTILE's range is 32 KiB for each 1024 x 512 texels. It's now among the
  ranges that the queue and draws may not use.

### Depth tests on a surface with HTILE: a read-only check

Status: on main, with the same-submit rule below, and its device tests pass. Run 25's dump
doesn't contradict it, and the lead accepted that. **No title's draw has reached it yet:** run
26 had it, and stopped before it.

**psxrs never writes guest HTILE** (the lead's decision). An earlier draft stored the expanded
word (`0xfffc000f`) after a full clear, and was removed before any run. Both references have
the same size rule, but no alignment rule was found in either for a surface without samples.
Even a range that fits the size wouldn't show that a write is safe.

The host's depth image answers a test only while all of this holds (`gfx10/htile.rs`):

- One of our draws cleared the whole surface: one rectangle, and an exact count of the samples
  that it passed equals the surface's texels. A clear of one plane alone is refused.
- **The clear is in the same submit, with no point between it and the test where the CPU could
  act on what the GPU did.** The queue counts those points (`Gfx10Queue::points`): the start of
  each submit, and each command that does something outside the GPU (a write, release, wait,
  safe wait or flip, even one that writes nothing or is already met). Any new command is one,
  unless it is added to the two that aren't: fillers, and the flushes and acquires that are
  already done when they are reached. HTILE's zeros are what a CPU clear would write, so
  comparing the bytes alone couldn't see one. In submit 33, nothing between the clear and the
  test is such a point. If a later submit stops because of this rule, it stays, and the lead
  decides.
- Every depth since then is from our own draws, with the same layout.
- No packet wrote the depth, stencil or HTILE memory. Every write or release there is refused,
  even of the same bytes. DMA, fills and compute aren't built, so they stop by name.
- HTILE holds what it did at that clear. It is read before and after the clear, and the two
  must be the same. **Every test compares all of it:** another guest thread could write at any
  time, so it can't be shown that fewer checks are enough.

What HTILE says is never taken as a clear. A test is refused if stencil is kept in HTILE. The
size, 32 KiB for each 1024 x 512 texels, is `reference-matched` (rps5e `backend.rs:608`, AnyPS5
`DepthSurface.cpp:5019`). A wrong size would weaken the check, and can't damage memory.
`PSXRS_GFX10_COUNTS` has `htile_tests`, the number of these tests. **If a picture is wrong and
it isn't 0, look here first.**

**Open gaps. The comparison finds changes, and never shows that there were none:**

1. **A CPU write of the bytes that HTILE already holds isn't seen,** if it comes between the
   clear and the test and waits for nothing from the GPU. If a title clears a surface that
   way, an old depth image is used where the console might have a cleared one. The GPU and the
   CPU would be racing there, so what a console would do isn't known. **This title's HTILE is
   all 0, which is what such a clear would write.** Whether its code does that wasn't
   traced. **The lead accepts this** only while every change that is seen stops the run, and
   only with the same-submit rule. rps5e has the
   same gap: where it decides whether HTILE clears a surface (`backend.rs:1525`,
   `htile_slice_cleared`), it uses only fills and compute stores that it recorded
   (`backend.rs:2258, 2482, 2825`). No check of CPU writes to HTILE was found there. That is
   from reading and searching, not from every path.
2. **CPU writes to the depth and stencil planes aren't checked,** because of the cost. Reading
   and comparing made-up data of a 4K surface's size (CPU only, Below Normal, with the machine
   at 63% load): **9.0 ms (median; 11.5 ms at the 90th percentile) for the two planes
   (42.3 MB)**, and **0.05 ms for HTILE**. The test read its own memory with
   `ReadProcessMemory`. A guest's may cost more, and recording the planes at each clear adds
   more. The references track writes to the planes' pages, and don't compare their bytes in
   the code read (rps5e `images/mod.rs:294`, AnyPS5 `DepthSurface.cpp:1099`, for stencil).
   **The same here would be write tracking in the runner. That needs a relink, so it isn't
   part of this slice** (the lead).
3. **A CPU write after a test's comparison, and before its draw has finished, isn't seen by
   that test.** Only the next one can find it, if its bytes still differ then. Whether the
   title's own synchronisation rules this out isn't known.

### `lift-run` could leave its game running (fixed, `dff9cae`)

**This was a problem in psxrs, not only for test scripts.** A lifted guest goes on when its
input closes: the runner's reader thread just returns. When `lift-run` was ended, `lift-image`
kept running. Only `play` put its children in a job, and now `lift-run` uses the same one.
`build/tests/lift_child_end.rs` runs the real `lift-run` with a guest that also goes on when
its input closes. On the old code it fails: "the guest outlived lift-run". It also ends the
guest by PID, and `lift-run` then ends with code 1. Packages linked before this have an older
`psxrs-lift-run.exe`, which isn't fixed.

### Headless runs

`lift-run <package> --test-run <new full-path folder>` with `PSXRS_X5_CONTINUE=1` draws on the
device without a window, opens no controllers or audio device, and keeps its files in that
folder (`QUIET.md`). It must be started with `CREATE_NO_WINDOW`, and stderr must have its lines,
the silent one among them, when the guest is seen. The title's pad **isn't connected**, which
may change what it does.

**The order was tried on a stand-in package**, whose guest goes on when its input ends and draws
nothing: the script ended the guest first, and `lift-run` then stopped by itself with code 1.
Both had exited and no child was left. It did the same when the run's time was up and when a
required line was missing while the guest ran. A tool from before `--test-run` refused
(exit 2) and started no guest. The script also hashes the package's image and manifest before
and after the run, and refuses another image. Runs 24 and 25 used it, and both ended by
themselves.

**The dump-only tool of runs 24 and 25** is `target\tetris-tools\a6-17343C4B`, built from
`673149c`, with neither the textures nor the HTILE check. With the new package's own `link`
record, it started a stand-in. With protocol 2 in that record, it refused by name.

### The missing stop panel (a likely cause, from the code)

The panel is drawn with GDI on the window that the Vulkan swapchain presents to. The swapchain
stays after the stop, because the player keeps the run's host. **Its last frame most likely
covers the panel.** The swapchain is made at the first present, which fits run 21 (no flip, a
panel) and run 23 (40 flips, no panel). PS4 runs use the same code, so they should have the
same problem. No window was tested and nothing was changed. Releasing the swapchain may not be
enough, because Windows may keep GDI off a window that has had a flip-model swapchain. The
options, for the owner of `crates/front`:

1. Present the panel through the swapchain.
2. Give the video its own child window.
3. Draw the panel into memory with GDI, and present that through the swapchain as a surface.

### What the next slice needs

**This list is from before run 27, and all of it is done except as the sections above say.** Now:

1. Run 32 is done (above).
2. Run 33 is done (above). The next stop is past the first menu, and the wave stops there.
   Later: check the merged `v_readfirstlane_b32` rule (`bc6c5c6`) against the lane check
   before the refusal is lifted. What follows was the plan for run 33:
3. Run 33 (approved, on the host `a6-AC005CFA`, built from `7d60f6a`), quiet and with a window,
   with the clamp and the new package: past the old stop, with
   the title's logo fully in. Press Cross once, read `status` straight away, and look at what is
   shown before pressing anything else.

The old list:

1. `gpu`'s whole device suite with the depth range rule, with validation on. No message ID but
   `04441` may appear.
2. Run the title headless again, as run 26, and save frames from flip 0 at wide intervals, or
   from flip 20. Look up the z of the new draw's vertices in its draw log. **The first new frame is expected to be plain
   black,** so a black picture shows neither success nor failure. Show from the draw log that
   the new draw ran, and how many `htile_tests` there were, and that flips go on. Save frames
   from after the first new draw, at intervals (`PSXRS_X6_FRAME_DUMP_FLIPS`). Its submit was
   the 33rd in run 26, the 34th in run 24 and the 41st in run 23, so start well before that. If it
   stops at a dispatch, the lead gets the program's hash, registers and user data.
3. If frames go on, see whether the planes change. If they stay black, find out what feeds
   them. Video often follows audio, so the silent audio's clock could matter. Don't change
   any timing for it.
4. A quiet run with a window (`scripts/quiet_play.py`), after a headless run shows a new frame.
   First find out what size a captured frame of this title is. Until the first frame, a
   capture is the player's own 1280 x 720 page.

## W-AGC: A5, the first frame's draws (started 2026-12-01, 12:01)

### Plan

Base `6adfded`, branch `wave-a5`. The package is `target\tetris-lift-2`, unchanged.

1. **State to draw request** (`gpu/src/services/renderer/gfx10/`): targets, depth, fixed state,
   programs and user data. A context register that differs from its cleared value and is not in
   the list of known ones (`constants/gfx10_draw.rs`) stops the draw by name, with its value.
   A register without a settled value stops the draw only where the draw's own state reads it.
2. **Rectangle lists** (primitive type 7): a geometry stage makes the fourth corner from the
   program's own three, not a fourth run of the program.
3. **Draws with no colour output:** the pixel program is left out only if its decoded
   instructions could change nothing here. Anything else stops by name.
4. **Targets** (`gpu/src/services/gfx10/`): each has a memory range and a layout. The same
   address with another layout, ranges that partly overlap, and any read or write of that
   memory by the queue stop by name.
5. **Flips:** a new `GraphicsHost` call shows what was rendered, before any memory is looked
   at. Its default is an error, so a host that doesn't have it can't show old memory.
6. **Draws 1 to 14 need R3** (their vertex program exports a layer). Draw 15 needs it too.

Expected files: those above; `gpu/src/services/{gfx10,host}.rs`, `renderer/request.rs`,
`platform/context.rs` and `platform/render/`, where the pixel program becomes optional and a
geometry program can be added (the PS4's draws always have the first and never the second);
`os/src/graphics_host.rs`, `video_out_flip.rs` and `ps5_hle/shown_buffers.rs`; two lines of
wiring in `build/src/cli/lift_run`; tests.

Disproved if a draw needs a value the references disagree on, or a target's bytes.

### Runs

The package is `target\tetris-lift-2` in all three. The host tool is the only change. GPU 1.

| Run | Tool | Result |
|---|---|---|
| 21 (42 s) | `0B9F3546` (the source of `e66fac5`) | draws 1 to 14 ran. Stopped at draw 15 (word 1389): its vertex loads had no shapes. No flip |
| 22 (38 s) | `0D40DD7A` (`00382d3`) | draw 15 ran and frames were flipped. 659 draw-log lines = 43 x 15 + 14: the 43 whole frames are **worked out from the draws**. The draws into the display buffers, 30, 29 and 28, were counted. The window is **plain black**: 5 captures with one hash, and 8 saved flips with one hash. Stopped at word 1395, below |
| **23** (38 s) | `95E406ED` (`4e6890f`, main merged) | **from the queue's own counters: 41 submits, 40 finished, 614 draws, 40 flips and 40 labels** (40 x 15 + 14 draws; the draw log also has 614: 327 with a colour target and 287 without). The same stop, in the 41st submit. In run 22 it was the 44th, worked out from the draws, so it isn't at a fixed submit. The window is **plain black** (4 captures, 2 of them looked at, and 8 saved flips with one hash). The two looked at differ only in the title |

**The frame loop goes on until the stop:** 40 flips and 40 labels. **Rendered flips count as
shown:** run 23's title read 3.0, then 15.6, 11.9 and 5.8 FPS. They pass through `show()`,
which counts them. Those numbers aren't a speed measurement: the run was also writing its draw
log, its flips and a dump. The last capture, after the stop, shows black and no panel.

### Tests on the final code (`4e6890f`)

- The gate passed with 1,066 tests. The merge commit's exact tree passed on its own with 1,064.
- `PSXRS_VULKAN=1 cargo test -p gpu -j 4 -- --test-threads=1`, on GPU 1 with the validation layer
  on (also `--no-fail-fast`, the title folder and the saved submit): **145 passed, 0 failed.** The
  only message ID was `04441` (18 lines).
- R3's `gfx10_first_frame`, `gfx10_formats`, `gfx10_quad` and `gfx7_arithmetic`, and A5's
  `gfx10_frame` and `gfx10_textured`, again with their output shown: 35 passed, none skipped.
  The only message ID was `04441` (7 lines).
- Special floats: without the two assignments, on a scratch copy of the merge tree, both tests
  fail (PS4: `false`, wanted `true`. PS5: `true`, wanted `false`). In a scratch clone, `9eb24af`
  reverts by itself without a conflict. That tree builds, and its 15 `gpu` unit tests pass. The
  rest of its tests weren't run.

### What A5 built

- **State to draw request:** `gpu/src/services/renderer/gfx10/`. A context, shader or
  user-config register that differs from its cleared value and is not known stops the draw by
  name, with its value (`constants/gfx10_draw.rs` for the context).
- **Rectangle lists:** a geometry stage finds the corner (one vertex shares its x with one
  neighbour and its y with the other) and makes the fourth from all three, for the position and
  every attribute. It emits nothing if there isn't exactly one corner, or if the w values
  aren't equal and above 0. A pipeline-statistics query must then count two triangles for each
  rectangle, or the draw stops by name. The references agree on the fourth corner. They differ
  on what we refuse: AnyPS5 drops it, rps5e draws it. Infinite coordinates are not checked
  (AnyPS5 checks them).
- **Depth control `0x7007b0`:** the stencil test, depth test, depth write, bounds test and
  conditional colour are all off. Its other fields belong to tests that are off.
- **Depth clears** (render control 3): ALWAYS with a write, the viewport's depth range set to the
  clear value, and stencil REPLACE, as AnyPS5 does. rps5e clears the scissor rectangle instead.
- **Targets** are device images, found by address and layout. Any other layout, partial overlap,
  or queue access to their memory stops by name. A new target starts as zeros (the PS4 rule). A
  draw that needs its old contents, through blending or a depth test, is refused. **Not checked:
  whether a target's first draw covers all of it.** HTILE ranges aren't among the checked
  ranges.
- **Draw 15:** `shader::fetch_plan`, over the state's own tables. All three loads have stride 24,
  262,144 records, range check 0 and base 0: the position (`0x884d701e0`, format 74), the colour
  (`0x884d701f4`, 56) and the texture coordinate (`0x884d701ec`, 64). The reach comes from the
  draw's real smallest and largest index. A texture must be exactly a rendered target.
- **Flips:** `GraphicsHost::present_rendered` runs before any memory is looked at, and its
  default is an error. A rendered target always wins, also after a CPU overwrite, as on the PS4.
- **Order:** each draw waits for the device, so what the CPU can see comes after it. The lock
  order is executor, renderer, presenter. No draw holds one at a flip.
- **sRGB or unorm: reference-matched and open.** The stored values are shown as they are. rps5e
  copies them to a `B8G8R8A8_UNORM` image (`backend.rs:3156-3206`), and AnyPS5 blits unorm to
  unorm (`DisplayFormat.cpp:38-48`). Its convert path reads `R32_UINT`
  (`PresentationPass.cpp:275`), but its shader wasn't read in full. No console was measured.
- **Special floats (its own commit, `9eb24af`):** every module, PS4 and PS5, says whether the
  device keeps 32-bit NaN, infinity and -0.0. It is the only change to PS4 draws.
- **Layers:** a view of more than one layer stops by name, so `shaderOutputLayer` isn't queried.
  `gpu` has no module cache, so there is no key to extend.
- **Switches, off by default:** `PSXRS_GFX10_COUNTS` (submits, finished buffers, draws, flips and
  labels, each counted after it happened), `PSXRS_AGC_DUMP_FROM` and `PSXRS_AGC_DUMP_MEMORY`.

### What A6 needs (read, not built)

**The stop:** word 1395 of the buffer at `0x880800560`, "a depth test on a surface with HTILE at
`0x888938000`". In the report, the draw uses 6 indices of 16 bits from `0x8867902e0`, primitive
type 4. It draws to `0x886990400` (3840 x 2160, format 10, linear). Depth control is
`0x7007b2` (test on, less or equal, no write) and blend is `0x65040504` (on: source alpha, add,
one minus source alpha).

**1. HTILE.** `0x888938000` is the HTILE of the 4K depth surface `0x889260000` (stencil
`0x8889e0000`), which is draw 2's. Z info is `0xa0000183` (HTILE on), stencil info is
`0x20000181` (bit 29 keeps stencil out of it), and `DB_HTILE_SURFACE` is `0x40000`. By rps5e's
size rule it is `0xa0000` bytes. On the hardware, draw 2 would update it. Our device never
writes it. Submits 0 to 7, the ones saved in run 22, have no `WRITE_DATA`, dispatch, DMA, copy
or jump. Each has one `RELEASE_MEM`. Run 23 saved only the submit that stops (40). **Not
checked: CPU writes to it, and the submits between.**

- **rps5e** (`backend.rs:596-680, 1455-1625, 2262-2300, 2478-2500`) tests against the host image.
  Only a recorded fill or compute store over the metadata changes that. If it covers all of it and
  ZMask (bits 0-3) is 0, depth becomes `DB_DEPTH_CLEAR` at the next bind. SMem (bits 8-9) = 0
  does the same for stencil, when HTILE holds it.
- **AnyPS5** also tests against the host image, but **it looks at the HTILE in guest memory when
  a surface is bound** (`DepthSurface.cpp:3591-3648`, `storeBackClearedHtile`). It skips that
  when the memory can't be used, is known not to have changed, or was written by a copy. If
  every word says cleared, it clears the plane and stores the expanded word (`0xfffc000f` for
  depth only). It also takes fills that compute programs make (`NoteHtileDepthClear`,
  `:4732-4765`). It refuses depth copy, resummarise and decompress draws (`State.cpp:587`).
  `DecodeDepthExpandPass` (`State.cpp:2924`) was only seen in a search. The skip rules'
  helper functions and `HtileFillClears` weren't read either.
- **When a host depth image can stand in (inferred from the two, not tested):** when our own
  draws made all the depth that is tested, since the last full clear, and nothing else has
  written to the HTILE, depth or stencil memory since. HTILE then only says what the image
  already holds.
- **When it can't, so stop by name:** a CPU write, DMA, `WRITE_DATA`, fill or compute store to any
  of the three ranges; a clear that is only in HTILE; a copy, resummarise, decompress or expand
  pass; the same memory under another layout; or a first use without a full clear.
- **Two traps.** HTILE memory must be in the checked ranges. And a rule like AnyPS5's must not
  take **our never-written HTILE** for a clear. If it holds zeros (not checked), ZMask is 0, which
  reads as "cleared", after our own draws. AnyPS5 avoids that by storing the expanded word. The
  queue can see its own writes. A CPU write needs a compare of the bytes, or page tracking.

**2. The draw at that stop.** Its vertex program is `0x881001e00` (hash `3e825686`, as in draw
15). The pixel program is `0x881002400`, hash `b34eec4f`, **which is only in `video.shader`**. Its
GL source samples three textures.

- **User data:** vertex: the constants' V# (`0x885b70760`, stride 16, 4,096 records, format 77),
  the V# table `0x880bfb360`, the attribute words `0x881001de0`, then 0 and 0. Pixel: three T#s
  and one S#, 28 words. The constants' contents weren't saved in run 22.
- **T#s:** all are 2D and linear (swizzle mode 0), format 1 (rps5e: `R8_UNORM`), one level,
  selects R, 0, 0, 1, words 4, 6 and 7 = 0, word 5 = `0x00700000`. They are `0x8be7f9d00`
  (**1344 x 720**), `0x8be94b700` (**672 x 360**) and `0x8be9d2900` (**672 x 360**). The S# is
  draw 15's: clamp, bilinear.
- **Row pitch:** word 4 gives none. Both references then pad each linear row to 256 bytes (rps5e
  `tiling_layout.rs:144-168`, AnyPS5 `TextureTiling.cpp:26-28, 170-203`): **1,536 and 768
  bytes**. AnyPS5 also has a pitch from word 4 (`GuestTextureResource.cpp:303-313`). The
  addresses are `0x151a00` and `0x87200` apart. Both gaps have room for those rows, but don't
  prove them.
- **Is it a movie?** The evidence points that way, but doesn't prove it. The program, the three
  one-channel planes (one full size and two half size) and 720 rows all fit 4:2:0 video.
  `digital_eclipse.webm` is VP9, **1280 x 720**, yuv420p, about 30 frames a second, so 1,344 is
  not its picture width. Whether that is a decoder's padded row isn't known. No run has shown
  any movie file being opened. Don't call it a movie until one does.
- **Who supplies the planes:** no import does, as far as the names show. A search of the 1,578
  imports' libraries for video, audio and player names finds only `libSceVideoOut` and the two
  save-data libraries, **not AvPlayer or a video decoder**. The eboot has text matches for VP8,
  VP9, Vorbis and WebM. So a decoder in the title's own code, writing with the CPU, is likely.
  **That is inferred.**
- **Are the planes already written at the stop? Not known.** No run saved them. The T#s were
  the same in runs 22 and 23, but the constants' address wasn't (`0x885b70760`, then
  `0x884d506a0`), so read it again. To find out, A6 can run with `PSXRS_AGC_DUMP`,
  `PSXRS_AGC_DUMP_FROM=37` (it saves submits 37 to 44, counted from 0; the stop was submit 40 in
  run 23, and 43 in run 22 by the draws) and
  `PSXRS_AGC_DUMP_MEMORY=8be7f9d00:10000,8be94b700:10000,8be9d2900:10000,888938000:a0000`.
  The last range is the HTILE. The dump is taken before the buffer runs. **Memory that can't be
  read ends the run at the first saved submit.** Those bytes are the title's: never commit them.
- **The draw after it** (word `0x5ab`) samples the 4K target into display buffer 1, then come
  its flip and release.

**3. Sampling guest memory beside targets.** Today a texture must be all of a rendered target
(`gfx10/resources.rs`). To add memory:

- **Which one it is:** by range, not by address alone. An exact match with a target uses its
  image. Any other overlap with a target's range is refused, and so is one with HTILE. Anything
  else is memory, read through the check that refuses targets (`Rendered::check_memory`). The PS4
  rule looks at the address only (`renderer/bindings.rs`, `texture`), so it must not be copied.
- **Changes:** reuse `platform/render/textures.rs`. It keeps each image with the bytes it was
  made from, compares them exactly with memory on every use, and uploads again when they differ.
  That sees CPU writes without page tracking, at the cost of reading all three planes for each
  draw. It also checks the device's limits. A write **during** the read isn't detected.
- **What is new:** a linear gfx10 layout with the pitch above (the PS4 key and
  `surface.read_level` are for the PS4's layouts), format 1, the channel selects, and the read
  size of a linear plane.
- **Not seen by this:** CPU writes to a **target's** memory. The target always wins, as on the
  PS4.

A6 also needs blending on a target with known contents. It should compare what it draws with the
effect's GL source.

### Open, and not checked

- The pictures so far are plain black. The exact-pixel tests prove the draws, but no console has
  been compared.
- `VUID-VkImageViewCreateInfo-image-04441` is reported in device tests. Its wording fits the
  presenter's upload image (`present/mod.rs`, `hold`): transfer usage, but a view is made. A5
  didn't change that code or fix it.

## W-AGC: A4, the first submitted buffer (2026-12-01, 11:27 to 12:00)

**The title stops at its first draw, by name, about 24 s in: word `0x4c` of its first submit.
One submit was made and refused, and nothing has flipped.** The window shows only the player's panel ("Stopped: ... a gfx10 draw is not
executed yet"). Commits: `c0ead97` (two start-up stops) and `37225a6` (A4).

### The relink and the runs

The package is `target\tetris-lift-2`, **relinked, not rebuilt**: a tool at `e1b0e54` with only
`e520b62`'s change to `runner_transport_c.rs`. 160 of 160 units were cache hits, it took 29 s,
and `runner.c` differs from build 2's only by that fix. `psxrs_cpu.h` is the same. (sha256
`29e08def...2ee2aa`; started by a scheduled task, since deleted.)

| Run | Host tool | End |
|---|---|---|
| 14 | `ee83be6` | `scePadSetVibrationMode` after 30 s |
| 15 | `22df939` and the pad call | `sceAgcDcbAcquireMem` (bit 14) after 24 s |
| 16 | the same, and the acquire | the first submit, listed and refused |
| 17 | `c0ead97` and A4, not yet committed | the first draw |
| 18, 19, 20 | `37225a6` | the first draw, with the same 15-draw report |

**The `Cpu` crash did not happen in any of the 7 runs** (7 of the 12 runs from run 2 on had it
before). No host fault was reported. **The directory stop is gone.** Loading, compared with run 8: the host tool
and the package both changed, so what made it faster is not separated:

| | Run 8 | Run 14 | Runs 15, 18, 19, 20 |
|---|---|---|---|
| `manuals` opened | 63.1 s | 2.5 s | 2.1, 2.1, 2.6 and 2.3 s |
| Imports in the first 10 s | 5,774 | 47,567 | 51,168, 51,160, 50,787 and 51,160 |
| Imports in the next 10 s | 4,275 | 5,147 | 2,340, 2,336, 2,438 and 2,340 |
| Host tool CPU | 81.9 s | 4.5 s | 3.7, 4.3, 4.7 and 3.9 s |

The player's whole CPU time is under 5 s of a 24 to 30 s run, so the host no longer limits
loading, and it was not sampled. What the guest does from 10 to 20 s was not looked into.

### The first submit, in order (1,416 words at `0x880400540`, thread 4, caller `0x140a8058f`)

1. `CLEAR_STATE` 0; wait until safe (port 1, buffer 0).
2. 14 groups, each in a context push-and-clear (operation 3) and a pop (2): context, shader
   and user-config tables, `NUM_INSTANCES` 1, `DRAW_INDEX_AUTO` of 3 vertices. The odd groups
   also bind a pixel program and write 4 words of its data. The even ones do not bind one.
3. `EVENT_WRITE` `0x410`, and `ACQUIRE_MEM` over all memory.
4. Draw 15: context, shader and user-config tables, its user data, the index type (`0x7a`,
   `0x400`), the index base, and `DRAW_INDEX_OFFSET_2` of 6 indices.
5. **The flip** (word `0x572`: port 1, buffer 0, mode 1, argument 0).
6. `ACQUIRE_MEM` over one block, then **`RELEASE_MEM`** (word `0x580`).

`NOP` subtypes: `0x00` (126 of them, all padding), `0x06`, `0x17` and `0x1a`. There are no jumps,
`WAIT_REG_MEM`s, `WRITE_DATA`s, dispatches or markers. **No frame can flip before its draws can
run**, so only the synthetic buffers show a flip.

**The release**, by field: event `0x14`, index 5, cache control `0x200`, policy 3; destination
1 (memory), **interrupt 0**, data kind 2 (64 bits); address **`0x8810005a0`**, data **2**,
context 0.

**The title waits for that label** (read from the generated code, not seen in a run). Start-up
(`0x1400b0c..`) allocates `0x60` bytes, keeps their address at `+0xd4830` in its graphics
context, and stores 2 in each of three 32-byte slots. The frame index (`+0xd4b50`) goes 0, 1,
2, then 0. Frame end (`0xb20f0`) releases the frame's label with 2, and frame start
(`0xb1eb0`) **loops until its 64-bit label is 2, calling `0x140b60f50`(1000) each time,** then
stores 0. So a frame is reused only once its label is written. Which import that call is was
not looked up. No end-of-pipe interrupt is used. `SuspendPoint` does not write this label.

### The 15 draws

From the report, which walks the rest of a refused buffer with the executor's decoder and
state and changes nothing. A base includes its `BASE_EXT` or `HI` register. **Display buffers:
0 `0x881010000`, 1 `0x8823a0000`, 2 `0x883730000`.**

Draws 1 to 14: 3 generated vertices, primitive type 7, vertex program `0x1413f9900` (hash
`bfa1dd51`, no user data), pixel program `0x1413fa500` (`d766bdf4`, 4 user words, all 0). Both
hashes are in the eboot and in no `.ags` file. **Corrected (R3):** they are
`eboot.bin@13f1f88` (vertex) and `eboot.bin@13f2e58` (pixel), **not** the toolkit's
`vex_clear_vv` and `pix_clear_p`, as A4 guessed.

| Draw | Target | Size | Details |
|---|---|---|---|
| 1, 3 | colour `0x886990400`, `0x88faf0100` | 3840 x 2160 | 1 to 11: format 10, number type 0, order 0, swizzle mode 0 |
| 5 | colour `0x8943a0100` | 1920 x 1080 | |
| 7, 9, 11 | colour `0x8956d0100`, `0x895c40100`, `0x895df0100` | 960 x 540, 480 x 270, 240 x 135 | |
| **13** | colour **display buffer 0** | 1920 x 1080 | **order 1, swizzle mode 27** |
| 2, 4, 6, 8, 10, 12, 14 | depth and stencil (below) | as the draw before | `DB_RENDER_CONTROL` 3, depth control `0x777`, clears to depth 1.0 and stencil 0, masks all 0 |

Depth format 3, swizzle mode 24, with stencil; `DB_HTILE_SURFACE` is `0x40000`. No colour
target has DCC, CMASK, FMASK or a fast clear. Addresses, as depth / stencil / HTILE:

- 2: `0x889260000` / `0x8889e0000` / `0x888938000`
- 4: `0x8923c0000` / `0x891b40000` / `0x891a98000`
- 6: `0x894e60000` / `0x894bd0000` / `0x894b90000`
- 8: `0x8959c0000` / `0x8958f0000` / `0x8958d0000`
- 10: `0x895d30000` / `0x895ce0000` / `0x895cc8000`
- 12: `0x895e50000` / `0x895e30000` / `0x895e18000`
- 14: `0x881890000` / `0x882110000` / none (the address register is 0; draw 15 uses the same)

**Draw 15** (display buffer 0, as draw 13): 6 indices from `0x885970220`, primitive type 4,
index type register `0x400` (16 bits). Blend `0x25040504`, depth control `0x7007b0`. Programs:
vertex `0x881001500` (`3e825686`, 10 user words) and pixel `0x881001b00` (`449c9551`, 12).
Every effect found in the shader files has that vertex hash; `sprite`, `sprite_saturation`,
`bloom` and `ps_blend_overlay` have that pixel hash, so **it alone does not name the effect**.
Its descriptors, decoded by hand (fields: rps5e `pipeline/sharps.rs`; AnyPS5 agrees on the
formats and the sampler fields used here):

- **T#** (pixel words 0-7): base `0x886990400`, 3840 x 2160, 2D, linear (swizzle mode 0),
  format 56 (R8G8B8A8 unorm), channels R, G, B, A, level 0 only, no DCC. **Draw 1's target, by
  address, size, swizzle mode and format.** So this draw should sample the 4K target and write
  it to display buffer 0. This is read from the state; the program was not run.
- **S#** (words 8-11): clamp to edge on all axes, bilinear for both filters, linear between
  levels, level-of-detail range 0 to 4095 (15.996).
- **Vertex words 0-3**, read as a V#: `0x884d507a0`, stride 16, 4,096 records, format 77
  (4 x 32-bit float). Words 4-5 hold `0x8807fb340` and 6-7 `0x884ab00e0`. The dump does not hold
  that memory. **How the vertex program uses these words, and its vertex attributes, are not
  decoded.**

**A frame that only clears its targets and then copies one may be one plain colour.** Until it
is seen, A5's first picture is not called more than that. Which submit is the first to draw
something else is not known: only the first submit has been captured.

### The pixel program in the even draws

Context operations clear, save and restore **the context bank only** (rps5e
`ps5gpu/src/render/regfile.rs:276-300`; AnyPS5 `QueueState.hpp:307-321` and `ApplyContextState`
in `Pm4.cpp`). Program addresses are in the shader bank, so **an even draw inherits the
pixel program bound before it**. Its export formats, input enable and shader mask are 0, and
its target mask is 0, so it writes no colour. It is a depth and stencil clear. **Not settled: whether the
hardware runs the inherited program.** No source for that was found. **A5:** it makes no
difference here. Both references leave the program out, and its decoded code has no effect
without a colour write, as wave32 or wave64. A program that could have one stops by name.

### What A5 must handle, for this frame only

| Item | What the frame uses |
|---|---|
| Colour targets | format 10 (8:8:8:8), number type 0, uncompressed, no mips or samples: 6 linear (swizzle mode 0, order 0) and display buffer 0 (swizzle mode 27, order 1) |
| Depth | 32-bit float with stencil, swizzle mode 24, cleared through render-control bits; HTILE on all but draws 14 and 15 |
| Programs | the eboot's clear pair (above), then the pair in draw 15 (R2 and R3) |
| Draw 15 | T#, S#, its vertex inputs, 16-bit indices, and blend `0x25040504` (off: bit 30 is clear). Depth control `0x7007b0` (A5): every test and write is off |
| Flip | a PS5 buffer that has been drawn into. Today only one that holds one value in memory is shown. **Once draws run, that check must not show old memory instead of the rendered target** |
| Locks | a flip takes the renderer's and presenter's locks, so a draw must not still be holding them |

**The cleared registers the references disagree on** have no value here until they are
written. Does a draw in this frame depend on one?

| Register | Depends on it? |
|---|---|
| `0x001` (`DB_COUNT_CONTROL`) | no use seen: it controls occlusion counts, and the buffer has no query events. No table writes it |
| `0x085` to `0x08b`, odd (clip rectangle corners) | no, by rps5e's rule (`render/mod.rs:1495-1520`): the rule register `0x083` stays at its cleared `0xffff`, which is the same in both references, so every combination is drawn. No table writes it or the corners |
| `0x282` (`PA_SU_LINE_CNTL`, line width) | no: the draws are triangles or type 7, not lines. No table writes it |
| `0x1b6` (`SPI_PS_IN_CONTROL`) | the odd draws and draw 15 write it. The even ones do not. They would depend on it only if their inherited pixel program ran. **A5:** that program has no effect either way, so the value isn't needed |

**sRGB or unorm: open, and not decided here.** Draws 13 and 15 write display buffer 0 as number
type 0 (unorm), but it is registered as `0x8000000000000000`, which rps5e names sRGB. What each
reference does when such a buffer is flipped:

- **rps5e** shows every buffer through a `B8G8R8A8_UNORM` image, with 8-bit values as stored
  (`ps5gpu/src/format.rs:6-12`, `vulkan.rs:36`). It encodes only half-float buffers.
- **AnyPS5** treats this format as `B8G8R8A8_UNORM` (`DisplayFormat.cpp:38-43`). If the stored
  image has that format too, `ResidentPresentPath` picks a plain copy (`:48`). Its other paths
  were not read.

Neither converts here, as far as was read. That is not a console measurement.

### What A4 built

- **`os`:** `AgcQueue` and `AgcDisplay` (`ps5_agc/queue.rs`). `sceAgcDriverSubmitDcb` gives its
  buffer to the gfx10 queue, which nothing else uses: **a buffer is gfx10 because of the call it
  came through.** `register_agc_submit` registers the submits and `SuspendPoint`. `Agr` stops by
  name. With `PSXRS_AGC_DUMP`, the first 8 submits are saved before they run.
- **`gpu`, new files:** `formats/gfx10.rs` and its `memory.rs` (the decoder: every field checked,
  anything unknown refused by name at its word), `model/gfx10.rs`, and `services/gfx10.rs` with
  `state`, `effects`, `report` and `describe`. The clear defaults are in
  `data/gfx10_context_defaults.tsv`, without the registers the references disagree on.
  In existing `gpu` files only module and export lines changed.
  **The gfx7 executor and its tests are unchanged.**
- **Order:** a buffer runs on its caller's thread before the submit returns. A release is written
  when it is reached. A wait until safe waits until no flip of the buffer is queued (rps5e
  `is_flip_done`; AnyPS5 waits for the flips reserved so far). A flip waits for room in the
  queue. Both stop by name after 5 s. `SuspendPoint` takes the queue's lock, so it waits for a
  submit on another thread, then resets the state (both references).
- **Refused by name:** draws; release interrupts, clocks (kinds 3, 4) and GDS (kind 5); waits in
  register space or with another operation; jumps; predicated packets; any marker or other `NOP`
  subtype; flip modes other than 1; state operations that the references do not share
  (`CLEAR_STATE` other than 0). rps5e also raises the end-of-pipe event for each flip. That is
  not done: no call that could receive it is registered, and the title uses none.
- **Flips:** `ps5_hle/shown_buffers.rs` shows a PS5 buffer only if its whole extent (64 KiB
  blocks of 128 x 128 texels) holds one value, as linear rows. Otherwise it stops by name, with
  the first texel that differs. The PS4's detiler never reads one.

| Test | Shows |
|---|---|
| `gpu/tests/gfx10_packets.rs` (5) | each packet above, each `RELEASE_MEM` field, the waits, writes and notes; all 60 other `NOP` subtypes and other unknown packets are refused by name |
| `gpu/tests/gfx10_queue.rs` (5) | effects in order; an unknown packet stops at its word; only the context is saved; the report changes nothing and says where it ends; a frame end resets the state |
| `gpu/tests/gfx10_submit.rs` (3) | the title's builders, the real submit, queue and VideoOut: a flip is shown and its label written; a buffer with one other texel stops by name; **the PS4's executor runs the same flip packet, answers success and shows nothing** |
| `os/tests/ps5_agc_queue_queries.rs` (4) | the buffer goes to the gfx10 queue only; bad descriptions; errors; `SuspendPoint`; the safe wait and a full flip queue wait for real vblanks; unknown ports, buffers and modes are refused |
| `os` `submit::listing` (2) | the saved packet list |
| `os/tests/ps5_pad_mode_queries.rs` (2), and one more case in `ps5_agc_memory_queries.rs` | the two start-up fixes. **Both files fail on a scratch copy of `22df939`** |

The other new tests use types that did not exist before, so they cannot run on the old code. The PS4 executor
test shows the fault itself.

Also: `scePadSetVibrationMode` (in `ps5_hle/pad_modes.rs`) now uses the `pad` module's own
checks, not `scePadResetOrientation`. `pad.rs` and `pad/port.rs` gained only re-exports,
`initialized` and one registration line.

### Provenance

Every gfx10 rule here is reference-matched: rps5e (`22e26be`) `ps5hle/agc/pm4/{mod,interp,queue}.rs`,
`ps5gpu/src/render/{regfile,regs,mod}.rs`, `videoout/mod.rs`, `pad.rs`; AnyPS5 (`55106ef002`)
`Execution/src/Pm4.cpp`, `PacketExecution.cpp`, `QueueState.hpp`, `DisplayBuffer.cpp`,
`VideoOutDriver.cpp`, `libScePad/Export.cpp`. Each file names its source. Nothing is
console-measured. **AnyPS5 does not list all the context registers, so the cleared zero of the
ones it does not list is rps5e's alone.**

## W-AGC: A1 to A3 (2026-12-01, 10:42 to 11:25)

**This section is the state before A4. Its stop, its runs and its A4 list are replaced by the
section above.**

**Where the title stops now: not known past its loading.** No run has used the directory fix
below: the five runs after it (9-13) all ended in the known crash. The furthest runs, 7 and 8,
stopped on that bug while loading. **Its three display buffers are registered** (run 4 on).
**It has not submitted a command buffer, and has called none of A3's functions.**

| Slice | Commit | Status |
|---|---|---|
| A1 | `625132a` | Done. Run 3: every call works, and 62 of 62 `CreateShader` calls answer 0 |
| A2 | `ee4cfb0` | Done. Run 4: `RegisterBuffers2` answers 0. A flip of these buffers stops by name |
| A3 | `87944e6` | With A1, 41 of the 42. A3's are tested word by word, **and the title has not called any of them yet**. `SuspendPoint` stays unimplemented: it waits for submitted work, and submits do not run. `CbNopGetSize` is extra |
| Refused paths | `47a7ddd` | `_open` and the other POSIX file calls show the bytes of a path they refuse |
| Directory reads | `8674705` | Records never cross a 512-byte block (shared files, approved by the lead) |

Main was merged in `3e1873e` (it has the cheap guest write, `1884b45`). The title was not built
or relinked.

### The runs

All use build 2's package, on GPU 1, Below Normal, one copy at a time. The source was there
before and after each. "Crash" is the known one: the runner aligns a new thread's `Cpu` to 16
bytes and the code needs 32 (found by the lead, being fixed in W-LIFT6). It is host instruction
`0x1809A75B5`, target `ffffffffffffffff`, on the audio thread, about a second in.

| Run | Host tool | End |
|---|---|---|
| 3 | `625132a` | stopped by name at `sceVideoOutRegisterBuffers2`, after 1,160 calls |
| 4 | `ee4cfb0` | 60 s limit while loading; 25,477 calls |
| 5 | `ee4cfb0`, the same file as run 4 | crash |
| 6 | `87944e6` | crash |
| 7 | `87944e6` | stopped at the bad path after 101 s; 38,513 calls (full trace) |
| 8 | `87944e6` and the path error | stopped at the bad path after 83 s (light log) |
| 9-13 | `3e1873e` (light log) | crash, all five |

**Crashes: 7 of the 12 runs from run 2 on; all 5 with the merged tool, and 2 of the 7 before
it.** Whether the merged tool makes the crash more likely is not known. Run 7 and run 8 were
counted with the reruns the lead allowed (6), as was reported to the lead at the time; counting
only runs started again after a crash, fewer were used.

**The stop in runs 7 and 8.** `sceKernelOpen` (through `_open`) was given
`/app0//assets/museum/manuals/`, then sixteen `0xAF` bytes and `f0 78 58 78 58 08`. The title
reads directory records in place in a 4096-byte buffer (`0x1400aa130`). `manuals` (249 files)
is the only one of the 33 directories it read that needs more than one read. Our records
crossed the buffer's end: rebuilt from the real names, the first read ends 8 bytes into the
record at 4088, so that name starts at the first byte past the buffer. The real folder was then
read with the real code and the title's buffer, outside the title (scratch tests, not
committed). The old code runs on to byte 4128; the fixed code reads 4096, 4096 and 1024 bytes,
and all 249 names are right. **The title itself has not run with the fix.** `lseek` on a
directory is still not served and stops by name (`startup_file_io.rs`, not changed).

**Loading speed** (before the cheap guest write):

| | Run 7, full trace | Run 8, light log |
|---|---|---|
| `manuals` opened | not timed | 63.1 s |
| The stop | 101.3 s | 83.4 s |
| Imports every 10 s | not measured | 4,073 to 5,774 |
| File reads | 1,860, 114 MB | not measured |
| Host tool CPU | 67 s at 77 s | 81.9 s |

So the host tool used about one core all the time, and loading was limited by it. The cause was
not looked into. Run 8's comparison with the cheap guest write was **not made**: no run with it
got that far. No run seemed to wait on audio, but that was not measured.

### The call order seen

1. Run 3, all on thread 1, at the addresses that section 4 gives: the direct memory, the two
   `Mprotect` calls, **`Init_0090`(`0x141925db0`, 13), `GetRegisterDefaults2`(13),
   `...Internal`(13), `GetIsTrinityMode`(`0x141925db8`)**, 62 `CreateShader` calls in the
   toolkit (`0x140a958a4` to `0x140a960ae`; objects `0x1413ec000` on, code `0x1413f4000` on),
   `DriverRegisterOwner`. The owner is refused, and the toolkit then skips every
   `DriverRegisterResource` (`0x140a9610c` tests the result and goes to `0x140a96c49`).
2. `sceVideoOutOpen`, `SetBufferAttribute2`, `RegisterBuffers2` (`0x1400b10f3`), `SetFlipRate`
   (run 4). Files are then loaded, directory by directory, under `assets/museum`.
3. **Run 7 made 67 AGC calls in all, the ones in 1.** So no game shader was created, and no
   frame was started, before the stop. The order after that is still from the code (section 4).

### The display buffers

From the calls in runs 3 and 4: set 0, slots 0 to 2, category 0, no option:

| Fact | Value | What the references call it, and how sure it is |
|---|---|---|
| Format | `0x8000000000000000` | Both name the byte order B, G, R, A: rps5e `FMT2_B8G8R8A8_SRGB` (`ps5gpu/src/format.rs:23`), AnyPS5 `PixelFormatB8G8R8A8` (`DisplayBuffer.cpp:29`). AnyPS5 also maps the PS4's `0x80000000` to it, which is shadPS4Plus's `A8R8G8B8` sRGB. **sRGB is in rps5e's name and the PS4's, not AnyPS5's.** Not seen in a picture |
| Tiling mode | 0 | rps5e: `SW_64KB_R_X`, gfx10 mode 27 (`ps5gpu/src/tiling.rs:38`). It says its tiling equations match a console library's, not that display mode 0 is mode 27. AnyPS5 gives it no name, but has 64 KiB blocks, 128 pixels wide, and its own equation. **The two equations were not compared, so the name is rps5e's alone** |
| Size | 1920 x 1080 | from the title's call |
| Row length | 1920 texels | not in the attribute (its pitch is 0). rps5e uses the width, which is also 15 blocks |
| Buffers | 3, in 64 KiB units | Run 4 accepted the addresses, so they are 64 KiB aligned (AnyPS5 requires that). They are not in the trace |
| Compression (DCC) | none | the control word, the clear colour and the metadata addresses are 0 |

**The shared files changed for A2**, all additively: `video_out_port.rs` (`Ps5Display`, and
`Attribute::ps5`, in the host's record of a group), `video_out_buffers.rs` (the PS4 call leaves
it empty), `video_out.rs` and `video_out_flip.rs` (one call each). The record is never copied
to the guest, and goes with its group. `GraphicsHost::present` would read a tiled buffer with
the PS4's tiling, so a flip of a PS5 group stops by name until A4 and A5 can show one.

### Decisions where the references differ

| What | rps5e | AnyPS5 | Used |
|---|---|---|---|
| Version 13's defaults (`data/agc_defaults_13.tsv`) | a table | an older table, changed in code | The same in both: all 18 tables were compared word by word. Other versions stop by name |
| The driver's table at `0xfe0040000` | one function entry set, with a program | all eight set, with another program | **Not mapped.** It would be made up. That address's low half is in the eboot three times, never at an aligned address, and not in the shader files (every match was checked). A shader that computes the address would stop with it |
| `GetIsTrinityMode` | false | false | false: psxrs is a base console, whatever `param.json` says |
| Owner and resource registration | handles, and 0 | `0x8a6c9018` | `0x8a6c9018`, with nothing written. obSCEne measured that code on a PS5 for a related call (through AnyPS5), not for these two |
| `CreateShader` | error codes; a second create is refused | stops; a second create moves the program | rps5e's codes. Code that is not 256-byte aligned, or past 48 bits, stops by name |
| Wait before rendering | builder 7 words, its own driver call 4 | 4 | 4 words |
| Release | a `NOP` subtype (`0x18`) | `RELEASE_MEM` (`0x49`) | `0x49`; the other words are the same |
| `CbNop` data | left as it is | cleared | left as it is |
| A buffer with no room, or no callback | answers 0 | stops | 0. With room from the callback, the positions are read again |
| `AcquireMem` that flushes depth or covers all memory by its flags | changes cache bits | does not | stops by name |
| Half-float pixel inputs | one set of bits | another | stops by name |
| Other arguments one masks and the other refuses | | | stop by name |

The object layout is in `os` as its own constants: `os` may not depend on `shader`.
`crates/build/tests/agc_object_layout.rs` gives R1's synthetic objects to both and compares
them.

### What A4 needs for the first frame

**No submit has been seen, so this list is from the code and the builders, not from a run.**
`DriverSubmitDcb` and `DriverAgrSubmitDcb` read every packet's header and stop by name with the
list: each packet's offset, opcode, length, `NOP` subtype and words, and the register tables
it refers to. They never run a packet or answer success. Jumps are listed, not followed. The
list ends, and says so, at a packet that does not fit. With `PSXRS_AGC_DUMP=<folder>` the
buffer, its tables and the list are saved there. **No dump exists yet.** The first one replaces
this list:

1. The buffer is gfx10 and must not go to the gfx7 executor, which skips every `NOP`. Subtypes
   `0x06` (wait before rendering, 4 words), `0x17` (flip, 6 words) and `0x1a` (context state,
   in the first packet of its group; the group's other `NOP`s are filler) must be run, or
   refused by name if unknown.
2. `SET_{CONTEXT,SH,UCONFIG}_REG_INDIRECT` (`0x9f`, `0x63`, `0x64`; 5 words: header, address
   low and high, `0x80000000`, count): tables of register and value pairs, read when the
   packet runs, not at the submit.
3. `CLEAR_STATE` (`0x12`) with gfx10 defaults. Version 13's public tables are the start-up
   data, but nothing shows they are what `CLEAR_STATE` loads.
4. `RELEASE_MEM` (`0x49`, 8 words): its fence write and its interrupt.
5. `WAIT_REG_MEM` (`0x3c`) and its 64-bit form (`0x93`), each between two writes of user-config
   register `0x342` (header low byte 4). Those notes are for the driver and set no state.
6. `SET_SH_REG` runs, index state (`0x26`, `0x2f`, `0x7a`) and draws (`0x2d`, `0x35`).
7. The flip itself: showing a PS5 buffer. `check_flip` (`ps5_hle/display_buffers.rs`) stops it
   until then.
8. `SuspendPoint`.

### Next, when the runner's alignment is fixed

1. Relink or rebuild the title, when the lead says to. **This also changes the package, so
   run 8's times can't be compared with it exactly.**
2. Run it with the light log and `PSXRS_AGC_DUMP`. Record whether it gets past `manuals`, its
   loading time and host CPU, and the first call of each A3 function.
3. Give A4 the first submit's dump.

## Known faults to check each run against (from the lead, 2026-12-01)

Neither is debugged or worked around in this wave.

1. **Found, being fixed in W-LIFT5: a lifted function that runs straight into the next one
   returns to its caller instead of continuing.** The 09:58 build has four such places:
   `0x33d1e0`, `0x3439b0`, `0x34a140` and `0x34fd20` (add `0x140000000` at run time). All are
   loop tops in an emulated CPU, entered at `0x33d1a0` from `0x36fd69`; which of the
   collection's games use it is not known. A strange return or a bad `rsp` near them is
   recorded as probably this.
   **Do not build or relink the title until the lead says the correction is on main.** The
   first fix (`ec6286e`, merged here in `b26368a`) also treats a function that ends in `ud2`
   as one that can continue. W-LIFT5 reports no wrong execution from that, but it changes
   150 of this title's 159 chunks and raises the unlifted count in code from 0 to 12,118,
   which would hide real ones. Build 2 was made before it and is not affected. Rebuilding the
   host tool is allowed. After a later title rebuild, a host stack overflow in that
   interpreter is reported, not worked around: where the dispatch is not a tail jump, each
   lap of a loop that crosses functions uses more host stack.
   **Update (lead, 2026-12-01, during W-AGC):** the correction is on main (`61e1d53`), so title
   builds are allowed again. W-AGC still does not build the title: a fix for how lifted
   functions jump to each other comes next and changes most chunks. A stop that needs a
   rebuild goes to the lead first. Build 2 was made before the fall-through fix, so it still
   returns early at the four places. After a rebuild the emulated-CPU loops may use more host
   stack: W-LIFT5 measured 224 bytes a round in a similar floating-point case, not in this
   title.
2. **`longjmp` returns to its C caller instead of the `setjmp` site: confirmed by W-LIFT5 in a
   compiled case, not seen in this title.** The C++ unwinder's jump to a handler probably does
   the same. If a run reaches `__cxa_throw`, `_Unwind_Resume`, `setjmp` or `longjmp`, the
   caller and what happened next are reported, and nothing is worked around.

## 1. Static diff and the import batch

475 library:NID pairs. Covered 154 -> 198 (batch 1) -> 201 (batch 2). Missing: 253 AGC and 21
others. All 26 new rows of `ps5_nid_names.tsv` pass the NID hash test.

| Functions | Behaviour | Provenance (reference-matched) | Test (`os/tests`) |
|---|---|---|---|
| `pthread_detach`, `cond_init`, `cond_signal`, `cond_destroy`, `condattr_init`, `condattr_destroy`, `equal`, `yield`, `exit`, `create` (10) | the registered `sce` function; its error becomes the errno itself. `pthread_create` passes no name | shadPS4Plus `threads/pthread.cpp`, `condvar.cpp` | `ps5_posix_thread_queries` (`pthread_exit` is only registered, not called) |
| `sem_init`, `sem_wait`, `sem_post`, `sem_destroy` (4) | counted semaphores known by address, mirrored into the 16-byte `sem_t`; -1 and errno | rps5e `sync/sema.rs:440-600,614-680` | same |
| `open`, `close`, `fstat`, `ftruncate`, `unlink` (5) | the registered `sceKernel*` function in its POSIX form | as `ps5_posix_files.rs` | `ps5_posix_file_queries`, `ps5_save_form_queries` |
| `sceKernelSyncOnAddressWait32`, `Wait64` (2) | the existing wait, with 4 or 8 bytes compared and aligned | rps5e `sync_on_address.rs:120-124,186-227` | `ps5_sync_on_address_queries` |
| `sceKernelMapNamedDirectMemory`, `MapNamedFlexibleMemoryInternal` (2) | the direct form checks the name (seventh argument) first, then maps; the flexible form is the existing call | rps5e `memory.rs:2535-2548,2748-2757,3488` | `ps5_stack_argument_queries` |
| libSceNpUniversalDataSystem (11) | contexts, events and properties as checked objects; a post is checked and kept nowhere; `_UnlockTrophy` fails by name | rps5e `np_uds.rs` (lines in `data_system.rs`) | `ps5_data_system_queries` |
| libSceSaveData_native: `Initialize3`, `Delete`, `Terminate`, `Mount3`, `Umount2` (5) | the PS4 library's session and mounts; an unmount that backs up fails by name | rps5e `savedata.rs:690-712,756-775,1430` | `ps5_save_form_queries` (`Delete` is not called under this name) |
| libSceSaveDataDialog.native (5) | the PS4 library's calls (`Open` still stops by name) | the same functions | same |
| `sceVideoOutSetBufferAttribute2` (1) | fills the 80-byte attribute | rps5e `videoout/exports.rs:1149-1188` | `ps5_stack_argument_queries` |
| `sceKernelGetModuleInfoForUnwind` and the libSceSysmodule name (2) | the 304-byte unwind record of the module that holds an address | rps5e `modules.rs:37-39,665-676,702-747` | `ps5_unwind_info_queries` |

The new tests would have failed on the base: the functions were not registered there. They were
not run against it.

Left out (21; each fails by name if it is called):

| Function | Why |
|---|---|
| `sceKernelMprotect` | **Done since, in M1** (it needed a protect operation in `Args` and the runner) |
| `sceKernelMlock` | W-MEM5 |
| `sceVideoOutRegisterBuffers2` | **Done since, in A2.** It needed the 64-bit PS5 format words in `gpu`'s surface type (slice A2 below). Expected to stop the start-up after AGC's own calls |
| `scePadSetVibrationMode` | needs the pad port's state, which is private to the `pad` module |
| `flock` | needs per-file locks in the shared file table |
| `sceSaveDataSaveIconByPath` | needs the mounts, which are private to `save_data` |
| `sceSaveDataPrepare`, `Create`/`DeleteTransactionResource` (3) | no commit model; the reference answers a prepare with 0 and does nothing |
| `scePthreadRwlockTimedrdlock`, `Timedwrlock` | need the locks in `startup_rwlock` (shared) |
| `__elf_phdr_match_addr` | compares a module handle, which `sceKernelGetModuleInfoFromAddr` does not write |
| `sceKernelInternalMemoryGetModuleSegmentInfo` | the module table does not say which module is the main one |
| `sceKernelUtimes`, `Chmod` | the writable mounts keep no times or modes |
| `signal`, `getrusage` | no signal delivery or resource accounting; no reference was checked for them |
| `__pthread_cxa_finalize`, `sceKernelDebugWriteCppExceptionInfo` | the references return 0 and do nothing (BRINGUP5.md batch 1) |
| `sceLibcInternalBacktraceForGame`, `HeapErrorReportForGame` | libc diagnostics; not looked into |

## 2. Build

Build 1 (tool at `71ea603`, `--jobs 10`, Below Normal): **exit 1 after 12 s.** Load and
translate ran and no unit was compiled, so there is no compile time, unit count, output size or
unlifted-target count yet. The title has 38,457 strong functions and 3,003,667 instructions (a
twelfth of GTA VI's 34.6 M). Only two forms are refused, at 21 sites: `vpsubusb` (1, RIP
`0x1ef011`) and `vpsubusw` (20, first RIP `0xa52f76`). `simd_remaining.rs` had the unsigned
saturating add and not the subtract. The fix is W-LIFT4's, at the lead's decision; the
translator was not edited here and the refusal was not worked around.

**Build 2** (tool at `e1b0e54`, `--jobs 8`, Below Normal, 2026-12-01 09:57:56 to 10:29:38):
**exit 0 after 1,902 s (31 min 42 s).** The source drive was there at every check.

| Stage | ms |
|---|---|
| load | 9,000 |
| translate | 3,518 |
| generate | 5,407 |
| **compile** | **1,881,651** |
| link | 1,457 |
| total | 1,901,405 |

38,457 functions, 3,003,667 instructions, 159 chunks, 160 objects, 0 cache hits, 160 misses,
**0 unlifted jump targets** (0 sites, and 0 of decoded data). `lift-image.exe` is 340,240,896
bytes (sha256 `f6857734...5f0447`). Over 186 samples, 10 s apart: the machine's load was 10
to 78% (62% on average), and free memory at least 87 GB. In one sample a compiler (whose, is
not recorded) was not Below Normal. A second `psxrs-build` was running in 183 of them, with up
to 16 compilers in all seen when the log was read. This wave's own tests (cargo `-j 6`) ran
beside it at times. **One compiler ran from 10:08:56 until the last
unit was done, about 20 minutes, and for more than the last three it ran alone.** Which unit
it was is not known (objects are named by hash). Not investigated.

Launched with the scheduled task `psxrs-tetris-build2`, deleted after both its processes had
exited. Build 1's launch, for comparison: a plain WMI query did not answer within 10 s, so the build was started with a Task
Scheduler task (`schtasks /Create`, `/Run`; task `psxrs-tetris-build1`), which is not a child
of any agent process, and only its status file was read. The task was deleted after both of
its processes had exited.

## 3. Run

**Run 1** (10:29:52, `play` in the window, import trace, 60 s limit, GPU 1): 10 traced calls,
all on thread 1, then a stop. `sceKernelMprotect` and AGC were not reached, nor was either
known fault above. The window was not captured (the capture script did not compile). Its
title was "Tetris® Forever - psxrs". The player was gone 0.3 s after it was told to close.
The script never saw the guest process, so neither its thread count nor its exit was measured.

| # | Call | Caller | Result |
|---|---|---|---|
| 1-3 | `rNhWz+lvOMU`, `pB-yGZ2nQ9o`, `WhCc1w3EhSI` | libc `0x142300110`, `11c`, `128` | 0 |
| 4 | `959qrazPIrg` | libc `0x142305ff6` | pointer |
| 5 | `p5EcQeEeJAE` | libc `0x142306203` | 0 |
| 6 | `959qrazPIrg` | libc `0x14230a7bf` | pointer |
| 7 | `NWtTN10cJzE` (libSceLibcInternalExt) | libc `0x14230a81d` | 0 |
| 8 | `pO96TwzOm5E`, `sceKernelGetDirectMemorySize` | eboot `0x1402651ab` | `0x320000000` |
| 9 | **`rTXw65xmLIA`, `sceKernelAllocateDirectMemory`(0, `0x320000000`, `0x80000000`, `0x200000`, type `0xb`)** | eboot `0x1402651cc` | **`0x80020016`** |
| 10 | `OMDRKKAZ8I4`, `sceKernelDebugRaiseException`(`0xa0020013`) | libc `0x14230013d` | stop |

**The cause (inferred from run 1, confirmed by run 2):** `startup_memory.rs` refused memory types above 10, the only argument
check these values fail. That is the PS4's limit (shadPS4Plus), and
`direct_memory_queries.rs` requires it. The PS5 references do not check the type (rps5e
`memory.rs:2374-2380,2650-2666`, AnyPS5 `DirectMemory/Export.cpp:314-326`). The fix had to be
per console, in files this wave does not own; the lead approved it. Others on the same path
were checked. The main-memory form shares the allocator, and the map calls the title imports
take no type. `sceKernelDirectMemoryQuery` reports the allocation's type unchanged (tested
for `0xb`, `0xc` and `0xffffffff`). `sceKernelMapDirectMemory2`'s type belongs to the mapping
(rps5e), and only `sceKernelVirtualQuery`, which is not implemented, would report it; only
its comment changed. `sceKernelSetVirtualRangeName` and `sceKernelMtypeprotect` are not
implemented, and the title imports neither.

Read ahead in the generated code (`0x1402651a0`, the eboot's heap start; names from the
manifest's import slots): `sceKernelMapDirectMemory` follows (2 GiB, protection 3, alignment
2 MiB) and is implemented. Then the title's own libc (`-hn1tcVHq5Q`, lifted) is given the
mapped address and size, and a zero result from it is a failure. No other system function is
called in this one. What comes after it has not been read.

**Run 2** (10:38:39, the same package, host tool rebuilt at `c78621b`): **the title calls
`sceAgcInit` and stops there**, less than a second after it started. 982 traced calls; three
guest threads made them: main 963, thread 2 13, thread 3 6. (Two `pthread_create` calls, both
from `0x140080e73`. The host threads were not measured: the run ended too soon.)

1. **The memory type was the cause of run 1's stop.** The same call with the same arguments
   (type `0xb`) answers 0, and the 2 GiB heap is mapped. The fix is `c78621b`: a run whose
   memory budget comes from `param.json` accepts any type. The PS4 limit and its test are
   unchanged. The graphics allocation (type `0xc`, `0x60000000` bytes) needs it too.
2. libc's start-up, then from `0x1400d0b3a` (call 802 on): the user, dialog and save
   services, a system module, the pad, audio (thread 2 writes audio output from `0x1400703bc`)
   and thread 3, which waits on a condition variable (`0x1400d8b3e`).
3. Graphics start, as read from the files (section 4): allocate and
   `sceKernelMapNamedDirectMemory` (protection `0x32`, calls 972-973), then
   **`sceKernelMprotect` `0x1413ec000`+`0x4c40` to `0x12` (caller `0x140a7c771`, 0) and
   `0x1413f4000`+`0x69b0` to `0x11` (caller `0x140a7c79b`, 0)**.
4. **The stop: `sceAgcInit_0090` (`23LRUSvYu1M`), caller `0x140a7c7b2`, thread 1, arguments
   `0x141925db0`, `0xd`.** It is the only AGC call, and is not implemented. The run's stop
   then ended thread 3's wait; thread 2's audio output had completed normally.

966 calls answered 0. The other 16: `sceAgcInit_0090`, thread 3's wait, and 14 that return a
value (five process-parameter pointers, three thread ids, three audio sizes, two memory
sizes, one audio handle). **So no call before `sceAgcInit` failed.** The trace has no exception, unwind or host-fault line, and no
dynamic dispatch was refused. (`setjmp` and `longjmp` inside the title's own libc would not
show in it.) **The window shows only the player's own panel** (cover, title, "Stopped at
sceAgcInit_0090"): no game frame. The capture is in `target\tetris-run\run2` and is not
committed. The player and the guest had both gone when the script looked, and the source
was there before and after.

**What was expected before the runs, and happened: `sceKernelMprotect`, just before the first
AGC call.** The
game's graphics start (`0xb0b60`) first maps its direct memory, then calls the AGC start-up
(`0xa7c730`), which protects two ranges before it calls `sceAgcInit`:

| Range | Holds | Protection asked for | Effect |
|---|---|---|---|
| `0x13ec000..0x13f0c40` | shader objects (the first starts with the `1234` magic) | `0x12`: CPU write, GPU read | adds GPU read |
| `0x13f4000..0x13fa9b0` | shader code (it starts with gfx10 instructions) | `0x11`: CPU read, GPU read | adds GPU read **and takes CPU write away** |

Both ranges are in an eboot segment that is loaded read-write, so answering 0 to the second
call without protecting anything would be a silent stub. A failure of either call skips
`sceAgcInit`. M1 protects the pages for real, and both calls succeed in run 2.

## 4. What its graphics need

### The AGC calls

How this was read: the eboot's import stubs, its direct calls, conditional jumps and address
references, and its unwind table for function starts. Calls through pointers are not followed.
All 253 AGC imports are referenced, mostly from small SDK wrappers (`0xa7c730` up). **The game's
own code reaches 42 of them by direct calls; that is a lower bound.** Grouped by what they do:

| Group | All | Reached: names |
|---|---|---|
| Start and defaults | `Init`, register defaults, default state, Trinity mode | `Init_0090`, `GetRegisterDefaults2`, `GetRegisterDefaults2Internal`, `GetIsTrinityMode` |
| Shaders and linkage | create, fuse halves, primitive state, interpolants | `CreateShader`, `CreatePrimState`, `CreateInterpolantMapping_10000` |
| Register writers | direct, range and table (indirect) writes, and patches | `DcbSet{Cx,Sh,Uc}RegistersIndirect`, their `Patch{SetAddress,AddRegisters}` (6), `CbSetShRegisterRangeDirect` and its `GetSize` |
| Draw and dispatch | draws (auto, indexed, indirect, multi), dispatches, index state | `DcbDrawIndexAuto`, `DcbDrawIndexOffset`, `DcbSetIndexBuffer`, `DcbSetIndexSize_0600`, `DcbSetNumInstances` |
| Memory, waits and cache | acquire/release, write, wait, copy, DMA, atomics, semaphores | `DcbAcquireMem`, `CbReleaseMem`, `DcbEventWrite`, `DcbWaitRegMem`, `DcbWriteData`, `CbNop`, `GetDataPacketPayloadAddress_0090`, `QueueEndOfPipeActionPatchAddress`, `WaitRegMemPatchAddress`, `WriteDataPatchSetAddressOrOffset` |
| Queue, flip and submit | reset, flip, rendering wait, context state, suspend, submits | `DcbResetQueue`, `DcbContextStateOp_0100`, `DcbWaitUntilSafeForRendering`, `DcbSetFlip`, `SuspendPoint`, `DriverSubmitDcb`, `DriverAgrSubmitDcb` |
| Resource registration | owners, resources, names | `DriverRegisterOwner`, `DriverRegisterResource` |
| Not reached directly | async compute (`Acb*`), predication, occlusion queries, jumps and branches, GDS, markers, workload streams, capture, validation, most `*GetSize` and patch calls | none |

**Order.** **Run 2 traced step 1 up to `sceAgcInit_0090`, the first AGC call, and it matches:**
the direct allocation and named mapping, then the two `Mprotect` calls and `Init`. The
allocation and the mapping are in `0xb0710` (return addresses `0x1400b07a0` and `0x1400b07cd`).
In the generated code, `0xb0b60` calls `0xb0710`, then the AGC start-up (`0xa7c730`), then the
toolkit (`0xa95870`), and is the only direct caller of the first two. The trace does not
record `0xb0b60` itself. **Update (W-AGC): runs 3 and 4 traced all of step 1 in this order,
except that no resource is registered, because the owner is refused.** Steps 2 to 5 are still
code order inside each function, not traced. `0xb0b60`, `0xb1eb0`
and `0xb20f0` have no direct caller, so "start", "frame start" and "frame end" are read from
what they call.

1. Start (`0xb0b60`): map direct memory (in `0xb0710`), `Mprotect` twice, `Init`, `GetRegisterDefaults2`,
   `...Internal`, `GetIsTrinityMode`; the toolkit (`0xa95870`: `CreateShader`,
   `DriverRegisterOwner`, `DriverRegisterResource`); then `sceVideoOutOpen`,
   `SetBufferAttribute2`, `RegisterBuffers2`, `SetFlipRate`. The frame index wraps at 3.
2. Shader load (`0xb3400`, `0xb38e0`): `CreateShader`.
3. Frame start (`0xb1eb0`): `DcbResetQueue`, `DcbWaitUntilSafeForRendering`, then the first
   graphics state.
4. Draws (`0xb2230`): register tables, primitive state and interpolants, user data, index
   buffer, `DcbDrawIndexOffset`. A fixed set in `0xb2e30` draws through the toolkit
   (`DcbDrawIndexAuto`).
5. Frame end (`0xb20f0`): `DcbSetFlip`, cache and release packets, `DriverSubmitDcb` (or the
   `Agr` form, in the same wrapper), `SuspendPoint`.

### What the existing code can take

Packet numbers are from rps5e `ps5hle/agc/pm4/mod.rs:60-140` and `builders.rs`.

| Need | Existing code | Verdict |
|---|---|---|
| Direct register writes, `WRITE_DATA`, `WAIT_REG_MEM`, `EVENT_WRITE`, `DMA_DATA`, `DRAW_INDEX_AUTO`, `DRAW_INDEX_OFFSET_2`, index and instance state | the executor runs these opcodes | Shared by opcode; each gfx10 body still has to be checked field by field |
| `ACQUIRE_MEM` (0x58) | a no-op, because packets run in order | Shared |
| `CLEAR_STATE` (0x12, from `ResetQueue`) | loads the gfx7 defaults (`context_defaults.tsv`) | **New data:** gfx10 defaults |
| `SET_{SH,UCONFIG,CONTEXT}_REG_INDIRECT` (0x63, 0x64, 0x9f): tables of register and value pairs | no decoding | **New**, and every draw uses them |
| `RELEASE_MEM` (0x49) | only the gfx7 end-of-pipe packets | **New** packet, existing fence code |
| **Flip, wait for flip, context state: subtypes of `NOP`** | **the executor skips every `NOP`** | **New, and a trap: a flip would be dropped with no error.** gfx10 must decode the subtypes, and refuse an unknown one by name |
| Register meanings (colour target, viewport, stages) | gfx7 map and `draw_state` | **New** map per generation; the draw model can stay |
| T#, V# and S# descriptors | gfx7 layouts | **New**: gfx10 has its own layouts and unified formats |
| Submit, events, end-of-pipe | `GraphicsHost::submit` (command and constant buffer pairs) | Shared, with no constant buffer |
| VideoOut port, flips, vblank, present | `os` VideoOut and the `gpu` host | Shared, but for `RegisterBuffers2` |
| Display buffers | `Surface.pixel_format` is 32 bits and two formats are known; a tiled buffer that was rendered to is presented from its image | **Registered (A2); showing them is new.** This title's are in "The display buffers" above |
| Textures | no gfx10 detiler (W-TILE is PS4 modes) | **New**; not needed for a clear |

### The shaders

- **An `.ags` file is an ELF64 for AMDGPU** (machine 224, no program headers):
  - `.shader_text`: gfx10 code, then a debug block that starts with `sl00`. Not all of the
    section is code.
  - `.shader_header`: 40 bytes that start with `barefoot`, then the **AGC shader object**
    (magic `1234`, version `0x18`) that `sceAgcCreateShader` takes, with its context and shader
    register tables, its input and output semantics and its stage at `+0x5a`. Layout
    reference-matched: rps5e `agc/shader.rs:8-27`. The stage byte agrees with all 22 names: 15
    compute (`_c`), 5 pixel (`_p`), 2 vertex (`_vv`).
  - `.metadata` and `.cfg`: compiler version, resource names, flow graph. Not needed to run it.
- **The game's own shaders are in `assets/shaders/`:** 22 RIFF `SHDR` files with one chunk per
  platform (GL, DX11, Xbox, `psgl`, `gnm ` for PS4, **`agc `**). Each `agc ` chunk holds two
  such ELFs, one vertex and one pixel. The GL chunks are source text and the PS4 chunks are
  gfx7, **so every effect has a readable source and a PS4 build to check a gfx10 translation
  against.**
- **More are inside the eboot:** 62 `barefoot` headers, matching the AGC Toolkit's shader names
  (clears, copies, DCC/HTILE). They are not disassembled or counted below.
- **66 programs, 4,466 instructions, 106 mnemonics**, disassembled by `llvm-objdump`
  (`gfx1013`, the closest target LLVM has; whether it is exactly the console's is not shown).
  Four dwords (two SDWA instructions, in `crt_bloom_bezel`'s pixel program) did not decode.

| | Mnemonics | Uses |
|---|---|---|
| In our gfx7 opcode table, by name | 93 of 106 | 4,193 (93.9%) |
| With a translation rule into the IR | 83 | **3,803 (85.2%)** |
| In the table without a rule (`s_bfe_u32` 284, `buffer_load_format_*` 69, `s_sendmsg` 24, `image_store` 9, three others) | 10 | 390 |
| Not in the table (`s_bfe_u64`, `s_lshl4_add_u32`, `s_inst_prefetch`, `s_lshr_b64`, `v_lshl_add_u32`, the `_nc_` adds, ...) | 13 | 273 |

This compares operations by **name**. It does not say that programs compile: our gfx10 decoder
accepts three opcodes, and gfx10 renumbers opcodes and changes encodings (SMEM, MIMG, the null
register). A shared name can also behave differently (`v_cmpx_*` writes only EXEC on gfx10). A
rule can still refuse a use. A rule was first looked for by opcode name in
`shader/src/translate`; the scalar loads, image, buffer, compare and branch opcodes were then
checked against the `has_translation` functions. The translator itself was not run on these
programs.

Three things about these programs shape W-RDNA:

1. **All 24 vertex programs are NGG:** they allocate with `s_sendmsg(GS_ALLOC_REQ)`, set EXEC
   with `s_lshr_b64` and export primitives (`exp prim`). A Vulkan vertex shader needs that
   prologue recognised and removed (it can be, if primitives are passed through unchanged).
2. **The 22 game vertex programs fetch their own vertices.** They read attribute words and a
   V#, rebuild the V#'s format with scalar code (`s_bfe_u64`, `s_lshl4_add_u32`), then use
   `buffer_load_format_*`. The format is known only at draw time, so this scalar code has to be
   evaluated per draw. This is most of the missing work.
3. **Pixel programs are close.** `sprite`'s is 27 instructions, all with a rule (except
   `s_inst_prefetch`, a hint): interpolation, one `image_sample`, multiplies and a compressed
   export. The programs looked at use 64-bit EXEC; not every program was checked for wave32.

### First milestone and the slices to it

**Milestone: psxrs's window shows a frame the title submitted and flipped itself.** A clear
would do; it needs no texture or detiler. Whether the title's first frame is a clear, and which
programs it uses, is not known until it runs. The smallest candidates are the toolkit's
`vex_clear_vv` (24 instructions, no vertex fetch) and `pix_clear_p` (8). **Corrected (A5):** the
first frame clears with two other programs, from the eboot (see A4's 15 draws). In order:

| Slice | Scope | Done when |
|---|---|---|
| M1 (W-MEM5) | protect memory through both backends; `sceKernelMprotect` | **done (`e1b0e54`):** the tests see the write refused, and run 2 reaches `sceAgcInit` |
| A1 (W-AGC) | `Init_0090`, register defaults, Trinity mode, owner and resource registration, `CreateShader` (relocates the shader object) | **done (`625132a`):** tests over a synthetic shader object; run 3 gets past `sceVideoOutOpen` |
| A2 (W-AGC, VideoOut) | `RegisterBuffers2`, 64-bit format words, the title's tiling mode | **done (`ee4cfb0`):** run 4 registers its buffers |
| A3 (W-AGC) | the rest of the 42: writers, patches, primitive state and interpolants, submit, suspend point | **partly done (`87944e6`):** each builder's packets are tested word by word. **Not done: the title has not submitted, and `SuspendPoint` waits for A4** |
| A4 (W-AGC, executor) | gfx10 state per generation: indirect register tables, defaults, `RELEASE_MEM`, **`NOP` flip, wait and context subtypes** | **done (`37225a6`):** synthetic buffers flip and an unknown subtype stops by name. This title's first frame draws before it flips, so it stops at its first draw |
| R1 (W-RDNA) | gfx10 decoding for all 66 programs, every length and operand checked against `llvm-objdump`; SDWA included | 66 of 66 decode to their end, and the list equals LLVM's |
| R2 (W-RDNA) | translate a pass-through NGG prologue, then `vex_clear_vv` and `pix_clear_p` | `spirv-val` clean, and drawn on GPU 1 with the expected colour |
| A5 (W-AGC, renderer) | gfx10 colour target, viewport and user-data registers; buffer descriptors | **the milestone, if the first frame is a clear** |
| R3 + A6 | per-draw vertex fetch (point 2), gfx10 T#/S#, indexed draws | `sprite` draws: the first real picture. Compare it with the same effect's GL source |
| T1 | a gfx10 detiler, if the title's textures or display buffers are tiled | textures checked against the title's own image files |

A1 to A4 and R1 don't need a picture. A1 to A4 changed only the host side. **Update (A4):** the
first frame is 14 clears (7 colour, 7 depth and stencil) and an indexed, textured draw. So
**clears alone do not reach the title's first flip. Draw 15 comes before it, and needs R3 and
A6** (a T#, an S# and vertex fetch). Its texture appears to be a render target, with linear
swizzle mode 0, so the first frame needs no texture detiler.
