# README-GIF: the README's hero GIF (the psxrs launcher building and playing Tetris Forever and Neptunia)

Branch `wave-readme-gif` (from `gameplay-60fps` 3a9d7ce3, the launcher merge). Owner, 2026-12-04:
"clone the nxrs launcher ... then get a gif of that like we have for nxrs". Follows nxrs's
README-GIF wave (its `docs/waves/README-GIF.md` and `scripts/readme/hero_gif.py` v2). Titles: Tetris
Forever (PS5, PPSA25646) and Neptunia x SENRAN KAGURA: Ninja Wars (PS4, CUSA29604), from the sources
named in `target\packages\tetris-slots` and `neptunia-slots` (`manifest.json` `source`; nothing there
was written). Games on PCI bus 04 (`PSXRS_GPU_BUS=04`). Raw captures, builds, saves:
`build\README-GIF\` (not in git).

## Plan

`docs/images/readme/hero.gif`, 12 fps, about 35-40 s, looping, under 10 MB, all real, nxrs's look:
the launcher's library (PSXRS centred in the title bar, the blue accent) -> Tetris Forever's Build
(progress, sped up) -> Play -> the game: title, menus, Modern Marathon with pieces falling -> back in
the library, Neptunia's Build (sped up) -> Play -> the game: title, story, mission, Purple Heart in
combat. Every click magnified with a ring and a pulsing pointer, hard cuts, no captions (nxrs had
none). README: the centred `<img>` after the nav links, before the IMPORTANT note, as nxrs has it.

## Built

- The first `docs/images/readme/hero.gif` (36.0 s, 9.22 MB) built and played both games, with
  quick cuts through Tetris's menus and play and Neptunia's story and combat. It was replaced by
  the remake below; 960x592 (not nxrs's 960x540) is kept: the launcher's window could not be 16:9
  (below), and game frames are letterboxed into it (26 px black above and below).
- `README.md`: the centred `<img ... width="100%">` with alt text.

## Remake 2026-12-05: one game, its boot and title screens

Owner, 2026-12-05: "the gif start off good, but it gets bad when the game launches and it flashes a
bunch of screens. its also launching two games which is confusing. it just needs to show the build
and play process of one game, and it just needs to show the title screens like we did for nxrs."
Branch `wave-readme-gif2` (from `gameplay-60fps` 658cf6eb); captures in `build\README-GIF2\` (not
in git; the first wave's takes had been deleted, so everything was recorded again in one take).

- `docs/images/readme/hero.gif`: 960x592, 12 fps, 330 frames = 27.5 s, loops forever, 2.18 MB
  (2,181,303 bytes). The launcher part is the first GIF's design; the game part follows nxrs's
  (its v2 GIF: logo, then the title screen held): each screen held 2.4-2.8 s at real speed or
  slower, hard cuts between held screens only, no menus, no gameplay, no input sent to the game.
- Segments (output seconds / real seconds):
  1. library (one card); Build magnified, ringed, clicked; Cancel build: 3.8 / 6.0
  2. the build, sped up to "Build complete": 3.0 / 359.5 (~150x; the build took 6 min beside
     another agent's GTA VI build on the CPU)
  3. Play magnified, clicked; the card turns to Stop: 3.0 / 3.5
  4. Digital Eclipse: the crescent, then the logo: 2.8 / 1.8 (cut before its static-noise
     transition and its white flash at 16.5-18.5 s after start)
  5. Gold Master Series logo: 2.4 / 2.0
  6. the Tetris licence screen: 2.4 / 1.7 (the white photosensitivity notice after it is cut, as
     is the dim quote screen)
  7. the Tetris Forever title screen: fades in, then held to the end ("PRESS (button) TO
     PLAY", tetrominoes drifting behind): 10.0 / 10.0
- Recording: `record.py` now has one game, Tetris Forever, whose steps only wait (150 s, `shot
  title`, 30 s) with `game-shot` frames 4 a second throughout (the boot is about 70 s to the title
  on the build's first run); games run on PCI bus 02. `hero_gif.py`'s `BEATS` are the seven above
  (`P` is the player's start in the take); its tests: one game, waits and shots only.
- Machine: the owner's session was connected over RDP (not disconnected as in the first take);
  `--record` and `game-shot` were used all the same. Another agent's GTA VI `psxrs-build build`
  (24 jobs, below-normal) ran on the CPU through the take; bus 02 had no game but this one.

```powershell
py scripts/readme/record.py build/README-GIF2 --dist dist/psxrs --packages D:/Projects/psxrs/target/packages
py scripts/readme/hero_gif.py build/README-GIF2 --out docs/images/readme/hero.gif --sheet build/README-GIF2/hero-sheet.png
```

Verified: a contact sheet of every 1.5 s of the game's frames and sheets of every 0.25 s around
each logo and the title fade (the cut points), launcher sheets at the Build and Play clicks, and
a contact sheet of every third frame decoded back from the finished GIF
(`build\README-GIF2\gif-decoded-sheet.png`) plus full-size decoded frames of both clicks ("Build"
and "Play" legible in the magnifier, the build output's "Build complete. Your game is ready to
play."). Mean luminance of every decoded frame: highest 37 of 255; the only frame-to-frame jumps
above 4 are the three hard cuts (launcher to the Digital Eclipse logo, Gold Master to the licence
screen, the licence screen to the title fade). One game in every frame; no white or noise frame.

## How it was made (to remake it)

All real: this branch's `dist\psxrs` (`scripts/build/build.ps1 -KeepCache`: `psxrs.exe` beside
`psxrs-build.exe`), `PSXRS_DATA_DIR=build\README-GIF\data` (the launcher's library; the games' title
storage follows it), `PSXRS_SAVE_DIR=build\README-GIF\save`, `CARGO_TARGET_DIR=build\README-GIF\cache`
(the lift object cache: both builds compiled every object), the launcher's Build location
`build\README-GIF\out` (its `outputRoot`), the launcher at below-normal priority.

```powershell
py scripts/readme/record.py build/README-GIF --dist dist/psxrs --packages D:/Projects/psxrs/target/packages
py scripts/readme/record.py build/README-GIF --dist dist/psxrs --packages D:/Projects/psxrs/target/packages --take raw2 --games tetris
py scripts/readme/hero_gif.py build/README-GIF --out docs/images/readme/hero.gif --sheet build/README-GIF/hero-sheet.png
```

1. **Machine state.** The owner's session 1 was disconnected (`query session`; the console at
   LogonUI, 1024x600 at 96 dpi). PrintWindow returns black for GPU-presented windows there, so
   nothing was copied from a window: the launcher's frames are its own read-back (`--record`, new)
   and the games' frames are the player's retained frames (`game-shot` over the control pipe). The
   session had no audio output device (`waveOutGetNumDevs` 0); see G49 below.
2. **Add.** `record.py` writes the launcher's settings into the scratch `library.json` (Build location,
   build output shown, 24 jobs, Blue, dark, the window at 1024x600), then adds each game through the
   real Add game window: `psxrs.exe --record <setup> --show-add <source>`, UI Automation invokes the
   window's footer "Add game" (`--record` draws the window inside the main one, in its AccessKit tree;
   a dialog of its own has none). Those frames are not used.
3. **Record.** `psxrs.exe --record build\README-GIF\raw\launcher`; `uia.ps1` (Windows PowerShell,
   UIAutomationClient; one JSON line per command) invokes the cards' `Build <title>` and
   `Play <title>` and notes each control's rectangle, moved into the frame's pixels by the window's
   client origin, in `raw\events.jsonl`. The player the launcher starts is found as its new child;
   `record.py` sends the scenario's steps (`tetris-play`, `neptunia-play` in `scripts/scenarios.toml`)
   over its pipe and takes `game-shot` frames, 2 a second until the scenario's `setup` / `tutorial`
   shot and as fast as they come after it (Tetris ~10 a second, Neptunia ~1.5), each with its time in
   `raw\<game>\frames.times`; at the end it sends `quit` and closes the launcher with WM_CLOSE.
4. **Takes.** Take 1 (`raw`) built both games and played both, and is the source of every launcher
   segment. Its game runs did not reach play: they were the builds' first runs (no pipeline cache),
   Tetris's presses came before its menus took input and went to Chapter 1's videos, and Neptunia
   stopped on its logo at `waveOutPrepareHeader: MMRESULT 6` (G49, the second case). The games'
   segments are from later launches of the same builds through the launcher's Play: Tetris from take
   2 (`raw2`, 21:37), Neptunia from take 3 (`raw3`, 21:44, its scratch save removed first so the
   scenario's first-boot route applied). Take 2's Neptunia run was quit when the owner's session
   reconnected (21:43) and is not used.
5. **Compose.** `scripts/readme/hero_gif.py` (nxrs's design): `BEATS` maps beat seconds onto capture
   times per source (`SOURCES`: `raw/launcher`, `raw2/tetris`, `raw3/neptunia`), takes the newest
   frame at or before each output time, magnifies each click 1.8x (cubic ease, 0.45 s) with a ring in
   the launcher's accent (`#6fa8ff`), a pointer gliding in and a pulse at the point; one palette
   (`palettegen stats_mode=full`), `paletteuse dither=bayer:bayer_scale=4`, `-loop 0`. Every frame
   whose whole picture changes costs 40-50 KB; the two play beats step at 6 fps (`q=6`), which took
   the clip from 10.4 MB to 9.2 MB.

