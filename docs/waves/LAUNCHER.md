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

(filled in after the run)
