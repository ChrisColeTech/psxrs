# psxrs

A standalone recompiler project: PlayStation 4 and PlayStation 5 games relinked into native Windows
programs, using C-lift or run-in-place CPU backends, with reimplemented system libraries and a Vulkan
GPU stack for GNM (PS4) and AGC (PS5). The CLI exposes a child-process launcher contract; this is not
a claim of completed launcher integration. A clean implementation in Rust: rps5e, AnyPS5, PS4Recomp,
shadPS4 and pkg-to-anyps5
are the references we read; the code here is written new. MIT licensed.

Status: C-lift and the GPU/shader paths render real titles. The native backend remains experimental
and has not reached its first rendered frame. Neptunia has reached an actual encounter with observed
movement, camera and sword-hit feedback; Tetris Forever has reached Time Warp with board controls.
These bounded checks do not establish complete game compatibility or sustained 60 fps. Presentation
lifecycle and performance work remains open. The plan and verification lines: `docs/01-PLAN.md` and
`docs/09-60FPS-PLAN.md`.
The study everything here came from: `docs/02-PS4-RECOMP-STUDY.md`.

## Build

```powershell
pwsh -File scripts/build/build.ps1             # optimized release, then lean Cargo-cache cleanup
pwsh -File scripts/build/build.ps1 -KeepCache  # retain caches for incremental builds
pwsh -File scripts/build/prune.ps1 -BudgetGB 5 -KeepDays 14 -WhatIf
cargo test                     # seconds-fast unit and CLI tests
cargo fmt --all --check        # CI also runs clippy --all-targets -- -D warnings
pwsh -File scripts/build/host.ps1 -Packages target/packages/tetris-slots # host-only iteration
pwsh -File scripts/build/tests-host.ps1       # CPU-only host identity/package fixtures
```

Release builds require PowerShell 7, installed x64 MSVC/Rust tools and cached locked Cargo
dependencies (the build is offline). All logical cores are used unless `-Jobs N` is supplied.
`-LlvmMingw <folder>` overrides the local developer toolchain source, whose default is
`D:\Projects\RecompLauncherEngine\build\tools\llvm-mingw`. No tools are downloaded or installed.

The release scripts build in `target/cargo-release`, hash-check a staged distribution, relocate it to a
path with spaces, run `contract`/`doctor`, and compile/link/run a synthetic C smoke before publishing
`dist/psxrs`. An unsuccessful build or validation leaves the previous distribution in place.
The distribution contains `psxrs-build.exe`, `native-run.exe`, required app-local runtime DLLs,
license/provenance files, x64 llvm-mingw, and `release.json` with commit/dirty state and file hashes.
The bundled compiler resolves relative to the executable after relocation; `PSXRS_LLVM_MINGW`
remains an explicit override. Windows system components and a suitable Vulkan driver are host needs.

After successful publication, default lean removes the entire marker-owned `target/cargo-release`
directory, including duplicate executables, plus eligible ordinary Cargo caches/stale stages.
`-KeepCache` retains the owned target and caches; failed publication never reaches lean cleanup.
Standalone prune preserves ordinary release binaries and selects only recognized cache subdirectories
and marked stale stages. Both validate the complete deletion plan against live executable paths
before removing anything: a running selected test/tool causes refusal, without killing it.
They preserve `target/packages`, other game build/object data, tools, unknown directories and user data;
links are refused and `-WhatIf` makes no filesystem changes. Protected-package or sibling-prefix
processes are not mistaken for selected cache users. No whole-target deletion/archive or automatic
branch/worktree deletion is performed.

For host-only changes, `scripts/build/host.ps1` builds only `cli --bin psxrs-build` in ordinary
`target/x86_64-pc-windows-msvc/release`, using default Cargo parallelism. It prints the exact
absolute executable path/SHA256 and source identity; `-Packages` checks every package file
unchanged and validates image/hash and protocol/code compatibility. It performs no game relink
or dist publication. Use that explicit executable for development play; a named player remains
its earlier copied host until the separately scheduled `relink` command in docs/03 §8.

