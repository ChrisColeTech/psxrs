# 05 - Ledger

One row per slice or wave, and one per defect (docs/04 §7). Status: `not started`, `briefed`,
`in progress`, `report`, `merged`, `blocked`. Verification lines come from docs/01-PLAN.md §2–3.

## Slices and steps

| Wave | Slice/step | Status | Report / evidence | Numbers recorded |
|---|---|---|---|---|
| W-PKG4 | PS4 fake-package extraction (`info` + `list` on the Senran Kagura dump; retail refused) | `merged` (f4968e0) | docs/waves/PKG4.md; 59 tests; `info`/`list` re-run by the lead on the dump: PS4, CUSA03235, 209 files, eboot SELF magic ok | sfo entries 16 B (measured); eboot.bin 10,461,853 B; 209 inner files |
| W-PKG5 | PS5 package extraction (FIH, PFS, NAPS, inner image, Kraken memcpy/Huffman, SELF) | `merged` (6ef8b5a) | docs/waves/PKG5.md; full suite re-run by lead; GTA VI pkg-folder oracle passed | 186 files; 107 small files + eboot hash-equal; eboot ELF 195,234,072 B; 87.6 MB/s/thread lead run |
| W-P1 | Unified probe; nxrs-parity front and harness (input/control/metrics/capture/help/reports) | `merged` (97dd632) | docs/waves/P1.md; Rust/Python suites rerun; four final sheets/reports read by lead; all on-route, anomaly-free | four shell scenarios, 10/10 steps, exit 0; metrics/input/capture/report parity |
| W-KRAKEN | Full Kraken (tANS/RLE/recursive), parallel decode, read-in-place VFS | `merged` | docs/waves/KRAKEN.md; full suite + lead benchmark/hash run passed | 2,180.5 MiB hash-equal; 1 worker 95.4 MiB/s vs 16 workers 510.2 MiB/s median; 62 files/578,278,740,160 B unverified |
| W-NAMES | Remove redundant `psxrs-` library package prefixes; keep product binary name | `merged` | docs/waves/NAMES.md; full Rust/Python/release probes rerun by lead | no stale prefixed library names; `psxrs-build` and `native-probe` retained |
| W-L1 | lifter integer core | `merged` (6af22e6) | docs/waves/L1.md; full suite + llvm-mingw fixture/benchmark rerun by lead | generated C byte-identical; lead median 0.951 ns/instruction vs native 0.933 (1.019×), synthetic ALU corpus |
| W-L2 | lifter SIMD/FP + wasm lowering | `merged` (c92571a) | docs/waves/L2.md; full suite/oracle/census/benchmark rerun by lead | lead: 5.85 ns scalar, 8.21 ns SIMD128, 7.06 ns SIMD256; GTA 5,240,155 implemented, 2,708 named crypto-extension gaps |
| W-L3 | lifter exceptions/setjmp | `merged` (df5b27c) | docs/waves/L3.md; generated guest unwind/setjmp + four-source EH census rerun by lead | Senran 285 LSDA; inFAMOUS 228; GTA 799, package/folder identical |
| W-R0 | native/run-in-place probes (address, sysv64, TLS, red zone, SIGILL) | `merged` (6c6c5c1) | docs/waves/R0.md; full suite and native-probe rerun by lead | exact PS4/PS5 reservations; ABI 0x4ee; TLS 0xc0de5a17d15ca11e; red-zone overlap removed; VEH lifecycle clean |
| W-R1 | native relinker (ELF/PRX→PE, AMD lowering, NID imports) | `merged` | docs/waves/R1.md; suite/synthetic PE/LLVM inspection + four real conversions rerun by lead | GTA pkg/folder byte-identical, 302,120,567 B; 132,677 patches; 736 unresolved NIDs; all static AMD/TLS classes lowered |
| W-R2 | native runtime package execution (synthetic headless main) | `merged` (d5f4c12) | docs/waves/R2.md; full suite + repeat execution/probe rerun by lead | deterministic two-thread trace; zero leaked mappings/handlers/TLS slots |
| W-R3 | dual-backend build/harness parity | `not started` | — | — |
| W-X2 | shared loader/census for C-lift and run-in-place backends | `merged` (5589c54) | docs/waves/X2.md; full suite + four real-source census runs rerun by lead | GTA VI pkg/folder identical: 3 executables, 326,535 functions, 32,671,894 instructions; 30–35 s real suite |
| W-X3 | shader spike (GCN/RDNA slice 1) | `merged` | docs/waves/X3.md; full suite + GPU 1 + validation rerun by lead | RTX 5090 driver 616.92; exact 0..63; lead dispatch 0.510 ms, validation 0.319 ms; no VUIDs |
| W-X4F | shared dual-backend boot foundation | `merged` | docs/waves/X4.md; full Rust/Python/release suite rerun by lead | inFAMOUS native build: 1,012 import records, 28 libraries, 421 unresolved slots; no boot claim |
| W-X4-LIFT | production generated-C build/cache/link/runner | `briefed` | — | — |
| W-X4-NATIVE | real native import binding/module/startup runtime | `briefed` | — | — |
| W-X4 | dual-backend real-title main/parity | `not started` | — | — |
| W-X5 | kernel/libc to first flip | `not started` | — | — |
| W-X6 | PM4 + first frame | `not started` | — | — |
| W-X7 | real shaders | `not started` | — | — |
| W-X8 | audio, pad, movies, saves; harness | `not started` | — | — |
| W-X9 | gameplay | `not started` | — | — |
| W-X10 | launcher integration; docs/03 | `not started` | — | — |
| W-L4 | web lane (on request) | `not started` | — | — |

## Issue list

| Id | Source | What | Status |
|---|---|---|---|
| — | — | none yet | — |
