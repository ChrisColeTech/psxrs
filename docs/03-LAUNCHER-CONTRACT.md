# 03 - Launcher contract

**Status: written at X10 (2026-11-30, wave `wave-x10`, with the nxrs launcher's LAUNCH-ENGINES wave).** The nxrs
launcher (`D:\Projects\RecompLauncherEngine\src\launcher`) drives `psxrs-build` as a child process, never a linked
crate (docs/00, the one boundary). The shape mirrors nxrs-build's contract v2
(`RecompLauncherEngine\docs\LAUNCHER_CONTRACT.md`, "v2"): subcommands, merged stdout/stderr, `@progress` and
`@result` machine lines, exit codes 0 ok / 1 failed / 2 bad arguments.

**No version gate.** `psxrs-build contract` lists the verbs below for a person or a script; it carries no number and
the launcher never asks it. The launcher and psxrs-build are built together; a version check was refusing nxrs
builds that would have worked (the launcher's issue L3), so neither engine has one.

## 1. Finding psxrs-build

The launcher looks, in order, at `PSXRS_BUILD` (a file or the folder holding `psxrs-build.exe`), the path chosen in
**Settings > Engine > psxrs-build** (also `nxrs.exe --psxrs-build <exe>`; saved as library.json `"psxrsBuild"`), then
a release's `psxrs-engine\psxrs-build.exe` beside `nxrs.exe`. Settings > Engine > Status shows whether it was found,
whether it runs, and its `doctor` checks. Ready to build a psxrs entry: psxrs-build found.

## 2. Which sources are psxrs's

Decided by the launcher from the container's bytes and files, never by a name: a `.pkg` starting `\x7FCNT` (PS4) or
`\x7FFIH` (PS5), or a game folder holding `eboot.bin` + `sce_sys/param.sfo` (a plain root) or `app0` +
`sce_sys/param.json` (a dump tool's layout). Such an entry is saved with `"engine": "psxrs"` and its `"titleId"`.
psxrs-build itself refuses anything its probe cannot read, by name (docs/00 §2).

## 3. The verbs the launcher runs

Program: psxrs-build; working directory: its folder; stdout and stderr merged; no keys are passed.

| What | Arguments | Lines the launcher reads |
|---|---|---|
| Card (Add game) | `info <source> --icon <png>` (20 s limit) | `title id: <id>`, `title: <title>` (also `console:`, `version:`, `content id:`); the source's `icon0.png` written to `<png>`, then `icon: <png>`. Exit 1 with `psxrs-build: <reason>` when the source cannot be read or carries no icon |
| Build | `build <source> --outdir <buildDir> -o <outputName> --jobs <n> --machine` | `@progress\t<stage>\t<done>\t<total>` on stderr, stages `load`, `translate`, `generate`, `compile` (units done of all, cache hits counted), `link`; the summary lines (`backend: lift`, `output:`, `functions:`, ... `output sha256:`); one final `@result\tok\t<buildDir>\<outputName>.exe` or `@result\terror\t<reason>` (with `--machine` only). The exit code decides |
| Status (Settings) | `doctor` (10 s limit) | one `ok   <check>` / `FAIL <check>` line per check: the lift compiler (llvm-mingw clang and its version), free memory for compilers; exit 1 when one fails |

`build` also takes `--backend lift|native` (lift by default; `-o` only with lift) and `--priority below|normal`
(below by default: the build and every compiler run at Below Normal inside a job object); flags may come in any
order after the source. The developer order `build <source> --backend <b> --outdir <dir>` is the same verb.
Cancel: the launcher ends the process tree; the job object ends the compilers with it.

## 4. The build folder

With `-o <outputName>` the lift package goes into `<buildDir>\<outputName>_data\` (nxrs's layout: `<name>.exe` beside
`<name>_data`), so a build replaces only that folder and never the launcher's build log, `psxrs.ini` or the logs
beside it. The package is staged into a sibling folder and renamed over `<outputName>_data` when the build succeeds
(a failed build leaves the previous one). A finished build holds:

| File | What |
|---|---|
| `<outputName>.exe` | the player: psxrs-build itself under the game's name (section 5) |
| `<outputName>_data\lift-image.exe` | the lifted program (the game's x86-64 as C, compiled and linked) |
| `<outputName>_data\manifest.json` | the build's manifest: backend `lift`, the source it was built from, hashes, modules, imports |
| `<outputName>_data\psxrs-lift-run.exe` | the headless runner (`lift-run` of its folder; developer use and harness) |
| `<outputName>_data\runner.c`, chunk sources and objects | the build's own inputs |
| `<outputName>.build.log` | the launcher's log of the build (written by the launcher, not by psxrs-build) |

Without `-o` (developer use) the package is `<buildDir>` itself, replaced whole. The launcher counts the build as
there when `<outputName>.exe` and `<outputName>_data\` with `lift-image.exe` and `manifest.json` are. The game's data
is read in place from the source the manifest names (docs/01 Q4); the build folder holds no copy of it. The launcher
writes no settings file: the player keeps its own `psxrs.ini`.

## 5. Play

The launcher starts `<buildDir>\<outputName>.exe` with no arguments, working directory `<buildDir>`, detached.
Started with no arguments under a name other than `psxrs-build` and with `<its name>_data\manifest.json` beside it,
the program plays that package (the same as `psxrs-build play <buildDir>\<outputName>_data`); `psxrs.ini`,
`run.log` and `lift-run.log` go into the folder holding the package (`<buildDir>`):

1. It reads the manifest and probes the source it names: the window's caption is the game's title, its icon the
   game's `icon0.png`, and under the icon the title ID and version, all from the package or folder.
2. It opens the `front` window (docs/waves/P1.md: input, control pipe, metrics, captures, F1 help, F11 fullscreen,
   `psxrs.ini`, `run.log`), backend `lift`, and runs `psxrs-build lift-run <package>` inside a kill-on-close job
   past the startup boundary (`PSXRS_X5_CONTINUE=1`), its output in `lift-run.log`.
3. The window states the run under the details, and `run.log` records each change (`run: ...`): "Running the game
   (lift backend)…", then where it stopped, read from lift-run's error line. Today every title stops at
   `sceVideoOutOpen` (no graphics until X6), which the window says as the run's state: "Stopped at sceVideoOutOpen:
   the game asked to open its video output, and psxrs has no graphics yet (the GPU slice, X6). This is where psxrs
   ends today; it is not a crash." Another unimplemented function is named the same way; any other stop carries
   lift-run's reason. No frame is drawn that the game did not draw.
4. Closing the window (X, Escape, the control pipe's `quit`, or the launcher's Stop) ends the run's processes.

The launcher's running-game watch sees `<outputName>.exe` by its full path, as for an nxrs game.

## 6. What the launcher does not offer for psxrs entries

Web (Build and Play): disabled with its reason ("psxrs-build builds this game as a Windows program only, for
now"); the wasm lane is W-L4, on request. Updates and DLC: none (docs/01, deferred). Import build: not offered for a
psxrs build folder.

## 7. Errors

Every failure is one sentence naming the file, the offset or the field (docs/00 §2), printed as
`psxrs-build: <reason>` on stderr, and as `@result\terror\t<reason>` with `--machine`. The launcher shows the
reason; its build log keeps every line.
