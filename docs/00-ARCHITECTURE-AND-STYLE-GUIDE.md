# 00 - Architecture and style guide

The rules for this repository: how it is put together, how code is written, and how it is verified.
`AGENTS.md` is the short version. psxrs is new code, so every rule applies to every crate from the first
commit — unlike nxrs, where the engine predates the rules. Where this guide and an older document disagree,
this one wins; where the owner's instructions disagree with both, they win.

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
  verification that did not happen. A function with no defensible behavior at all fails by name, the way
  AnyPS5's `NotImplemented` does; a CLI verb that has not landed refuses and says why.
- No per-file copyright, SPDX or "ported from" headers: credits live in the README's Credits table and
  `LICENSES/`. Files ported from nxrs gain one row each in `PROVENANCE.tsv` (psxrs path, nxrs path, the
  nxrs commit they were copied at).
- Git commits use the configured person's real identity, never an agent alias. A commit message may end
  with one attribution trailer naming the model that actually did the work; the line is supplied per
  session (delegation prompt), never hardcoded in a document or copied from history. Unknown means
  omitted.
- **A failure the user sees says why**: errors name the file, the offset and the field (`package`'s
  `Error`), the way pkg-to-anyps5's do.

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

## 4. Processes

- **Never kill by image name**: kill by PID.
- The lead allocates one GPU workload across both cards at a time, with the PCI bus, command,
  timeout and process owner recorded in the ledger. GPU 1 is preferred; an idle GPU is not an
  agent's permission to launch. Stop on device loss/reset, with no automatic retry. CPU-only
  checks may continue, but one heavy build/test gate is separately assigned by the lead.
- Do not wait for a quiet machine (owner, 2026-12-02); record concurrent load with timings.

## 5. Tests and verification

- The default test run takes seconds: `cargo test`. Synthetic byte fixtures are built in test code; real
  dumps are opt-in through environment variables naming the dump (`PSXRS_DUMP_PS4`,
  `PSXRS_DUMP_PS5`), asserting their known title ids (`CUSA03235`, `PPSA38500`).
- `psxrs-build` is tested by running the real binary (exit codes and lines).
- A window is verified by a `PrintWindow` capture (this machine is at 3x scaling; never a screen copy),
  closed by PID afterwards.
- Heavy runs are opt-in and never part of `cargo test`.
- Keep concise command/date/host/count/hash/verdict summaries in the wave document and ledger.
  Captures and raw logs are temporary verification output: remove them after acceptance and merge,
  along with disposable wave build output. Do not commit game screenshots or archive entire target
  directories. Existing textual historical summaries remain documentation, not a reason to keep raw
  runs. Required harness input references are separate from run output and live outside the checkout
  under `%LOCALAPPDATA%/psxrs/references` (or `PSXRS_REFERENCES_DIR`). Preserve game builds.
- A requested play/demo is a normal interactive launch. Quiet `--test-run` sessions are automated
  verification, not delivery of a visible application. Distinguish direct visual confirmation from
  process/control-status checks when reporting the result.

**Front/harness parity with nxrs is a product contract, not optional polish.** The psxrs front carries
the same operational features: ini/log, keyboard and pads, control pipe, metrics/stats, captures, help,
fullscreen and graceful exit. `scripts/play.py` keeps nxrs's command/scenario/report grammar:
`scenarios.toml`, contact sheets, `report.md`, route checks, anomaly timelines and `--faults`. Console-
specific button names and anomaly kinds extend the grammar; they do not replace it. Every run/report
names the CPU backend (`lift` or `native`).

## 6. Exemptions

| File | Limit | Reason |
|---|---|---|
| *(none)* | | |

## 7. Machine rules (this machine)

- GPU ownership and heavy CPU slots follow section 4 and the current ledger allocation. Verify
  the selected device's PCI bus and owned process IDs before accepting a run.
- Kill by PID. No throwaway temp builds of games; builds land in the normal `target/`.
- `py` with `PYTHONDONTWRITEBYTECODE=1` for any Python.

**macOS (Apple silicon)** — these Windows bullets do not apply to the Mac; AGENTS.md's "macOS
(Apple silicon)" section is authoritative. In short: one integrated GPU that also drives the display
(no PCI buses — one GPU/window run at a time under a lead grant); Vulkan via the LunarG SDK with
KosmicKrisp default and MoltenVK fallback (`VK_DRIVER_FILES`, docs/13 §0.3); kill by PID with
`kill`; a window is verified by an in-process capture over the Unix-socket control channel (never
`screencapture`); Python is `python3`; dumps are read-only under `/Users/chris/games/`.
