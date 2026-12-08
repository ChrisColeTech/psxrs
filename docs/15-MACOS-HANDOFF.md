# 15 — macOS port lead handoff (2026-12-08)

The outgoing lead's handoff to the next one for the Apple-silicon port. The macOS ledger
(`14-MACOS-LEDGER.md`) stays the record of what is done; this file says where the work stands, what
went wrong in how it was led, and the plan. Read `AGENTS.md`, `00`, `04` (delegation protocol), `13`
(the port plan, rev 4) and `14` before acting on it. Nothing here overrides `13`/`14`; it gathers
them and the live state of `macos`/`m5b` in one place. The rules themselves are in docs/00 (§4,
§5, §7) and `AGENTS.md`; where this file restates one, those win. Status here was brought in line
with the ledger after the floor and B-0 merges; for anything later, the ledger is current.

## 1. Where things stand

Plan `docs/13-MACOS-PORT-PLAN.md` (rev 4). Feature branch `macos` (M5b merged at `179a47c2`, pushed to
`origin/macos`); waves merge into it (D-M15), and `macos` goes to `gameplay-60fps` only when the
Phase-3 exit is met and Windows CI is green. Waves already merged into `macos`:

| Wave | State |
|---|---|
| M0, M1a (first part), B-0 (first, superseded reference) | merged `2c38ef63` — workspace builds and tests green on arm64 |
| M3 (front AppKit window + gpu clear) | merged `cd726530` |
| M5a (toolchain → arm64 Mach-O dylib, doctor, names) | merged `f93b0bcb` |
| M4 (input macOS backend) | merged `6e48885d` |
| M2 (os macOS backend) | merged `1079f5ab` |
| M1a remainder (`mac_reference`, sanitizer `idiv` fix) | merged `26fc2f33` |
| ML (launcher macOS backend, minimal `.app`, `launcher-macos` CI) | merged `2273c19f` |
| audit (ledger rewritten to rev-4 ground truth) | merged `95d6ba71` |
| M5b (single-process runner, CPU helpers, `lift_*` macOS arms) | merged `179a47c2` — §2 |
| floor (D-M5 floor 14.4, D-M16b, census-gated M5c, D-MT audit and filler deletion) | merged `4809e817` |
| B-0 re-reference (Lane B falsifier on Lane A's lifted C) | merged `a65b8dd9` |
| M5c (census: 96 x87 forms/title, 6 `cmpxchg16b`; arm64 x87 path vs SoftFloat, 0 wrong) | merged `2c0d913e` |
| M6 | partial on `m6` — `bringup` First Light 128→56, Second Son 112→42; `play` reaches the guest's `main`, then `SIGBUS` (ledger M6 row) — §5 |
| M7 | not started (needs M6) |
| B-1 … B-4 (Lane B) | not started; ready (B-0 passed, D-M14) |

Recorded verifications: First Light builds `@result ok` (46786 functions) to `lift-image.dylib`
(Mach-O arm64, adhoc linker-signed); `doctor` exit 0; workspace tests green on arm64. The ledger
(`14`) is the per-wave record.

## 2. The M5b blocker (resolved 2026-12-08, merged `179a47c2`)

**Resolution.** A wave agent added the arm64 `lx_tsc` / `lx_tsc_aux` / `lx_cpuid` bodies (24 MHz
`mach_absolute_time`; aux 0; a family-16h leaf table, `reference-matched`, unknown leaf halts class
12), `dlerror()` in the loader, the four `lift_*` macOS arms, and five in-process run fixes
(`docs/waves/M5b.md` §5–§7). `play games/FirstLight/FirstLight_data` now stops by name:
`lift guest stopped at Unimplemented libSceDiscMap:fJgP+wqifno` (frame 0, GPU not initialized).
That stop is M6's first item. The history below is kept for the record.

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
   never invented.

The correction is in §5 and §7: the lead briefs, opens worktrees, reviews, re-runs the gates
(§7), merges, keeps the ledger — and does not author wave code.

## 4. Work in flight and repository state

- **In flight: M6** (ledger "In flight"), worktree `psxrs-m6`, branch `m6`. `m5b`, `floor`, B-0
  and M5c are merged and their worktrees and branches removed. Every next wave branches from `macos` in its own worktree.
- **Worktrees:** `/Users/chris/Projects/psxrs` (`macos`) plus the in-flight waves'. `.DS_Store` is
  never committed (docs/00 §2; `.gitignore` lists it).
- **Read-only references:** dumps `/Users/chris/games/inFAMOUS-First-Light/CUSA00575`
  (+ `-patch`), `/Users/chris/games/inFAMOUS-Second-Son/CUSA00223` (+ `-patch`). Never copy, write
  into, or build inside them. `/Users/chris/Projects/osxrs` is a read-only macOS reference (empty
  platform crates; docs/decisions only).

## 5. The plan: next moves

M5b is done. These were the three waves ready at handoff, each in its own worktree from `macos`
under a §3 brief, with owned sources that do not overlap; B-0 (`a65b8dd9`) and M5c (`2c0d913e`)
have since merged, and M6 is in flight, blocked on the eboot segment-2 / `.init_array` bound
(ledger side finding #7). One GPU/window run at a time across all of them (docs/00 §4), so the lead
sequences their `play` runs.

| Order | Wave | Needs | Owns | Exit gate |
|---|---|---|---|---|
| 1 | **M6 — First Light to its first frame** (Phase 2 visual exit) | M5b ✓ | `os` HLE modules, `gpu` wiring, as each stop requires | `play games/FirstLight/FirstLight_data` reaches ≥1 guest flip and a non-clear capture through the socket |
| 2 | **M5c — census, then x87 only if found** — done, merged `2c0d913e` | M1a ✓, M5a ✓ | the census; then, only for x87 forms it finds, the `translator` x87 path, its `mac_reference` cases and vendored SoftFloat (test-only, `LICENSES/`; D-M16 permits, does not require) | `census` both titles recorded in the wave doc (x87 forms, `cmpxchg16b` sites, AJM/Videodec, CPUID leaves vs M5b's table); for each x87 form found, `mac_reference` mismatches = 0 vs SoftFloat `extF80` and each transcendental reference-matched or stopping by name; **none found → no x87 tests, no SoftFloat, recorded as not needed** |
| 3 | **B-0 re-reference (Lane B)** — done, merged `a65b8dd9` | M1a ✓ | `relinker/src/arm64`, `tests/arm64_probe.rs` | the probe compares against Lane A's lifted C on the Mac (not the superseded recordings); mismatches = 0, sanitizer reports = 0 (no `otool -tv` check, D-MT) |

**M6 starts from the static inventory** (docs/13 M6): `psxrs-build bringup <dump>` lists every
import the registry does not implement without running the game. Measured 2026-12-08: First
Light 128 missing (libSceGnmDriver 68 of them), Second Son 112, all inside First Light's 128.
Implement by library in batches, boot-path libraries first; use `play` (read the named stop in
`games/FirstLight/FirstLight_data.host/lift-run.log`) to confirm order and catch what the scan
cannot; re-run `bringup` after each batch. The current first stop is `libSceDiscMap:fJgP+wqifno`.
The lists, each batch and the falling missing count go in `docs/waves/M6.md`. If M5c's census puts x87 or `cmpxchg16b` on First Light's path, M6's frame
gate waits for M5c's x87 gate.

**After those:**

- **M7 — both games to gameplay** (Phase 3 visual exit): needs M6, plus AJM/Videodec if the census
  lists them (Videodec on `VTDecompressionSession` from the stream's SPS/PPS, M2-01), and Second
  Son built from `CUSA00223` + patch.
- **B-1…B-4:** ready now that B-0 has passed (Lane B is in scope, D-M14).
- **M1b:** backlog (osxrs R1, Q-M12).

**Test gates serve working games (D-MT, owner 2026-12-08).** A wave adds a test only if it
catches a bug a running game would not pinpoint (maths/rounding, races, the runner's memory and
faults) or protects working code from silently breaking; everything else is the phase's visual
exit. docs/13 §5.4 is the audit; docs/14 lists the existing tests it flagged, which the owner had
deleted (`79f6c181`).

Every wave's gates, re-run by the lead before its `--no-ff` merge:

```sh
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo fmt --all --check
cargo test -p cli --test lift_memory --test lift_protect --test lift_fault --test lift_child_end --test style
cargo test -p <each changed crate>
PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo run -p cli --bin psxrs-build -- play games/FirstLight/FirstLight_data
```

## 6. Open questions (for the owner)

None blocks the next waves.

- **Settled:** Q-M7 (Windows-parity selectors stand, M5b), Q-M8 (run files go to the sibling
  `.host`, M3).
- **Decided (owner, 2026-12-08):** Q-M14 → D-M14, Lane B is in scope (the goal already said
  so); Q-M5 → D-M5, macOS floor 14.4 (`MACOSX_DEPLOYMENT_TARGET` in both workspaces'
  `.cargo/config.toml`, `-mmacosx-version-min=14.4` in the lift's macOS `FLAGS`; branch `floor`
  verified `minos 14.4` on `psxrs-build` and `lift-image.dylib`); Q-M16 part 1 → D-M16, SoftFloat
  permitted test-only, vendored only if the census finds x87 forms; Q-M16 part 2 → D-M16b,
  Rosetta is not used; D-MT, test gates serve working games (docs/13 §5.4).
- **Owner cleanup:** delete the stray `CUSA00223/psxrs.ini` and `run.log` from the pre-M3 run.

The cpuid leaves are not an owner question; M5c's census confirms them.

## 7. Rules that bit this lead (full text in AGENTS.md, `00`, `04`; those win)

- The lead briefs, opens/removes worktrees, reviews reports, re-runs every changed crate's tests
  plus fmt and clippy, reads captures, merges `--no-ff`, keeps the ledger — and stays out of wave
  code. A recovery takeover ends when the wave is handed back, not when it feels finished.
- Every brief has §3's parts; every report has §5's headings. A report missing a heading is
  returned. Gates are re-run by the lead, independently, before any merge (§7 checklist).
- Do not invent or fake evidence: an unimplemented function fails by name; a
  `reference-matched` value does the real work and records its provenance; when evidence is
  missing, run the smallest experiment that settles it.
- On the Mac (docs/00 §4, §5, §7): kill by PID (never by name), GPU/window runs are opt-in
  (`PSXRS_VULKAN=1`) and one at a time under a named grant, verify a window through the control
  Unix socket (`nc -U`) and never with `screencapture`, close it with `quit` and check its PID is
  gone, and never commit `.DS_Store`.
