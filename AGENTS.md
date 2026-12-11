# Agent Guide — psxrs

psxrs relinks PlayStation 4 and PlayStation 5 games into native programs with the game's x86-64 lifted
to C (nxrs's translator techniques) against reimplemented system libraries and a Vulkan GPU stack for
GNM (PS4) and AGC (PS5). It is a standalone Rust implementation.

The plan and its verification lines are `docs/01-PLAN.md`; the rules are `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md`;
delegated work follows `docs/04-DELEGATION-PROTOCOL.md` (binding, strictly enforced — read it before any
wave, send-back or audit). The ledger is `docs/05-LEDGER.md`; one doc per wave under `docs/waves/`.
The full study behind every format fact is `docs/02-PS4-RECOMP-STUDY.md`.

**Every rule applies to every crate from the first commit** — psxrs is new code; there is no legacy
exemption like nxrs's engine has.

## Layout

- Root workspace: `crates/package` (containers and metadata → `Game`), `crates/front` (nxrs-parity
  window/input/control/metrics/capture/help), `crates/config`, `crates/build`; later: `loader`,
  `translator` + `runtime` (C-lift primary), `relinker` + `runtime_native` (run-in-place secondary),
  `os`, `gpu`, `shader`. Full graph: docs/01 §1 and docs/00 §1.
- Layer order inside a crate: `constants` → `model` → `formats` → `services` → commands. `unsafe` only in
  `services/platform`, with `// SAFETY:` lines.
- One boundary, at X10: a launcher drives `psxrs-build` as a child process, never a linked crate.
  psxrs's own launcher (`psxrs.exe`, ported from nxrs's) is `launcher/`: its own workspace and
  Cargo.lock, building into `target/launcher`, never a member of the root workspace.
- Files ported from nxrs get a `PROVENANCE.tsv` row (psxrs path, nxrs path, nxrs commit).

## Commands

```powershell
cargo build --release        # the workspace, including psxrs-build
cargo test                   # seconds-fast; real dumps opt-in via PSXRS_DUMP_PS4 / PSXRS_DUMP_PS5
cargo fmt --all --check      # CI runs this, clippy --all-targets -- -D warnings, and cargo test
cd launcher; cargo test      # the launcher (seconds: a fake psxrs-build, egui_kittest); fmt, clippy too
pwsh -File scripts/build/build.ps1             # validated dist/psxrs; lean Cargo caches by default
pwsh -File scripts/build/build.ps1 -KeepCache  # keep caches; -Jobs and -LlvmMingw overrides
pwsh -File scripts/build/prune.ps1 -BudgetGB 5 -KeepDays 14 -WhatIf
pwsh -File scripts/build/tests.ps1            # CPU-only temporary packaging/prune fixtures
```

Release scripts own `target/cargo-release` and stage before publishing `dist/psxrs`; never
remove target wholesale (it also holds games). Prune preserves packages, game objects, tools,
unknown paths and user data, refuses links/active users, and never deletes branches/worktrees.
Normal interactive play: `dist/psxrs/psxrs-build.exe play target/packages/neptunia-slots`.

`crates/build/tests/style.rs` enforces the line limits (200 source, 250 test, wrapped at 100 columns) over
the whole workspace; its exemptions table lives in docs/00 §6 and stays empty until a file earns a row.

## Rules that bite (full text: docs/00)

- 200 lines per source file, 250 per test, wrapped at 100 columns; split by concern.
- `rustfmt` max_width 100; `cargo clippy --all-targets -- -D warnings` clean.
- No `unwrap`/`expect`/`panic!`/`todo!` in production; tests may (`clippy.toml`).
- `unsafe` only in `services/platform`.
- No `utils`/`helpers`/`misc`/`common` modules; snake_case file names; words, sizes, magics and limits in
  `constants/`.
- **No silent stubs, no invented evidence**: an HLE function does the real work (validate inputs, write
  outputs, return the modeled result); constants without console measurement come from the references and
  are recorded `reference-matched` in the ledger; a value invented by nothing, writing no output while
  returning success, or faked verification is forbidden. A function with no defensible behavior fails by
  name; a verb that has not landed refuses and says why.
