# LAUNCHER: psxrs's own launcher, ported from nxrs's

## Brief

Owner, 2026-12-04: "we need a launcher for psxrs. maybe clone the nxrs launcher and update the
branding and change the default color to our blue." Base `17219783` (`gameplay-60fps`), worktree
`D:\Projects\psxrs-launcher`, branch `wave-launcher`. Source: the nxrs launcher,
`RecompLauncherEngine` `origin/main` `d0849db9ca44d8f1e43325c401e8d8db101f6349`, `src/launcher`
(256 files), imported with `git archive` as one commit, then changed by Edit/Write.

## Decisions

- **Where:** `launcher/` at the root, its own workspace and Cargo.lock, building into
  `target/launcher`. Not under `crates/`: every folder there is a root workspace member, and
  nxrs keeps its launcher outside its crates the same way (`src/launcher`). `style.rs` walks the
  whole repository, so the 200/250-line rule covers it; no file needed an exemption (the nxrs
  files over psxrs's limits were the DLC, INI, Qt-library and 3DS tests, all removed).
- **Engine:** psxrs-build alone (docs/03). Found at `PSXRS_BUILD`, then the Settings choice
  (`--psxrs-build`), then beside `psxrs.exe`. `doctor` and `contract` (for `relink`) are asked off
  the UI thread; no version gate. psxrs-build gained nothing: `info --icon`, `build --machine`
  (`@progress` on stderr, `@result`), `relink`, `doctor` and `contract` already said all the
  launcher reads.
- **Data:** `%LOCALAPPDATA%\psxrs\library.json` and `artwork\`; `PSXRS_DATA_DIR` moves it (the same
  variable the player's storage follows, so a game started from a scratch launcher keeps its
  `data`/`temp` there too). nxrs's `%LOCALAPPDATA%\nxrs` is never read.
- **Accent:** Blue, the default and first: dark `#6fa8ff`, light `#1f5fbf`. The shared accent text
  (`#10180b` on dark, white on light) reads at 7.5:1 and 6.1:1; a test checks every accent in both
  modes against 4.5:1. Lime, Mint, Violet, Rose and Cyan stay selectable.
- **Branding:** window and class names, wordmark `PSXRS`, About (GitHub
  `github.com/ChrisColeTech/psxrs`; no website), startup log, manifest, child viewport ids. The
  icon is nxrs's gamepad tile (no wordmark in it) recoloured from lime to the blue.

## Kept and removed against nxrs

Kept: the library (gallery, list, Search & Filter, background art, artwork copies), Add game (a
`.pkg` or a game folder, also by drop), its card from `psxrs-build info --icon` (title, title ID,
icon), Properties (General, Build, Artwork; the player's `psxrs.ini` opens from Build), Build with
the dock, progress and log, Cancel (job object), Relink host, Play / Stop (the player
`<name>.exe`, detached; running games matched by full path), Open build folder, Open save folder
(`savedata\<user>\<title id>`), View game log (`<name>_data.host\run.log`), Remove from library
(and the build folder), Settings (Engine with status and doctor checks, Build defaults,
Appearance), the window chrome, the CLI verbs (`--build`, `--relink`, `--source`, `--doctor`,
`--smoke-build`, captures).

Removed, because psxrs cannot do them: nxrs-build and its engine.json, Keys and prod.keys,
Switch (NUP/NSP/XCI/NRO/extracted ExeFS) and 3DS sources and cards, Web builds and Play in
browser (server, pad bridge, shader translation), the Native/Web chooser (Build and Play act at
once), DLC, Updates, Import build, the Qt library migration and legacy folders, the build-folder
migration, the per-game INI writes (renderer, screen mode, controller layout, Play settings) and
the Controller and Play settings tabs.

Fixed on the way: the nxrs launcher's psxrs folder check (`eboot.bin` + `param.sfo`, or `app0` +
`param.json`) refused a PS5 root such as Tetris Forever's folder; it now takes the three layouts
`crates/package` `formats::folder::detect` reads. The `taskkill` fallback of a job-less cancel
is replaced by ending the child through a handle (psxrs's `style.rs` forbids naming it).

## Release and CI

`scripts/build/build.ps1` also builds `launcher/` into the same release target; the package
holds `psxrs.exe` beside `psxrs-build.exe`, and verification runs `psxrs.exe --version` and
`psxrs.exe --library <scratch> --doctor` (it must find the psxrs-build beside it). The PE audit
knows the window's system DLLs (`comctl32`, `dxgi`, `opengl32`, `uiautomationcore`). CI gains a
`launcher` job: fmt, clippy `-D warnings`, test.

## Tests

`cd launcher; cargo test`: 68 tests, about ten seconds once built. Model (paths, JSON, filters,
card states, names, psxrs-build's lines, doctor), services (build facts, deletion, save folder,
library file, sources by magic and layout), the fake engine as psxrs-build (build stream of
10,000 lines, failure reason, cancel ends the tree; relink and its refusals; info card; status
and choice), the CLI, and the window by its accessible names (menus hold only what psxrs does,
Properties' sections, Build and Play without a question, the blue default, accent contrast,
the wordmark).

## Verification

2026-12-04, worktree `dist\psxrs` from `scripts/build/build.ps1 -KeepCache` (validated, including
the new launcher checks), scratch data `build\LAUNCHER\data` (`PSXRS_DATA_DIR`), saves
`build\LAUNCHER\saves` (`PSXRS_SAVE_DIR`), Build location `build\LAUNCHER\out`, jobs 24,
`PSXRS_GPU_BUS=04` (both cards idle, none of the owner's programs running). The launcher was
driven through its AccessKit tree with UI Automation and its own `--show-add` hook; every
process was closed by its control pipe or by PID.

| Step | Result |
|---|---|
| `--show-add <Tetris folder>` | Add game window: `Tetris® Forever`, GAME FOLDER, title ID `PPSA25646` from `psxrs-build info`; PSXRS wordmark, blue accent, Engine ready |
| UIA: Add game | entry saved (title ID, cover copied into `artwork\`), build folder `out\psxrs\Tetris Forever`; card "Build needed" |
| UIA: card Build | `psxrs-build build <src> --outdir … -o "Tetris Forever" --jobs 24 --machine`; status bar "Compiling native code 20/146" with the bar; 3 min 35 s, `@result ok`, 38463 functions, 146 objects, output sha256 `194ec484…0218`; card "Ready to play" |
| UIA: card Play | `Tetris Forever.exe` started detached from the build folder; card Stop, status "Running", "Game launched"; its run.log: shell, control pipe, `run: Running the game (lift backend)` |

Captures (`build\LAUNCHER\shots`, not committed): `01-add-game`, `02-library`,
`03-build-progress`, `04-ready`, `05-running`, `06-game-a` (intro), `06-game-b` (title screen).

**What the environment did not allow.** Session 1 was disconnected (the console at LogonUI,
1024x600 at 96 dpi), so `PrintWindow` returned black for every GPU-presented window (launcher
and game alike). The launcher captures are its own `--screenshot` frame read-back (dialogs drawn
inside the main window); the game captures are the player's `game-shot` (retained frames). The
same session has no audio endpoint, so the launcher-started run stopped at `host audio
waveOutOpen: MMRESULT 2` (named in run.log; the launcher showed it running until it was quit
through its pipe). The launcher-built player then ran with `play <name>_data --silent-audio` on
bus 04: the intro quote at 59.8 FPS about 45 s in, the title screen ("PRESS X TO PLAY") by
75 s, then quit through the pipe.

Side finding for the ledger: a run without an audio device stops at `waveOutOpen` instead of
playing silently; a player started by the launcher (no arguments, docs/03 §5) has no way to ask
for `--silent-audio`.

Gates: launcher `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`
(68 tests); root workspace fmt, clippy, test (with `style.rs` over `launcher/`); `py -m unittest
discover -s scripts -p "test_*.py"` (124 tests; one failure on the first run while the Tetris
build loaded every core, all pass on the rerun).