## Use

```powershell
.\dist\psxrs\psxrs-build.exe contract
.\dist\psxrs\psxrs-build.exe doctor
.\dist\psxrs\psxrs-build.exe play .\target\packages\neptunia-slots
.\dist\psxrs\psxrs-build.exe play .\target\packages\tetris-slots
```

`play <package>` is the normal interactive game window, with keyboard/pad input and audio;
it has no `--test-run` flag in these commands. The packages retain their original source paths,
so those game dumps must still be available. Release validation itself does not launch a game.

Automated scenarios use `target/packages/{neptunia-slots,tetris-slots,neptunia-native}` and
input references under `%LOCALAPPDATA%/psxrs/references`; set `PSXRS_REFERENCES_DIR` to relocate
that small reference set. Explicit absolute scenario reference paths and `--source`/`--exe`
overrides remain available. `play.py` prefers `dist/psxrs` executables when present. Quiet
`--test-run` verification is separate from a requested visible play/demo.

### First Win32 host-controls milestone

The development host implements **F1 owned Controls**, F11/Alt+Enter fullscreen, **F4 host cap
60/off**, **F3/F8 retained game PNGs**, and **F5 diagnostic text files**. Results appear in an
action result in the title, status and log, without a popup covering the game. F6 cheats and F7 recording explicitly
report their pending VM/encoder. These features have CPU/file tests; live Vulkan/DPI/input
acceptance remains unproven pending a window grant (see `docs/waves/X9-HOST-CONTROLS.md`).

WASD = left stick, IJKL = right stick; arrows = D-pad; X/Space = Cross, Z = Circle,
C = Square, V = Triangle, Q/E = L1/R1, 1/3 = L2/R2, Enter = Options. Help clears physical
holds and shields guest input; Esc/F1/Backspace/child-X dismiss it without quitting the parent.
Host toggles suppress key repeat. The cap changes only host-added waiting, never guest vblank.

Normal play stores lossless settings/logs/captures in a sibling `<package>.host` directory,
importing the legacy parent ini once. `PSXRS_RUN_DIR` overrides run output; test runs keep their
existing isolated folder. Capture names are collision-safe, and supplied relative paths resolve
once under the absolute run root. Pipe `shot [path]` is window PrintWindow; `game-shot`/`fullres`
are retained game pictures; legacy `capture <path>` keeps game-then-window behavior.
These captures are synchronous retained snapshots, **not next-frame capture**. Full H04 capture
jobs/identity, complete diagnostics/settings/input, recording/cheats, scenarios and P07a shutdown
remain explicit follow-on work in docs/10. `diagnostics`, `controls`, `cap 0|60` and
`fullscreen 0|1` use the same host actions as keys; `help` lists the complete pipe grammar.

Verification against real dumps is opt-in through environment variables (`PSXRS_DUMP_PS4`,
`PSXRS_DUMP_PS5`); the default test run needs nothing.

## Rules

Read `AGENTS.md` (short) and `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md` (full) before changing anything.
Delegated work follows `docs/04-DELEGATION-PROTOCOL.md`. The ledger is `docs/05-LEDGER.md`.

## Credits

| Project | What we took |
|---|---|
| nxrs | the plan's home, style rules, launcher contract shape, front/keyboard/owned-help behavior and pad/media ports; exact source revisions in `PROVENANCE.tsv` |
| PS4Recomp | the format studies behind docs/02, the GNM/HLE order of work, the C-emitter's lessons |
| shadPS4 / shadPS4Plus | shader recompiler design, the PS4 fake-package chain, `cpu_patches` facts |
| AnyPS5 | the relink-to-native model, the GCN-through-RDNA shader design, the run-in-place precedent |
| rps5e | native-execution runtime facts: TLS trampolines, the red zone, SIGILL emulation |
| pkg-to-anyps5 | the PS5 package format layers and the safety rules psxrs adopts |
| OpenOrbis / ps4libdoc | PS4 module and NID facts |