- No per-file attribution headers; credits in README + `LICENSES/`; ported nxrs files in `PROVENANCE.tsv`.
- Errors name the file, the offset and the field. Sources are read by their bytes, never by name order.
- One `\x7FCNT` reader serves both consoles; nothing in `front` or `build` names a console.

## How to edit this repository

- Change files with the editor tools (Edit for existing, Write for new), one file at a time, so every
  change is a readable diff.
- Branches (owner, 2026-12-04): wave branches merge into the feature branch `gameplay-60fps`, which
  is pushed after each merge; GitHub CI runs on every branch push. `main` moves (fast-forward to a
  pushed `gameplay-60fps` commit) only after that commit's CI is green. Nothing lands on `main`
  directly. **Owner, 2026-12-08: GTA VI work reaches `main` in one merge when GTA VI is
  playable, not change by change.** Until then `gameplay-60fps` is the integration branch (it is
  pushed and CI runs on it) and `main` stays where it is; before that merge a Tetris and a
  Neptunia regression pass (relink and run) checks the shared changes.
- **Never write a script to write a file** (no Python/Node/shell program that rewrites `.rs`, `.toml` or
  `.md`; no multi-file replace batches). `cargo fmt` is the only bulk rewrite.
- Commits use the configured person's real identity (`ChrisColeTech <chris@chriscole.tech>` here), never
  an invented agent identity. A commit may carry one `Co-Authored-By: …` trailer naming the model that
  actually did the work, as given in the delegation prompt for that session. No document hardcodes a
  model name, and a footer is never copied from a document or history; if the correct line is not known,
  omit the trailer. Before merge, check `git log --format=%(trailers:key=Co-Authored-By)` matches the
  session prompt.
- The shell runs things: builds, clippy, tests, the CLI.
- Verify by running the real thing. Keep the default test run seconds-fast; heavy runs are opt-in.
- Verify a window visibly with a capture of that window, never a screen copy: on Windows a
  `PrintWindow` capture (3x scaling here), closed by PID; on the Mac see below.
- A user-requested play/demo uses the normal interactive player, not `--test-run`. State separately
  whether a window was directly observed or only its process/control status was checked.
- After acceptance and merge, delete run captures, raw logs and disposable wave outputs; remove the
  completed worktree and merged branch. Do not retain whole `target/` trees in archive folders.
  Preserve game builds and concise results. There are no harness picture references
  (owner, 2026-12-04); `PSXRS_REFERENCES_DIR` is not read.
- The shell and harness keep nxrs parity: control channel, metrics/stats, captures, help, input, graceful
  exit; `scripts/play.py` scenarios produce report.md, sheets, route checks, anomalies and `--faults`.
  Every build/run/report names `lift` or `native` backend.

## Machine rules (Windows; full text docs/00 §4, §7)

