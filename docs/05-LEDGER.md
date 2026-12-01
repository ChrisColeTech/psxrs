# 05 - Ledger

One row per slice or wave, and one per defect (docs/04 §7). Status: `not started`, `briefed`,
`in progress`, `report`, `merged`, `blocked`. Verification lines come from docs/01-PLAN.md §2–3.

## HLE provenance

Every HLE behavior carries one of three tags, recorded beside it in the wave doc:

- `console-sourced`: measured on real console hardware, or taken from a console-measured oracle.
- `reference-matched`: taken from a reference implementation's behavior (a value, validation order or
  output layout) because no console measurement exists; upgraded when a measurement lands.
- `refused`: no defensible behavior exists; the import fails by library, NID, and name.

A reference-matched value is a fact taken from a reference and reimplemented in our own Rust; it is not
transcription (docs/02 §2.8). Forbidden regardless of tag: writing no output while returning success,
inventing a value from nothing, or claiming verification that did not happen (docs/00 §2).

## Slices and steps

| Wave | Slice/step | Status | Report / evidence | Numbers recorded |
|---|---|---|---|---|
| W-PKG4 | PS4 fake-package extraction (`info` + `list` on the Senran Kagura dump; retail refused) | `merged` (cf3b195; history rewritten, original SHA f4968e0 orphaned) | docs/waves/PKG4.md; 57 tests at merge (49 package + 7 CLI + 1 style); `info`/`list` re-run by the lead on the dump: PS4, CUSA03235, 209 files, eboot SELF magic ok | sfo entries 16 B (measured); eboot.bin 10,461,853 B; 209 inner files |
| W-PKG5 | PS5 package extraction (FIH, PFS, NAPS, inner image, Kraken memcpy/Huffman, SELF) | `merged` (e10c22c; history rewritten, original SHA 6ef8b5a orphaned) | docs/waves/PKG5.md; full suite re-run by lead; GTA VI pkg-folder oracle passed | 186 files; 107 small files + eboot hash-equal; eboot ELF 195,234,072 B; 87.6 MB/s/thread lead run |
| W-P1 | Unified probe; nxrs-parity front and harness (input/control/metrics/capture/help/reports) | `merged` (97dd632) | docs/waves/P1.md; Rust/Python suites rerun; four final sheets/reports read by lead; all on-route, anomaly-free | four shell scenarios, 10/10 steps, exit 0; metrics/input/capture/report parity |
| W-KRAKEN | Full Kraken (tANS/RLE/recursive), parallel decode, read-in-place VFS | `merged` (b83c6f8) | docs/waves/KRAKEN.md; full suite + lead benchmark/hash run passed | 2,180.5 MiB hash-equal; 1 worker 95.4 MiB/s vs 16 workers 510.2 MiB/s median; 62 files/578,278,740,160 B unverified |
| W-G12 | G1/G2 Kraken real-coverage and resumable full hash verification | `closed` — withdrawn, not a product gap | misclassified: tANS/RLE/recursive are unused by the owned package, and full-package hash re-verification is a test technique, not a feature; branch `wave-g12` left unmerged, no further run | decoder already validated 2,180.5 MiB hash-equal on the consumed data |
| W-NAMES | Remove redundant `psxrs-` library package prefixes; keep product binary name | `merged` (efa4b19) | docs/waves/NAMES.md; full Rust/Python/release probes rerun by lead | no stale prefixed library names; `psxrs-build` and `native-probe` retained |
| W-L1 | lifter integer core | `merged` (6af22e6) | docs/waves/L1.md; full suite + llvm-mingw fixture/benchmark rerun by lead | generated C byte-identical; lead median 0.951 ns/instruction vs native 0.933 (1.019×), synthetic ALU corpus |
| W-L2 | lifter SIMD/FP + wasm lowering | `merged` (c92571a) | docs/waves/L2.md; full suite/oracle/census/benchmark rerun by lead | lead: 5.85 ns scalar, 8.21 ns SIMD128, 7.06 ns SIMD256; GTA 5,240,155 implemented, 2,708 named crypto-extension gaps |
| W-L3 | lifter exceptions/setjmp | `merged` (df5b27c) | docs/waves/L3.md; generated guest unwind/setjmp + four-source EH census rerun by lead | Senran 285 LSDA; inFAMOUS 228; GTA 799, package/folder identical |
| W-R0 | native/run-in-place probes (address, sysv64, TLS, red zone, SIGILL) | `merged` (6c6c5c1) | docs/waves/R0.md; full suite and native-probe rerun by lead | exact PS4/PS5 reservations; ABI 0x4ee; TLS 0xc0de5a17d15ca11e; red-zone overlap removed; VEH lifecycle clean |
| W-R1 | native relinker (ELF/PRX→PE, AMD lowering, NID imports) | `merged` (68d9f41) | docs/waves/R1.md; suite/synthetic PE/LLVM inspection + four real conversions rerun by lead | GTA pkg/folder byte-identical, 302,120,567 B; 132,677 patches; 736 unresolved NIDs; all static AMD/TLS classes lowered |
| W-R2 | native runtime package execution (synthetic headless main) | `merged` (d5f4c12) | docs/waves/R2.md; full suite + repeat execution/probe rerun by lead | deterministic two-thread trace; zero leaked mappings/handlers/TLS slots |
| W-R3 | dual-backend build/harness parity | `not started` | — | — |
| W-X2 | shared loader/census for C-lift and run-in-place backends | `merged` (5589c54) | docs/waves/X2.md; full suite + four real-source census runs rerun by lead | GTA VI pkg/folder identical: 3 executables, 326,535 functions, 32,671,894 instructions; 30–35 s real suite |
| W-X3 | shader spike (GCN/RDNA slice 1) | `merged` (40830c6) | docs/waves/X3.md; full suite + GPU 1 + validation rerun by lead | RTX 5090 driver 616.92; exact 0..63; lead dispatch 0.510 ms, validation 0.319 ms; no VUIDs |
| W-X4F | shared dual-backend boot foundation | `merged` (2fde38b) | docs/waves/X4.md; full Rust/Python/release suite rerun by lead | inFAMOUS native build: 1,012 import records, 28 libraries, 421 unresolved slots; no boot claim |
| W-X4-LIFT | production generated-C build/cache/link/runner | `merged` (dfda6fe) | docs/waves/X4-LIFT.md; lead clean/cache/hash/HLE-stop rerun passed | strong 45,194/2,334,215; 354 chunks, 355 objects, 223,956,480 B, SHA-256 `c3060027...4e74ac7`; clean 316.2 s, cached 16.8 s |
| W-X4-NATIVE | real native import binding/module/startup runtime | `merged` (0128f2a) | docs/waves/X4-NATIVE.md; lead real build/run reached boundary twice | 1,012 bound slots; 663-call equal trace; boundary `0x93908a` -> main `0x63b9c0`; zero leaks |
| W-X4 | dual-backend real-title main/parity | `merged` (7ca9211) | docs/waves/X4-PARITY.md; lead real lift/native builds/runs compared | 663 calls each, 0 semantic differences, boundary `0x93908a` → `0x63b9c0`, zero leaks; evidence: docs/waves/evidence/x4-parity-lead-20261129.txt |
| W-X5I | unresolved import partition and PS4 NID-name foundation | `merged` | docs/waves/X5.md inventory section; full suite/release rerun by lead | GTA 736 across 61 groups; inFAMOUS 404 across 28; zero unknown-library ids; no first-flip claim |
| W-X5A | startup memory/TLS/libc/sysmodule/sync HLE | `merged` (abfaf0d) | docs/waves/X5.md active-HLE sections; full suite/release rerun by lead | fixed direct-memory corruption; real trace reaches `scePthreadCreate` with validated attrs |
| W-THREAD | dual-backend guest-thread/callback transport | `merged` (8b19189) | docs/waves/THREAD.md; full suite and real boundary evidence rerun by lead | both backends execute worker entry/self/equal and reach `scePthreadCondWait`; no deadlock |
| W-X5 | kernel/libc/startup HLE substrate | `merged` (520f507) | docs/waves/X5.md; condition waits, clock/NP/system-service/user-service/dialog/net/savedata HLE, teardown fix, 7-for-7 real-trace parity, provenance tables; sources now the games in `P:\Games\PS4\DUMPS` (owner, 2026-11-30, no special title) | first flip re-scoped to W-X6; the inFAMOUS folder at `P:\Games\PS4\RECOMPS\inFAMOUS-Second-Son\CUSA00223` is historical evidence only |
| W-BRINGUP | DUMPS per-title bring-up with the fix loop (census → static import diff → implement with unit tests → real run → fix in-wave; boundary reached when the title needs the GPU, not HLE) | `in progress`: milestones 1-5 merged (`0d8e145`, `0a6b91b`, `ba1de60`, `69f685a`, milestone 5 below); session 3 from the handover; taken over from the previous session 2026-11-30 (its in-progress work checkpointed as `6e6e13e`) | docs/waves/BRINGUP.md; evidence `docs/waves/evidence/bringup-milestone{1,2,3}-20261130.txt`; lead reran fmt/clippy/`cargo test` (284, 306, 306 passed) at each merge | Estival: builds in 200 s (C 983 -> 215.6 MB, 73 chunks, 4.9 GB peak); fixed jump tables read from the module image and bounded through copied selectors, condattr/static mutexes/signal sets/getpagesize/yields/anonymous mmap HLE, host segment selector reads, an 8-byte stack leak on every host import (the libc `0x55880` crash); milestone 4: module table and `sceKernelGetModuleInfoFromAddr`, 16-instruction jump-table history, `_is_signal_return`, `msync`, guest fatal raises named, import-return regression fixture (fails with the pop removed); Estival now stops at the game's own `sceKernelDebugRaiseExceptionOnReleaseMode` error `0xa0020008` after an unwind walk (an uncaught throw, or libc's unwinder failing on a lifted frame). inFAMOUS unchanged at the X4 boundary (663 calls, 45,194 / 2,334,215); lead reran `cargo test` 314 passed. Milestone 5 (`b340f05`): no module initializer had ever run (every module's `DT_INIT` is 0, read as absent), so malloc was never set up and the `0xa0020008` was an uncaught `bad_alloc`; initializers now run (finalizers are each `DT_FINI`), `libSceLibcInternal` binds to the bundled libc, mutexes are guest-memory objects, and a lifter bug fixed (a false SETcc / 32-bit CMOVcc kept its destination) that affected every lifted title. Estival: 3,220 imports, stops at `sceUserServiceGetUserColor`; inFAMOUS still reaches the X4 point (845 calls, libc/Fios2 init first). Lead reran `cargo test` 333 passed. Session 3 progress (`c34f912`, merged `eebe710`): `/app0` file surface (read-only, served from the probed source), 152 sourced sysmodule ids, user color/name; inFAMOUS reads `playgo.pgm` and stops at `scePlayGoInitialize` (1,216 imports); Estival reaches 3,223 imports, then `sceKernelAllocateDirectMemory` returns EINVAL and lifted code writes to `0x18438e361`, inside `lift-image.exe` (an escape past the guest-range check). Lead reran `cargo test` 339 passed. Owed: a unit test for the `/app0` source mapping. Next per the session-3 handover in BRINGUP.md: the EINVAL, the escape, PlayGo, the other four titles. **Sessions 4-5 (`d793333`..`ffb9705`): four DUMPS titles and inFAMOUS reach the GPU boundary (`sceVideoOutOpen`):** Estival 3,234 imports, inFAMOUS 2,988, Peach Beach Splash 449, Burst Re:Newal 439. The "escape" was a misread diagnostic (a null-pointer store inside guest memory; the exception line now separates instruction, target and guest). Fixed: direct-memory checks in shadPS4's order, PlayGo over `/app0`, a transport slot deadlock and teardown that hid main's stops, `punpck[lh]qdq`/`unpck[lh]pd` interleaving 4-byte lanes and jump-table bounds counted N+1 (both broke every lifted title), more jump-table shapes, `PT_SCE_RELRO` mapped, DiscMap/POSIX/heap-trace/NeoMode/thread-exit HLE. Lead reran `cargo test` 387 passed. Left: Neptunia x SK (stops at `gettimeofday`), Gravity Rush 2 (needs `/app0` served from a `.pkg`, patch over base). Then W-X6. **Session 6 (`63cba4f`..`b18400f`):** method changed (owner, 2026-11-30) to implementing the static-diff worklist in batches without game runs: time of day and sleeps, thread keys/attrs, clocks, RTC, service queries, event flags, semaphores, event queues; registered 168 -> 244, unique missing 1,301 -> 1,236 (the rest need GPU, audio, network, dialogs, a writable mount, or runtime work; listed by reason in BRINGUP.md). Cross-function jump targets become function starts. Neptunia x SK 314 -> 461 imports, stops on a guest write to uncommitted memory in `f_14017ae10`. The four titles and inFAMOUS unchanged at `sceVideoOutOpen`. Lead reran `cargo test` 403 passed. Left: that fault; Gravity Rush 2 (executable overlay, `/app0` from packages); rebuild the four titles on the cross-jump loader change |
| W-BP | build performance (docs/07): memory-gated compile scheduler, job-object compilers, chunks by bytes, lighter resumable emission, G13 bounding | `merged` (`89f2464`) | docs/waves/BP.md; evidence `docs/waves/evidence/bp-20261130.txt`; lead reran fmt/clippy/`cargo test` (270 passed) | inFAMOUS clean build 299 -> 252 s; compilers 24 (or `--jobs N`) at Below Normal, killed with `psxrs-build` within 3 s; 40 resumable functions 378 -> 166 s, 892 -> 401 MB |
| W-X6 | VideoOut HLE and PM4 executor to the first real flip | `not started` | — | — |
| W-X7 | real shaders | `in progress` (owner, 2026-11-30): one agent for X7 then X8, worktree `psxrs-x78`, branch `wave-x78`; offline and standalone proof only until W-X6 exists. Slice 2 merged (`6896a30`) | docs/waves/X7.md; lead reran fmt/clippy/`cargo test` (green) | slice 2: a gfx7 class decoder (13 classes, opcodes from `data/gfx7_opcodes.tsv`), 25 opcodes translated, SPIR-V for compute/vertex/fragment; the full-screen copy pair draws an 8x8 texture byte-equal on GPU 1 (0 of 64 texels differ, 0.818 ms warm), `spirv-val` and the Vulkan validation layer clean, bytes assembled independently with `llvm-mc`. Census merged (`8e07f5b`): 3,378 stored records, 1,614 distinct programs (832 pixel, 682 vertex, 64 compute, 36 other stages in Gravity Rush 2), 424,615 instructions, 234 opcodes across the five DUMPS titles; all decode to their end but one Gravity Rush 2 program; evidence `docs/waves/evidence/x7-shader-census.txt`. Decision (owner away, docs/04 §6): one lane, forward branches if-converted, loops (135 programs) refused by name until a structurizer. Not scanned: Gravity Rush 2's two `.psarc` chunks, Peach Beach Splash's 237 DLC packages. Lead reran the gate (green). Coverage batch 1 merged (`d29f00e`): float ALU, VOP3 output multiplier and clamp, compressed exports; 324,499 of 424,615 instructions (76.4%, 51 opcodes) have a rule; 26 of 1,615 programs compile and pass `spirv-val` under assumed registers, 0 emitted modules rejected. First blockers: `s_swappc_b64` fetch-shader call 640, descriptor loads 364, `s_mov_b64` masks 223, scalar reads outside user data 139, constant-buffer loads 112. Decision to check: `v_sin_f32`/`v_cos_f32` take the angle in turns (AMD ISA text and LLVM) against shadPS4/AnyPS5's plain `sin`; weak evidence, a census of what feeds each `v_sin` is owed. Lead reran the gate (441 passed). Next (fresh agent from the X7.md handover): batch 2 masks and forward branches, descriptors, the fetch-shader call; then W-X8 |
| W-X8 | audio, pad, movies, saves; harness | `queued behind W-X7` in the same wave (`wave-x78`); in-game proof waits for W-X6 | — | — |
| W-X9 | gameplay | `not started` | — | — |
| W-X10 | launcher integration; docs/03 | `merged` (`26b3f4b`; nxrs side LAUNCH-ENGINES `b9c5bea`), done ahead of X6-X9 at the owner's direction (2026-11-30) | docs/waves/X10.md; docs/03 written; lead reran fmt/clippy/`cargo test` after merging main, and read the captures | Burst Re:Newal (CUSA11712) imported, built (62/62 units, Below Normal) and played from the nxrs launcher; the player window shows the icon, title ID and version and states the stop at `sceVideoOutOpen` (no graphics until W-X6). Unproven: a capture of build progress in the launcher window (the session was disconnected), PS5 sources, Estival through the launcher |
| W-L4 | web lane (on request) | `not started` | — | — |

## Issue list

| Id | Source | What | Status |
|---|---|---|---|
| G3 | X2/R1 imports | partition complete (GTA 736, zero unknown libraries); HLE bodies unresolved | open; carrier: X5 HLE entry |
| G4 | L2 | wasm SIMD emitted but never executed | open; carrier: L4 when requested |
| G5 | P1 | physical Sony pad button transition unproven | open; carrier: X8 |
| G6 | audit | lead performance numbers lack committed evidence summaries | convention landed; historical five close on natural reruns |
| G7 | X4-LIFT | conservative code ownership yielded 77,552 unsupported/data-like lift sites | closed by W-X4-LIFT; zero unsupported strong sites |
| G8 | X4-NATIVE | 421 host imports and startup metadata block real native execution | closed by W-X4-NATIVE; evidence in docs/waves/X4-NATIVE.md |
| G9 | owner correction, 2026-11-29 | Lead breach: first G1/G2 brief gave an agent ledger ownership and accepted no report | logged; ledger remains lead-owned; branch remains pending report |
| G10 | X5 real trace | lift had one synchronous import channel and could not service spawned-thread callbacks | closed by W-THREAD |
| G12 | X5 lift trace | lift main loops a libc TLS/dlopen cycle (sixteen `__tls_get_addr` at caller `0x1402189c8` returning the same block under mutex lock/unlock cycles) and issues no further import, while native passes the region; evidence in docs/waves/X5.md | open; carrier: W-BRINGUP. Since the import-return fix (milestone 3) inFAMOUS with `PSXRS_X5_CONTINUE=1` makes 889 calls and idles with threads 2-3 in `scePthreadCondWait`; the `__tls_get_addr` cycle no longer appears (the stack leak may have been its cause). Milestone 4: 70 `__tls_get_addr` calls then 109 more imports including thread creation, but main then idles within 60 s and no SystemService/Net call is reached, short of the X5 parity point (recorded while the stack leaked). Checked (`b2fbba1`): a build without the import-return pop behaves identically (889 calls, same libraries), and X5.md's own bounded lift runs describe this state, so not a regression of W-BRINGUP; which run produced the "seven past `sceSystemServiceParamGetString`" line is open. **Closed 2026-11-30 (W-BRINGUP milestone 5):** with module initializers running and the SETcc/CMOVcc fix, the inFAMOUS continue run no longer loops or idles: 858 calls, then on to `sceKernelOpen("/app0/playgo.pgm")` from libSceFios2 |
| G14 | W-BRINGUP milestone 5 side findings | `sceSystemServiceParamGetInt` answers only ids 1 and 400 (Estival asks 3, 4, 5); the native backend registers no module table, process param or flexible memory; cond/condattr/rwlock/thread-attr handles are still host addresses; flexible memory is never released; a detached thread that returns keeps its attribute record; the lift runner's READ/WRITE requests don't range-check the guest address; the user name differs between `sceUserServiceGetUserName` ("Player") and `sceSystemServiceParamGetString` ("PS4User"); a stale `DONE` source; `lx_trace_dispatch` faults on unmapped memory; class-5 halts don't name the instruction; the new lowerings (`addsubpd`, saturating adds/subs, `sfence`, `crc32`) are checked as emitted text only | parked; carrier: W-BRINGUP as the titles reach them |
| G13 | 07-BUILD-PERFORMANCE-PLAN (F1) | W-BRINGUP's uncommitted change adds a function at every relocation target, each running to the next *strong* function (`lift_demand.rs:23-25`), so overlapping demand functions repeat the same code: Estival's C grew 187 MB / 442 chunks -> 983 MB / 712 (chunks to 14.6 MB, ~20 min and 2.1 GB each), the main cause of builds freezing the machine. Fix: bound each demand function by every known root (strong or demand); no instruction emitted twice | fixed in W-BP (merged `89f2464`): every root bounds a demand function; reproduced bringup seeding on Estival gives demand instructions 7.84 M -> 125,749 (ratio 1.00 to unique addresses). **Verified on the real Estival build (W-BRINGUP milestone 1):** C 983 MB / 712 chunks -> 215.6 MB / 73, largest chunk 3.18 MB, clean build 200 s at 4.9 GB peak (never finished before) | closed |

## Audit 2026-11-29: discrepancies and gaps

Audit of every merged wave against the repository (agent audit; tests, clippy, fmt and the release
build were re-run green at `4d2950d`). No claim in the ledger was found false; the corrections below
reconcile references and counts.

### Discrepancies (resolved)

- Orphaned merge SHAs: the W-PKG4 row named `f4968e0` and W-PKG5 `6ef8b5a`, neither an ancestor of
  `main`; the true merges are `cf3b195` and `e10c22c` (identical trees; history around them was
  rewritten). Rows corrected, originals kept in the parenthetical.
- Missing merge SHAs: W-KRAKEN (`b83c6f8`), W-NAMES (`efa4b19`), W-R1 (`68d9f41`), W-X3 (`40830c6`)
  were merged without a recorded SHA; rows now carry them.
- W-PKG4 test count: ledger said "59 tests"; the merge commit `cf3b195` counts 57 `#[test]`
  (49 package + 7 CLI + 1 style). Corrected.
- W-R0 evidence: docs/waves/R0.md had no recorded-results section; its numbers existed only in the
  ledger row. R0.md now carries a "Recorded results" section marked as ledger-sourced.

### Gaps at the audit point (G3–G6 remain open; G1–G2 withdrawn as non-gaps; G7–G8 added later, now closed)

| Id | Source | What | Status |
|---|---|---|---|
| G1 | docs/waves/KRAKEN.md | withdrawn: codecs unused by the owned package; decoder already validated on consumed data; was a test-coverage note | not a gap |
| G2 | docs/waves/KRAKEN.md | withdrawn: full-package hash re-verification is a test technique, not a product requirement | not a gap |
| G3 | docs/waves/R1.md, docs/waves/X2.md | 736 unresolved NIDs in the GTA VI relink | open; frontier for W-X5 |
| G4 | docs/waves/L2.md | Web (wasm SIMD128) execution path structurally gated but never run | open; blocked on W-L4 |
| G5 | docs/waves/P1.md | Physical Sony pad button delivery unproven (real connect event only) | open; verify at W-X8 |
| G6 | docs/05-LEDGER.md rows vs wave docs | Lead-rerun benchmark numbers not traceable to stored artifacts; wave docs must carry the rerun notes | open; notes added this audit |
| G7 | docs/waves/X4-LIFT.md | Real lift build originally had 353 unsupported records / 77,552 sites | closed; strong ownership + demand roots, zero unsupported strong sites |
| G8 | docs/waves/X4-NATIVE.md | Real native run originally lacked imports/startup metadata | closed; reached user main boundary twice with zero leaks |

Benchmark-number pairs, ledger (lead rerun) vs wave doc, to reconcile when artifacts are stored:

| Wave | Ledger | Wave doc |
|---|---|---|
| W-PKG5 | 87.6 MB/s/thread | 83.6 MB/s per thread |
| W-KRAKEN | 1 worker 95.4 / 16 workers 510.2 MiB/s | 1 worker 96.6 / 16 workers 522.1 MiB/s |
| W-L1 | 0.951 ns gen vs 0.933 native (1.019×) | 0.961 ns gen vs 0.839 native (1.145×) |
| W-L2 | 8.21 ns SIMD128, 7.06 ns SIMD256 | 8.151 ns SIMD128, 7.233 ns SIMD256 |
| W-X3 | dispatch 0.510 ms, validation 0.319 ms | dispatch 0.558 ms; validation run 0.502 ms dispatch |

Remediation plan: docs/06-REMEDIATION-PLAN.md (G1–G2 withdrawn 2026-11-29 as non-gaps).