## Code changes

- **Launcher `--record <folder>`** (`launcher/src/ui/recording.rs`, `services/frame_record.rs`,
  flag, option, `constants/timing.rs`): while the window is open its frame is taken up to 12 times a
  second (`request_screenshot`; dialogs drawn inside the main window, as for `--screenshot`) and
  written as numbered PNG files on a thread of their own, with `frames.times`; queued frames are
  written before exit (5 s at most). Tests: the flag parses and keeps the window
  (`cli/options_tests.rs`), the writer writes numbered frames and their times in order
  (`services/services_tests.rs`). In the disconnected session the window draws about 2 frames a
  second, so the launcher's captures are at 2 fps (every launcher beat is a held picture or sped up).
- **G49 fixed: no audio device plays silent and says so.** `os::audio_output_present()`
  (`waveOutGetNumDevs`); a run on a machine without one opens no device, and a player's
  `lift-run.log` (and lift-run's stderr) begins `audio is silent: this machine has no audio output
  device, so none is opened; buffers are taken at the rate a device would play them`
  (`cli::test_run::silence`, tested). A device that is there at the start and goes away during the run
  (`MMSYSERR_BADDEVICEID` / `MMSYSERR_NODRIVER` from any `waveOut*` call: what take 1's Neptunia hit)
  plays on silently and says so once on stderr (`services/platform/audio_gone.rs`, tested with a fake
  device; any other device error still stops the run by name). Tests that compare lift-run's stderr
  exactly drop the no-device line (`tests/lift_package`, `tests/silent_audio.rs`), so they pass on
  machines with and without audio (CI has none). Seen working: both scratch players' `lift-run.log`
  carry the line; Tetris and Neptunia played from the launcher with no audio device.

## Verified

Read: sheets of every take's game shots (Tetris take 1's wrong route to Chapter 1's video, take 2's
title, menus and Modern Marathon; Neptunia take 1's logo, take 3's notice, title, story, White Heart,
tutorial and combat), sheets of the launcher frames at each click, the composer's contact sheet of
every half second, a sheet of every half second decoded back from the finished GIF, and full-size
frames decoded from it (the magnified Build with "Tetris® Forever" legible; Modern Marathon). No black
or blank frames, no half-drawn windows, no other program in any frame; PSXRS centred in the title bar
and the blue accent on every launcher frame. Gates: root `cargo fmt --all --check`, `cargo clippy
--all-targets -- -D warnings`, `cargo test --no-fail-fast`; launcher fmt, clippy, test; `py -m unittest
discover -s scripts -p "test_*.py"` (132 tests). `%LOCALAPPDATA%\psxrs` and `target\packages` were not
written; no launcher, player or capture process left running.

## Unproven

- The launcher is 1024x631 (its window cannot be wider than the session's 1024-pixel screen, nor
  shorter than its 600-point minimum), so the GIF is 960x592; a remake in a connected 3x session
  could record 16:9 at higher resolution with the same tools.
- Neptunia's frames came at ~1.5 a second (`game-shot` of a 1080p frame took ~0.6 s in that run;
  Tetris's ~0.1 s); the combat beat is 1.5x, so it reads as quick cuts rather than motion.

## Slips

- The first record run read the scratch `library.json` with the console's code page and wrote
  Tetris's title back as "TetrisÂ® Forever"; that take was abandoned and the title restored, and
  `record.py` reads and writes the library as UTF-8 (`uia.ps1` crosses its pipes as UTF-8).
- Two earlier add attempts invoked the strip's "Add game" (the dialog had no AccessKit tree), which
  opened a file picker; those launchers were ended by PID.

## Questions

None.
