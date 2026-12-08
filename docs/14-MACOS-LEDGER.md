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
| M0 | 1 | merged (`2c38ef63`) | — | workspace compiles + tests green on arm64 (527 binaries / 0 fail); clippy/fmt clean | counters: `mach_absolute_time`/`mach_timebase_info`/`getrusage`+`CLOCK_THREAD_CPUTIME_ID` |
| M1a | 2 | merged (`2c38ef63`); `--test replay` gate open (Windows recordings) | D-M15 | `docs/waves/M1a.md`; `cargo test -p translator` exit 0 | segment selectors CS=0x33, DS/ES/SS=0x2b (Q-M7); `lx_cas16` atomic + unaligned stop-by-name; x87 16-byte staging (80-bit → M5c) |
| M2 | 2 | merged (`1079f5ab`) | D-M15; M2-01 (AvPlayer decodes via `AVAssetReaderTrackOutput` `outputSettings` — the same VideoToolbox decoder as a hand-held session; the literal `VTDecompressionSession` is reserved for Videodec, raw H.264/no container, a separate track) | `docs/waves/M2.md`; `cargo test -p os` 522/0, clippy/fmt/style clean | `arc4random_buf`; `statfs` `f_bavail`×`f_bsize`; `tm_gmtoff`/`tm_isdst`; BSD `sockaddr_in` 16/`sockaddr_in6` 28; `POLL*`; ASBD `'lpcm'`; `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange` `'420f'`; `avc1`/`aac ` |
| M3 | 1 | merged (`cd726530`) | — | `docs/waves/M3.md`; front 39 + gpu tests green per-driver; window + socket verified | portability enumeration, integrated fallback, `VK_KHR_portability_subset` |
| M4 | 3 | merged (`6e48885d`) | D-M15; M4-01 (adapter in `input`, not `front`); M4-02 (IOHID wins for Sony 0x054c, GameController else) | `docs/waves/M4.md`; `cargo test -p input` 26 pass, `-p front` pass, clippy/fmt/check clean | Apple HIToolbox virtual-key table; GC A/B/X/Y → PS positions; float→byte stick/trigger scaling |
| M5a | 2 | merged (`f93b0bcb`) | D-M15 | `docs/waves/M5a.md`; doctor exit 0; build First Light `@result ok` (46786 fns); `lift-image.dylib` Mach-O arm64, adhoc linker-signed | Apple clang via `xcrun`; `-ffp-contract=off`; `MH_DYLIB` no fixed base; folder-patch layering |
| M5b | 2 | not started (unlocked: M2+M3+M5a) | | | |
| M5c | 2 | not started (FP value semantics on arm64 — deferred) | | | |
| M6 | 2 | not started | | | |
| M7 | 3 | not started | | | |
| ML | 3 | launcher platform backend + tests committed (`ae5ac6a2`, `c7146036`; 67/0); integration w/ M3 socket + M5a build + `.app` not started | D-M2 | `launcher/` macOS process backend + SF-font fix | — |
| B-0 | Lane B | merged (`2c38ef63`) | | relinker `src/arm64/` + `arm64_probe` test + recordings gate | 5 relink shapes |
| B-1…B-4 | Lane B | not started | | | |

## Open questions

Carried from docs/13 §9. Outstanding and blocking: **Q-M5** (macOS/Xcode floor), **Q-M7** (segment
selector values), **Q-M8** (`front::data_dir` writing into a folder source). Q-M2/Q-M6/Q-M15 are
resolved above.