- The lead assigns GPU runs explicitly; agents never claim an idle GPU independently. Both cards
  are used (lead revision 2026-12-04; the 2026-12-02 one-workload limit was ours, not the
  owner's): speed A/Bs run on bus 04, interleaved (A, B, A, B) so both sides share the same load, with
  no quiet windows; non-speed runs (play routes, captures, correctness fixtures) run on bus 02 at
  the same time. Bus 02 drives the monitor: stop at once on any hang or device loss
  there. Each grant names the wave, PCI bus, command, timeout and owned PIDs.
  Check availability immediately before launch; never run beside the owner's game on that GPU.
  Release the grant only after its processes have exited. Stop on device loss or a driver reset;
  do not retry automatically. The active allocation is in docs/05-LEDGER.md.
- Do not wait for a quiet machine (owner, 2026-12-02). Record concurrent load with timings.
  CPU-only work may continue beside a GPU run, but only one heavy build/test gate at a time;
  the lead assigns it too. Keep opt-in GPU/window tests disabled outside a GPU grant.
- **Never kill by image name** (`taskkill /IM`): kill by PID.
- No throwaway temp builds of games; builds land in the normal `target/`.
- `py` (with `PYTHONDONTWRITEBYTECODE=1`) for Python. `rg`/`fd`/`bat`/`eza` are installed system-wide.
- The owner's dumps live outside this repo (`P:\Games\PS4\DUMPS`, `E:\Games\PS5\...`); point the env
  variables at them, never copy them into the repo.

## macOS (Apple silicon)

**Commands (zsh).**

```sh
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo test --workspace
cargo run -p cli --bin psxrs-build -- doctor
cd launcher; cargo test --locked
```

The `scripts/build/*.ps1` scripts run under `pwsh` (installed) but are not yet macOS-aware
(docs/13 §4.9); do not use them for Mac builds until that lands.

**Machine rules on the Mac** (restating the Windows ones above; full text docs/00 §4, §5, §7):

- One GPU (M2 Ultra, integrated), and it drives the display. There are no buses and no
  `PSXRS_GPU_BUS`: one GPU/window run at a time, under a lead grant naming the wave, command,
  timeout and owned PIDs, recorded in docs/14-MACOS-LEDGER.md. Stop at once on a hang, device loss
  or a frozen display; do not retry automatically. CPU-only work may run beside it; one heavy
  build/test gate at a time.
- Owner revision (2026-12-10): the owner's game may run alongside psxrs GPU tests and game
  runs on the Mac. Do not block on it or ask the owner to close it. The one-run limit applies
  to agent-owned GPU workloads; record concurrent load for measurements. This overrides the
  general prohibition on running beside the owner's game.
- Owner revision (2026-12-10): the active First Light implementer has standing authority
  to resolve all blockers to correct gameplay at about 60 fps. Related file changes,
  tests, builds, profiles and game runs do not require repeated scope/run approvals.
  Record commands, bounds, PIDs and results in the wave report; keep agent GPU work
  sequential and preserve fault-stop, cleanup and read-only dump rules. Escalate only
  genuine owner decisions, not routine implementation or verification choices.
- Vulkan is the LunarG SDK at `~/VulkanSDK` with two drivers, MoltenVK and KosmicKrisp, chosen by
  `VK_DRIVER_FILES`. MoltenVK is the default and KosmicKrisp the supported fallback (D-M6 as
  revised by M7: KosmicKrisp's Metal compiler dies on large compute modules; docs/13 §0.3);
  GPU tests run on both and the wave doc lists each driver's differences. GPU/window tests stay
  opt-in (`PSXRS_VULKAN=1`).
- Kill by PID with `kill <pid>`; never `killall`/`pkill` by name.
- Verify a window with the in-process capture through the control socket (there is no
  `PrintWindow`); never a screen copy (`screencapture`). Close it with the socket's `quit`, then
  check its PID is gone. The control channel is a Unix socket (`nc -U`), not a named pipe.
- Python is `/opt/homebrew/bin/python3` or `/usr/bin/python3`, called by path, with
  `PYTHONDONTWRITEBYTECODE=1`; never a project virtualenv that happens to be first on `PATH`.
  `rg` is available; `fd`, `bat`, `eza` and `duf` are not. Check disk with `df -h`.
- The lift compiler is `PSXRS_CC`, else `xcrun --find clang`; `-ffp-contract=off` is mandatory.
  The floor is macOS 14.4 (D-M5): `MACOSX_DEPLOYMENT_TARGET` in both workspaces'
  `.cargo/config.toml`, `-mmacosx-version-min=14.4` in the lift `FLAGS`. Rosetta 2 is never used
  (D-M16b). Signing is ad hoc only (the linker's); no Developer ID, no notarisation.
- Never commit `.DS_Store`.

**The dumps on the Mac** are read-only folders under `/Users/chris/games/`:
`inFAMOUS-First-Light/CUSA00575` (+ `CUSA00575-patch`) and `inFAMOUS-Second-Son/CUSA00223`
(+ `CUSA00223-patch`); the sibling `DLC/` folders are out of scope. Never copy them, never write
into them, and never run a build in them. `show` and `play` on a folder source write their
`psxrs.ini`/`run.log` to a sibling `<folder>.host`, not into the dump (M3).
