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

## Results

(Filled in as items land.)
