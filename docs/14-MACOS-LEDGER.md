# 14 — macOS (Apple-silicon) port ledger

Status: `macos` branch, base `2153924d`. This file tracks the waves of `docs/13-MACOS-PORT-PLAN.md`;
the Windows waves stay in `docs/05-LEDGER.md`. One row per wave; every `reference-matched` value a
wave introduces is recorded here. Decisions are cited from docs/13 §0.3.

## Provenance tags (as docs/05)

- `windows-sourced` — measured against real Windows behaviour.
- `reference-matched` — taken from a reference (PS4Recomp/shadPS4/osxrs) or documented behaviour;
  upgraded to `windows-sourced` when a measurement lands.
- `refused` — no defensible behaviour; fails by name. Never a silent stub.

## Decisions (docs/13 §0.3)

| Id | Decision |
|---|---|
| D-M2 | Bare Mach-O player through Phases 1–2; a minimal ad-hoc-signed `.app` in Phase 3, with ML. |
| D-M6 | KosmicKrisp is the default Vulkan driver; MoltenVK is a supported fallback, not second-class. |
| D-M15 | macOS waves merge into `macos`; `macos` merges into `gameplay-60fps` when work is complete, the Phase-3 exit is met and Windows CI is green. |

## Waves

| Wave | Phase | Status | Decisions | Report / evidence | `reference-matched` / numbers |
|---|---|---|---|---|---|
| M0 | 1 | in progress | — | workspace compile fixes (front/os/build/gpu + CI) | record at completion |
| M1a | 2 | code done, independently verified, uncommitted; `--test replay` gate open (Windows recordings) | D-M15 | `docs/waves/M1a.md`; `cargo test -p translator` exit 0; clippy/fmt clean | segment selectors CS=0x33, DS/ES/SS=0x2b (Q-M7); `lx_cas16` atomic + unaligned stop-by-name; x87 16-byte staging (80-bit → M5c) |
| M2 | 2 | not started | | | |
| M3 | 1 | not started | | | |
| M4 | 3 | not started | | | |
| M5a | 2 | not started | | | |
| M5b | 2 | not started | | | |
| M5c | 2 | not started | | | |
| M6 | 2 | not started | | | |
| M7 | 3 | not started | | | |
| ML | 3 | launcher platform backend + tests committed (`ae5ac6a2`, `c7146036`; 67/0); integration w/ M3 socket + M5a build + `.app` not started | D-M2 | `launcher/` macOS process backend + SF-font fix | — |
| B-0 | Lane B | retrying (2 empty attempts) | | | |
| B-1…B-4 | Lane B | not started | | | |

## Open questions

Carried from docs/13 §9. Outstanding and blocking: **Q-M5** (macOS/Xcode floor), **Q-M7** (segment
selector values), **Q-M8** (`front::data_dir` writing into a folder source). Q-M2/Q-M6/Q-M15 are
resolved above.
