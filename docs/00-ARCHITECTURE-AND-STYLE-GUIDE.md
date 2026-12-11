# 00 - Architecture and style guide

The rules for this repository: how it is put together, how code is written, and how it is verified.
`AGENTS.md` is the short version. psxrs is new code, so every rule applies to every crate from the first
commit — unlike nxrs, where the engine predates the rules. Where this guide and an older document disagree,
this one wins; where the owner's instructions disagree with both, they win.

The repository is worked on two hosts: **Windows** (x86-64, two discrete GPUs) and **macOS** (Apple
silicon, one integrated GPU). A rule that names no host applies to both. A rule that differs by host
says what applies on Windows and what applies on macOS; the macOS port plan, ledger and handoff
(docs/13, 14, 15) record history and status, not rules.

## 1. Architecture

One Cargo workspace, edition 2024:

| Crate | Holds | Depends on |
|---|---|---|
| `crates/package` | containers and metadata: `\x7FCNT`/`\x7FFIH` packages, folder layouts, SELF, `param.sfo`, `param.json` → `Game` | std (`serde_json` and the crypto crates arrive with their slices) |
| `crates/config` | the per-game ini | std |
| `crates/front` | window, log, ini-backed settings, capture; a `FrontHost` trait boundary, no console names | `config` |
| `crates/build` | `psxrs-build`: the CLI (`info`, `show`, `list`, `contract`), later compile and link | `package`, `front`, `config` |

Later crates, in dependency order (never the reverse): `runtime` → `loader` → `package`;
`os` → `runtime`; `gpu` → `os`, `shader`; a `runtime`-carrying `front` library links them the way nxrs's
`nxfront.lib` does.

Two CPU backends stay separate and meet at one HLE argument boundary:

| Backend crate | Holds | Never |
|---|---|---|
| `translator` + `runtime` | x86-64 → C lift, generated-C ABI, dispatch and lifted state | Windows PE relinking or native fault patching |
| `relinker` + `runtime_native` | run-in-place PE output, AMD-only lowering, identity memory, sysv64/TLS/red-zone/SIGILL path | C instruction semantics or generated-C state |

`os`, `gpu`, `shader`, `front` and the harness are shared. HLE reads arguments through one `Args`
interface implemented by both backends; no HLE function branches on a backend.

**Layer order inside every crate:** `constants` → `model` (pure) → `formats` (pure functions on byte
slices) → `services` (file and OS access) → the crate's commands. `unsafe` lives only in a crate's
`services/platform` module.

