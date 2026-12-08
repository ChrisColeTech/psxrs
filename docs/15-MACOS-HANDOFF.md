# 15 — macOS port lead handoff (2026-12-08)

The outgoing lead's handoff to the next one for the Apple-silicon port. The macOS ledger
(`14-MACOS-LEDGER.md`) stays the record of what is done; this file says where the work stands, what
went wrong in how it was led, and the plan. Read `AGENTS.md`, `00`, `04` (delegation protocol), `13`
(the port plan, rev 4) and `14` before acting on it. Nothing here overrides `13`/`14`; it gathers
them and the live state of `macos`/`m5b` in one place.

## 1. Where things stand

Plan `docs/13-MACOS-PORT-PLAN.md` (rev 4). Feature branch `macos` (tip `81fd5dee`, pushed to
`origin/macos`); waves merge into it (D-M15), and `macos` goes to `gameplay-60fps` only when the
Phase-3 exit is met and Windows CI is green. Waves already merged into `macos`:

| Wave | State |
|---|---|
| M0, M1a, B-0 | merged `2c38ef63` — workspace builds and tests green on arm64 |
| M3 (front AppKit window + gpu clear) | merged `cd726530` |
| M5a (toolchain → arm64 Mach-O dylib, doctor, names) | merged `f93b0bcb` |
| M4 (input macOS backend) | merged `6e48885d` |
| M2 (os macOS backend) | merged `1079f5ab` |
| M1a remainder (`mac_reference`, sanitizer `idiv` fix) | merged `26fc2f33` |
| ML (launcher macOS backend, minimal `.app`, `launcher-macos` CI) | merged `2273c19f` |
| audit (ledger rewritten to rev-4 ground truth) | merged `95d6ba71` |
| **M5b (single-process runner)** | **in flight on branch `m5b`** — §2 |
| M5c, M6, M7 | not started |
| B-1 … B-4 (Lane B) | not started |

Recorded verifications: First Light builds `@result ok` (46786 functions) to `lift-image.dylib`
(Mach-O arm64, adhoc linker-signed); `doctor` exit 0; workspace tests green on arm64. The ledger
(`14`) is the per-wave record; its M5b and ML rows are stale and need updating on the next merge.

## 2. The M5b blocker (this is all of "in flight")

`m5b` (worktree `/Users/chris/Projects/psxrs-m5b`, branch `m5b`, base `29378d0a`) has the macOS
single-process runner building, linking and starting First Light in-process. Four commits: the
runner (`dlopen` + `lx_runner_run` + the import callback), the platform-dispatched runner header,
the `lift_protocol` transport gating + runner C decl order, and the Windows-only dead-code gating +
clippy cleanup. `cargo clippy --workspace --all-targets --locked -- -D warnings` and
`cargo fmt --all --check` are clean; the tree is committed clean.

**What blocks it:** the run never executes the guest, because `dlopen` fails:

```
psxrs-build: games/FirstLight/FirstLight_data/lift-image.dylib: could not be loaded
```

The real reason (swallowed by `single_process::dlopen`, which does not call `dlerror`) is:

```
symbol not found in flat namespace '_lx_cpuid'
```

This is M1a's explicitly-deferred item: on arm64 the emitted header declares `lx_tsc` /
`lx_tsc_aux` / `lx_cpuid` and **the runner must define them** (docs/13 §2.2 item 1;
`docs/waves/M1a.md` §Deferred). `runner_macos_c.rs` does not, so the dylib links with the symbol
undefined and `dlopen(RTLD_NOW)` rejects it. Until the three bodies exist, `lx_runner_run` never
runs and `play` reaches no stop at all.

**How this was misdiagnosed.** `play` was read as "hanging for 4+ minutes with no output". It
was not: the `lift-run` thread stopped within seconds, the failure went to
`games/<name>_data.host/lift-run.log` (not stdout), and the player simply kept its window open.
Diagnose with `sample <pid>` — the guest/runner thread is absent, main sits in the AppKit event
loop — and read the `.host/lift-run.log`.

**Also still owed for M5b's acceptance (§5 of the plan, `docs/13` line 1256):** the four
`crates/build/tests/{lift_memory,lift_protect,lift_fault,lift_child_end}.rs` are `#![cfg(windows)]`
today and need macOS arms; and `play games/FirstLight/FirstLight_data` must reach a *named* HLE/GPU
stop (a gap, not a runner fault). Deliberately out of the first run's scope (recorded, docs/13
§3.3 / `docs/waves/M5b.md` §4): the write-watch/mprotect tracker, `os_sync_wait_on_address`
address-waits, and the F6 / Gnm / AGC in-image fast paths (the `os` registry answers those NIDs).

## 3. What went wrong in how it was led

The owner asked, at the end, whether the delegation protocol was being followed. It was not, fully:

1. **Wave-agent work done by the lead.** M5b's implementation, tests and commits were done in the
   main session, not by a wave agent in a worktree under a §3 brief. It began as a recovery: the
   assigned `general` subagent stalled six times and left work uncommitted, and the owner said to
   take over directly. That exception was never closed, so it became the mode.
2. **No §3 brief, no §5 report.** Because the lead was also the author, the independent check the
   protocol exists to create was gone. The `m5b` commits have no agent report behind them.
