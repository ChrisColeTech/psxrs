# W-FLWIN round 3, picture: inFAMOUS First Light on Windows

Worktree `D:\Projects\psxrs-flpic`, branch `wave-flpic`, from `gameplay-60fps` at `2436ec65`.
Title CUSA00575, `lift` backend, the wave's own copy of the build
(`D:\Projects\psxrs\games\FirstLightPic`, relinked from this worktree's host). Bus 02 only (it
drives the monitor: stop at the first hang or device loss, no retry). The speed wave runs beside
this one on bus 04 and owns `games\FirstLight`.

Owner's goal (2026-12-11): "fix the graphical issues like textures not loading". The deliverable
is committed fixes for the defects below, each with a test and captures before and after.

## Defects, in the order they are worked

- **P1. A face drawn black but for its eyes and teeth** (round 2's D1, captures 014 and 015). May
  be a regression of round 2: C2 `b86bc486` (draws copy read-only buffers of 64 KiB or less), C7
  `45984886` (lane ranges across the import grid get their own import), C4 `bfc989fd` (the write
  watch's per-stripe clean bit). The host before C2 once drew dark eye sockets and mouth.
- **P2. A face drawn apart from its hair**, sometimes the hair twice (round 2's D3; 028, 032,
  035, 041, 042, and the baseline's 029, 030).
- **P3. Pink hair under the torch at the pier.** GFX-FL judged it right against a console
  picture; rechecked here.
- **P4. Anything missing, black or a placeholder** on the route (title, menu, boat cutscene,
  pier).

## Bisect method (P1)

The history between the base before round 2's speed items and now is not linear: FPS-FL and
GFX2-FL arrived by the merge `4ee8c286` between C7 and C4. So five hosts are built in this
worktree (a detached checkout each, then back to `wave-flpic`; `cargo build --release -p cli`):

| Host | What it adds |
|---|---|
| `fed38afd` | A1 + A2 only (round 2's D1 baseline host) |
| `b86bc486` | C2 |
| `45984886` | C7 |
| `0943c6b9` | the merge of FPS-FL and GFX2-FL (and the line-limit fix) |
| `bfc989fd` | C4 (= the base's code) |

For each: `psxrs-build relink --outdir D:\Projects\psxrs\games\FirstLightPic -o FirstLight
--machine` (C4 changes the runner's tracking block, so every host relinks its own runner), then
the capture run below twice. The commit is named by which hosts show the black face; with an
intermittent defect, a host that never shows it in two runs is only "not seen", so the bisect is
followed by the diagnosis of the draw itself (which pass, which input), and the cause is named by
the data, not by the bisect alone. `PSXRS_DIAG_LANE_IN_PLACE=1` turns C1/C7's lane copies off and
separates them from C2.

## Capture method

From this worktree (run folders land in its gitignored `build/play/`):

```text
py scripts/play.py firstlight-play --bus 02 --seconds 200 --label pic-<host>-<n>
   --exe D:/Projects/psxrs/games/FirstLightPic/FirstLight.exe
   --source D:/Projects/psxrs/games/FirstLightPic/FirstLight_data
```

`firstlight-play`'s route takes a capture at the intro, after Cross, the menu, the loading card,
three starts, then one every four to five seconds (presses that turn the camera) from about 95 s:
the boat cutscene, "TWO YEARS EARLIER" (round 2's 014, 015) and the pier. Longer runs
(`--seconds 300`) reach the pier's faces (P2) and the torch (P3). Every capture is read, not the
sheet alone. A defect is traced with the draw trace in a window (`PSXRS_DIAG_AT=<s>:<draws>`,
`PSXRS_DIAG_DRAW_TRACE`) and the pass dump (`PSXRS_DIAG_PASS_DUMP=<folder>:<first>:<last>`,
`PSXRS_DIAG_PASS_DUMP_EACH=1`), or the frame dump (`PSXRS_X6_FRAME_DUMP`, docs/20 §8.3).

The captures cited below are kept in their run folders until the lead's review; every other run
folder is deleted.

## Expected files

`crates/shader/**` (translation of a face's or hair's programs), the renderer's texture, image,
target, texel and degamma files (`crates/gpu/src/services/renderer/textures/**`, `texel_*`,
`texture_*`, `targets.rs`, `degamma.rs`, `platform/render/stored*`), capture and dump
diagnostics. If a cause lies in a file the speed wave owns (`renderer/bound*`, `pool*`,
`draw_words*`, `request_draw*`, recording, `platform/guest_import_*`, `wave_memory*`,
`executor/**`), the fix there is minimal and named in the report.

## Verification

Per fix a test that fails before and passes after (a shader translation test, a unit test of the
data chosen, or an opt-in device test run on bus 02), and the same frames captured before and
after. Gates at each commit: `cargo fmt -p <crate> --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, `cargo test -p <crate>`, `cargo test -p cli --test style`; the
whole `cargo test --workspace` before the report, never beside a game run. At the end: Tetris
relinked and `tetris-smoke` once on bus 02, `games\FirstLightPic` relinked to the final commit.

## Results (2026-12-11)

Runs from this worktree, `firstlight-play` on bus 02 as above; the speed wave ran on bus 04
throughout. Capture times are the harness's seconds since launch.

### P1: the black face. Not a round 2 regression; fixed in `c8e631ff`

**Bisect** (one `--seconds 160` run per host; the black or broken face is in the "TWO YEARS
EARLIER" shots, 138 to 152 s):

| Host | Run | What the faces show |
|---|---|---|
| `2436ec65` (base) | `pic-head-1` | 014, 015 Shane black but eyes and teeth, scalp apart |
| `fed38afd` (before C2) | `bis-fed-1` | 015 face off the head; 016 no mohawk; 017 eye on cheek |
| `b86bc486` (C2) | `bis-b86bc486-1` | 016 Shane black but eyes and mouth ring |
| `45984886` (C7) | `bis-45984886-1` | 012 Fetch with an eye on her cheek |
| `0943c6b9` (merge) | `bis-0943c6b9-1` | 015 Fetch black but eyes and teeth |

Every host draws it, so no commit of round 2 introduced it; the shapes differ by which frame
of the cutscene each capture caught. (The brief's two runs a host were cut to one once the
cause below was measured: the earliest host already shows it.)

**Cause.** The face is skinned by a compute dispatch every frame, into guest memory the draws
then read as vertex streams. The device writes that memory through its imports, which no page
protection sees, and the Windows two-process run never registered the device's side of the
write watch (`os::watch::DeviceMemory`; the macOS run has had it since M7,
`single_process/access/track_setup.rs`). `wave_stream_retire.rs` told
`os::watch::device_wrote` of every range a lane or wave run stored, and on Windows nobody
listened, so the next look over the vertices answered "unchanged" and the draw used the bytes
it kept from an earlier frame: an old pose (eyes on a cheek, a face beside its head) and, with
the lighting of the new pose, black. Measured with `PSXRS_WATCH_CHECK=1` (every use read and
compared) at the title, run `pic-head-check`: 64,130 stream uses the watch called unchanged
had different bytes (disagreements), named at `0x8692868b8` and nearby. Round 2's
"0 disagreements" lines compared no bytes, as that document says.

**Fix** (`c8e631ff`): `lift_protocol/guest_device.rs` registers the device's side for the
run's guest memory; `write_watch_device.rs` records the ranges as one report of their pages
(a range over `WATCH_DEVICE_PAGES`, 16 MiB, as one changed range, so a full wave log naming
every import does not list millions of pages). A look runs after the in-flight runs over its
range retire (`executor/deferred.rs` `Ordered::watch` calls `before_host`), and the retire
tells the tracker, so the look sees the write. Windows only (`lift_protocol` is
`cfg(windows)`); the macOS tracker is not touched.

**Tests:** `write_watch::device::tests` (3): a range the device wrote is changed since an
earlier look, and only its pages are read again; a look after it is unchanged again; a range
over the limit is changed whole. The first and third fail with the recording switched off
(checked by emptying the loop, then restored).

**Verified:** `pic-fix-check` (`PSXRS_WATCH_CHECK=1`, same route, to the loading card): 0
disagreements of any kind; the stream uses the watch now calls changed: 73,310, of which
69,198 had different bytes. `pic-fix-1` (plain): 014 Shane and 015 Shane close-up with the
whole face, skin, mohawk and stubble lit; 016 Fetch's face whole. Before: `pic-head-1`
014, 015.

The check-mode run's player stopped answering its status at the loading card (frames of 6 to
9 s while every texture and stream is read and compared) and was ended by the harness; the
plain runs were not affected.

### P2: the face apart from its hair. The same cause; fixed by `c8e631ff`

The face apart from the hair is the same stale skinned vertices, seen from behind at the pier:
the face mesh is drawn where an earlier frame left it while the hair (skinned in its vertex
program from bones in a constant buffer, read fresh every draw) follows the head.

| Run | Host | Pier captures (020 to 042, 205 to 300 s) |
|---|---|---|
| `pic-base-300` | base `2436ec65` | 034 a second face below left of the head; 039 face apart |
| `pic-fix-300` | `c8e631ff` | none in 26 captures (017 to 042); face with head in 021, 024, 038 |
| `fix-300b` | `c8e631ff` | none in 13 captures (030 to 042); face with head in 034, 037, 041 |

The runs do not reach the same frames: the base run's pier was the heavy one of round 2
(8.2 fps, median 122 ms over 200 to 295 s) and walked down the pier; both fixed runs had the
light one (15.9 and 15.7 fps, medians 56 and 59 ms) and stayed by the boat in the guard's
torch. Whether the fix moves the pier's state was not separated (speed is not this wave's;
reported for the speed wave). A starved first base run (`discard-base-300-starved`: a cargo
build on the machine took the load to 87 %, the player stopped answering at the loading card,
no device loss) was discarded and run again.

### P3: pink hair under the torch. Not a defect

Fetch's hair is dark purple out of the light (`pic-fix-300` 016, the close-up) and pink to
magenta where the guard's torch, a warm white, falls on it (017, 020, 028, 035): a purple
albedo under a warm light. No frame shows pink where the hair is unlit. That is GFX-FL's
finding against the console's picture (`docs/waves/GFX-FL.md`, "Looked at and not a
defect"), and nothing seen here contradicts it. No console capture was available to this wave.

### P4: anything missing, black or a placeholder. Nothing found

Every capture of `pic-fix-300` (42, 22 to 300 s) and 030 to 042 of `fix-300b` were read
(contact sheets of nine, 640 pixels wide, and the full captures where a face showed): title,
menu, intro text, the boat cutscene, "TWO YEARS EARLIER", the pier with HUD and minimap. No
surface is missing, black where it should be lit, or drawn with a placeholder. Black frames are the
loading card (004, 005); a near-black frame and an all-white one (018, 019) are the exposure
turning with the torch (GFX2-FL row 2). The faces were the "textures not loading" seen in
these runs: skin drawn black, or a face missing from the head. With `PSXRS_WATCH_CHECK` the
watch's texture answers had 0 disagreements before the fix too (`pic-head-check`), so no
texture was kept stale by it on the route to the loading card; past it the check mode is too
slow to reach the pier (Unproven, below).

### Side effect on speed (for the speed wave)

The tracker now records every range a retire reports, so looks over device-written vertex
ranges read them again (in `pic-fix-check`, 73,310 stream uses called changed against 4,216
before). That is the price of the correct answer. Not measured on bus 04.

## Gates and shared code

- At `c8e631ff`: `cargo fmt -p cli --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test -p cli`, `cargo test -p cli --test style`: all pass.
- `cargo test --workspace` (with `PSXRS_SPIRV_VAL` at the Vulkan SDK 1.3.268 validator): 7,150
  passed, 1 failed: `shader` `gfx10_alike_reads::a_write_after_branches_that_met_again_is_read_
  from_every_lane`, "Invalid execution mode operand: 6023", which that old validator does not
  know. With msys64's newer `spirv-val` that test and the whole `shader` suite pass (525). This
  wave changed nothing in `shader`.
- Tetris: `target/packages/tetris-slots` relinked with this host, `tetris-smoke` on bus 02:
  completed, exit 0, 675 frames from 5 to 27 s, median 16.6 ms, p95 17.3, p99 17.7; the
  capture is the Gold Master Series card.
- `games\FirstLightPic` is relinked with the host of `c8e631ff` (the docs after it change no
  code); `FirstLight.exe` SHA-256 `0d28bfc1…`.

Run folders kept for review under this worktree's `build/play/`: `pic-head-1`,
`pic-head-check`, `pic-fix-1`, `pic-fix-check`, the four `bis-*`, `pic-fix-300`, `fix-300b`,
`pic-base-300`. The starved base run and the Tetris run were deleted.

## Unproven

- Textures and indices after the loading card with `PSXRS_WATCH_CHECK` (check mode runs at
  under 1 fps there).
- Whether the light/heavy pier state is moved by the fix (two fixed runs light, one base heavy).
- A draw's stored buffer is told to the tracker when its batch ends (`ending.rs`); a look by a
  later draw of the same batch still precedes it. No First Light draw was seen reading what an
  earlier draw of its batch stored.