**The one boundary (at X10).** A launcher runs psxrs only as a child process through
`psxrs-build`'s launcher contract (docs/03), never by linking a psxrs crate. psxrs's own launcher
(`psxrs.exe`, ported from nxrs's, wave LAUNCHER) lives in `launcher/`: a workspace of its own with its
own Cargo.lock, outside `crates/` so it is never a root member; these rules (and `style.rs`) apply
to it too.

**Console neutrality.** Nothing in `front` or `build` names a console; they take a `Game`. One
`\x7FCNT` entry-table reader serves both consoles' packages; only the outer header differs
(docs/02 section 2.10).

## 2. Code rules

Enforced by CI (`.github/workflows/ci.yml`) and by `crates/build/tests/style.rs`:

- **200 lines per source file, 250 per test file**, counted wrapped at 100 columns. Split by concern, not
  by count. The exemptions table (below) stays empty until a file earns a row, with its reason; long data
  tables are data files (`.tsv`, `.bin`) read with `include_bytes!` or parsed in `build.rs`, so they never
  need an exemption (docs/02 section 12.5).
- `rustfmt` `max_width = 100`; `cargo clippy --all-targets -- -D warnings` clean.
- **No `unwrap`, `expect`, `panic!`, `todo!` in production code.** Tests may (`clippy.toml`).
- **`unsafe` only in `services/platform`**, each block with a `// SAFETY:` line
  (`undocumented_unsafe_blocks` = deny).
- No `utils`, `helpers`, `misc` or `common` modules. `snake_case` file names.
- Words, sizes, magics and limits live in `constants/`; code never spells a user-facing sentence inline.
- **No silent stubs, no invented evidence.** An HLE function is implemented by doing the caller-visible
  work: validate inputs, write outputs, return the modeled result. A constant no console measurement covers
  is taken from the reference implementations and recorded as `reference-matched` beside the behavior
  (docs/05 §HLE provenance); a console-measured one is recorded `console-sourced`. A value invented by
  nothing is forbidden, as is writing no output while returning success, faking evidence, or claiming
  verification that did not happen. A function with no defensible behavior at all fails by name; a CLI
  verb that has not landed refuses and says why.
- No per-file copyright, SPDX or "ported from" headers: credits live in the README's Credits table and
  `LICENSES/`. Files ported from nxrs gain one row each in `PROVENANCE.tsv` (psxrs path, nxrs path, the
  nxrs commit they were copied at).
- Git commits use the configured person's real identity, never an agent alias. A commit message may end
  with one attribution trailer naming the model that actually did the work; the line is supplied per
  session (delegation prompt), never hardcoded in a document or copied from history. Unknown means
  omitted.
- **A failure the user sees says why**: errors name the file, the offset and the field (`package`'s
  `Error`).
- **Line endings: the repository stores LF.** Every text file in the index is LF
  (`git ls-files --eol`). The same repository is checked out on both hosts: a Windows checkout
  converts text to CRLF in its working tree and back to LF on commit (Git's `core.autocrlf`; that
  conversion is what added a byte to `lift_forms.bin`, 34d59a3a), and a Mac checkout is LF as
  stored. Never commit CRLF from either host. Text a test or `include_str!` reads can therefore be
  CRLF on Windows and LF on the Mac; parse it without depending on which. A file whose bytes are
  compared (`.bin`, `.spv`, `.png`, or any new such format) gets a `binary` line in
  `.gitattributes` in the commit that adds it.
- **Never commit `.DS_Store`** (Finder writes one into any folder it opens on the Mac);
  `.gitignore` lists it.

## 3. Data rules

- A source is read by its own bytes, never by name order: a folder's layout (plain or a dump tool's
  `app0` + `source` + `sce_sys`) is found by the files present (docs/02 section 2.10).
- **Every inconsistency is an error; no partial or guessed output.** Sizes from headers are checked before
  anything is allocated; paths that leave the container are refused.
- Reading in place is the goal (Q4, open): the runtime's VFS serves `/app0` straight from the package.
  Extraction (`psxrs-build extract`) is optional, for tools and the folder layout.
- Retail packages are refused by name (the PFS key digest says fake or retail); only fake packages are
  read. The two fake-package RSA keys are source constants in our own layout, split one per file
  (docs/02 section 12.5, Q11 answered).

## 4. Processes and the GPU

Both hosts:

- **Never kill by image name**: kill by PID, and only processes you own.
- **The lead grants every GPU or window run**; an idle GPU is not an agent's permission to launch.
  The grant names the wave, the exact command, the timeout and the owned PIDs, and is recorded in
  the host's ledger. Check availability immediately before launch; never run beside the owner's
  game on that GPU. Release the grant only after its processes have exited.
- Stop on device loss or a driver reset; do not retry automatically.
- CPU-only work may continue beside a GPU run, but only one heavy build/test gate runs at a time,
  and the lead assigns it too. Opt-in GPU/window tests stay disabled outside a grant.
- Do not wait for a quiet machine (owner, 2026-12-02); record concurrent load with timings.

