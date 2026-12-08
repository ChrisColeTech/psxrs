# 14 — macOS (Apple-silicon) port ledger

Status: `macos` branch, base `2153924d`, tip `e683acc6` (last audited `29378d0a` against docs/13
rev 4, 2026-12-08). This file tracks the waves of `docs/13-MACOS-PORT-PLAN.md`; the Windows waves stay
in `docs/05-LEDGER.md`. One row per wave/track; every `reference-matched` value a wave introduces
is recorded here. Decisions are cited from docs/13 §0.3.

## Provenance tags (as docs/05)

- `windows-sourced` — measured against real Windows behaviour.
- `reference-matched` — taken from a reference (PS4Recomp/shadPS4/osxrs, the Arm/Apple SDK
  headers, or the plan's own defined values) or documented behaviour; upgraded to
  `windows-sourced` when a measurement lands.
- `refused` — no defensible behaviour; fails by name. Never a silent stub.

## Decisions (docs/13 §0.3)

| Id | Decision |
|---|---|
| D-M2 | Bare Mach-O player through Phases 1–2; a minimal ad-hoc-signed `.app` in Phase 3, with ML. |
| D-M6 | KosmicKrisp is the default Vulkan driver; MoltenVK is a supported fallback, not second-class. |
| D-M15 | macOS waves merge into `macos`; `macos` merges into `gameplay-60fps` when work is complete, the Phase-3 exit is met and Windows CI is green. |

## Waves

Status is against the rev-4 acceptance gate in §5.3. `done` = merged and its gate met; `partial` =
merged but a rev-4 gate item is missing (see the last column); `needs-X` = not started, waiting on
the §5.3 "Needs".

| Wave | Phase | Status | Decisions | Report / evidence | `reference-matched` / missing |
|---|---|---|---|---|---|
| M0 | 1 | done (merged `2c38ef63`) | — | workspace check/clippy/fmt/test green on arm64; macOS CI job added (`.github/workflows/ci.yml:44-57`) | counters: `mach_absolute_time`/`mach_timebase_info`; `getrusage`+`CLOCK_THREAD_CPUTIME_ID` |
| M3 | 1 | done (merged `cd726530`) | — | `docs/waves/M3.md`; window + socket + per-driver device tests verified; `data_dir` fix (`c8cab140`) | portability enumeration, integrated-device fallback, `VK_KHR_portability_subset` |
| M1a | 2 | done (merged `2c38ef63` + `26fc2f33`) | D-M15 | `docs/waves/M1a.md`; `arm64_compile.rs` + `generated_c` + `mac_reference.rs` green; `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` (`c_remaining.rs:47-56`), segment guard (`:57-64`), `lx_cas16` CASP (`c_header.rs:148-162`), ABI 2 (`c_runtime.rs:10`); sanitizer-clean `idiv` (`integer.rs`) | segment CS=0x33 / DS·ES·SS=0x2b (Q-M7 open); `lx_cas16` atomic + unaligned stop; x87 16-byte staging; `cmpxchg16b` spec rows=6 lost-updates=0; families under UBSan reports=0 |
| M2 | 2 | done (merged `1079f5ab`) | D-M15; M2-01 (AvPlayer decodes via `AVAssetReaderTrackOutput` `outputSettings` — the same VideoToolbox decoder; a literal `VTDecompressionSession` is reserved for Videodec, raw H.264/no container) | `docs/waves/M2.md`; `cargo test -p os` 522/0, clippy/fmt/style clean | `arc4random_buf`; `statfs` `f_bavail`×`f_bsize`; `tm_gmtoff`/`tm_isdst`; BSD `sockaddr_in` 16/`sockaddr_in6` 28; `POLL*`; ASBD `'lpcm'`; `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange` `'420f'`; `'avc1'`/`'aac '` |
| M5a | 2 | done (merged `f93b0bcb`) | D-M15 | `docs/waves/M5a.md`; doctor exit 0; build First Light `@result ok` (46786 fns); `lift-image.dylib` Mach-O arm64, adhoc linker-signed | Apple clang via `xcrun`; `-ffp-contract=off`; `MH_DYLIB` no fixed base; folder-patch layering (§6.3) |
| M5b | 2 | in progress (branch `m5b`, base `29378d0a`, at `69a7459c`) | | 4 commits: the single-process runner (`dlopen` + `lx_runner_run` + import callback), the platform-dispatched runner header, the `lift_protocol` transport gating + runner C decl order, and the Windows-only dead-code gating + clippy cleanup; clippy `-D warnings`/fmt clean. **Blocked on the arm64 `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` runner bodies (M1a's deferred `#else` side): `dlopen` fails `symbol not found in flat namespace '_lx_cpuid'`.** See `docs/15` §2. | §3.3 single-process runner; `lift_*` tests' macOS arms; `play` to a named HLE/GPU stop |
| M5c | 2 | needs-M1a (`mac_reference`) + M5a + Q-M16 | | `census` verb exists (`cli/census.rs`); `form_census.rs` present | x87 80-bit path vs SoftFloat `extF80`; census of x87/`cmpxchg16b`/AJM/Videodec |
| M6 | 2 | needs-M5b (M5c only if the census lists x87/`cmpxchg16b` on First Light's path) | | | `play games/FirstLight/FirstLight_data`; ≥1 flip; non-clear capture |
| M4 | 3 | done (merged `6e48885d`) | D-M15; M4-01 (adapter in `input`, not `front`); M4-02 (IOHID wins for Sony 0x054c, GameController else) | `docs/waves/M4.md`; `cargo test -p input` 26 pass, `-p front` pass; clippy/fmt/check clean | Apple HIToolbox virtual-key table; GC A/B/X/Y → PS positions; float→byte stick/trigger scaling |
| ML | 3 | done (merged `2273c19f`) | D-M2; Q-M1 resolved (drop `psxrs/` level, build to `games/<name>`) | `docs/waves/ML.md`; `cd launcher && cargo test --locked` 69/0, clippy/fmt clean; real smoke-build First Light `@result ok`; 4 dump folders byte-unchanged | `.app` layout (Info.plist + 3 `../../../<name>` symlinks); `proc_pidpath` vs `current_exe`; `PSXRS_IMAGE`=`lift-image.dylib` |
| M7 | 3 | needs-M6 + M4 + §6.3 patch layering (+ AJM/Videodec if the census lists them) | | | docs/11 §1 per title; `play.py` report naming `lift` |
| M1b | backlog | not started (gated outside this repo: osxrs R1, Q-M12) | | | `generated_c` goldens byte-identical; `cargo test -p translator` unchanged |
| B-0 | Lane B | **partial** — arm64 lowering + probe committed (`2c38ef63`), but the reference is the **superseded** Windows-recordings gate, not rev-4's Lane-A-lifted-C (§5.2) | | `relinker/src/arm64/{emit,recordings}.rs`, `tests/arm64_probe.rs`; Mach-O run + `otool -tv` | 5 shapes: add/load/store/je/call/ret. **Missing: compare vs Lane A's lifted C on the Mac; recordings gate (`recordings.rs:17-19`, `arm64_probe.rs:78-89`) is stale** |
| B-1…B-4 | Lane B | needs-B-0 passed + Q-M14 (not started) | | | B-1 Mach-O writer + arm64 ISel; B-2 arm64 host runtime; B-3 HLE + one title; B-4 `--backend native\|both` |

## Open questions and issues

### Open questions (docs/13 §9, as revised)

None are hardware blockers on rev 4: every value is plan-defined or a Mac-only reference, and no
step needs a Windows machine, run or recording.

| Id | Question | Status / blocking |
|---|---|---|
| Q-M1 | Does the launcher's `psxrs/` level stay under `games/`? | open; non-blocking |
| Q-M2 | Packaging (bare Mach-O vs `.app`) | **resolved §0.3 = D-M2** |
| Q-M3 | Vulkan extensions/guest-memory behaviour | **answered §0.2** (extensions advertised); behaviour stays open (M3/M5b measure) — non-blocking |
| Q-M4 | Does the harness socket-transport change belong to this port? | open; non-blocking (`play_control.py` into M3 per §4.9) |
| Q-M5 | macOS/Xcode floor (proposal macOS 14.4) | open; non-blocking |
| Q-M6 | Which Vulkan driver defaults | **resolved §0.3 = D-M6** |
| Q-M7 | Segment-selector values (Windows parity 0x33/0x2b vs inferred console 0x43/0x3b) | open; gates M1a's `mac_reference` |
| Q-M8 | Where a folder source's `psxrs.ini`/`run.log` go, and the two stray files in `CUSA00223/` | **destination resolved by M3** (sibling `.host`, `c8cab140`, `M3.md`); the two stray files remain open |
| Q-M9 | Self-hosted runner on the owner's Mac, or manual GPU grants? | open; non-blocking |
| Q-M10 | TSC rate (24 MHz counter vs console-like) | open; non-blocking |
| Q-M11 | Sibling `DLC/` folders in scope? | open; non-blocking (out of scope by default) |
| Q-M12 | Cross-repo `isa-core` dependency (M1b) | open; gates M1b |
| Q-M13 | Fullscreen chord (F11 only vs Ctrl+Cmd+F) | open; non-blocking |
| Q-M14 | Is Lane B wanted at all once Lane A reaches M7? | open; **go/no-go gate for B-1/B-2** |
| Q-M15 | Branch flow (`macos` → `gameplay-60fps` → `main`) | **resolved §0.3 = D-M15** |
| Q-M16 | (1) May SoftFloat 3e be vendored as a test-only x87 reference? (2) Optional Rosetta 2 as a test-only x86 executor | open; **(1) blocks M5c's x87 gate**; (2) optional test oracle only |

### Issues found in this audit (code vs the rev-4 plan)

1. **M1a `mac_reference` test does not exist.** ~~Rev-4 gate `docs/13:1018-1022` closes with
   `PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference`~~ **RESOLVED** — merged
   `26fc2f33` adds `crates/translator/tests/mac_reference.rs` (plan values, `cmpxchg16b` table +
   contention, families under `-fsanitize=undefined`), and the sanitizer caught + fixed an `idiv`
   left-shift-of-negative UB in `integer.rs`.
2. **B-0's reference is the superseded Windows-recordings gate.** `crates/relinker/src/arm64/recordings.rs`
   reads a `native_recordings.tsv` and refuses by name without a Windows recorder
   (`recordings.rs:17-19`; `arm64_probe.rs:78-89`), citing "the executed native x86 result". Rev 4
   removed every Windows dependency and re-based B-0 on Lane A's lifted C run on the same Mac
   (`docs/13:1191-1194,1206-1215`). The arm64 lowering, the Mach-O run and `otool -tv` exist and are
   correct; the comparison reference (and its zero-sanitizer left side) is what is superseded.
   Severity: high for Lane B's falsifier, off the M7 critical path.
3. **The ledger's own M1a row still names the pre-rev-4 `--test replay` gate** (Windows
   recordings), which this revision replaces with `mac_reference`. Corrected above.
4. **No `launcher-macos` CI job** (`docs/13:1369-1370` wants it "from ML on"); only the `macos` job
   exists (`ci.yml:44-57`). Consistent with ML being partial; flagged so ML does not close without it.
5. **Q-M8 is not blocking** as the old "Open questions" section implied: M3's `data_dir` fix
   (`c8cab140`, `M3.md` §Decisions) already moved folder-source data to a sibling `.host`. Only the
   two stray files in `CUSA00223/` still await the owner.

## In flight

| Wave | Branch | Worktree | Owns | State |
|---|---|---|---|---|
| M5b (runner) | `m5b` | `psxrs-m5b` | `crates/build` runner + `crates/gpu` guest memory | base `29378d0a`, at `69a7459c` (runner + gating + clippy clean); blocked on the `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` runner bodies (`dlopen` fails `_lx_cpuid`); the four `lift_*` macOS arms owed |

Process: each wave merges into `macos` only after the lead (§7) re-runs its gate independently.
