# 03 - Launcher contract

**Status: written at X10 (2026-11-30, wave `wave-x10`, with the nxrs launcher's LAUNCH-ENGINES wave).** The nxrs
launcher (`D:\Projects\RecompLauncherEngine\src\launcher`) drives `psxrs-build` as a child process, never a linked
crate (docs/00, the one boundary). The shape mirrors nxrs-build's contract v2
(`RecompLauncherEngine\docs\LAUNCHER_CONTRACT.md`, "v2"): subcommands, merged stdout/stderr, `@progress` and
`@result` machine lines, exit codes 0 ok / 1 failed / 2 bad arguments.

**No version gate.** `psxrs-build contract` lists the verbs below and carries no number. The launcher reads it only to
see whether the `relink` verb is there (W-HOST, 2026-12-01); it gates nothing else. The launcher and psxrs-build are built together; a version check was refusing nxrs
builds that would have worked (the launcher's issue L3), so neither engine has one.

## 1. Finding psxrs-build

The launcher looks, in order, at `PSXRS_BUILD` (a file or the folder holding `psxrs-build.exe`), the path chosen in
**Settings > Engine > psxrs-build** (also `nxrs.exe --psxrs-build <exe>`; saved as library.json `"psxrsBuild"`), then
a release's `psxrs-engine\psxrs-build.exe` beside `nxrs.exe`. Settings > Engine > Status shows whether it was found,
whether it runs, and its `doctor` checks. Ready to build a psxrs entry: psxrs-build found.

The standalone release script now produces `dist/psxrs/psxrs-build.exe` with its bundled
toolchain. That file can be selected through the existing setting/override above. Building this
distribution does not itself rebuild the separate nxrs launcher or change its saved engine path.

psxrs's own launcher (`launcher/`, `dist/psxrs/psxrs.exe`, wave LAUNCHER) drives the same verbs and
psxrs-build alone. It looks at `PSXRS_BUILD`, then its Settings > Engine choice (`--psxrs-build`,
library.json `"psxrsBuild"`), then the `psxrs-build.exe` beside `psxrs.exe`. Its library and artwork
are in `%LOCALAPPDATA%\psxrs` (`PSXRS_DATA_DIR`, which a game it starts inherits), builds go to
`<source folder>\psxrs\<name>`, and Build and Play act at once (no Web, Updates or DLC).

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
| Relink host | `relink --outdir <buildDir> -o <outputName> --machine` | section 8: `@progress\tlink\t<done>\t<total>`, then what was linked, and the same closing `@result` line as a build. The exit code decides |
| Whether it has Relink host | `contract` (3 s limit, after `doctor`) | a line starting `relink ` (a psxrs-build from before the verb has none) |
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
`run.log` and `lift-run.log` now go into a sibling `<package-folder-name>.host` directory
(for example `target/packages/tetris-slots.host`). On first normal play, the complete legacy
parent `psxrs.ini` is imported if no host-folder ini exists; the parent file stays intact.
Separate packages have separate preferences, preserved when a full build replaces the package:

1. It reads the manifest and probes the source it names: the window's caption is the game's title, its icon the
   game's `icon0.png`, and under the icon the title ID and version, all from the package or folder.
2. It opens the `front` window (docs/waves/P1.md: input, control pipe, metrics, captures, F1 help, F11 fullscreen,
   `psxrs.ini`, `run.log`), backend `lift`. HLE, input and Vulkan run on threads of this same
   host process. It starts `lift-image.exe` as the guest child, confined by the existing
   kill-on-close job, and continues past startup. `psxrs-lift-run.exe` is not spawned by play.
   `lift-run.log` records host identity and the terminal result; runtime stderr remains separate.
3. The window states the run under the details, and `run.log` records each change (`run: ...`):
   "Running the game (lift backend)…", or a named stop read from the run's error. Supported
   titles now render their own frames; current compatibility and performance are recorded in
   the ledger. Missing functions and other failures retain their actual reason. No frame is
   invented to stand in for missing game execution.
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

## 8. Relink host (`relink`, W-HOST, 2026-12-01)

`psxrs-build relink --outdir <dir> [-o <name>] [--priority below|normal] [--machine]` makes this psxrs-build the host
of a finished lift build. With `-o`, the build is `<dir>\<name>.exe` and `<dir>\<name>_data`. Without it, `<dir>` is
the package itself (a developer build), and no player is written. It does not need the source, translates nothing and
compiles no chunk. One image and split images (`lift-part-NN.dll`) both work, for either console.

What holds host code, and what happens to it:

| Part | Relink |
|---|---|
| `<name>.exe`, `psxrs-lift-run.exe` | replaced by this psxrs-build (each is a copy of it) |
| the runner (`runner.c`) inside `lift-image.exe` | generated again. If the image already holds it, it is kept, and the output says so. Otherwise the runner is compiled and linked with the kept objects (beside parts: with the dispatch table; the DLLs stay as they are) |
| `manifest.json` | the new hashes, and `link` (below) |

**Records.** A build records in the manifest's `link`: `protocol`, `code`, the entry point, the import addends, and
`image`, a key of what the image was linked from besides its objects. A build from before this has no `link`: its
entry point and addends are read from its `runner.c` and checked against the manifest's imports. Because nothing says
which runner its image holds, it is always linked once; after that it has a record.

**It needs a full build** (exit 1, `Cannot relink <name>: <why>. Build the game in full once ...`, nothing changed)
when:
- the generated code's header changed (or the package's copy was changed);
- an object is missing for this compiler, its flags and the kept source (each object's name is its cache key, and
  every key is worked out again);
- the fixed part of the dispatch table changed, or the code contract (`code`) did;
- with parts, a part's file is missing, or what the parts call in `lift-image.exe` changed;
- `runner.c` is missing, or gives no entry point and addends in a build that records none.

A native build is refused by name: it holds no host program and keeps no objects. A change to the translator that
changes only the code it generates does not stop a relink: the game keeps the code it was built with.

**All or nothing.** Everything is made in a folder beside the build, then moved into place with the manifest last; a
failure puts every file back. The files are held while they are replaced, so a running game is named (`... is in use`)
and nothing changes; psxrs-build never ends a game. psxrs.ini, saves and logs are not touched. If the process itself
is killed while the files are being moved, the build can be left incomplete: the old files are beside the new ones as
`<file>.psxrs-old-<pid>`, and a run refuses an image that the manifest does not name.

**Protocol.** `constants::relink::PROTOCOL` is the version of what the host and `lift-image.exe` say to each other. A
run whose package records another version is refused before the game starts; a package that records none counts as
version 1. A test fails when a message in the runner changes without a new version. A host from before this check
does not read the field, so it cannot refuse.

## 9. Development host loop and first host-controls milestone

```powershell
pwsh -NoProfile -File scripts/build/host.ps1 -Packages target/packages/tetris-slots
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe identity
# Normal visible play, only under the separately assigned window/GPU grant:
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe play .\target\packages\tetris-slots
```

The host-only script builds `cli --bin psxrs-build`, locked/offline, default Cargo parallelism,
in explicit ordinary `target`. It prints the absolute executable path, SHA256, embedded source
revision/dirty state, Rust compiler and protocol/code. Optional `-Packages` hashes every retained
package file before/after and validates image SHA256 and protocol/code against the selected host.
It neither translates/relinks a game nor publishes/prunes dist. Existing named players remain
copies of their earlier host until an explicitly scheduled `relink` (§8). Matching these fields
does not prove a future kept-object/compiler relink succeeds; no generated-code compiler runs
in this loop. Direct `play` uses the selected fresh host with the kept guest image.

Current normal Win32 controls (implemented; visible acceptance is recorded separately in the wave):

| Key / pipe | Effect |
|---|---|
| F1 / `controls` | Owned Controls window, above the game; game presentation continues. Temporarily windowed, parent disabled, physical input cleared and all game input shielded. Esc/F1/Backspace/child-X returns and restores fullscreen preference |
| F11 / Alt+Enter / `fullscreen 0|1` | Borderless fullscreen / restore; preference saved immediately. While Controls is open the request applies at dismissal |
| F4 / `cap 0|60` / `set fps_limit 0|60` | Toggle or set host-added wait, default60. Off removes only this wait; guest vblank, simulation and draws stay unchanged |
| F3 / `game-shot [path]` | Native-resolution **retained** game frame PNG; no-frame is an error |
| F8 / `fullres [path]` | Same retained native picture, distinct fullres filename |
| `shot [path]` / `shot window [path]` | Parent window PrintWindow capture; separate owned Controls/result windows are not composited into it |
| `capture <path>` | Compatibility path: retained game frame, otherwise shell PrintWindow |
| F5 / `diagnostics` | Text file: runtime state/log, observed imports/in-flight counts/latest caller and refusal, GPU availability/flips/GNM submits/accepted presents, CPU/private memory and source/effective input |
| F6 / `cheats`; F7 / `record` | Named unavailable feedback: VM and encoder remain future work |
| `get fps_limit|fullscreen`, `set fullscreen 0|1` | Read session preference / set and persist through the same action |

Host key repeats are suppressed. Action feedback goes to the title, status and run.log;
no action-result popup covers gameplay. F1 remains the explicitly requested Controls window.
WASD/IJKL drive sticks; opposing directions cancel. Keyboard aliases and separate physical/pipe
button holds release independently. Blur clears physical sources while keeping scripted holds;
Controls shields scripted holds too, and pipe presses/touches during help are refused by name.

Run directories become absolute once. Supplied relative capture paths resolve once beneath that
root; automatic names include time/PID/sequence. PNG/text publication refuses collisions and
never overwrites an existing output. Encoding/readback remains synchronous, and these are not
next-frame requests. Capture frame IDs, asynchronous bounded jobs, diagnostic stacks/pass dumps/
AGC submission counts, run-only settings/live reload, mouse/pad extensions, scenario changes and
native interactive adapters remain docs/10 work. Quiet `--test-run` still refuses physical keys
and visible Controls activation. P07a shutdown/present retirement remains a separate dependency.