**Windows.** Two cards, both used at once (lead revision 2026-12-04; the 2026-12-02 one-workload
limit was ours, not the owner's). Bus 04 takes speed A/Bs, run interleaved (A, B, A, B) so both
sides share the same load, with no quiet windows. Bus 02 drives the monitor and takes non-speed
runs (play routes, captures, correctness fixtures) at the same time; stop at once on any hang or
device loss there. Each grant also names the PCI bus (`PSXRS_GPU_BUS`; bus 04 when unset), and
the selected device's bus is verified before a run is accepted. The ledger is
`docs/05-LEDGER.md`. Kill with `taskkill /PID <pid>`, never `taskkill /IM`.

**macOS.** One GPU (the M2 Ultra's, integrated), and it drives the display. There are no PCI buses
and no `PSXRS_GPU_BUS`: one GPU/window run at a time across every wave, so the lead sequences
them. Stop at once on a hang, device loss or a frozen display. The ledger is
`docs/14-MACOS-LEDGER.md`. Kill with `kill <pid>`, never `killall` or `pkill`.

Owner revision (2026-12-10): the owner's game may run alongside agent GPU tests and game
runs on the Mac. Its presence does not block launch or require the owner to close it;
this overrides the general prohibition above. The one-run limit applies to agent-owned
GPU workloads. Record concurrent load, particularly for performance comparisons.

## 5. Tests and verification

- The default test run takes seconds: `cargo test`. Synthetic byte fixtures are built in test code; real
  dumps are opt-in through environment variables naming the dump, and each test asserts its title id
  (`crates/loader/tests/dump_tests.rs`, `crates/package/tests/dump_ps*_tests.rs`).
  - Windows: `PSXRS_DUMP_PS4` (`CUSA03235`), `PSXRS_DUMP_PS5` (`PPSA38500`), and their `_FOLDER`
    forms.
  - macOS: only `PSXRS_DUMP_PS4_FOLDER`, pointed at Second Son's `CUSA00223` folder (the title that
    test asserts). The other variables name packages the Mac does not have; leave them unset.
- `psxrs-build` is tested by running the real binary (exit codes and lines).
- **A window is verified by a capture of that window only, never a screen copy.**
  - Windows: a `PrintWindow` capture (this machine is at 3x scaling); close the window by PID
    afterwards.
  - macOS: the player's own in-process capture, asked for over its control socket (`shot`,
    `fullres` or `game-shot` sent with `nc -U` to `<run dir>/psxrs_ctl_<pid>.sock`, or
    `/tmp/psxrs/psxrs_ctl_<pid>.sock` when that path is too long). `screencapture` is never used,
    in any form. Close the window with the socket's `quit`, then check that its PID has exited; if
    it has not, kill that PID (`kill <pid>`) and report it.
- Heavy runs are opt-in and never part of `cargo test`. GPU and window tests are opt-in
  (`PSXRS_VULKAN=1`) and run only under a grant (§4).
- Keep concise command/date/host/count/hash/verdict summaries in the wave document and ledger.
  Captures and raw logs are temporary verification output: remove them after acceptance and merge,
  along with disposable wave build output. Do not commit game screenshots or archive entire target
  directories. Existing textual historical summaries remain documentation, not a reason to keep raw
  runs. Preserve game builds.
- There are no harness picture references on either host (owner, 2026-12-04): scenarios are timed
  sequences and no check reads a picture. `PSXRS_REFERENCES_DIR` is no longer read; the harness
  strips it from a run's environment (`scripts/play_lift.py`).
- A requested play/demo is a normal interactive launch. Quiet `--test-run` sessions are automated
  verification, not delivery of a visible application. Distinguish direct visual confirmation from
  process/control-status checks when reporting the result.

**Front/harness parity with nxrs is a product contract, not optional polish.** The psxrs front carries
the same operational features: ini/log, keyboard and pads, the control channel (a named pipe on
Windows, a Unix socket on macOS, one grammar), metrics/stats, captures, help,
fullscreen and graceful exit. `scripts/play.py` keeps nxrs's command/scenario/report grammar:
`scenarios.toml`, contact sheets, `report.md`, route checks, anomaly timelines and `--faults`. Console-
specific button names and anomaly kinds extend the grammar; they do not replace it. Every run/report
names the CPU backend (`lift` or `native`).

## 6. Exemptions

| File | Limit | Reason |
|---|---|---|
| *(none)* | | |

## 7. Machine rules

Both hosts: GPU runs, heavy gates and killing follow §4; windows are verified as §5 says. No
throwaway temp builds of games. The owner's dumps are read-only: never copy them into the repo,
write into them, or run a build inside them; point the environment variables at them.