3. **Games run by the lead.** A game build / `play` / `sample` was run directly, against §2 ("the
   lead does not build or run the actual games while agents are doing CPU- or GPU-heavy work", and
   one heavy gate is separately assigned).
4. **About to invent evidence.** The plan for the `lx_cpuid` body was to pull a leaf table off a web
   search. §4/§6 require the smallest experiment to settle it (here: M5c's census records which
   leaves the two titles actually read) and `reference-matched` values with recorded provenance —
   never invented or transcribed from a reference.

The correction is in §5 and §7: the lead briefs, opens worktrees, reviews, re-runs the gates
(§7), merges, keeps the ledger — and does not author wave code.

## 4. Work in flight and repository state

- **Branch `m5b`** — committed clean at `69a7459c`, not merged. Keep this work: it is the whole
  single-process runner bar the three helper bodies and the test arms. A next wave branches from
  `macos`, not from `m5b`, once `m5b` is merged.
- **Worktrees:** `/Users/chris/Projects/psxrs` (`macos`), `/Users/chris/Projects/psxrs-m5b`
  (`m5b`). Remove the `m5b` worktree and branch immediately after its merge (§7).
- **Stale state to fix on the next merge:** ledger `14` rows M5b (says "not started") and ML (says
  "not started" but is merged). `.DS_Store` at the repo root must never be committed.
- **Read-only references:** dumps `/Users/chris/games/inFAMOUS-First-Light/CUSA00575`
  (+ `-patch`), `/Users/chris/games/inFAMOUS-Second-Son/CUSA00223` (+ `-patch`). Never copy, write
  into, or build inside them. `/Users/chris/Projects/osxrs` is a read-only macOS reference (empty
  platform crates; docs/decisions only).

## 5. The plan: next moves

Run these in order; the first closes M5b.

1. **Finish M5b.** One wave agent, its own worktree from `macos`, under a §3 brief. Deliverables:
   the arm64 `lx_tsc` / `lx_tsc_aux` / `lx_cpuid` bodies in `runner_macos_c.rs` (`lx_tsc` reads
   `mach_absolute_time`, the same clock as `os`'s `read_tsc`/`tsc_frequency`; `lx_tsc_aux` a fixed
   processor id; `lx_cpuid` a console-shaped table — PS4 = AMD Jaguar, family 16h — recorded
   `reference-matched`, with the leaves M5c later confirms); `dlerror()` in `single_process::dlopen`
   so a load failure names itself; the four `lift_*` macOS arms; and `play` to a named HLE/GPU stop.
   Then §7-verify and `--no-ff` merge into `macos`; update ledger `14`; remove the worktree+branch.
2. **M5c** (census) can start in parallel once M1a is done (it is): `census` both titles, record
   their x87 forms, `cmpxchg16b` sites and `libSceAjm`/`libSceVideodec` imports. It also settles
   which cpuid leaves the titles read (feeds 1) and gates M6 only if it lists x87/`cmpxchg16b` on
   First Light's path.
3. **M6** (first frame): `play games/FirstLight/FirstLight_data` to ≥1 guest flip and a non-clear
   capture through the socket. This is the W-BRINGUP loop that consumes whatever M5b's first real
   run exposes in HLE/GPU wiring.
4. **M7**, then **Lane B B-0 re-reference → B-1…B-4** (B-0 today compares against the superseded
   Windows recordings; re-reference it against Lane A's lifted C).

Exact commands for step 1, in the agent's worktree:

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
cargo test -p cli --test lift_memory --test lift_protect --test lift_fault --test lift_child_end
PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo run -p cli --bin psxrs-build -- play games/FirstLight/FirstLight_data
```

## 6. Open questions (for the owner)

Carried from `14`/`13` §9 and still blocking: **Q-M5** (macOS/Xcode floor), **Q-M7** (segment
selector values; defaulted to Windows parity 0x33/0x2b, `reference-matched`), **Q-M8**
(`front::data_dir` writing into a folder source). New from this session: **Q-M14** (is Lane B
wanted once Lane A hits M7?), **Q-M16 part 1** (may Berkeley SoftFloat 3e be vendored test-only as
the x87 reference? — gates M5c's x87 gate). Settle each by §6 before asking; the cpuid-leaf
question is not a new owner question — M5c's census answers it.

## 7. Rules that bit this lead (full text in AGENTS.md, `00`, `04`)

- The lead briefs, opens/removes worktrees, reviews reports, re-runs every changed crate's tests
  plus fmt and clippy, reads captures, merges `--no-ff`, keeps the ledger — and stays out of wave
  code. A recovery takeover ends when the wave is handed back, not when it feels finished.
- Every brief has §3's parts; every report has §5's headings. A report missing a heading is
  returned. Gates are re-run by the lead, independently, before any merge (§7 checklist).
- Do not invent, transcribe or fake evidence: an unimplemented function fails by name; a
  `reference-matched` value does the real work and records its provenance; when evidence is
  missing, run the smallest experiment that settles it.
- On the Mac: kill by PID (never by name), GPU/window runs are opt-in (`PSXRS_VULKAN=1`) and one at
  a time under a named grant, verify a window through the control Unix socket (`nc -U`) and never
  with `screencapture`, and never commit `.DS_Store`.
