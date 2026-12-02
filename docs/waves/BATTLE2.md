# W-BATTLE2 - Neptunia's first battle without the draw survey (2026-12-01, branch `wave-battle2`, base `113dcdb`)

Run 45 (X6.md, "W-BATTLE") reached the first battle only with the draw survey, which skipped 6,972
draws into a target that W-TARGETS has since added. This wave takes the same route with the
survey off.

## Plan (written before anything else)

1. **Host:** a release build of main in `target\battle2\cargo`, copied to `target\battle2\host`.
   Its commit and SHA-256 are recorded. It is rebuilt if W-READS' measurements merge first.
2. **Kit:** a copy in `target\battle2\kit`. Nothing under the rest of `target\` changes.
   - **W-BATTLE's `battle.py` sets `PSXRS_X6_DRAW_SURVEY=1`, so the copy must not.** The survey is
     on whenever the variable exists, whatever its value, so it must be missing, not 0.
   - Run folders and outputs go under `target\battle2\`. GPU 1 is checked twice, 30 s apart, just
     before the launch. The screens and limits stay the same.
   - Without starting a title: the checks of the survey and paths, the matcher on the four
     captures that W-BATTLE scored, and a battle capture that must match no screen.
3. **Title run 3 of 4** (run 46): only on this wave's GPU 1 turn, quiet, 1,500 s at most, on the
   unchanged candidate package (`6e4b1a8c`). Every press needs its screen first. If a limit
   fails, the presses stop. If the game stops, its exact line is the result.
4. **If the battle starts:** read and close the tutorial, take captures for at least 60 s without
   input, then send run 45's inputs one at a time, without R1, which was a guess. A control the
   game names may follow. Its pictures are compared with run 45's by eye.
5. **Afterwards:** the battle's frame and phase lines with the load, any sign of the constant
   engine in the log, and the owner's steps as a draft marked "not tested".

Run 4 needs the lead's yes. No source change is planned. What would disprove the goal: a stop
before or in the battle without the survey. Expected files: this document and one evidence file,
`evidence/battle2-20261201.txt`.

## Result

**Without the survey, the game stops before the battle (run 46, 409 s, on the loading card).** It
refused a draw that blends into a target of two 32-bit floats. With the survey (run 47), the
battle starts, and every one of its 5,496 refused draws is that same blend. No battle picture
can be called right, and there are no shadows under Purple Heart. The details, and how each
number was taken, are in `evidence/battle2-20261201.txt`. Other agents' builds ran throughout,
so no time here is a speed result.

The host was a release build of main `32627ad` (W-READS' measuring), SHA-256 `7d119dbc...`. The
package was the unchanged candidate, `6e4b1a8c...`.

**Run 46 (title run 3 of 4, no survey):**
- **The early checks match run 43's:** the notice scored 1.10 then 1.22 (icon colour 88), and
  create data 0.96 then 0.92 (panel 0.06). Every later screen matched within the tightened
  limits.
- **The stop:** "a target of two 32-bit floats with blending (0x40000504) at 0x997780000". The
  programs and depth info are those of run 45's largest group of refused draws.
- **The blend:** by shadPS4Plus' register layout, `0x40000504` is SrcAlpha, Add and
  OneMinusSrcAlpha. Blending is enabled, and BLEND_BYPASS is off.
- **Flips, not explained:** from 360 s, flips took about 300 to 380 ms each, and frames were 500
  ms each. Run 47 didn't do this.

**Run 47 (title run 4 of 4, survey on; its timings and pictures don't count):**
- **The refused draws:** all 5,496 have one reason, the blend above. They are indexed triangle
  lists in three program pairs. Each has export format `0x4`, shader mask `0xf`, target mask
  `0xf`, blend control `0x40000504` and no bypass. No generated strip was refused.
- **The target moves:** it was at `0x997750000` in this run, `0x997780000` in run 46 and
  `0x997760000` in run 45.
- **The battle:** it first shows in `127-watch.png` at 456 s. The tutorial pages were read and
  closed. Then the driver was ended from outside (19:31:29, not explained). The player stayed
  unused and was closed through the pipe. Run 45's inputs weren't sent again.
- **The constant engine: its packets ran.** W-READS' timer counts them from 420 s on (1,165 to
  7,957 a row), with 3,300 dumps a row. Whether they were right isn't shown.
- **Where time goes** in the battle without input, 456 to 535 s (shares only):
  - The submits' time: reads 46.3%, draws 23.8%, textures 8.8%, buffers 8.3%, pipelines 0.1%.
    10.0% of it isn't listed by the renderer.
  - W-READS' lines: not timed 0.01 s of 66.4 s.
  - The reads by kind: streams 35.2 GB in 17.8 s, and textures 22.1 GB in 11.6 s.
  - Frees: 5.0 s.

**For the owner:** don't try it yet. Without the survey, the game stops on the loading card
before the first battle. With the survey, the battle can be played, but its shadows are among
the 5,496 draws left out.

**Run 48 (main `a97b632`, survey off) ran on the wrong GPU and was stopped.** It reached part 3
with every check matching. Then nvidia-smi showed the player on GPU 0, the one now driving the
display, so it was quit through the pipe. The host picks Vulkan device 1, and Vulkan's order
seems to follow the display, which has moved to GPU 1. That cause is inferred. There is no
battle data from it.

**Run 48 again (main `a612014`, bus 04, survey off) reached the battle with no refusal.** By eye,
Purple Heart now has a shadow (`run48b\captures\121-watch.png`). The battle ran at about 1.2 fps
(frames of 807 to 858 ms), with 0.03% of submit time not timed. The reads, now 48.6%, are the
largest share; streams and textures are most of them. Batches take 13.8% and device set-ups
14.5%. Other agents ran too (load 13 to 46%), so this isn't a clean speed result.

**Runs 49 and 50 (main `299c6a0`, and the same with W-BATCH's `12f7183`).** A Yoshi build was
loading the CPU, so neither speed is clean. Run 49 reached the battle at 0.79 fps, and the shadow
shows again. Its draw buffers were made and freed about 1,070 times every 10 s, costing 8.8% of
submit time. Run 50 never reached the battle, because its window was clicked and the driver of the
time stopped there. The owner's rules since then are in the evidence: clicks on our window are
only logged, and an agent always closes the window it opened.

**Run 51 (main `c4b9732`, with the draw-memory fix).** It reached the battle cleanly, with the
shadow. Device set-ups fell from 12.8 to 14.5% of submit time (runs 49 and 48) to 1.5%, and no
draw buffer was made in the battle. It ran at 1.10 fps, against run 48's 1.18, but the CPU load
was 48% against 22%, so that isn't a speed result. Reads are now 56.6% of submit time.

**Run 52 (main `288885b`, with W-READS' and W-STREAMS' read changes; the first through
`play.py`, W-HARNESS).** It reached the battle cleanly at about 379 s, with no refused draw and
no fault in the whole run. In the battle without input (380 to 465 s) it ran at **2.80 fps**,
against run 51's 1.10, at a 21% load (run 51 48%, run 48 22% at 1.18 fps), so this one is a
speed result. Frames take 300 to 360 ms (run 51: 781 to 975). Reads are still the largest share,
at 57.4% of submit time (56.6%), and batches are 22.8% (13.9%). Textures fell to 1.2% (7.4%) and
frees to 2.3% (8.3%). A frame now reads about 147 MB of streams, against 733 MB, and about the
same textures (485 MB against 474). The numbers are in the evidence.

**Open, for the ledger:**
1. **Float-pair blending.** W-TARGETS' rule must cover export format 4, shader mask `0xf`,
   target mask `0xf` and blend `0x40000504`, with no bypass. Merged in `a97b632`, but no run
   has checked it yet.
2. **Run 46's flips.** Frames took 500 ms and flips about 300 to 380 ms each, from 360 s, in
   run 46 only. W-BATCH is reading the logs.
3. **The driver's end at 19:31:29.** All of this wave's background shells ended at once, like
   the event at 17:23. Not looked into.
4. **What the constant engine's packets produce.** The packets ran, but their results aren't
   checked.
5. **The GPU is picked by Vulkan's index (`crates/gpu/src/constants.rs:7`), not by the card.**
   After the display moved, a "GPU 1" run lands on nvidia-smi GPU 0. Fixed in `a612014`; run 48
   again was on bus 04.

## Battle runs

W-BATTLE2's kit is now part of `scripts/play.py` (W-HARNESS): the `neptunia-battle` scenario in
`scripts/scenarios.toml`. There is no second harness. From the repository, in PowerShell, only on
the lead's GPU 1 turn:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'; (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
py scripts/play.py neptunia-battle --exe <full path>\psxrs-build.exe --label run52
```