### Windows

- Game builds land in the normal `target/` (`target/packages/<name>`); never remove `target/`
  wholesale.
- Python is `py` with `PYTHONDONTWRITEBYTECODE=1`. `rg`, `fd`, `bat` and `eza` are installed
  system-wide. Check disk with `duf` before opening a worktree.
- The lift compiles with llvm-mingw `clang.exe` (`PSXRS_LLVM_MINGW`, else the bundled copy, else
  the developer installation).
- Release builds and pruning go through `scripts/build/*.ps1` (`AGENTS.md` Commands).
- Dumps: `P:\Games\PS4\DUMPS`, `E:\Games\PS5\...`.
- Branches: wave branches start from and merge into `gameplay-60fps`; worktrees are
  `D:\Projects\psxrs-<wave>`.

### macOS (Apple silicon)

- **GPU and Vulkan.** §4's single-GPU rules. Vulkan is the LunarG SDK at `~/VulkanSDK` with two
  drivers, chosen by `VK_DRIVER_FILES`: MoltenVK is the default and KosmicKrisp a supported
  fallback, not second-class (D-M6 as revised by M7). GPU tests run on both and the wave doc
  lists each driver's differences. Shader tests need
  `PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val`, or SPIR-V
  validation is skipped silently.
- **Game builds** go under `games/` (gitignored): `--outdir games/<name> -o <name>`. A folder
  source's ini and log go to a sibling `<folder>.host`, never into the dump.
- **Compiler.** The lift compiles with Apple clang from the Xcode command-line tools: `PSXRS_CC`,
  else `xcrun --find clang` (`crates/build/src/lift/toolchain/discovery.rs`). The macOS `FLAGS`
  carry `-ffp-contract=off`, which is mandatory (without it Apple clang fuses `a*b+c` into
  `fmadd` and the guest's rounding changes), and the floor below.
- **Deployment floor macOS 14.4 (D-M5).** `MACOSX_DEPLOYMENT_TARGET = "14.4"` in both workspaces'
  `.cargo/config.toml` (root and `launcher/`), and `-mmacosx-version-min=14.4` in the lift's
  `FLAGS` (`constants/compile.rs` `MACOS_VERSION_MIN`), so `psxrs-build` and every
  `lift-image.dylib` declare `minos 14.4` (check with `vtool -show-build`). Changing the floor is an
  owner decision.
- **Rosetta 2 is never used (D-M16b)**: not as a runtime backend, not as a test executor, not as
  an oracle. Nothing runs under `arch -x86_64`.
- **Signing is ad hoc only.** Apple's linker ad-hoc signs every arm64 binary and dylib it links;
  there is no Developer ID signing and no notarisation. Any re-sign is ad hoc (`codesign -s -`).
- **Scripts.** `scripts/build/*.ps1` are not macOS-aware (`build.ps1` refuses a non-Windows Rust
  host; prune lists only Windows triples): do not use them for Mac builds or pruning until docs/13
  §4.9 lands. Build with `cargo` directly.
- **Python** is `/opt/homebrew/bin/python3` or `/usr/bin/python3`, called by path, with
  `PYTHONDONTWRITEBYTECODE=1`. Never a project virtualenv: the first `python3` on `PATH` can be one.
  There is no `py`.
- **Tools.** `rg` is installed; `fd`, `bat`, `eza` and `duf` are not. Check disk with `df -h`
  before opening a worktree.
- **Never commit `.DS_Store`** (§2).
- **Dumps** are folders under `/Users/chris/games/`: `inFAMOUS-First-Light/CUSA00575`
  (+ `CUSA00575-patch`) and `inFAMOUS-Second-Son/CUSA00223` (+ `CUSA00223-patch`). The sibling
  `DLC/` folders are out of scope.
- **Branches (D-M15).** macOS waves start from and merge into `macos`; worktrees are
  `/Users/chris/Projects/psxrs-<wave>`. `macos` merges into `gameplay-60fps` only when the macOS
  work is complete, the Phase-3 exit is met and Windows CI is green.
