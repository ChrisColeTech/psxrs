# Agent Guide — psxrs

psxrs relinks PlayStation 4 and PlayStation 5 games into native programs with the game's x86-64
lifted to C (nxrs's translator techniques) against reimplemented system libraries and a Vulkan GPU
stack for GNM (PS4) and AGC (PS5). It is a standalone Rust implementation.

This file holds the rules; each is stated once here, and it wins over anything another doc says.
The plan is `docs/01-PLAN.md`, the architecture `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md`, the
delegation protocol `docs/04-DELEGATION-PROTOCOL.md` (read before any wave, send-back or audit),
the ledger `docs/05-LEDGER.md` (one doc per wave under `docs/waves/`), and the format study
`docs/02-PS4-RECOMP-STUDY.md`. Every rule applies to every crate; there is no legacy exemption.

## Layout

- Root workspace: `crates/package` (containers and metadata → `Game`), `crates/front` (nxrs-parity
  window/input/control/metrics/capture/help), `crates/config`, `crates/build`, `input`, `loader`,
  `translator` + `runtime` (C-lift primary), `relinker` + `runtime_native` (run-in-place
  secondary), `os`, `gpu`, `shader`. Full graph: docs/00 §1.
- Layer order inside a crate: `constants` → `model` → `formats` → `services` → commands.
- A launcher drives `psxrs-build` as a child process, never a linked crate. psxrs's own launcher
  (`psxrs.exe`, ported from nxrs's) is `launcher/`: its own workspace and Cargo.lock, building
  into `target/launcher`, never a member of the root workspace.

## Commands

```powershell
cargo build --release        # the workspace, including psxrs-build
cargo test                   # seconds-fast; real dumps opt-in via PSXRS_DUMP_PS4 / PSXRS_DUMP_PS5
cargo fmt --all --check      # CI runs fmt, clippy --all-targets -- -D warnings, and cargo test
cd launcher; cargo test      # the launcher (a fake psxrs-build, egui_kittest); fmt, clippy too
pwsh -File scripts/build/build.ps1             # validated dist/psxrs; lean Cargo caches by default
pwsh -File scripts/build/build.ps1 -KeepCache  # keep caches; -Jobs; -LlvmMingw on Windows
pwsh -File scripts/build/prune.ps1 -BudgetGB 5 -KeepDays 14 -WhatIf
pwsh -File scripts/build/tests.ps1            # CPU-only temporary packaging/prune fixtures
```

On the Mac (zsh): `cargo check --workspace --all-targets --locked`, the same clippy and fmt,
`PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo test --workspace`,
`cargo run -p cli --bin psxrs-build -- doctor`, `cd launcher; cargo test --locked`. The
release, prune and fixture commands above support native arm64 PowerShell 7 on macOS.
The Mac release validates the packaged loader and driver via the launcher's headless doctor.

Release scripts own `target/cargo-release` and stage before publishing `dist/psxrs`; never remove
`target` wholesale (it also holds games). Prune keeps packages, game objects, tools, unknown paths
and user data, refuses links and active users, and never deletes branches or worktrees. Normal
interactive play: `dist/psxrs/psxrs-build.exe play target/packages/neptunia-slots`.

## Code

- 200 lines per source file, 250 per test, wrapped at 100 columns; split by concern. Enforced by
  `crates/build/tests/style.rs` over the whole workspace; its exemptions table (docs/00 §6) stays
  empty until a file earns a row.
- `rustfmt` max_width 100; `cargo clippy --all-targets -- -D warnings` clean.
- No `unwrap`/`expect`/`panic!`/`todo!` in production; tests may (`clippy.toml`).
- `unsafe` only in `services/platform`, each block with a `// SAFETY:` line.
- No `utils`/`helpers`/`misc`/`common` modules; snake_case file names; words, sizes, magics and
  limits in `constants/`.
- **No silent stubs, no invented evidence**: an HLE function does the real work (validate inputs,
  write outputs, return the modeled result). A constant no console measurement covers comes from
  the references and is marked `reference-matched` in the code; a value invented by nothing,
  writing no output while returning success, or faked verification is forbidden. A function with
  no defensible behavior fails by name; a verb that has not landed refuses and says why.
- **References** (owner, 2026-12-12): working functionality in a reference is ported properly,
  GPL code included; psxrs stays MIT. No per-file attribution headers and no reference citations
  in source (no other project's name, file or line).
- Errors name the file, the offset and the field. Sources are read by their bytes, never by name
  order.
- One `\x7FCNT` reader serves both consoles; nothing in `front` or `build` names a console.

## Editing, commits and branches

- Change files with the editor tools (Edit for existing, Write for new), one file at a time. Never
  write a script to write a file (no Python/Node/shell program rewriting `.rs`, `.toml` or `.md`;
  no multi-file replace batches). `cargo fmt` is the only bulk rewrite.
- Commits use the configured identity (`ChrisColeTech <chris@chriscole.tech>`), never an agent
  identity. A commit may carry one `Co-Authored-By: …` trailer naming the model that did the work,
  as given in the session's delegation prompt; never copied from a document or history, omitted
  when not known. Before a merge, check `git log --format=%(trailers:key=Co-Authored-By)`.
- Branches (owner, 2026-12-04 and 2026-12-08): wave branches merge into `gameplay-60fps`, pushed
  after each merge; CI runs on every push. `main` moves only when GTA VI is playable, in one
  fast-forward to a pushed `gameplay-60fps` commit whose CI is green, after a Tetris and a Neptunia
  relink-and-run regression pass.
- After acceptance and merge, delete run captures, raw logs and disposable wave outputs; remove the
  worktree and merged branch. Keep game builds and concise results; no `target/` archives. There
  are no harness picture references (owner, 2026-12-04); `PSXRS_REFERENCES_DIR` is not read.

## Verifying and running

- Verify by running the real thing. The default test run stays seconds-fast; heavy runs are
  opt-in, and GPU/window tests stay off outside a GPU grant (`PSXRS_VULKAN=1` on the Mac).
- Verify a window with a capture of that window, never a screen copy: `PrintWindow` on Windows (3x
  scaling here); on the Mac the in-process capture through the control socket (a Unix socket,
  `nc -U`), never `screencapture`. Close by PID (Mac: the socket's `quit`, then check the PID).
- A user-requested play or demo uses the normal interactive player, not `--test-run`; say whether
  a window was observed or only its process/control status checked.
- The shell and harness keep nxrs parity: control channel, metrics/stats, captures, help, input,
  graceful exit; `scripts/play.py` scenarios produce report.md, sheets, route checks, anomalies and
  `--faults`. Every build, run and report names the `lift` or `native` backend.
- No throwaway temp builds of games; builds land in the normal `target/`.

## Machine

- **GPU grants.** The lead assigns every GPU run; agents never claim an idle GPU. A grant names the
  wave, the GPU, the command, the timeout and the owned PIDs; release it only after its processes
  exit. Active allocations: docs/05-LEDGER.md (Windows), docs/14-MACOS-LEDGER.md (Mac).
  - Windows: both cards are used. Speed A/Bs run on bus 04, interleaved A, B, A, B; non-speed runs
    (play routes, captures, correctness fixtures) on bus 02 at the same time. Bus 02 drives the
    monitor. Never run beside the owner's game on that GPU. After a driver reset, preserve
    the failed run's evidence, verify driver recovery and process exit, then continue with
    the next bounded grant without waiting for owner approval.
  - Mac: one GPU (M2 Ultra, integrated) that drives the display; no buses, no `PSXRS_GPU_BUS`; one
    agent GPU/window run at a time. The owner's game may run alongside (owner, 2026-12-10): don't
    block on it or ask to close it.
- Don't wait for a quiet machine (owner, 2026-12-02); record concurrent load with timings.
  CPU-only work may run beside a GPU run; one heavy build/test gate at a time, assigned by the lead.
- Kill by PID only: never `taskkill /IM`, `killall` or `pkill`.
- Python: `py` on Windows, `/opt/homebrew/bin/python3` or `/usr/bin/python3` by path on the Mac
  (never a project virtualenv), always with `PYTHONDONTWRITEBYTECODE=1`. `rg` everywhere;
  `fd`/`bat`/`eza` on Windows only; disk on the Mac with `df -h`.
- **Dumps are read-only and stay outside the repo**: never copy them, write into them or build in
  them; point the env variables at them. Windows: `P:\Games\PS4\DUMPS`, `E:\Games\PS5\...`. Mac:
  `/Users/chris/games/` `inFAMOUS-First-Light/CUSA00575` (+ `-patch`) and
  `inFAMOUS-Second-Son/CUSA00223` (+ `-patch`); the `DLC/` folders are out of scope. `show` and
  `play` on a folder source write `psxrs.ini`/`run.log` to a sibling `<folder>.host` (M3).
- Owner revision (2026-12-10): the active First Light implementer has standing authority to
  resolve all blockers to correct gameplay at about 60 fps; related file changes, tests, builds,
  profiles and game runs need no repeated approvals. Record commands, bounds, PIDs and results in
  the wave report; escalate only genuine owner decisions.

## Mac toolchain

- Vulkan is the LunarG SDK at `~/VulkanSDK` with two drivers chosen by `VK_DRIVER_FILES`: MoltenVK
  (default) and KosmicKrisp (fallback; its Metal compiler dies on large compute modules, docs/13
  §0.3). GPU tests run on both; the wave doc lists each driver's differences.
- The lift compiler is `PSXRS_CC`, else `xcrun --find clang`; `-ffp-contract=off` is mandatory.
  The floor is macOS 14.4: `MACOSX_DEPLOYMENT_TARGET` in both workspaces' `.cargo/config.toml`,
  `-mmacosx-version-min=14.4` in the lift `FLAGS`. No Rosetta 2. Signing is ad hoc only.
- Never commit `.DS_Store`.