**Outside the repository, read only (game data, never committed):** the package
`D:\Projects\psxrs\target\packages\neptunia` (never relinked; image SHA-256
`6e4b1a8cf1dc4f5af2c4161d7093fef2fa04864d9f2b2d399209ef54dfc019f3`, checked before and after),
and the screen references `D:\Projects\psxrs\target\references\neptunia\run34` (`dpi-c`, `d`,
`f`, `h`, `l`, `m`, `q`) and `run31` (`window-382`, `window-561`).

**A host:** build main in release at Below Normal, `cargo build --release -j 4 -p cli`, and give
`--exe` the `psxrs-build.exe`; the run records its SHA-256.

**The run folder** is `build\play\<time>-<label>\` (git ignores it): `run.json`, `steps.jsonl`,
`player.out.txt` (the player's output with the progress lines), `result.json`, `report.md`,
the sheets, and `game\`, the test run's own folder (`run.log`, metrics, `captures\`, saves).

**Before the start** (`play_lift.py`; any failure starts nothing):
- no `PSXRS_` variable is set; the player gets only `PSXRS_LIFT_PROGRESS=1` and
  `PSXRS_LIFT_WHERE=10`. The draw survey is on whenever its variable exists, so a survey run
  needs `--env PSXRS_X6_DRAW_SURVEY=1`, and then its timings and pictures don't count;
- the image hash, and every screen reference present; `--real-save` is refused;
- **GPU 1 at two looks 30 s apart** (`play_gpu.py`). Busy means a process that nvidia-smi lists on
  bus `00000000:04:00.0` which isn't ours and is a game, an emulator, a test program (from
  `D:\Projects` or a target folder) or a child of the owner's nxrs launcher. Builds (cargo,
  rustc, the linkers, `nxrs-build`) and desktop apps never count, nor the launcher left open with
  only builds under it. A program whose path can't be read counts.

**The player** starts with `play <package> --test-run <run>\game`, `CREATE_NO_WINDOW`, at Below
Normal, and must be a silent, unused test run with the foreground window unchanged
(`quiet_play.check_start`). **Within 30 s** its output's `graphics:` line must say "PCI bus 04"
and nvidia-smi must list it (or its child) on bus 04; otherwise it is quit at once.

**While it runs** (`play_lift_run.py`):
- **GPU 1 every second**, on its own thread: if anything busy appears on bus 04, our player is
  sent `quit` at once (within 2 s) and the run stops;
- **window rules (the owner's):** a change of `test_run_used` is only logged, because quiet mode
  drops the user's keys, clicks and pads; the run goes on. Our window coming to the front is
  noted for the timings;
- every 10 s, the load, frame, fps and GPU 1's memory and use are noted;
- a stop that the game's `run.log` names ends the run, with a capture.

**The route** (`play_screens.py`, scored by `play_match.ps1`, W-BATTLE2's metric unchanged, so
its limits hold): each press needs its screen twice, with these limits:

  | Screen | Limit |
  |---|---|
  | Notice | 1.5, and icon colour at least 30 |
  | Create data | 1.5, and panel at most 1 |
  | Title | 10 |
  | Part 1 | 2 |
  | Part 2 | 2.5 |
  | Part 3 | 4.5 |
  | Skip dialog | box at most 5, buttons at most 6, a margin of at least 10 |

  A screen that doesn't come stops the presses, and the run only watches.

**After the route** the scenario's step `watch` captures every 5 s until the limit (1,500 s) or
a line `end` added to `<run folder>\commands.txt`; a `press ...` line there is sent with captures
before and after. **The end is always the same:** the pipe's `quit`, then, if the player hasn't
exited 30 s later, our own process through the handle it was started with. Nothing else is ever
ended, and never by name.

**Route timings** (runs 48 to 51, no input after the route):

| Point | Time |
|---|---|
| Notice | about 64 s |
| Create data | about 67 s |
| Title | about 125 to 148 s |
| Route done | 265 to 304 s |
| Loading card | until about 380 to 450 s |
| Black frames | about 25 s |
| Battle starts | about 413 to 479 s |
| Tutorial appears (Right turns pages, Circle closes) | about 40 s after the battle starts |

For a measurement, watch for the battle in `game\captures`, wait 80 s with no input, then add
`end` to `commands.txt`. Sum the battle's window of the 10-second progress lines with
`py scripts/play.py summary <run folder> <from s> <to s>`: fps, the renderer's shares, the
measured times and timers, reads by kind (textures, streams, ...), draw buffers, batches, batch
times, new targets, the load noted by the run, and the refusal, fault and stop lines (a refused
draw stops the game without the survey). Other agents' work on the machine means no speed result
is clean unless the load matches. Raw logs aren't kept once their numbers are recorded.

The tests (`scripts/test_play.py`, no title or GPU) play a stand-in player on the real control
pipe with nvidia-smi faked, and score made-up frames with the real matcher:
`cd scripts; py -m unittest test_play test_quiet_play`.
