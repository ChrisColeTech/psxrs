# 14 — macOS (Apple-silicon) port ledger

**2026-12-17 — [Apple silicon lean release](waves/FLMAC-RELEASE.md) closed.**
Studio `pwsh -NoProfile -File scripts/build/build.ps1 -Jobs 12` at
`f58722ff`, PID 23545 exit 0. Serial Cargo builds (1800 s each),
relocated launcher `--doctor` (60 s, Vulkan enumeration only) passed.
All 15 payload files verified, `target/` absent, game hashes unchanged.

**2026-12-17 — [Mac cache pruning](waves/FLMAC-PRUNE.md).**
`pwsh -NoProfile -File scripts/build/prune.ps1 -WhatIf` previews the
shared 5 GiB / 14-day policy. Remove `-WhatIf` to apply. Native Mac
fixtures passed; Windows packaging remains a separate command.

**2026-12-17 — [Studio artifact closeout](waves/FLMAC-RETIRE.md).**
One `macos` checkout. First Light lift in `games/FirstLight/`, native
Mac distribution in `dist/psxrs/`, patched driver in `build/moltenvk/`.
Earlier worktree and raw trace paths are historical. The remaining
5.003 ms/flip setup overlap was distributed across 181 pixel IDs;
no single family met the 2 ms screen. See [driver timing](waves/FLMAC-DRIVER-SPLIT.md)
for the separate committed-gap results. No active run.

Current status: `macos` tip `a59e9a20`, R18 integrated at `73bd6973`. Only
`/Users/chris/Projects/psxrs` remains as a worktree. M7 is **in progress**.
The packed CPU-FP image was rebuilt and routed: pier 6.269 fps, median 160 ms,
pink hair and sun wash still present (`docs/waves/R18-FL-CPU-FP.md`). An
uncommitted lane-defer host was device-tested and routed; it did not cut the
wave-settle count, and its 3 fps window shared the machine with another game
at about 500% CPU. Graphics research excluded the lighting dispatch and the
presenter; the pink pass is still unnamed. Second Son is deferred. No GPU or
heavy-build allocation is active. Resume: `docs/20-MACOS-HANDOFF.md`. docs/18
is the audited roadmap; docs/19 is the previous wrap. This file tracks the waves
of `docs/13-MACOS-PORT-PLAN.md`; the Windows waves stay in `docs/05-LEDGER.md`. The rules for the
Mac are in docs/00 (§4, §5, §7) and `AGENTS.md`, not here; GPU/window grants are recorded under
"In flight". One row per wave/track; every `reference-matched` value a wave introduces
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
| D-M6 | (revised by M7, lead, 2026-12-08) **MoltenVK is the default Vulkan driver; KosmicKrisp is the supported fallback**, not second-class; one driver per run. Evidence: KosmicKrisp's Metal compiler dies on the wave model's largest compute module (`47a670fd`, 111,573 words: -1000012000 after ~66–75 s, `XPC_ERROR_CONNECTION_INTERRUPTED`); MoltenVK builds it in ~4–4.7 s and runs both titles to their named stops (docs/13 §0.3, `docs/waves/M7.md` §12). Was: KosmicKrisp default, MoltenVK fallback. |
| D-M15 | macOS waves merge into `macos`; `macos` merges into `gameplay-60fps` when work is complete, the Phase-3 exit is met and Windows CI is green. |
| D-M14 | (owner, 2026-12-08; was Q-M14) Lane B is in scope on the Mac, as the goal (docs/13 §0) states; B-1…B-4 need only B-0 passing. |
| D-M16 | (owner, 2026-12-08; was Q-M16 part 1) Berkeley SoftFloat 3e may be vendored as a test-only x87 reference, credited in `LICENSES/`, never linked into a lifted image. A permission, not an obligation: vendored only if M5c's census finds x87 forms on the titles' code. |
| D-M16b | (owner, 2026-12-08; was Q-M16 part 2) psxrs never uses Rosetta 2: not as a runtime backend, not as a test executor. Removed as an option from docs/13. |
| D-M5 | (owner, 2026-12-08; was Q-M5) macOS minimum 14.4 (`os_sync_wait_on_address`). `MACOSX_DEPLOYMENT_TARGET = "14.4"` in `.cargo/config.toml` and `launcher/.cargo/config.toml`; `-mmacosx-version-min=14.4` in the lift's macOS arm64 `FLAGS` (`constants/compile.rs` `MACOS_VERSION_MIN`). Verified `minos 14.4` on `psxrs-build` and First Light's `lift-image.dylib` (branch `floor`). |
| D-MT | (owner, 2026-12-08) The goal is working games: a test stays only if it catches a bug a running game would not pinpoint, or protects something that works from silently breaking. Filler is cut or folded into the phase's visual exit. Audit: docs/13 §5.4. |

## Historical wave record

Rows retain incremental evidence and statements from their original checkpoints;
later notes can supersede earlier claims within a row. In particular, early
“correct pictures” and Second Son loader-stop claims are not current conclusions.
Use the current status above and docs/20 for present graphics/progression state.

Status is against the rev-4 acceptance gate in §5.3. `done` = merged and its gate met; `partial` =
merged but a rev-4 gate item is missing (see the last column); `needs-X` = not started, waiting on
the §5.3 "Needs".

| Wave | Phase | Status | Decisions | Report / evidence | `reference-matched` / missing |
|---|---|---|---|---|---|
| M0 | 1 | done (merged `2c38ef63`) | — | workspace check/clippy/fmt/test green on arm64; macOS CI job added (`.github/workflows/ci.yml:44-57`) | counters: `mach_absolute_time`/`mach_timebase_info`; `getrusage`+`CLOCK_THREAD_CPUTIME_ID` |
| M3 | 1 | done (merged `cd726530`) | — | `docs/waves/M3.md`; window + socket + per-driver device tests verified; `data_dir` fix (`c8cab140`) | portability enumeration, integrated-device fallback, `VK_KHR_portability_subset` |
| M1a | 2 | done (merged `2c38ef63` + `26fc2f33`) | D-M15 | `docs/waves/M1a.md`; `arm64_compile.rs` + `generated_c` + `mac_reference.rs` green; `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` (`c_remaining.rs:47-56`), segment guard (`:57-64`), `lx_cas16` CASP (`c_header.rs:148-162`), ABI 2 (`c_runtime.rs:10`); sanitizer-clean `idiv` (`integer.rs`) | segment CS=0x33 / DS·ES·SS=0x2b (Q-M7 settled, M5b); `lx_cas16` atomic + unaligned stop; x87 16-byte staging; `cmpxchg16b` spec rows=6 lost-updates=0; families under UBSan reports=0 |
| M2 | 2 | done (merged `1079f5ab`) | D-M15; M2-01 (AvPlayer decodes via `AVAssetReaderTrackOutput` `outputSettings` — the same VideoToolbox decoder; a literal `VTDecompressionSession` is reserved for Videodec, raw H.264/no container) | `docs/waves/M2.md`; `cargo test -p os` 522/0, clippy/fmt/style clean | `arc4random_buf`; `statfs` `f_bavail`×`f_bsize`; `tm_gmtoff`/`tm_isdst`; BSD `sockaddr_in` 16/`sockaddr_in6` 28; `POLL*`; ASBD `'lpcm'`; `kCVPixelFormatType_420YpCbCr8BiPlanarFullRange` `'420f'`; `'avc1'`/`'aac '` |
| M5a | 2 | done (merged `f93b0bcb`) | D-M15 | `docs/waves/M5a.md`; doctor exit 0; build First Light `@result ok` (46786 fns); `lift-image.dylib` Mach-O arm64, adhoc linker-signed | Apple clang via `xcrun`; `-ffp-contract=off`; `MH_DYLIB` no fixed base; folder-patch layering (§6.3) |
| M5b | 2 | done (merged `179a47c2`; lead re-ran fmt, clippy `-D warnings`, the four `lift_*` and style on the merge) | D-M16 recorded; Q-M7 settled | `docs/waves/M5b.md` §5–§7. `play` stops by name: `lift guest stopped at Unimplemented libSceDiscMap:fJgP+wqifno` (frame 0, GPU not initialized). `cargo test -p cli` unit 106/0, the four `lift_*` 1/0 each, style 2/0; clippy `-D warnings`/fmt clean; Windows target type-checks | `lx_tsc` = `mach_absolute_time` (24 MHz, as `os::tsc_frequency`); `lx_tsc_aux` 0; `lx_cpuid` table of leaves 0/1/0x80000000/0x80000006, AMD family 16h (`reference-matched`), unknown leaf halts class 12; macOS local data `~/Library/Application Support/psxrs` |
| M5c | 2 | **done** (merged `2c0d913e`) | D-M16 (permission), D-MT | `docs/waves/M5c.md`. Census both titles: 96 x87 forms/title (~5180 insns), 6 `cmpxchg16b` sites, Ajm 4 + Videodec 6 NIDs, CPUID leaves 0/1/`0x80000000`/`0x80000006` (match M5b's table → M5b confirmed complete). x87 80-bit software path (`c_f80*.rs`, `c_x87_soft*.rs`; `c_x87*` behind `LX_NATIVE_X86`). `PSXRS_LIFT_PROBE=1 … --test mac_reference` → `x87=extF80-cases-5000000-wrong-0`; translator tests/clippy/fmt/style green; lead re-ran them | SoftFloat 3e `extF80` vendored test-only (D-M16), provenance in `LICENSES/SoftFloat-3e.txt`; ABI 2→3; no transcendentals in the census |
| M6 | 2 | **done** (merged `25f40023`) — First Light to its first frame | D-MT | `docs/waves/M6.md`. `bringup` First Light 128→56, Second Son 112→42. Gate: `play games/FirstLight/FirstLight_data` reaches hundreds of flips (frame 371 observed) and a non-clear capture — 1920×1080 PNGs with 582–109 540 distinct sampled colours at frames 33–304, taken over the control socket, then `quit` and the PID gone (lead re-ran the run and re-decoded the PNGs). Boot fixes: `/app0` folder patch layering (`build/…/app0.rs`), 32-bit `idiv` sign-extension (`translator/integer.rs`), indirect size bits 0-19 + GDS + `RELEASE_MEM` (`gpu` executor), gfx7 1D/1D-array `image_shape` (`shader`), and the boot-path HLE (Net/NetCtl/Http/Ajm/AudioOut/adaptive-mutex EDEADLK/Videodec+VideoToolbox) | `reference-matched` per `docs/waves/M6.md` §7.1 (shadPS4 file:line). Frames plateau ~400 and the run then ends (compute ring refuses type-1 packet `0x68756000`, side finding #9); 4 of the 6 listed GnmDriver entries were not reached; the frame is the title's own, not the clear colour. The pre-existing flaky `test_run` test (side finding #10) is unrelated |
| floor | — | done (merged `4809e817`): D-M5 floor, D-M16b, M5c census-gated, D-MT audit and filler-test deletion | D-M5, D-M16b, D-MT | `minos 14.4` on rebuilt `psxrs-build` and First Light `lift-image.dylib` (was 11.0 / 27.2) | docs/13 §0.3, §5.4 |
| M4 | 3 | done (merged `6e48885d`) | D-M15; M4-01 (adapter in `input`, not `front`); M4-02 (IOHID wins for Sony 0x054c, GameController else) | `docs/waves/M4.md`; `cargo test -p input` 26 pass, `-p front` pass; clippy/fmt/check clean | Apple HIToolbox virtual-key table; GC A/B/X/Y → PS positions; float→byte stick/trigger scaling |
| ML | 3 | done (merged `2273c19f`) | D-M2; Q-M1 resolved (macOS drops the `psxrs/` level and builds to `games/<name>`, `launcher/src/model/build_layout.rs`) | `docs/waves/ML.md`; `cd launcher && cargo test --locked` 69/0, clippy/fmt clean; real smoke-build First Light `@result ok`; 4 dump folders byte-unchanged | `.app` layout (Info.plist + 3 `../../../<name>` symlinks); `proc_pidpath` vs `current_exe`; `PSXRS_IMAGE`=`lift-image.dylib` |
| M7 | 3 | **in progress** (resumed 2026-12-08; merged increments `dedf866b`, `1e7d4ce2`, `06db1fd8`, `7ab6a73f`, `67c471bf`, `7933ae96`, `1bfe3a54`, `00286fa0`, `8e92bf15`, `3c119e30`); **gameplay (docs/11 §1) not reached** | D-MT, D-M6 revised | `docs/waves/M7.md` §12–24. Both titles render correct pictures. First Light plays the intro cinematic and reaches the main menu at ~5 fps; Second Son still stops in the loader. Remaining, in order: (1) ~~First Light's Metal hang~~ **fixed on `m7d`** (§26: `NoContraction` became `optnone` helper calls in MSL, 330–390 ms per lit draw; D5 contraction in pixel programs -> 15 ms; five consecutive 187–200 s soaks with no device loss; with D4 buffer bounds, guarded reads, D6 early depth). (2) First Light speed: title frames 510 -> 292 ms on `m7d` (texel cache, kept sampled images, ranged texture-read forgets, §26.5); past the title to the story level with no refusal (compute ring read pointer, half floats, UBNORM, dual-source blend, least level; §26.7), level ~1,000 -> ~650 ms a frame (arm64 FP lane, kept guest sections); tens of ms not reached. (3) Second Son's class-5 halt is the concurrent hash-map rehash building a `2<<40`-tagged GPU-visible table over committed heap; the allocator/map/VirtualQuery/tag semantics and `Cpu.gfx_resolve` are merged (`m7c`, `3c119e30`) with unit tests, but **in-game validation is owed** and direct-memory *physical sharing* (two maps of one range) is unimplemented. **On `m7e` (§27):** draw buffers bound from live guest memory (level 685 -> 529 ms a frame); Second Son's `0xc000000` SIGBUS was the main thread entered 8 bytes off the console's stack alignment (reference-matched shadPS4 `exec.cpp:71-80`), fixed in both runners; it now reaches the title and the intro crawl (~410 ms a frame). Wave dispatches put off and sent together, labels and DMA copies made by the queue (reference-matched shadPS4 `pm4_cmds.h:768-808`, `liverpool.cpp:728-736,784-790`): First Light level 536–578 -> 486–490 ms; its black picture is the game's own held fade quad (§27.3). **On `m7f` (§28):** the play tests pass on macOS (`47204ffa`); the write watch by page protection (16 KiB pages armed `PROT_READ`, first write faults and disarms; device writes told: wave-model page log, queued labels/copies, stored draw buffers; imports serialised with arming): `PSXRS_WATCH_CHECK` 0 disagreements, level texture reads 24.5 GB -> 0.7 MB a 10 s, level frame 485.9 -> 437.8 ms. Then (§28.3–28.6): a fetch past a V#'s records reads a zero-padded copy (MoltenVK has no `robustBufferAccess2`; reference-matched PS4Recomp), memory waits met in queue order (reference-matched shadPS4 `liverpool.cpp:728-759,848-864`), a draw's LDS slot a whole wave away is the lane's own, occlusion pixel-pipe events as shadPS4 does them: **First Light reaches its first controllable scene** (run `oc1`, ~375 s: the pier, minimap, "use right stick" prompt) at 459 ms a frame. §28.7: one render pass for draws that share their attachments, pier 459 -> 379 ms. §28.8: a buffer's end sends instead of finishing and put-off end-of-pipe writes land later, raising their interrupts as they land: 374 ms, same pictures; the host's wrapper now forwards that send (it had hidden it: 45% of the command thread was the drain). §28.9: **First Light is controlled at the pier with the pad and the keyboard** (`key` control command through the AppKit key path; LUp and W each walk Delsin to the booth, the right stick clears the flashlight prompt), at 345-560 ms a frame; the frame rate is what is left of First Light's gate. §29.1 (the 00:26 machine freeze, 11,042 `preparedBytes != requiredBytes` faults at ~10 GB required): the GPU now reaches only GPU-mapped memory (reference-matched shadPS4 `vm_map.h:150-153` `IsGpuMapping`), draws and the wave model share one import per 256 MiB cell, and MoltenVK's Metal argument buffers are off (**host choice**, `VK_EXT_layer_settings`); `res7` (First Light 505 s) and `res9` (Second Son 594 s) had 0 fault lines, at most +5.83/+4.79 GB system wired, 6.66 GB imported, and the same captures. §29.3: the wave model keeps each half's SGPRs in workgroup memory, so the hot lighting kernel `a2fcc356` runs at 512 threads a group, not 384 (title: 30 ms a dispatch, not 56-59; frame 151-155 ms, not 169-184). (4) Then controlled movement at ~60 fps with pad + keyboard and the macOS `play.py` gameplay report. Landed this wave: the 64-lane wave model (D1/D2), MoltenVK default (D-M6 revised), GNM writers, colour order, stencil, gather4_lz, own-depth reads, wave-model images incl. integer texels/shapes/`_o`, gfx7 MRT, draw storage images/GDS/buffer stores, draw LDS (Private + same-subgroup shuffle), software binary64 over `u64` (the GPU has no `shaderFloat64`), null T#, 1024-thread groups, quad lists, SetBase/indirect draws, sub-dword typed loads, surface level views, GDS-delta page table, and the macOS `play.py` lift lane. `cargo test --workspace` green; clippy/fmt clean |
| M1b | backlog | not started (gated outside this repo: osxrs R1, Q-M12) | | | `generated_c` goldens byte-identical; `cargo test -p translator` unchanged |
| B-0 | Lane B | **done** (merged `a65b8dd9`) | D-MT (no `otool -tv`); D-M14 | `docs/waves/B-0.md`; `PSXRS_LIFT_PROBE=1 cargo test -p relinker --test arm64_probe` → `cases=6 rounds=2000 mismatches=0`, 0 sanitizer reports; `cargo test -p relinker` 12 groups green; clippy/fmt clean. Lead re-ran the gates and a negative control (`S=0` → 2712 mismatches, so the falsifier is real) | 5 shapes add/load/store/je/call/ret compared against Lane A's lifted C on the same Mac; `add`→`adds` (S=1). Superseded `recordings.rs` deleted. Known gaps: `AF`/`PF` not in NZCV; `rsp` and `call` memory not compared (all B-1 items) |
| B-1…B-4 | Lane B | ready: B-0 passed (in scope, D-M14) | | | B-1 Mach-O writer + arm64 ISel; B-2 arm64 host runtime; B-3 HLE + one title; B-4 `--backend native\|both` |

## Open questions and issues

### Open questions (docs/13 §9, as revised)

None are hardware blockers on rev 4: every value is plan-defined or a Mac-only reference, and no
step needs a Windows machine, run or recording.

| Id | Question | Status / blocking |
|---|---|---|
| Q-M1 | Does the launcher's `psxrs/` level stay under `games/`? | **resolved by ML** (`2273c19f`): on macOS the launcher builds to `<Build location or games/>/<name>`, no `psxrs/` level |
| Q-M2 | Packaging (bare Mach-O vs `.app`) | **resolved §0.3 = D-M2** |
| Q-M3 | Vulkan extensions/guest-memory behaviour | **answered §0.2** (extensions advertised); behaviour stays open (M3/M5b measure) — non-blocking |
| Q-M4 | Does the harness socket-transport change belong to this port? | `play_control.py` done (it opens the Unix socket on the Mac, M3); the rest of `play.py`'s Mac lane is open, non-blocking |
| Q-M5 | macOS/Xcode floor (proposal macOS 14.4) | **decided: 14.4 (D-M5, owner 2026-12-08)**. Before: `psxrs-build` `minos 11.0`, `lift-image.dylib` `minos 27.2` (clang's SDK default); after (branch `floor`): both `minos 14.4` |
| Q-M6 | Which Vulkan driver defaults | **resolved §0.3 = D-M6** |
| Q-M7 | Segment-selector values (Windows parity 0x33/0x2b vs inferred console 0x43/0x3b) | **settled (M5b, docs/04 §6: the plan answers it)** — §2.2 item 2's rule (Windows parity, `reference-matched`, change only on console evidence) stands; First Light's 15 selector reads only store CS/SS/ES into saved contexts, and a segment load traps by name. Reopen on console evidence |
| Q-M8 | Where a folder source's `psxrs.ini`/`run.log` go, and the two stray files in `CUSA00223/` | **destination resolved by M3** (sibling `.host`, `c8cab140`, `M3.md`); M5b's `play` runs wrote only `FirstLight_data.host` (dump listing equal before/after). Left for the owner: delete `CUSA00223/psxrs.ini` (48 B) and `run.log` (78 B), from 2026-11-29, before the fix — agents never write into a dump |
| Q-M9 | Self-hosted runner on the owner's Mac, or manual GPU grants? | open; non-blocking |
| Q-M10 | TSC rate (24 MHz counter vs console-like) | open; non-blocking |
| Q-M11 | Sibling `DLC/` folders in scope? | open; non-blocking (out of scope by default) |
| Q-M12 | Cross-repo `isa-core` dependency (M1b) | open; gates M1b |
| Q-M13 | Fullscreen chord (F11 only vs Ctrl+Cmd+F) | open; non-blocking |
| Q-M14 | Is Lane B wanted at all once Lane A reaches M7? | **decided: in scope (D-M14, owner 2026-12-08)**; the goal (docs/13 §0) already covered both lanes, so it gates nothing |
| Q-M15 | Branch flow (`macos` → `gameplay-60fps` → `main`) | **resolved §0.3 = D-M15** |
| Q-M16 | (1) May SoftFloat 3e be vendored as a test-only x87 reference? (2) Optional Rosetta 2 as a test-only x86 executor | **(1) decided: permitted (D-M16), vendored only if the census finds x87 forms; (2) decided: Rosetta is not used (D-M16b)** (owner 2026-12-08) |

### Issues found in this audit (code vs the rev-4 plan)

1. **M1a `mac_reference` test does not exist.** ~~Rev-4 gate `docs/13:1018-1022` closes with
   `PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference`~~ **RESOLVED** — merged
   `26fc2f33` adds `crates/translator/tests/mac_reference.rs` (plan values, `cmpxchg16b` table +
   contention, families under `-fsanitize=undefined`), and the sanitizer caught + fixed an `idiv`
   left-shift-of-negative UB in `integer.rs`.
2. **RESOLVED** by B-0 (merged `a65b8dd9`: re-referenced on Lane A's lifted C, `recordings.rs`
   deleted). The finding was: **B-0's reference is the superseded Windows-recordings gate.** `crates/relinker/src/arm64/recordings.rs`
   reads a `native_recordings.tsv` and refuses by name without a Windows recorder
   (`recordings.rs:17-19`; `arm64_probe.rs:78-89`), citing "the executed native x86 result". Rev 4
   removed every Windows dependency and re-based B-0 on Lane A's lifted C run on the same Mac
   (`docs/13:1191-1194,1206-1215`). The arm64 lowering, the Mach-O run and `otool -tv` exist and are
   correct; the comparison reference (and its zero-sanitizer left side) is what is superseded.
   Severity: high for Lane B's falsifier, off the M7 critical path.
3. **The ledger's own M1a row still names the pre-rev-4 `--test replay` gate** (Windows
   recordings), which this revision replaces with `mac_reference`. Corrected above.
4. ~~**No `launcher-macos` CI job**~~ **RESOLVED** — the `launcher-macos` job now exists
   (`.github/workflows/ci.yml:61`, the same three gates as the Windows launcher job). It landed with
   the ML merge; ML is `done` (`2273c19f`).
5. **Q-M8 is not blocking** as the old "Open questions" section implied: M3's `data_dir` fix
   (`c8cab140`, `M3.md` §Decisions) already moved folder-source data to a sibling `.host`. Only the
   two stray files in `CUSA00223/` still await the owner.

### Side findings from the waves

6. **The C lift does not carry a callee's flags back to the caller.** (B-0 wave, 2026-12-08; suspected
   from code, `translator/src/emit_flow.rs:88-101` `call_state`.) The emitted caller re-materialises
   `c->rflags` from its own lazy `F` at the call (the comment calls this deliberate under the ABI), so
   a guest that reads the flags *after* a call could see the caller's stale values instead of the
   callee's. B-0 proves the `bl` control transfer by testing `call` with a bare-`ret` callee. Lane A
   (`translator`), off the M5b/M6 critical path; triage with the owner.
7. **RESOLVED** by M6 (`25f40023`). The finding was: **a missing engine-registry registration, not a
   zeroed segment.** The "segment-2 read-only data is 0" lead was a segment-mapping arithmetic error
   (`[0x140e97208]` is inside `PT_SCE_RELRO` and holds a valid relocated pointer). The real stop was
   the engine resolver `f_1404eaab0` (`main-after-runtime-init`) missing two of its 44 registry keys:
   the build layered the **patch's eboot** over the base (docs/13 §6.3), so the engine looked up 44
   keys, while `/app0` served the **base folder alone** (42 keys). `app0::root` now serves a folder
   source's layers uppermost first (`[patch, base]`), as a package source already did; the run then
   continued to a frame.
8. **RESOLVED** by M6 (`0223f5af`). The finding was: **the macOS `lift_child_end` test is flaky.**
   `crates/build/tests/lift_child_end.rs::lift_run_and_its_guest_end_together` failed ~1 run in 4 —
   the guest's `guest-alive` count was written with `fopen(path,"w")` (truncate before flush), so a
   guest ending in that window left a zero-byte file. The guest now writes `guest-alive.new` and
   `rename()`s it over the path (atomic), and holds `guest-started` until the first count lands;
   0/35 failures after.
9. **RESOLVED** by M7 (`dedf866b`). The finding was: **First Light's frames plateau ~400 and the
   run then ends** — a compute ring refused `header 0x68756000 is a type 1 packet` and the executor
   left it out. M7's pm4 work (a zero header is one word, not a two-word type-0 register write; and
   the GNM type-0 header is one word) parses the ACB to its end. The run now advances past that into
   first-frame gfx7 compute dispatch; the current stop is inside a compute shader, not the pm4 parser.
10. **RESOLVED** by M7 (`dedf866b`). The finding was: **the macOS `test_run` unit test is flaky under
    parallel runs.** The marker lock is now retried briefly (`words::LOCK_TRIES`) before `IN_USE`
    (`crates/front/src/services/test_run.rs:152-162`), because an `flock` lock is inherited by a
    forked child of a concurrent run until it execs. The retry clears the race.
11. **RESOLVED** by M7 increment 1 (`m7`, docs/waves/M7.md §12): gfx7 compute now runs as a real
    64-lane wave (D1/D2), and both stops below pass in real runs. The finding was:
    **gfx7's 64-lane wave vs the device's 32-lane subgroup — the remaining M7 architectural gap.**
    (M7 wave, 2026-12-08; seen in runs.) gfx7 compute waves are 64 lanes; Metal/`robustBufferAccess2`
    subgroups are 32, so a full-wave read (`v_readfirstlane_b32`, a VCC mask word) must cross two
    subgroups. That is done where a value is wave-uniform or where the code reconverges
    (`lanes_together`); the two unresolved stops are the cases inside **divergent control flow**
    (First Light's same-address store whose exec is split from its guard; Second Son's shared-memory
    read of another lane in a loop that turns more often in some threads). This is the shape the next
    M7 session must solve — a wave model, not another translator rule.

12. **First Light's intermittent Metal hang in the intro (open).** (M7, 2026-12-09; seen in runs.)
    `VK_TIMEOUT` / `Lost VkDevice` at 25–330 s in guest buffer 23, in two intro draws:
    `c8e247c8`/`74895c1d` (37,191 indices) then `22fc5784`/`dd80372e`, both drawing into colour
    `0x8fd9d0000` while attaching and sampling depth `0x86b218000`. Leaving out the first pair avoids
    the hang for 219 s. Ruled out by experiment: batching, run-ahead (one draw per submission), sampled
    target copies, the presenter, and barriers/atomics/stores in the shaders. `MTL_DEBUG_LAYER=1`
    reports no API misuse. Next: index-range bisect (harness on `m7b-bisect-wip`) and a wild
    vertex/index fetch. The intro decode also runs at ~1 fps (`bound` 105–138 ms + device ~57 ms per
    dispatch, ten a frame).
13. **Direct-memory physical sharing is not implemented (open, Second Son).** (M7 `m7c`, 2026-12-09;
    from source.) `sceKernelMapDirectMemory` calls that map the same physical range still get
    independent host pages; the console shares one `VmObject` (shadPS4 `kernel/dmem_map.cpp:238-276`).
    The observed hash-map store is one mapping, so this is not the current halt's cause, but a title
    that remaps a physical range would see zeros. Implement before claiming direct-memory parity.
14. **A running game pinned a core; GPU pressure did not starve the display (host load).**
    (side lane `host-load`, 2026-12-09; measured, docs/waves/M7.md "Host load".) First Light's
    main guest thread spun on `rdtsc` in its timed waits (`f_14060bb40`) at 100% for the whole
    run. `32f75944`: the macOS runner's `lx_tsc` naps 20 µs after 128 quick reads at one site
    (**host choice**, not `reference-matched`: the console spins); title runs went from 99% to
    26% on that thread and 161% to 79% for the process, frame median 247 ms either way. Queue
    global priority LOW, one submission in flight and 4-draw command buffers left a compositor
    stand-in's GPU latency unchanged (p99 ~1.5 ms at 84% GPU) and were not kept. Later in a long
    route run the stand-in's p99 rose to 11 ms (0.3% of its frames over 16.7 ms); the options are
    untried there (open: the level is past a 120 s run). GPU resets (`recoveryCount`) freeze the
    display; a hanging run is the other stutter suspect. m7f: past the title that nap never
    fired (the loading's waits are 16-63 reads, re-entered every 0.7-1.3 µs; the thread was back
    at 95%). It now counts reads at the thread's two latest sites within 2 µs of the site's last
    read and naps after 32: `lift-run` 18% / 11% / 2% on First Light's title, loading and level,
    9-13% on Second Son through the tutorial, pacing unchanged (M7.md, Host load).

### Existing tests the D-MT audit flagged as filler (owner, 2026-12-08: deleted)

| Test | Why it looks like filler |
|---|---|
| `os` `disk_macos::free_bytes_reports_a_positive_number` | restates `statfs` |
| `os` `local_time_macos::host_zone_matches_localtime_r` | compares `localtime_r` with itself |
| `os` `local_time_macos::offset_is_within_a_day_of_utc` | any real zone passes; catches only a stub zero, which `host_zone` already refuses |
| `os` `random_macos::fill_writes_every_byte` | restates `arc4random_buf` |
| `os` `tests/audio_macos.rs` `the_device_query_reports_a_boolean` | asserts nothing |
| `os` `tests/audio_macos.rs` `the_pcm_format_matches_the_reference` | restates the ASBD constants; a wrong format is heard |
| `translator` `tests/mac_reference.rs` `the_emitted_fixes_hold_the_plan_values` | duplicates the `generated_c` goldens and `arm64_compile` (an x86 intrinsic left in fails the arm64 compile) |
| `translator` `tests/data/mac_reference.c` the selector part of `plan=selectors-0x33-0x2b-…` and the `nan=canonical-quiet-sign-kept` line | restate a fixed constant and pin a known deviation; the clock part of the `plan=` line stays |
| `input` `tests/macos_sources.rs` `sources_start_and_poll_without_error` | with no pad attached it asserts nothing is reported |
| `launcher` `services/app_bundle.rs` `bundle_id_lowers_and_dashes_the_name` | restates a string transform |

## In flight

**City Options closed — no further attempts.** 38966 exited 1 at an incorrect
Map-only supervisor gate; 39006 exited 0 after socket quit, G40 passed. 048
shows Options directly, Save Game highlighted, L2 Challenges. Both direct
Options and Map → L2 Options are legitimate. No selection or new files;
walking master retained. All save allocations below closed. See
[lead handoff](waves/FLMAC-LEAD-HANDOFF.md) for both paths and evidence.

**City menu probe closed**: 38736 deliberately stopped (1) at Map, 38752
socket quit 0, G40 true. 052 showed L2 Options, Cross Place Waypoint.
No selection, autosave or mount. Cache restored.

**City Options verification**: one M2 Ultra lift under same exact City New
command, with fresh `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/city-options-ce592417-01/game`.
Same agent owns supervisor and player, 720 s + 60 s cleanup. Same lock,
load, cache clone/restore, safety, PID and G40 checks. At confirmed Evade
the Police → Map with L2 Options label, tap `L2~0.20` once, verify release
and inspect. Only select visibly enabled Save Game then explicit New under
all original gates. Preserve native payload privately only after successful
unmount and clean exit. No retry, reload or changes to the walking master.

**Escape probe closed**: supervisor 38490/player 38512 exited 0, G40 true.
Evade the Police +260.81 s; no autosave, `d035597d` unchanged. See
[lead handoff](waves/FLMAC-LEAD-HANDOFF.md) for steering and boundaries.

**City New only**: one M2 Ultra lift, same agent, 720 s + 60 s cleanup,
single supervisor and player. Exact New command in FLMAC-SAVE-CHOICE.md
with a fresh outside-Git `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/city-ce592417-01/game`,
no seed or existing root. Same warm cache clone, lock, observer, safety and
restoration rules. Reach confirmed Evade the Police and only then inspect
Options. Require absent savedata, visible Save Game, released opener, neutral
pad, stable ready generation and sole New Save option. One fresh Cross for
New. Stop on ambiguity, existing slots, refusal or overwrite risk. No retries
or reload. Preserve any native payload after clean close and G40, separately
from the walking master. Record PIDs, hashes, route and first blocker.

**FLMAC-SAVE Continue closed**: 38205/38227 exit 0, G40 true. One earlier
preflight exited before launch due to wrong expected inode; supervisor restarted
outside its limit, one player only. Source, master and copy hash unchanged.
Continue bypassed long movie, repeated flashlight and booth; Circle by 135.02 s.

**FLMAC-SAVE later checkpoint probe**: one unmeasured M2 Ultra lift, same
agent, 720 s + 60 s cleanup, one supervisor and player. Exact copy and launch
from FLMAC-SAVE-CHOICE.md restore section with fresh run name
`escape-ce592417-01` instead of `restore-ce592417-01` and additional
`PSXRS_LIFT_FRAMES="$RUN/frames.csv"`. Verify private seed and cache isolation
and restore original cache on exit. Continue only, follow visible objectives
through booth and Escape Docks, observe native autosaves on disposable copy.
No manual save, overwrite, delete, relaunch or retry. Preserve changed payload
privately after confirmed unmount and clean shutdown, no restore yet. Same
observer deadlines, safety stops, PID and G40 checks. No other allocation.

**2026-12-13 — Mac → Windows checkpoint transfer verified.** Owner requested
SMB transfer to `smb://192.168.0.9/D/Projects/FL60-local/incoming-d035597d/`.
Copied only the test marker and three files under the `infamousssUser0` slot,
preserving relative paths. Mac source and SMB readback both matched
`d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
Windows lead independently confirmed the drop and a disposable copy. The
temporary mount was released. No save data in Git. Transfer integrity does
not establish where the title resumes; see the lead handoff for restore status.

**Start here — [Mac lead handoff](waves/FLMAC-LEAD-HANDOFF.md)**, 2026-12-13.
Post-audit queue/fence fixes integrated; restart census isolated `f69a66a3`,
save choice implementation `ce592417`, cancellation verified `34a7961b`.
New Save closed: 37630/37642 exited 0, G40 true, 69 calls without faults.
Mount2 → SaveIcon → SetParam → Umount succeeded; `infamousssUser0/dis.dat`
131072 bytes plus icon and SFO. Private master `FLMAC-SAVE-local/new-ce592417-01/snapshot`
outside Git. Marker plus save tree SHA-256
`d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
See linked handoff for exact path, fingerprint recipe and commands.

**Restore probe only**, Studio implementer `ses_d8f89f2e4ffe69i3GOTVI4Ijq0`.
One new unmeasured M2 Ultra lift process, 720 s + 60 s cleanup; same supervisor,
lock, cache clone, stop conditions and launch block as New. Use handoff's
disposable copy `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/restore-ce592417-01/game`.
No owner data, original launch, overwrite, new slot, retry or metadata forgery.
Check actual load, skipped content, first control and movement, socket quit,
G40, all PIDs gone and source/cache restored. Closed as recorded above.

**FLMAC-SAVE-CHOICE Back closed**: 37430/37442 exit 0, G40 true. Lead
verified captures 037/038, successful result and terminate, zero mounts.
Real presents 8822→8943; returned to Options without saving.

**New Save only**: one unmeasured M2 Ultra lift using the identical command
from FLMAC-SAVE-CHOICE.md “First proposed grant” and verified `c70827fe…`
host. Fresh private `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/new-ce592417-01/game`
outside Git, must not already exist. 720 s + 60 s cleanup, one supervisor
and owned player. Same lock, observer, load, PID, cache clone and restoration
rules as Back. After walk and Options verify visible New Save, absent savedata,
released opener, neutral pad and stable ready generation. One fresh Cross
for New only. No overwrite or other confirmation. Observe mount, payload,
unmount, clean quit and G40. Preserve stopped root and snapshot outside Git
after confirmed writes and clean close. No restore, retries or extra runs.

**FLMAC-CLOSE-PROGRESS live closed**: supervisor 49989 exit 0, harness
49993 exit 1 (14 restart warnings), player 49994 exit 0, G40 passed. No
stack trigger. 4777 rows; join pending on non-frame 54456 then successful,
detach confirmed, cache save confirmed by player log. Frame 6342 advanced.
No historical cause inferred. See [close report](waves/FLMAC-CLOSE-PROGRESS.md).

**FLMAC-CLOSE-PROGRESS release**: one lead CPU build, 600 s, no device:
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build`.
49924 exit 0, 20.02 s; load 6.36/7.49/5.74. Verified SHA-256
`7b56f21fe9be7ab6baa5fe46df65d2ed67c6797a30e147e268c4c9a82727887a`.

**Live allocation**: one M2 Ultra warm lift `flmac-close-progress`, exact
command and triggers in FLMAC-CLOSE-PROGRESS.md “Next proposal”. Same agent
owns supervisor, harness, verified player and at most one async 3 s sample
(8 s outer, after 10 s no progress or 5 s delayed close). 720 s + 60 s
cleanup, single control issuer. No Metal profiler, map or timing probes.
Stop on safety event, no relaunch. Verify original cache restoration, exits,
G40 and lock release. Record load, PIDs and limitations in the wave doc.

**FLMAC-CLOSE-PROGRESS CPU review closed**: lead repeated the five
commands below. 48360 and 48414 passed five each; 48420 passed 8476;
49498 fmt and 49518 workspace Clippy exited 0. No window or GPU run.
Preserve `11903517` SourceClose reporting during any future integration.

**FLMAC-CLOSE-PROGRESS**: isolated `5d872ec3`, same production base as
frame 6342. CPU-only attribution. Sequential 600 s gates; record actual
filters, PIDs and exits in `docs/waves/FLMAC-CLOSE-PROGRESS.md`.
No GPU, game, profiling or dump grants.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib close_progress
cargo test --locked -p cli --bin psxrs-build close_progress
cargo test --locked -p gpu -p cli
cargo fmt --all --check
cargo clippy --workspace --locked --all-targets -- -D warnings
```

**FLMAC-RESOURCES timed run stopped**: `4ab35b9f`, supervisor 44971 exit 1,
harness 44975 interrupted, player 44976 SIGABRT. All gone; seed restored.
6342 flips / 12794 submits for 219 status replies. Stall preceded capture
011, recorder window and profiler. Socket quit acknowledged, backend status
0, presentation close worker exceeded 20 s; no detach marker, G40 failed.
No trace or timed inference. No retry granted. Separate CPU diagnosis next.

**FLMAC-RESOURCES timed live**: preflight passed on both historical cuts;
13 debug, 15 release, 8267 GPU crate CPU tests passed. Same agent, exact
commands in FLMAC-RESOURCES.md “Proposed timed grant only” on `594e6225…`.
One M2 Ultra lift, 720 s + 60 s cleanup; supervisor, harness, player and
one conditional 8 s Metal/CPU attachment (180 s outer) only. Use validated
031 admission predicate and 342:24:240 map. Record PIDs/load, lock, G40,
misses and seed restoration. Stop on ambiguity, hang, loss, reset or freeze;
no retries. After exit serial exports 180 s each, offline analysis 120 s each.

**FLMAC-RESOURCES timed preparation**: same agent at `9d31140d`.
CPU only. First replay the attachment decision offline on R1 and counts
timestamps, including startup margin, map capacity and minimum usable
intervals. Separate mandatory work, sampled resources, descriptor updates
and empty control. Record PIDs and evidence in FLMAC-RESOURCES.md.
Sequential 600 s gates; no live trace, GPU or game grant.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib recorder_
cargo test --release --locked -p gpu --lib recorder_ -- --nocapture --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-RESOURCES counts closed**: supervisor 42495 exit 0, harness 42499
exit 1 (14 warnings + recovered intro capture), player 42500 exit 0, G40 true.
All gone, no lock. Lead independently counted 98,851 all-eight matches,
4,443 partial and 860 seeds. Capture 031 arrived after the profiler cutoff;
no trace acquired. 7.989 ms/flip overlaps same-batch queued work only.
Strict GPU-gap overlap, running CPU time and recoverable cost unknown.

**FLMAC-RESOURCES live counts**: CPU gates closed, 8207 passed, 43 ignored.
Approved exact commands and safety conditions in FLMAC-RESOURCES.md
“Proposed single counts diagnostic”, release `703a8b64…`. Same agent,
one M2 Ultra lift run 720 s + 60 s cleanup. Supervisor, harness, player and
one 6 s attached trace (180 s outer), no other launches. Restore original
cache on exit. Record PIDs, load, G40 and warnings. Stop on safety event;
no retry. After exit serial FLMAC-RECORDER-MAP exports (180 s each) and
read-only Python analysis (120 s per invocation).

**FLMAC-RESOURCES**: isolated from `b8ce3ccf`. Plan and read-only analysis
first. Mac owns recorder attribution; Windows owns Sources/Kept, watch,
submission and lifetime diagnostics. Separate recorder CPU preparation,
worker overlap and GPU waits. Plan reviewed; CPU-only counts-first diagnostics.
Same agent; 600 s each sequentially. Record PIDs in FLMAC-RESOURCES.md.
No GPU, game or profile grant.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib recorder_
cargo test --release --locked -p gpu --lib recorder_ -- --nocapture --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-SAVE-CHOICE cancellation only**: CPU gates closed, 9985 passed,
43 ignored. One M2 Ultra lift with `c70827fe…`, exact command and procedure
in FLMAC-SAVE-CHOICE.md “First proposed grant”. 720 s + 60 s cleanup;
supervisor/control issuer and player only. Fresh isolated outside-Git root,
cache-only clone and verified restoration. Confirm visible dialog, neutral
pad, current generation and real present counts. Back only; never choose
New. Stop on failure or safety event. Socket quit, G40, verify PIDs gone.
Record evidence and load in the wave doc. No retry, creation or reload.

**FLMAC-SAVE-CHOICE**: `flmac-save-dialog` at `2d6a1063`, one agent.
Observed empty LIST/SAVE only. CPU implementation, no live profile or game.
Windows owns Windows surface and harness. Sequential 600 s checks with
validator and no GPU opt-ins, focused regressions first; record PIDs,
bounds and outcomes in `docs/waves/FLMAC-SAVE-CHOICE.md`.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p os --lib save_dialog
cargo test --locked -p os -p front -p cli
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-SAVE-DIALOG mode confirmed**: 31265 exit 1 on expected refusal,
31278 exit 0, G40 passed. LIST/SAVE, zero entries, new item, default Back.
No payload. Shared `front::model::host` choice contract initially opts out.
Lead CPU `cargo check --locked -p front` (600 s), 31378 exit 0.

**FLMAC-SAVE-DIALOG mode probe**: CPU gates closed (7 focused, 560 OS
passed). Approve exact command and procedure at FLMAC-SAVE-DIALOG.md:146–167
on release `f36443d5…`. One M2 Ultra lift, 720 s + 60 s cleanup, agent
owns one supervisor/control issuer and player. Fresh private test root,
verified cache clone and restoration. Observe one visible Save Game choice
only. Record PIDs, load, request shape, named failure and G40. No relaunch.

**FLMAC-SAVE-DIALOG**: isolated from `37b62e25`. CPU-only ABI and mode
investigation, one Mac agent. No behavior, profile, front or harness edits.
Sequential 600 s gates, record PIDs in `docs/waves/FLMAC-SAVE-DIALOG.md`:

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p os --lib save_dialog
cargo test --locked -p os
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-SAVE E4b closed**: 29723 supervisor exit 1 on named guest stop,
29736 lift player exit 0, socket quit and G40 passed, cache restored.
At the post-walk Circle prompt, Options → Save Game led to a successful
dialog initialization then `sceSaveDataDialogOpen` refusal (`4tPhsP6FpDI`,
caller `0x140227e25`). Confirmed menu and trace independently. Seven searches,
zero mounts or save files. No restore candidate; see `docs/waves/FLMAC-SAVE.md`.

**FLMAC-SAVE E4b probe**: CPU gates closed (5 focused / 198 CLI passed).
One unmeasured M2 Ultra lift launch, 720 s + 60 s cleanup. Agent owns
player and single bounded supervisor/control issuer only. Use a new private
`ROOT=/Users/chris/Projects/FLMAC-SAVE-local/<unique>/game` outside Git.
Verify package and cache, preserve original via APFS cache-only clone under
exclusive lock, restore after exit. Follow FLMAC-SAVE.md post-walk procedure.
Record PIDs, load, control and capture evidence, G40, errors and relative
save fingerprints only. No owner profile, real-save override or reload.
Stop on hang, loss, reset or freeze; socket quit, verify PIDs gone, no relaunch.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

**FLMAC-SAVE** from `b2112135`, audit E4b. CPU-only Mac lift save and dialog
observation, Windows owns shared restore harness. Sequential 600 s gates;
record PIDs in `docs/waves/FLMAC-SAVE.md`. No game, profile or device grant.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p cli --bin psxrs-build save_trace
cargo test --locked -p cli
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-AUDIT — 2026-12-13.** Fresh independent audit from `macos` `aa71eb45`
in `/Users/chris/Projects/psxrs-flmac-audit`, branch `flmac-audit`. Auditor
owns `docs/waves/FLMAC-AUDIT.md`; lead owns this ledger and independent review.
Read-only evidence analysis including unmerged `7d258992`; no GPU, game,
heavy CPU or implementation grants. Review each ranked hypothesis against
source and run evidence, return gaps and re-review before assigning fixes.
Windows owns GPU lifetime/reset and `lent_memory_staged` CI triage.

First review returned: `docs/waves/FLMAC-AUDIT-REVIEW.md`. Coverage gaps,
overlong citations, queue-stop hazards and cache-load latency need revision.
No fixes granted pending re-review.

Pass 2 accepted for investigation: 20 ranked sets / 85 entries. See
`docs/waves/FLMAC-AUDIT-REVIEW.md` for lead dispositions and limitations.
Separate queue stop and stale fence CPU waves first. No live stall cause
assigned. Auditor allocation closed; no active device work.

**FLMAC-QUEUE Mac CPU gates closed.** Lead checked the queue, worker and
landing callers. Repeated the commands below, with full `cargo clippy
--all-targets -- -D warnings` for the last gate. Debug 18659 and release
18664 each passed 14, full GPU crate 18667 passed 7826 (device opt-ins off),
fmt 18875 and Clippy 18879 exited 0. Windows and CI pending. No game claim.

**FLMAC-QUEUE** from `aa71eb45`, independent audit `fce1c039` Q.1–3.
Mac wave owns CommandThread and queue only. Windows owns lender tests.
Sequential CPU gates, 600 s each, Mac validator exported, opt-ins unset.
Report PIDs and evidence in `docs/waves/FLMAC-QUEUE.md`. No GPU/game grant.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib command_thread -- --test-threads=1
cargo test --release --locked -p gpu --lib command_thread -- --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

**FLMAC-FENCE Mac CPU verification closed.** Lead reruns 21217 debug and
21224 release passed 24 each, 21226 full GPU crate 8142 passed, fmt 21436
and full `cargo clippy --all-targets -- -D warnings` 21440 exited 0.
Confirmed lazy proxy resolution under the generation guard and failure
precedence. Current wait timing now includes proxy assignment. No device
or historical stall conclusion; Windows verification pending.

**FLMAC-FENCE**: separate `macos` base `aa71eb45`, S.1 / Windows Z.
Same Studio implementer, CPU only. Sequential 600 s gates, record PIDs and
evidence in `docs/waves/FLMAC-FENCE.md`. No GPU, game or dump opt-ins.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib fence -- --test-threads=1
cargo test --release --locked -p gpu --lib fence -- --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

**FLMAC-LANE-PROOF closed**: observer 87321 exit 0, harness 87322 exit 1
(14 primitive restart warnings), player 87323 exit 0, G40 passed. All six
hashes recorded both shapes: 905 records, 12 preloaded acquisitions, 893
local reuses, no selected builds or refusals. Recording is not per-dispatch
completion evidence. Booth 14.459 FPS, burst 10.464 FPS; no causal gain claimed.

**FLMAC-LANE-PROOF warm lift**: CPU gates closed, 7300 passed, 41 ignored,
release `296334cc…`. One M2 Ultra lift run, same agent, harness, player and
bounded observer, 720 s + 60 s cleanup. Verify lock, PIDs, load, hash selection,
store and actual acquisitions, G40, close and exit. FLMAC-CAPTURE recovery
rules; stop on hang, device loss, reset or freeze, no relaunch.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lane-proof-warm \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1 \
  --env PSXRS_DIAG_LANE_PROOF=406fbf28,8607c0db,ae955b19,6148a7c6,c83407ff,deed60fb
```

**FLMAC-LANE-PROOF**: isolated `abbde785`, same agent, bounded opt-in
non-serializing lane outcome trace. CPU only, sequential 600 s each, PIDs
and evidence in FLMAC-SPECIALIZATION.md, GPU/dump opt-ins off:

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib compute_lane
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-RECORDER-MAP closed**: observer 6913, player 6915 and profiler 7026
exit 0; harness 6914 exit 1 solely on 14 restart warnings. G40 passed. 40
moving flips: 4.942 ms recurring render pass, 0.022 ms following copy and
18.501 ms of GPU gaps overlapping queued work. No speedup inferred.

**FLMAC-RECORDER-MAP live grant**: CPU gates closed (7805 passed, 43 ignored).
Approve the exact commands in FLMAC-RECORDER-MAP.md “Proposed diagnostic
grant only” on host `bad71813…`. One M2 Ultra `flmac-ramp` lift, 720 s + 60 s
cleanup, same agent owns harness, player, bounded observer, one 6 s attached
Metal + CPU trace (180 s outer), optional conditional 3 s sample (30 s outer).
Restore seed after exit; use FLMAC-CAPTURE safety limits, record load/PIDs and
G40. Stop on hang, loss, reset or freeze; no relaunch. After exit, serial
exports 180 s each and read-only analyses 120 s each per plan.

**FLMAC-RECORDER-MAP**: isolated Mac CPU-only experiment from `ce894d01`.
Same agent; gated diagnostics, no GPU or game. Record PIDs, limits, alignment
and coverage in `docs/waves/FLMAC-RECORDER-MAP.md`. Sequential 600 s gates:

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib recorder_map
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-KEPT-HIT pair 2 closed**: A2 4179/4180/4181 and B2 4372/4373/4374
exits 0/1/0 each, 14 restart warnings each, G40 passed both. Pooled texture
phase 984→887 and 934→848 ns/use in pairs 1 and 2. Retain the narrow change;
burst p95 rose twice and pre-full gaps were flat. No general FPS claim.

**FLMAC-KEPT-HIT B1 closed**: build 3844 exit 0, observer 3913 exit 0,
harness 3917 exit 1 (14 restart warnings), player 3918 exit 0. G40 true.
Booth 14.151→14.317 FPS and 979→880 ns/use, burst 9.568→9.875 FPS;
one partial pair, no accepted speedup.

**A2 and B2**: two separate M2 Ultra lift grants in that order. Exact
pair-1 command and bounds below, no build. A2 `LABEL=flmac-kept-a2`,
`HOST=$PWD/build/flmac-kept-a/psxrs-build` (`7b41e337…`); B2
`LABEL=flmac-kept-b2`, `HOST=$PWD/target/release/psxrs-build` (`228e856f…`).
Each 720 s + 60 s cleanup, same agent owns harness, player, bounded observer.
Verify seed `638a9299…` each time and restore original. Same lock, load,
RSS, PIDs and safety checks. Retain recoverable cache diagnostics as for B1.
Require A2 player 0, G40 true and all PIDs gone before B2. Stop on unexpected
failure, hang, loss, reset or freeze; no retries.

**FLMAC-KEPT-HIT A1 closed**: 3467 observer 0, 3468 harness 1 (interrupted),
3469 player 0, G40 true. At +454.653 the observer stopped on cache serialization
`VK_INCOMPLETE` after both cuts. `FAULT-FL.md:213`, ash 0.38 `prelude.rs:37–64`
and the verified 73,946,261-byte final payload support treating this exact
size/fill diagnostic as recoverable. Retain it and verify the final file;
no general relaxation for errors, loss or stalled progress.

**B1 only**: build B once per pair-1 CPU grant below, 600 s. Then one M2 Ultra
lift, 720 s + 60 s cleanup, same agent, harness, player and bounded observer,
exact pair-1 command with `HOST=$PWD/target/release/psxrs-build` and
`LABEL=flmac-kept-b1`. Require original seed `638a9299…`, preserve A and
restore original, record load/PIDs/whole-run issues. Same recovery and safety
rules with above cache clarification. Only compare verified pre-stop cuts;
A1 is not a completed qualification. No further arms or relaunch.

**FLMAC-KEPT-HIT pair 1**: device gates closed, 12 passed with validation;
one patched MoltenVK teardown reported 256 MB outstanding. Watch memory.
Retain baseline `7b41e337…` by copying executable to
`$PWD/build/flmac-kept-a/psxrs-build` (A, `4822b15a` source). Candidate B
`$PWD/target/release/psxrs-build` after one sequential CPU build (600 s):
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build`.
Verify toolchain, hashes and production delta. Separate grants A1 then B1,
labels `flmac-kept-a1`, `flmac-kept-b1` and absolute HOST paths above.
One M2 Ultra lift run each, 720 s + 60 s cleanup, same agent, harness, player
and bounded observer. Identical verified APFS cache seeds; restore original.
Record PIDs, load and RSS, use FLMAC-CAPTURE recovery and stop rules. No
relaunch. Require matched setup, clean player quit, G40 and PIDs gone before B1;
stop on unexpected fault, hang, loss, reset or freeze. Keep known warnings.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$HOST" --label "$LABEL" --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' \
  --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_GPU_PSTATE=1 \
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-KEPT-HIT device verification**: CPU gates passed, 7730 GPU crate
tests passed with 43 ignored. Three serial M2 Ultra grants, one invocation
per ICD as specified under FLMAC-KEPT-HIT.md “Proposed device gate”:
patched MoltenVK, SDK MoltenVK, then KosmicKrisp. Same agent owns Cargo
and its test child only, 600 s each. Verify validation layer, driver and
four actual tests each; record load, PIDs and exits. Check all gone before
advancing. Stop on validation error, failure, hang, loss, reset or freeze.
No retry, game or release build.

```sh
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val \
  VK_LAYER_PATH=/Users/chris/VulkanSDK/macOS/share/vulkan/explicit_layer.d \
  VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation \
  cargo test --locked -p gpu --lib services::platform::render::textures::tests:: \
  -- --nocapture --test-threads=1
```

**FLMAC-KEPT-HIT**: isolated `4822b15a` (traced host base, without the
descriptor allocation change). CPU-only first pass, same agent. Sequential
600 s commands with Mac validator, no GPU or dump opt-ins; record PIDs and
results in `docs/waves/FLMAC-KEPT-HIT.md`.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib kept_texture
cargo test --locked -p gpu --lib texture_room
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

**FLMAC-STEADY closed:** observer 802 exit 0, harness 803 exit 1 (14 restart
warnings), player 804 exit 0, profiler 824 and exports 890/902/904/906 exit 0.
G40 passed. 47 whole moving booth intervals: 29.60 ms all-depth GPU coverage
and 21.77 ms of recorder-envelope gap overlap per flip. `Textures::image`
5.89 weighted ms inclusive; not a prediction of savings. See FLMAC-STEADY.md.

**FLMAC-STEADY**: approved exact commands and limits in
`docs/waves/FLMAC-STEADY.md` lines 56–106. One M2 Ultra `flmac-ramp` lift
on retained host `7b41e337…` (not the stage optimization), 720 s + 60 s cleanup.
Same agent owns harness, verified player, bounded observer and one attached
6 s Metal System Trace + Time Profiler (180 s outer); conditional sample only
as documented. Check lock, load and exits, record PIDs, stop on hang, loss,
reset or freeze, no relaunch. Afterward serial CPU exports (180 s each) and
analysis (120 s each). No source or build changes.

**FLMAC-STAGE-READS**: isolated from `4822b15a`, CPU only. Sequential 600 s
per gate, one agent, no GPU, game or dump access. Plan and record PIDs in
`docs/waves/FLMAC-STAGE-READS.md`. Verify differential behavior before speed.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib stage_second
cargo test --release --locked -p gpu --lib stage_second -- --nocapture --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

Clock-stop warm verification closed: observer 97514 exit 0, harness 97515
exit 1 (14 restart warnings), player 97516 exit 0. 136 steps, 88 captures,
G40 passed, 0.23 s quit to close. Booth 14.563 FPS, burst 10.031 FPS.
No pipeline creates on the warm burst. No proof of the exact exit safe point.

**FLMAC-CLOCK-STOP cold run closed**: fresh build 96887 exit 0, observer
97276 exit 0, harness 97277 exit 1 solely on 14 restart warnings, player
97278 exit 0. 136 steps, 88 captures, G40 passed. Quit to shell close 0.25 s
at an import boundary; not evidence of a live clock cancellation.

**Warm verification**: same agent, one M2 Ultra lift run with retained store,
720 s + 60 s cleanup, harness, player, bounded observer. Same lock, load,
hash, PID, conditional sample and recovery rules as cold. Stop on hang,
device loss, reset or freeze. Verify socket quit and exits, no relaunch.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-clock-stop-warm \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-CLOCK-STOP live verification:** CPU gates closed (9484 passed,
43 ignored). Same agent, fresh isolated package, existing packages preserved.
One CPU build (1800 s), read-only CUSA00575 + patch. Only after verifying
the exported stop symbol, actual linked poll and hashes, one M2 Ultra lift
run, harness, player and bounded observer, 720 s + 60 s cleanup. Same
FLMAC-CAPTURE rules and conditional sample as FLMAC-HISTORY-VERIFY. Stop
on hang, loss, reset or freeze. Verify quit and exits, no retry. Record
PIDs, load, worker/guest status and G40 in FLMAC-CLOCK-STOP.md.

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLightClock -o FirstLightClock --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-clock-stop \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-CLOCK-STOP**: isolated from verified history run `7acd22ef`. CPU only.
One Mac agent, sequential 600 s per gate, focused regressions first. Preserve
Windows behavior and existing timeout. Record commands, PIDs and evidence in
`docs/waves/FLMAC-CLOCK-STOP.md`. No device, dump or game grant.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p cli --bin psxrs-build
cargo test --locked -p translator -p cli -p front
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```

**FLMAC-HISTORY-VERIFY closed**: release 90977 exit 0, observer 91009 exit 0,
harness 91010 exit 1, player 91011 SIGABRT, sample 91052 exit 0. All gone.
136 steps, 88 captures, 9742 flips. Surface detached, runtime still in guest
clock loop during sample. Close deadline expired. Different route; no verdict
on original 9117 stall. See FLMAC-HISTORY.md for sample and limitations.

**FLMAC-HISTORY-VERIFY**: isolated original `17f90755` baseline plus history
correction only. Sequential release build (600 s), then one M2 Ultra lift
verification, 720 s + 60 s cleanup. Agent owns harness, player and bounded
observer. Ordinary history only. On first sustained lack of progress (10 s
without flip or verified build progress) or delayed close (5 s), one optional
`sample "$PLAYER_PID" 3 -file "$RUN/history.sample.txt"` of the verified player
only, 10 s outer limit, asynchronous to safety checks. Record PIDs and load,
stop on hang, loss, reset or freeze, no relaunch. Same FLMAC-CAPTURE controls.

```sh
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-history-verify \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-SPECIALIZATION verification closed**: 85838 build 0; 85959 observer 0,
85960 harness 1 (14 restart warnings), 85961 lift player 0, G40 passed. All
136 steps and 88 captures completed. Six prior refusals absent, six matching
new 1D lane variants inferred, no unresolved-path refusals. No speedup claim:
booth 13.879, burst 10.290 FPS. See FLMAC-SPECIALIZATION.md for limitations.

**FLMAC-SPECIALIZATION lift verification**: CPU 7295 passed, 41 ignored.
Three drivers each passed the three persistent-runner and seven image tests;
all PIDs gone. Same agent, sequential CPU release build (600 s), then one
M2 Ultra lift diagnostic (720 s + 60 s cleanup, harness, player and bounded
observer). Verify v2 image, lock, cache class, load and matched landmarks.
Follow FLMAC-CAPTURE recovery and safety rules, socket quit and verify PIDs;
no automatic relaunch. Record evidence in FLMAC-SPECIALIZATION.md.

```sh
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo build --release --locked -p cli --bin psxrs-build
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-specialization-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-SPECIALIZATION verification**: first CPU gates passed (11 focused,
7289 GPU crate passed, 41 ignored). Same agent, review unresolved direct paths
on failed planning before device tests. Sequential CPU gates below may be
repeated for the fixture, 600 s each, Mac validator set throughout.
M2 Ultra fixture grant, one foreground run per command per ICD, 600 s each,
Cargo and its test child only. In order:
`/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json`,
`/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json`,
`/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/libkosmickrisp_icd.json`.
Record driver, actual test counts, load, PIDs and exits in wave doc. Check
processes gone before advancing. Stop on failure, hang, reset, loss or freeze.
No game grant or retry.

```sh
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu --lib \
  compute_lane::tests::device -- --test-threads=1
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 cargo test --locked -p gpu \
  --test lane_path_images -- --test-threads=1

**FLMAC-HISTORY verification**: four original CPU failures, 19 focused tests
green after correction, 7653 passed / 43 ignored in GPU crate. This is a
demonstrated lock-order defect, not proof of the cause at frame 9117.
Lead sequential gates (600 s each): `PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu`, `cargo fmt --all --check`,
`cargo clippy --all-targets -- -D warnings`.
Lead reruns 90530 (7653 passed), 90875 and 90878 exited 0.

**FLMAC-HISTORY**: isolated Mac wave from `ef8570e9`, CPU-only investigation
of lock order in submission history. Frame 9117 cause unknown. Single agent;
sequential 600 s per gate; record PIDs, evidence and limitations in
`docs/waves/FLMAC-HISTORY.md`. Device and game opt-ins unset.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib in_flight
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

Warm capture replay closed: 82782 observer, 82783 harness exit 1 (14 restart
warnings), 82784 socket quit 0; G40 passed, all gone. 136 steps, 88 captures.
Six type-8 refusals persisted despite preload. See `docs/waves/FLMAC-CAPTURE.md`.

**FLMAC-SPECIALIZATION**: isolated from `29d38555`, Mac agent, CPU only.
Prove or disprove stale direct descriptor types against fresh compilation
before changing reuse. Sequential 600 s each, validator exported for every gate,
no device or dump opt-ins. Record PIDs in `docs/waves/FLMAC-SPECIALIZATION.md`.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib compute_lane
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

Closed capture-v2 ramp: 82525 exit 1 (14 restart warnings and recovered capture
081), 82526 socket quit 0. Mac G40 passed. 136 steps, 88 shots. Booth 13.694 FPS.
Host capture waited 3 s before PNG. No attribution to a specific internal wait yet.

**FLMAC-CAPTURE-V2 warm replay**: one M2 Ultra lift run, same agent, harness,
player and bounded observer, 720 s + 60 s cleanup. Same lock, hashes, load,
PIDs, capture recovery and safety rules. Verify expanded store at boot and
actual matched landmarks. No relaunch.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-capture-v2-warm \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-CAPTURE-V2 ramp**: CPU gates closed, 152 Python passed/4 skipped,
57 front passed, lead 11 close tests passed. Same agent and worktree, single
M2 Ultra lift diagnostic on host `cfa9737f…`, image `6c67e49c…`, 720 s +
60 s cleanup, harness, player and bounded observer. Record PIDs/load, enforce
the monitor rules in FLMAC-CAPTURE.md, no relaunch. Stop on hang, device loss,
reset or freeze; socket quit, confirm exit and log failures independently.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-capture-v2-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

**FLMAC-CAPTURE-V2**: CPU only, Mac G40 and monitor regression checks.
Sequential 600 s gates, same agent, PIDs in `docs/waves/FLMAC-CAPTURE.md`:

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'
cargo test --locked -p front
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

Prior lifecycle ramp closed: 81013 exit 1, 81014 socket quit 0, monitor 81025
stopped early during ongoing pipeline work. All gone. Capture branch independent
lead checks 81228 (52 front tests), 81239 fmt, 81242 clippy passed.

**FLMAC-LIFECYCLE gameplay verification**: `daa56692`, same agent, M2 Ultra,
one `lift` run, 720 s + 60 s cleanup, harness and owned player only. Check lock,
hashes, load and process exits. Record PIDs in wave doc. Socket quit on completion;
stop on hang, loss, reset or freeze. No automatic retry. Allow bounded harness
capture recovery with confirmed frame progress. No new build or source changes.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lifecycle-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

V2 lift build 80139 exited 0; smoke 80501 exit 1 (13 primitive restart
warnings, recovered capture 002), player 80502 socket quit exit 0. Detached
before shell closure. Lead reviewed sheet and logs. CPU-only old package
rejection (60 s, no window; expect exit 1 and named rebuild reason):

```sh
target/release/psxrs-build lift-run /Users/chris/Projects/psxrs/target/FirstLight/FirstLight_data \
  --test-run "$PWD/build/flmac-legacy-rejection"
```

Lead gates sequential 600 s each: `cargo test --locked -p cli -p front`,
`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`.
Closed: legacy PID 80586 exited 1 as expected: `rebuild the Mac lift image:
lx_runner_lifecycle_v2 required`. Original SHA-256 still `64595a30…`.
Lead 80590 (241 passed), 80947 and 80971 all exited 0.

**FLMAC-LIFECYCLE v2 verification, `faa960b3`**: CPU gates below closed
(9079 passed, 41 ignored). Same agent, read-only CUSA00575 + patch. New
lift package in this worktree only, CPU 1800 s, then one M2 Ultra lift smoke,
120 s + 60 s cleanup. Harness and its player only; record PIDs and load in
wave doc. Verify hashes, v2 export, actual capture, socket quit, worker log,
detach and process exits. Stop on hang, loss, reset or freeze; no relaunch.

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLight -o FirstLight --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-smoke \
  --seconds 120 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lifecycle-v2
```

**FLMAC-LIFECYCLE**: `flmac-integration` at `4b362f95`, Mac single-process
lift cancellation, guest halt classification and worker completion. CPU only,
sequential 600 s each, record PIDs and results in docs/waves/FLMAC-LIFECYCLE.md:

```sh
cargo test --locked -p cli --bin psxrs-build
cargo test --locked -p front -p cli
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```

Focused CPU regressions and corrections within the same limits. No game or
GPU work under this grant.

FLMAC-CLOSE result at `57ed938a`: release 67760 exit 0, lift smoke harness
68075 exit 1 (capture 002 unavailable), player 68076 socket quit exit 0,
monitor 68088 gone. Confirmed detach 3.77 s after quit, before shell close.
A2 cause unresolved. Lead CPU reruns sequentially, 600 s each:
`cargo test --locked -p front`, `cargo fmt --all --check`,
`cargo clippy --all-targets -- -D warnings`.
Lead reruns 68157 (49 passed), 68167 and 68170 exited 0. Capture 001 and
both detach logs reviewed. All allocations below are closed.

**FLMAC-CLOSE follow-up at 57ed938a**: prior CPU restriction superseded after
A2 review; processes gone, no logged device loss. Sequential CPU release grant
`cargo build --release --locked -p cli --bin psxrs-build` (600 s), then one
M2 Ultra lift verification (harness and child only, 120 s + 60 s cleanup).
Record PIDs and load in wave doc. Verify in-process capture, socket quit,
detach log before window close and both exits. Stop on hang/loss/reset/freeze.
No automatic retry. This checks closing, not reproduction of A2.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-smoke \
  --seconds 120 --source /Users/chris/Projects/psxrs/target/FirstLight/FirstLight_data \
  --exe "$PWD/target/release/psxrs-build" --label flmac-close
```

**FLMAC-CLOSE**: isolated Mac wave from `macos` 59a73c12, worktree
`/Users/chris/Projects/psxrs-flmac-close`. All GPU/window/game work suspended
after A2. CPU-only close decision and regression tests. Sequential 600 s per gate,
record PIDs and outcomes in docs/waves/FLMAC-CLOSE.md:

```sh
cargo test --locked -p front --lib close
cargo test --locked -p front
cargo fmt --all --check
cargo clippy --locked -p front --all-targets -- -D warnings
```

**FLMAC-CAPTURE**: isolated `flmac-capture` from `macos` 59a73c12. CPU-only
front lifecycle diagnostics. No GPU or game grant. Sequential 600 s per gate:
`cargo test --locked -p front`, `cargo fmt --all --check`,
`cargo clippy --locked -p front --all-targets -- -D warnings`. Record PIDs and
outcomes in `docs/waves/FLMAC-CAPTURE.md`.

**W-FL-MAC-BASE follow-up, 2026-12-12:** Mac lead and one dedicated wave agent in
the `macos` checkout (docs/04 §2 single-wave exception), starting at `371d4c8d`.
Plan reviewed: prioritize P1 displacement on the existing verified host while Windows
owns shutdown. P0 remains a correctness gate. Agent owns wave doc and `flmac-exit`
before `firstlight-turn` in scripts/scenarios.toml; lead owns ledger. Windows notified.
CPU grant: `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover
-s scripts -p 'test_play*.py'` (600 s). Then one M2 Ultra lift grant, harness and
its child only (log PIDs at launch in wave report), 720 s plus 60 s cleanup:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-exit \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-exit \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1
```

Closed: flmac-exit 56326 exit 1, player 56327 socket quit 0, both gone. 14 restart
warnings, empty lift-run.log despite DONE 1. 47 captures: no travel, turn away from
light. City-facing hold 12.07 FPS, not established gameplay. Windows notified.

Next: same agent, same Python gate (600 s), then one M2 Ultra lift run (720 s +
60 s cleanup, harness and player only, PIDs in wave report). Add flmac-aim before
firstlight-turn to test centered flashlight and travel.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-aim \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-aim \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1
```

Verify hashes and input timing first. No parallel heavy work, no retry. Stop on hang,
loss, reset or freeze. Socket quit and verify all PIDs gone before release.

Closed: flmac-aim 56624 exit 1 (14 restart warnings), player 56625 quit 0, both gone.
45 captures, light still above-left; no traversal. Launch-only lift-run.log, no DONE.

**Mac lead grant: flmac-center, lift.** Windows notified of OS pad trace files and
scenario. Same agent, macos. One sequential CPU allocation (600 s each; PIDs and
exits in wave report), default-off successful guest write trace, no guest changes:

```sh
cargo test --locked -p os --test pad_axes_queries
cargo test --locked -p os
cargo fmt --all --check
cargo clippy --locked -p os --all-targets -- -D warnings
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'
cargo build --release --locked -p cli --bin psxrs-build
```

After gates, one M2 Ultra window (720 s + 60 s cleanup), harness and player only.
Verify new host, same image and ICD. Allow only timed pad presses and end via
this run's commands.txt during watch. Same lock, safety, exit and no-retry rules.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-center \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-center \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

Closed: flmac-center 57700 exit 1 (14 primitive restart warnings), 57701 socket
quit 0; both gone. Reviewed 025–036: left-stick prompt, travel past booth, Circle
prompt. 347.98–354.58 s: 94 intervals at 14.40 FPS, median/p95/p99 69.22/75.81/76.98 ms.
All 21 commands reached guest writes. No sustained traversal or clean guest claim.
Lead sequential CPU verification (600 s each): `cargo test --locked -p os`,
`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`.
Lead reruns 57841 (552 passed), 57997, 58000 all exit 0; Cargo emitted a translator
manifest warning.

**flmac-speed grant** (same agent, `5dca7741`, lift). CPU 600 s:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'`.
Then M2 Ultra once, 720 s + 60 s cleanup, harness and player only, PIDs in wave
report. Same verified host/image, safety, lock and no-retry conditions as center.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-speed \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-speed \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

Closed: Python 58385 (116 passed, 4 skipped), harness 58450 exit 1, player
58451 socket quit 0, both gone. Walking reproduced (14.40 FPS). Circle+LUp
reached guest, then gfx7 f55227cd at 0x1b94 refused SMRD source 255 on both
paths. No device loss observed. No relaunch. Windows informed.

**SMRD investigation**: CPU only, same agent. Verify encoding, alignment and units
before correction. Sequential 600 s per gate, PIDs in wave report:

```sh
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --locked -p shader
cargo fmt --all --check
cargo clippy --locked -p shader --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

No GPU, window or dump access granted. Report any missing evidence before guessing.

Closed CPU pass: shader 540 passed (58711), fmt 60482, clippy 60485 and release
60547 exit 0. See wave report for negative control. Title bytes still unverified.

**SMRD fixture grant**: same agent, CPU `cargo test --locked -p gpu --test lane_path
--no-run` (600 s), then M2 Ultra, one foreground run per ICD in order below
(600 s each, only cargo and its test child, record PIDs/exits in wave doc):

1. `/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json`
2. `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/MoltenVK_icd.json`
3. `/Users/chris/VulkanSDK/macOS/share/vulkan/icd.d/libkosmickrisp_icd.json`

```sh
VK_DRIVER_FILES="$ICD" PSXRS_VULKAN=1 PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val \
  cargo test --locked -p gpu --test lane_path smrd_literal_x4_reads_the_last_word \
  -- --exact --test-threads=1
```

Verify one test actually ran, check PIDs gone before advancing. Stop on failure,
hang, loss, reset or freeze; no retries. No game grant.

Closed: no-run 60608, patched 60639/60640, SDK 60668/60670, KosmicKrisp
60686/60687 exited 0, gone. Each driver passed both execution paths, including
descriptor bounds, output guard and source integrity.

**flmac-smrd**: one corrected-host diagnostic on M2 Ultra, lift, same agent.
720 s + 60 s cleanup, harness and child only, PIDs in wave report. Verify host
`0c17d360…`, unchanged image and patched ICD. Stop on first command failure,
hang, device loss, reset or freeze. Socket quit and check PIDs gone. No retries.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-speed \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-smrd \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env 'PSXRS_DIAG_COMPUTE_DUMP={run}/compute'
```

Closed: 60718 exit 1 (14 restart warnings, guest halt), 60719 socket quit 0,
both gone. Real f55227cd literal 264 dwords; passed the previous refusal, reached
ESCAPE COPS. Walking 13.92 FPS, cold boat leg 6.00 FPS; no sustained route.
152 dispatch-time pipeline creations (29.928 s summed); check persistence on repeat.
Lead CPU checks, sequential 600 s each:
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --locked -p shader -p gpu`,
`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`.
Lead checks 60982 (7241 passed, GPU opt-in off), 63269 and 63285 exited 0.
Confirmed `c28000ff 00000108 bf8c007f` in the dump; reviewed captures 037–048.

**flmac-escape grant**: same agent on `f43ebf4a`, lift. Python gate 600 s
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'`.
Then one M2 Ultra run 720 s + 60 s cleanup, harness and player only; log PIDs
and load in wave doc. Same hashes, lock and socket quit; stop on command failure,
hang, loss, reset or freeze. Verify PIDs gone; no retry.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-escape \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-escape \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

Closed: Python 63646 passed, harness 63683 exit 1 (restart warnings, guest
halt), player 63684 socket quit 0; both gone. Correct objective: ESCAPE DOCKS.
Warm 3831 modules, 13 dispatch creates (891 ms), 12.69 FPS past shed.

**flmac-ramp**: same agent, existing host, sequential 600 s Python gate
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts -p 'test_play*.py'`.
One M2 Ultra lift grant, harness and child, 720 s + 60 s cleanup, record PIDs
and load in wave doc. Same lock, safety, quit and no-retry rules.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

After player and harness exit normally, CPU-only Mac tracker instrumentation
grant (no optimization until attribution), 600 s each in sequence:

```sh
cargo test --locked -p cli --bin psxrs-build single_process::access
cargo fmt --all --check
cargo clippy --locked -p cli --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

Closed: ramp 63875 exit 1, player 63876 socket quit 0 after capture 061 failed
during pipeline creation. Both gone. Reached ramp view, not a confirmed crossing.
Tracker gates passed (64018, 64023, 64026, 64033); 12 focused tests.

**flmac-ramp-track**: single M2 Ultra lift attribution on new host `35731aa6…`,
720 s + 60 s cleanup, same agent, harness and child only; log PIDs and load
in wave doc. Same lock/quit checks. Stop on failed command, hang, device loss,
reset or freeze, no retry. Compare matching landmarks before the previous stop.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-ramp-track \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_TRACK_BATCH=1
```

Closed: 64115 exit 1 after missed shot 051 during pipeline creation, player
64116 socket quit 0, both gone. Booth/shed multi watches 4.64/4.51 ms per flip,
estimated lock 1.20/0.96 ms. Deprioritize batching. Reached ramp transition.

**flmac-ramp-fine**: same agent and host, one M2 Ultra lift diagnostic, harness
and player only plus one 3 s sample of that verified child during shots 035–039:
`sample "$PLAYER_PID" 3 -file "$RUN/looks.sample.txt"` (30 s bound, absolute
run folder). 720 s + 60 s cleanup. Record load and PIDs; stop on first failed
command, hang, loss, reset or freeze. Socket quit, verify PIDs gone, no retry.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-ramp-fine \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_LIFT_PROGRESS=2
```

Closed: harness 64246 exit 1 (14 restart warnings), player 64247 socket quit 0,
sample 64298 exit 0; all gone. 136 steps, 88 captures. Camera transition into city,
no confirmed street control. `before_host` mutex waits: commands 112/820 samples,
looks 56/820. Accumulated hazard-lock scopes are not predicted wall savings.

Lead CPU check (600 s each, sequential): `cargo test --locked -p cli`,
`cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`.
64437 (182 passed), 64816 and 64820 all exited 0.

| Source | Open issue | Evidence needed |
|---|---|---|
| Baseline shots 019–024 | Walking unproven | Displacement beyond the flashlight tutorial |
| Baseline report | Failed despite host quit 0 | Distinguish guest halt, capture misses and driver warnings |
| Baseline timing | Boat idle +8.18 ms/flip | Locate the wait preceding full batches |
| Baseline timing | GPU busy > 16.67 ms in both views | Measure device work separately from queue starvation |

**W-FL-MAC-BASE (2026-12-12), Mac lead, macos, closed:** one CPU gate
`cargo build --release --locked -p cli --bin psxrs-build` (600 s, 55633 exited 0),
then the wave doc's `target/FirstLight` lift build (1200 s), then one M2 Ultra
lift grant per `docs/waves/W-FL-MAC-BASE.md` (only the harness and its child; PIDs
firstlight-walk 660 s plus cleanup). Lift build 55724 exit 0, harness 55816 exit 1,
player 55817 socket quit exit 0, all gone. [Wave report](waves/W-FL-MAC-BASE.md):
patched MoltenVK pier 25.52 FPS, boat 21.17 FPS; extra idle before full batches.
Camera turns confirmed; walking unproven. Guest halt and warnings need triage.

### Lead integration and cleanup complete

R18 follow-ups through `57ddc496` merged into `macos` at `73bd6973`.
Lead independently ran workspace tests: **5694 passed, 0 failed, 30 ignored**;
fmt and both workspace clippy targets passed. Lead also reran logical-target
and copied-alias device fixtures on MoltenVK and KosmicKrisp; all passed and
all owned PIDs exited. Source/report review and final pier capture review complete.
CPU-FP is integrated as a tested candidate, not a demonstrated gameplay speedup.
The image rebuild and the 6.269 fps route finished afterward; see the current
status at the top of this file and `docs/20-MACOS-HANDOFF.md`. The sentences
below this heading describe the cleanup checkpoint, not today's next edit.

Only the main checkout remains. Completed R18 worktrees/branches removed.
Old `r1` checkout removed, but its unproven code remains safely on branch `r1`;
do not merge it blindly. Its builds/cache are `games/r1-unmerged/`, evidence
`build/r1-unmerged/`. Current First Light/partial Second Son builds, lift cache,
release host and unfinished CPU-FP evidence moved into the main checkout;
host and image hashes unchanged. Reviewed R18 raw outputs/disposable Cargo
caches removed. Resume instructions at that checkpoint were
`docs/19-MACOS-HANDOFF.md`; current ones are `docs/20-MACOS-HANDOFF.md`.

CI distinction: actual Windows root/launcher jobs passed on earlier `83993a82`;
that run's Mac root job was cancelled before execution. GitHub check annotations
identify hosted arm64 runner capacity: "The job was not acquired by Runner of type
hosted even after multiple attempts." This is not a failed compiler/test gate,
nor CI proof for the new merge.
The new pushed revision requires its own CI result; `main` remains untouched.

CI run `48688797046` for `3ab2941e`: Mac root and both launcher jobs passed,
Windows root failed `os/tests/bound_imports.rs` (one allocation on a bound call).
R18 sync tracing initialized its environment lookup lazily on the first call;
that lookup allocates on Windows even with tracing absent. Narrow follow-up
`R18-CI-SYNC-TRACE` moves diagnostic configuration into registry construction,
preserving the allocation-free call gate. Actual Windows CI must verify the fix.
Fix implemented; agent and lead independently passed all 527 OS tests, formatting
and host/Windows-target OS clippy. The allocation assertion remains cold and strict,
with a mutex-named fixture covering the tracing name filter. Report:
`docs/waves/R18-CI-SYNC-TRACE.md`.
Actual CI `48691516024` for `5638991a`: Windows root and both launcher jobs passed,
confirming the sync-trace fix. Mac root exposed a separate fixture race:
`missing_file_uses_defaults` and the malformed `fullscreen` case both used
`config-<pid>-missing.ini` concurrently. `R18-CI-CONFIG-FIXTURES` separates their
paths without weakening parser assertions or serializing the tests.
Agent passed all 9 config tests and 20 parallel INI repeats (120 executions);
lead independently passed the config suite, fmt and both config clippy targets.
Fixture isolation is ready for actual CI verification.
CI `48693379385` for `9db78f88` passed config, Windows and both launchers; Mac
failed the clock test's scheduler-dependent <200 µs median lateness bound (215 µs).
`R18-CI-CLOCK` replaces that invalid scheduling guarantee with deterministic checks
of the actual nap policy and post-sleep timestamps, including negative controls,
while retaining real-clock integration. Runtime behavior is unchanged. Agent and
lead passed the full build crate suite, fmt and host/Windows-target clippy;
agent also passed ten parallel repeats. Actual four-job CI remains pending.
Report: `docs/waves/R18-CI-CLOCK.md`.

### Roadmap execution history (closed allocations, 2026-12-10)

All allocations and worktree paths below are historical. They do not authorize a
new run or imply those worktrees still exist. Current integration state is above.

The owner requested the same audit agent execute docs/18's fixes. Audit roadmap committed
at `c7ad59a1`. First allocation: **R18-STENCIL**, branch `r18-stencil`, worktree
`/Users/chris/Projects/psxrs-r18-stencil`, from `c7ad59a1`. Owns lane-path stencil
resolution and focused regression coverage; copied-buffer aliases follow separately.
The agent has the sole heavy CPU build/test allocation for this wave, sequential commands.
GPU fixture grant: sequential commands below in the wave worktree, 120 s each after
CPU precompilation. Repeat with each ICD filename `MoltenVK_icd.json` and
`libkosmickrisp_icd.json` under `$HOME/VulkanSDK/macOS/share/vulkan/icd.d/`:

```sh
VK_DRIVER_FILES=<ICD-path> PSXRS_VULKAN=1 cargo test -p gpu --locked --lib lane_stencil -- --nocapture --test-threads=1
VK_DRIVER_FILES=<ICD-path> PSXRS_VULKAN=1 cargo test -p gpu --locked --lib stencil_views -- --nocapture --test-threads=1
VK_DRIVER_FILES=<ICD-path> PSXRS_VULKAN=1 cargo test -p gpu --locked --test lane_path_images -- --nocapture --test-threads=1
```

Also granted: one original-resolver negative control using the MoltenVK `lane_stencil`
command, then one restored-fix confirmation with that command. Agent records each owned
Cargo/test PID in its run log immediately at launch and confirms exit before the next.
Check agent-workload availability immediately before launch; owner's game may coexist.
Stop on timeout, hang or device loss, no automatic retry; kill owned PIDs only.
No game/window runs granted yet. Grant applies to `R18-STENCIL` only.
Availability check blocked device verification: owner's `NFSMWRecomp` PID 3004 was
running; no GPU fixture launched and no process killed. Agent GPU allocation paused.
Lead owns the sequential CPU review gate while paused: GPU-crate tests with Vulkan
unset, format check, GPU-crate all-target clippy. Device verification remains owed.
Owner subsequently removed the Mac restriction on running beside their game. The above
GPU grant is resumed; record concurrent load, keep agent-owned GPU runs sequential.
Lead CPU review gates passed before resumption. AGENTS.md and docs/00 record the revision.
R18-STENCIL accepted: source `c105afa5`, device report `1a3a6ddf`. Both ICDs pass
lane stencil 2/2, stencil views 3/3, lane images 6/6. Original-resolver negative
control reads guest 17 instead of device 59 and accepts the unsupported store;
restored fix passes 2/2. Agent workspace 5669/0; Mac/Windows-target clippy clean.
Lead independently passed GPU-crate CPU tests, fmt and clippy and reviewed the
source and device report. Live visual impact remains unproven. All owned PIDs exited.

Next allocation **R18-BASELINE / WP0**, same agent, branch `r18-baseline` and worktree
`/Users/chris/Projects/psxrs-r18-baseline` from the accepted stencil merge.
Sole sequential heavy CPU grant: `cargo build --release --locked -p cli --bin
psxrs-build` (1800 s); each exact game build in `docs/waves/R18-STENCIL.md:175-181`
(7200 s each, eight jobs, external dumps read-only, worktree-local `games/` output).
Both exact MoltenVK `play.py` commands at `R18-STENCIL.md:191-198` are granted
sequentially: First Light 780 s, Second Son 600 s. Record owned harness/player PIDs
at launch; quit via socket, confirm exit, kill only owned PIDs if needed. Owner's
game may coexist; record concurrent load. Watch psxrs-only `preparedBytes` and
`GPU Restart` events excluding the log process; stop on hang/device loss without
automatic retry. Preserve captures/reports for lead review. No trace attachment
granted until the agent supplies an installed template and exact command.

WP0 trace grant (installed configuration confirmed by agent): attach only to the
owned First Light player after an in-process capture confirms pier gameplay.
One recording, 10 s duration, 60 s outer timeout, alongside the granted FL run:

```sh
xcrun xctrace record --template 'System Trace' \
  --instrument 'Metal Application' --instrument 'GPU' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 10s \
  --output "$PWD/build/r18-baseline/fl-pier.trace" --no-prompt
```

Record profiler PID and load, confirm profiler exit; do not attach to the owner's
game. Retain an unprofiled comparison window and report profiler overhead.

**Owner priority revision:** fully finish one game at a time. First Light is the
exclusive active title until controllable gameplay, about 60 fps and correct
textures/graphics are demonstrated. Second Son work and its run grant are deferred;
stop its owned build gracefully if still running, preserving game artifacts.
WP0 now establishes First Light's baseline/critical path, followed by its scoped fixes.

WP0 cold FL run ended at 271.4 s, 20/49 steps: capture retry discarded an explicit
busy response and waited for a file without issuing another request while frames
advanced. Socket quit succeeded; no device-fault watcher hits, all owned PIDs exited.
Scope extension: fix `scripts/play_capture_retry.py` and its focused regression tests
in the baseline worktree. Preserve the fixed deadline and ambiguous-timeout handling;
retry completed busy requests only after frame progress. CPU test grant:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -m unittest discover -s scripts
-p 'test_play_capture*.py'`.
Then one warm First Light repeat is granted: same command/source/ICD as WP0,
label `wp0-fl-warm`, 780 s outer timeout, same PID/watch/quit rules. Carry the
unused single 10 s pier trace grant forward; no trace ran during the cold attempt.

R18-BASELINE completed: capture fix `3d9e42e6`, report `15ba669d`. Lead reran
capture tests (21 pass), reviewed diff and pier capture. Warm route 49/49 steps,
24 captures, clean quit; verdict still fails on 32 mutex-unlock refusals.
Unprofiled pier 288.7/319.0 ms median/p95, concurrent owner load recorded; no
controlled regression claim against historical timings. Graphics remain wrong.
Profiler finalization failed and exceeded its outer limit during cleanup; exited,
no trustworthy synchronized trace obtained. All owned run PIDs exited.

Next wave **R18-FL-DRAW-PATH**, same agent, fresh branch `r18-fl-draw-path` from
accepted baseline merge, reusing the baseline worktree's built game assets.
Own narrow aggregate diagnostics in renderer request/recorder and platform hazard
retirement, then the largest demonstrated avoidable cost in those boundaries.
Brief first, preserve semantics; no blind queue-capacity increases.
Sole sequential heavy CPU build/test allocation. Two First Light route runs granted
(diagnostic baseline, then candidate), same MoltenVK/source/command as WP0,
labels `r18-fl-draw-base` and `r18-fl-draw-fixed`, 780 s each, normal PID/watch/quit
rules. One narrower trace during the baseline only, confirmed pier first:

```sh
xcrun xctrace record --template 'Metal System Trace' --instrument 'Time Profiler' \
  --attach "$PLAYER_PID" --time-limit 6s \
  --output "$PWD/build/r18-fl-draw-path/fl-pier-metal.trace" --no-prompt
```

180 s outer timeout includes finalization; terminate owned profiler on expiry,
confirm exit, no retry. Record unprofiled windows separately. If two runs cannot
establish a load-matched gain, report it unproven and request a bounded follow-up.

R18-FL-DRAW-PATH scope expansion approved: `renderer/kept_patch.rs`,
`renderer/texture_patch.rs` and focused tests. Successful trace: 33 whole frames,
175.04 ms/frame and 40.61 ms GPU union; sampled eager cached-texture copying
5.24 ms/frame. Compare required dirty ranges before materializing a full replacement;
preserve reads, errors, clipping, fallback/check modes and immutable queued data.
The previously granted candidate run remains available; no extra run granted here.

**Owner autonomy revision:** the same First Light agent now has standing authority
for all related blocker fixes, source/test scope, builds, diagnostic profiles,
device checks and game runs needed for correct gameplay at about 60 fps. This
supersedes the preceding per-file/per-run approval requirements and run counts.
Choose bounded commands, record owned PIDs/load/results and continue without waiting
for lead approval. Keep agent-owned heavy/GPU work sequential, dumps read-only,
stop on device loss and clean up owned processes. Lead reviews completed checkpoints;
review is not a routine execution blocker. Only genuine owner decisions escalate.
Second Son stays deferred until First Light is working.

**Original agent wrap, subsequently integrated by the lead.** Handoff:
`docs/19-MACOS-HANDOFF.md` in the main checkout. Agent tip `57ddc496` was merged
at `73bd6973`; its worktree and merged branch were removed, builds preserved.
Latest complete First Light route: 49/49 steps,
stationary pier 6.057 fps, graphics/audio/mutex faults still open. Packed float32
candidate has CPU tests and a microbenchmark only. Its game rebuild was stopped at
92/116 for wrap; finish rebuilding before measuring it. Agent confirmed no owned
PIDs remain. See docs/19 for exact commits, evidence, limitations and resume commands.
The lead reviews and independently verifies before merging. Roadmap WP0 measurements
remain owed; no new speed or graphics-completeness claim is made by this allocation.

Owner's subsequent standing authority extends this branch's related First Light fixes,
bounded builds/tests/profiling and sequential runs; no routine reapproval or further agents.
Second Son is deferred. Checkpoints stay local for lead review, with artifacts retained.
R18 follow-ups: lazy draw patch `ac755899`, watched compute texels `87ef4f2b`,
copied-buffer alias refusal `e41718b3`, within-run A/B report `60498478`.
The same-run check/skip comparison is 163.633/159.985 ms median at the stationary
pier, not a 60 fps result. Reports are in the corresponding `docs/waves/R18-FL-*`.

**R18-FL-TARGET-EXTENTS** (`980f14d0`): both drivers pass color/depth and cropped
depth/stencil fixtures; workspace 5691/0, both clippy targets passed.
Current lift/arm64 First Light run command:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3
build/r18-fl-compute-texels/supervise.py r18-fl-target-extents
--root build/r18-fl-target-extents` (780 s outer limit).
Supervisor PID 85512; harness/player ownership and concurrent load are recorded
under that output root. One agent GPU workload; no concurrent heavy gate.
That run was closed through the socket after a named storage-alias refusal at frame
457; all owned PIDs exited, no device loss. Live visual effect remains unproven.
Next diagnostic uses the same command with label `r18-fl-target-alias-shape`,
`--timeout 60`, same output root, to report the refused bindings' exact dimensions.
The supervisor now closes immediately on a named GPU-submit refusal.
Diagnostic completed, owned 86200/86204 exited: sampled and stored bindings both
name 1920x1080 on a 1920x1088 target. Follow-up implements a shared logical image
with ordered writeback, preserving padding. Sequential 120 s fixture grants:
`build/device_run.py build/r18-fl-target-extents/<driver>-shared-parts.log <ICD>
cargo test -p gpu --locked --lib compute_target_parts -- --nocapture --test-threads=1`
under `/usr/bin/python3` with bytecode disabled, MoltenVK then libkosmickrisp.
Owned fixture PIDs and concurrent load are in those logs.
Shared-write follow-up `48897df2`: workspace 5692/0, fmt, both clippy targets;
three target-part and three stencil fixtures per ICD passed, all owned PIDs exited.
Release host rebuilt. Next lift/arm64 run uses the same supervisor/root, label
`r18-fl-target-shared`, 780 s outer limit, with named-refusal/fault stop enabled.
Owned PIDs/load/watch output are recorded in `r18-fl-target-shared-*` under the root.
That run quit on a named multi-level/layer target-part refusal at `0x908250000`,
frame 457. Harness/player 93760/93764 exited, no device loss.
The next increment preserves full mip/layer structure in cropped images and
copies each subresource. Sequential 120 s `device_run.py` fixture grants continue
for `compute_target_parts` and `lane_stencil`, both ICDs, under the same output root.
Subresource increment `74ae12db`: five target-part and three stencil tests per ICD
passed; workspace 5694/0, both clippy targets and style passed. Release host rebuilt.
Next lift/arm64 run: same supervisor/root, label `r18-fl-target-subresources`,
780 s outer limit, named-refusal/fault stop; PIDs/load/watch logged under that label.
Completed: 494.8 s, 49/49 steps, clean quit, harness/player 99621/99625 exited.
Pier 164.992/174.380 ms median/p95 at 14–17% CPU load; graphics faults persist,
no matched speed claim. Harness still fails on inherited mutex-unlock refusals.
Next standing-authority diagnostic, **R18-FL-MUTEX**:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3
build/r18-fl-compute-texels/supervise.py r18-fl-mutex-trace
--root build/r18-fl-mutex --timeout 30 --env PSXRS_DIAG_MUTEX=0x848005380`.
One MoltenVK lift/arm64 run, bounded stop/quit; PIDs and concurrent load logged
under that root. No source change or CPU image rebuild for the first trace.
First trace completed its 30 s bound, harness/player 1353/1357 exited. Thread 18
relocks an error-checking mutex, gets EDEADLK, then unlocks twice.
Next same bounded command uses label `r18-fl-sync-sites` and adds
`--env PSXRS_DIAG_SYNC_THREAD=18`; rebuilt host, unchanged CPU image.
This records call sites and condition waits to locate the originating behavior.
Sync-site trace exited at its 30 s bound, harness/player 3400/3404 gone.
Diagnostic checkpoint `34014501`; no sync behavior changed. The generated guest
path locks the same default error-checking mutex twice after condition reacquisition,
then unlocks twice. Original-instruction/console equivalence remains unproven.

**R18-FL-CPU-FP** continues under standing authority, sequential CPU build/test grant:
inspect the retained valid trace, then floating-point specialization fixtures,
workspace gates, release host and a First Light CPU-image rebuild only after gates.
Forced inlining was rejected and reverted for no benefit. Normal-input arm64 packed
arithmetic passes initial output/flag comparisons and improves the bounded probe;
real-game benefit remains unproven. See its wave doc for scope and evidence.
Packed candidate checkpoint `5ca52ef4`: output/flag comparisons, translator tests,
both workspace clippy targets and workspace behavior/style gates passed. Host rebuilt.
Sequential First Light rebuild grant: `target/release/psxrs-build build
/Users/chris/games/inFAMOUS-First-Light/CUSA00575 --outdir games/FirstLight
-o FirstLight --jobs 8 --machine`, 7200 s outer timeout, owned build PID/group
recorded in `build/r18-fl-cpu-fp/game-build.log`. Baseline image alone is retained
there for verification; game outputs stay at their normal path. No GPU run during build.
**Owner session wrap, 2026-12-10 20:06 -0500:** no new fixes/builds/runs.
Rebuild group 15155 stopped with SIGTERM at 92/116 compile progress, exit -15;
wrapper 15153 and all recorded descendants gone. Original image hash unchanged;
CPU-FP candidate requires rebuild. Final workload scan found no owned players,
profilers, watchers or builds. Partial builds/logs retained; no push/merge.
Resume state and owner standing decisions: `docs/19-MACOS-HANDOFF.md`.

The M7 fix plan of `docs/16-MACOS-M7-DIAGNOSIS.md` §7, owner-approved 2026-12-10. Base `macos`
`e64a1810`. Three waves at once (lead allocation, 2026-12-10):

| Wave | Lane | Worktree / branch | Owns | GPU grant |
|---|---|---|---|---|
| W1 stencil plane | G | **merged, gate not met** (`d246509f`; lead re-ran fmt, both clippys, workspace 5585/0) | the stencil binding is correct and proven (device test reads 59; kernel reads 0/32/51/59), but faces, scalps and the green calf are unchanged, so docs/16 §5.2's cause is **disproved**. Ruled out: depth EQUAL misses, the forward skin passes, zero textures (watch runs show them filled). `docs/waves/W1.md` §4 | **open issue, carried into W2's gate**: faces re-judged once compute runs on the lane path (W1c found real wave-model bugs). Leads if still wrong: the lighting kernel binds the skin buffer `0x8fd9d0000` from guest memory before the held target; it reads a 1920x1080 R8 mask at `0x908010000` that only a dispatch can write |
| W1c lane path core | C | **done**, merged `d5ad01af` (lead re-ran fmt, both clippys, workspace 5607/0) | lane path behind `PSXRS_DIAG_LANE_PATH`; census FL 43/43, SS 64/64 compile and validate; bit-exact against the wave model FL 42/43, SS 64/64. Wave-model bugs fixed, each with a device test: **W-1** float rounding (no contraction), **W-2** `s_buffer_load` bounded by stride×records (shadPS4 `resource.h:102`), **W-3** lane masks in shared SGPRs kept one lane's bit (a regression from `f2323e1d`, live on `macos` until now). `docs/waves/W1c.md` | **L-1** (to W2c): the lane path breaks D2 on same-address stores (last active lane wins); its device test is `#[ignore]`d with that reason. `a2fcc356`/`ce1675e0` still refused on the lane path until W2c |
| W3c module cache | C | **done**, merged `7eeb0b59` (lead re-ran fmt, both clippys, workspace 5514/0) | gate (restated by the lead: in-frame creation, not steady frame cost) met on `w3c-warm2`: 0 translated, 0 made in the frame, 0 frames over 2x median; `docs/waves/W3c.md` §5 | open: the 33 MB pipeline cache load took 56 ms in one run and 48 s in the next (off-thread, but it delays the wave-pipeline preload); four first-seen programs translated in the frame on `w3c-warm3` |

Every GPU run polls `/usr/bin/log` for `preparedBytes`/`GPU Restart` and kills its player on a hit
(the 2026-12-10 host freeze). Builds of the three waves may overlap; timings name the concurrent
load.

**Round 2** (lead allocation, 2026-12-10; base `macos` after `d5ad01af`). Order corrected: W2's
gate times `a2fcc356` and `ce1675e0` on the lane path, which W2c unblocks, so W2 follows W2c.

| Wave | Lane | Worktree / branch | Owns | GPU grant |
|---|---|---|---|---|
| W3 one stream | G | **held, gate not met** (`w3` `8653b512`, kept unmerged; workspace 5633/0 by the wave) | black pier found and fixed (write plans read the V# base as 48 bits, not 40); draw slots and a wave stream land with pictures as base. Pair 1 (load not matched): fence waits 244 vs 242 ms/frame, pier median 312 vs 289 ms. The pier is GPU-bound, so waits can't fall until device cost does. `docs/waves/W3.md` §7 | merge only after a matched-load pair shows it no slower; §4 steps 4–5 not done. Its watchdog killed D2's two players on a false hit (the log matching its own command) |
| W2c cross-lane lowering + L-1 | C | **merged, gate not met** (`a8c2daf9`; lead re-ran fmt, both clippys, workspace 5617/0) | the hot pair compiles from its dispatch's T#s and runs on the lane path; L-1 fixed; **W-4** (wave model read SNORM_NZ as SNORM) fixed; census FL 69/71, SS 78/80; real records bit-exact FL 58/71, SS 68/80. `docs/waves/W2c.md` §6 | **docs/16's speed premise disproved**: whole-dispatch device time, lane path vs wave model, `a2fcc356` 67 vs 37 ms, `ce1675e0` 67 vs 42 ms (docs/16 measured `a2fcc356` at 132 ms in-frame). 21 real-record mismatches open (§6.4). Records kept at `build/compute/{cdump,crec}-{fl,ss}` in the main tree |

The faces render right on `w3` with base-like waits (`w3-diag-any` capture 013, Fetch's face);
white edge outlines and pink-white hair streaks remain.

**Round 3** (lead, 2026-12-10). W2 is held: the lane path is not faster, so routing compute to
it would slow the game. Diagnosis before more fixing:

| Wave | Lane | Worktree / branch | Owns | GPU grant |
|---|---|---|---|---|
| D2 compute cost | G (short) | **merged** `adfe817f` (lead re-ran fmt, both clippys, workspace 5629/0) | pier frame 346.7 ms, GPU 211.7: compute 182 (`a2fcc356` 53, other waves ~128), draws 31.5, blits 5.4. `a2fcc356` on a device-image record: wave model 62–64 ms, L1 lane path 47–48 ms and bit-exact over 316 MB; all paths latency-bound (occupancy 12–16%). `docs/waves/D2.md`; traces kept at `build/d2/` | the 132 ms of docs/16 not reproduced; draws' cost not analysed; `ce1675e0` and Second Son not re-recorded |
| S1 settle mismatches | C | **merged** `983f091c` (lead re-ran fmt, both clippys, workspace 5624/0) | wave model **W-5** (VOP3 abs/neg dropped on `v_mov_b32`/`v_cndmask_b32`), **W-6** (sub-dword element byte offset), **W-7** (a wave's atomic add takes one block; undefined start words); lane-path formats (`5b1e2375`, `929b8015`, `d7fe6238`) and D3; real records FL 66/71, SS 74/80. `docs/waves/S1.md` | stopped by the lead at the owner's switch to the shadPS4 approach; 8 of 19 left open (S1.md) |

**GPU lock** (from round 3): the GPU belongs to whoever created the directory
`/Users/chris/Projects/psxrs/build/gpu.lock` (`mkdir`, atomic; it fails if someone else holds it).
Remove it with `rmdir` when your processes have exited. Hold it as briefly as possible; game runs
(W3) at most one run at a time, then release. Revised the same day: the lock covers only timed game
runs and profiles; correctness device tests run without it, beside anything (they take seconds; the
host freeze was psxrs's own, fixed in `0487ccfe`). The log watch filters `NOT process == "log"`
and acts on psxrs hits only.

**Owner decision (2026-12-10): gfx7 compute switches to shadPS4's approach.** Each GCN lane is
one host invocation; scalar state is uniform per-invocation values, not shared memory; cross-lane
ops are subgroup ops, with wave-64-on-32 handled the way shadPS4 handles it (design studied, no
code copied: shadPS4 is GPL). This supersedes D1's faithful wave-64 model as the default and the
lane path's ordering machinery where shadPS4 does not pay for it (D2 store order, atomic order by
group barrier, mask pairs in shared memory). The wave model stays only as the fallback for
programs the lane path refuses by name. Wave L1 does it.

D2 (pier, wave model, `d2-g1c-wave`, Metal System Trace): GPU busy 211.7 ms a frame, compute
182.1 (`a2fcc356` 53.2, about 210 other dispatches about 128), draws 31.5, blits 5.4.

| Wave | Lane | Status | Result | Open |
|---|---|---|---|---|
| D3 draw cost | diagnosis | **merged** `f38ee3a6` (lead re-ran gates, workspace 5629/0) | vertex time was NoContraction's `[[clang::optnone]]` helpers (10–111x); CPU drawing ~54 ms a frame; ranked routes in `docs/waves/D3.md` | pass names, the command thread's blocked time |
| F1 per-op rounding | fix | **merged** `74d1cd43` (lead re-ran gates, workspace 5638/0) | MoltenVK fast math "never" plus `fma(l,r,-0.0)` products instead of NoContraction (KosmicKrisp keeps the decoration). Pier A/B: frame median 314 → 274 ms, GPU 233.6 → 184.2, vertex 29.0 → 11.4, compute 202 → 167; `a2fcc356` wave 87 → 68, lane 86 → 49 ms; bytes equal per-op rounding. `docs/waves/F1.md` | the lane path's 8 words on KosmicKrisp; the wave model fails pipeline creation on KosmicKrisp (before F1 too) |
| L1-GFX7 shadPS4 approach | G | **merged** `909c2744` (lead re-ran gates, workspace 5667/0; pier captures compared by the lead) | gfx7 compute on the lane path by default; W3's stream; in-place binding. Pier A/B: compute 160.7 → 32.4 ms, frame median 280 → 172 ms, GPU 29% busy. `docs/waves/L1-GFX7.md` | the frame is CPU-bound; Second Son not run on it |
| R1-DRAW draw-side CPU | C/G | **stopped, not merged** (`psxrs-r1` / `r1`, `ee1cc529`, local) | no gain proven: CPU drawing 54.5 ms base, 55.8 after step 1 (noise); step 2's trace invalid (NFSMWRecomp ran beside it). `docs/waves/R1-DRAW.md` on the branch | does not include `909c2744`; see docs/17 §3 |

**Earlier session close:** docs/17 preserves that checkpoint. Current state and
resume instructions are in `docs/19-MACOS-HANDOFF.md`.

The branch `m7b-bisect-wip` (`00bbc889`) holds an older, unmerged bisect harness.

**CI-MAC, 2026-12-11 (merged).** The hosted `macos` job was red from 11:15Z at `cargo fmt --all
--check`: four files in commits `706c40d3`, `cc9c8724` and `18eae7e2` were formatted file by file
and not with `cargo fmt`. Wave `ci` (`5b78dfaf`, `2ed09b09`; `docs/waves/CI-MAC.md`) ran `cargo fmt
--all`; clippy and the workspace tests needed no change (6606/0, 41 ignored, no device). The lead
re-ran fmt, workspace clippy and the gpu and translator tests (5031/0) in the wave's worktree. Side
finding, open: cargo warns of the unused dependency `runtime` in `crates/translator/Cargo.toml`.
Rule from it: before a push the lead runs what CI runs, `cargo fmt --all --check` first.

**GFX-FL, 2026-12-11 (accepted; worked in the main tree on `macos`).** First Light's picture, four
defects fixed (`docs/waves/GFX-FL.md`): a dispatch's image store ignored the T#'s channel selects,
red and blue exchanged (`6c4efa28`); the sampler's `FORCE_DEGAMMA` was ignored, washed picture and
grain (`35cdacf0`); a gfx7 compressed export of UNORM16 was read as halves, black characters
(`1db2394d`); a `v_interp` pair under a narrowed EXEC wrote every lane, green patches (`9a050c3a`).
The lead re-ran fmt, workspace clippy and the workspace tests (6687/0, no device) and compared the
pier sheets of `g15-walk` with the run before the wave. Slips reported by the wave: three files
edited by script, one build and one test run outside the lock, the wave doc started late. Open
rows from it: pale upright bands in pier gameplay (`g15-walk` 018–024); one frame of bright pink
hair in the camera turn (017); degamma not applied to dispatch samples or register-built samplers;
gfx7 Uint16/Sint16 compressed exports; the gfx10 masked interpolation pair unchecked; gpu device
binaries beyond the known eight failing on MoltenVK, not compared with a base build, and the
device suite not re-run after `9a050c3a`.

**GFX2-FL, 2026-12-11 (merged; `docs/waves/GFX2-FL.md`).** The pier's pale upright bands: the
lighting dispatch stored 1920x1080 through a T# at an address whose device target was still the
frame before's 1024x576, so only a corner was written and the draws after stretched it; the target
is now remade at the T#'s size (`6060dff7`). `FORCE_DEGAMMA` also decodes what a dispatch samples
(`28737a80`); gfx7 integer compressed exports keep their words (`980bd705`); a gfx10 masked
interpolation test, no defect (`f2604652`); the diagnostic `PSXRS_DIAG_AT` and the scenario
`firstlight-turn` (`1316151d`). The lead re-ran fmt, workspace clippy and the workspace tests
(6726/0, no device) and compared the wave's captures before and after the band fix. Closed without
a fix, on the wave's evidence: the dark frame with bright hair after the camera turn is the game's
own exposure scale (about 16 in the glare, 84 on the dark dock); the older rows of docs/16 do not
show in fresh captures. Open: no console capture of that dark frame; the gpu device binaries'
failures on MoltenVK were classified by message (geometry shaders, a Metal buffer-location error
in 17 wave compute tests, no bindless image arrays, NaN and signed-zero results), not by a run at
the base commit; integer exports have no device test. Slips reported: one chained job held the
lock about 40 minutes before the wave stopped it; a module line removed and restored during a
running test.

**FPS-FL, 2026-12-11 (merged; `docs/waves/FPS-FL.md`).** First Light's pier, median frame time by
the scripted walk: 133 ms at the wave's base, 94.5 ms at its end (wave's runs `fl0-base`,
`fl4-awake-translator`); 100 ms on the lead's acceptance walk of the wave merged with GFX-FL and
GFX2-FL (`acc1-merged`, load average 23.8 at its start; picture compared by the lead with
`g15-walk`). The street at the walk's end: about 108 ms on the same run. Landed: macOS no longer
naps the game when its window is covered (`248d7234`; every earlier timed run could hold napped
stretches at priority 4, so earlier numbers above about 250 ms are suspect); packed float32 and
vector moves at the call site in the lifted C (`c92d7bf1`, needs the game image rebuilt; guest
render thread 71 to 42 ms busy a frame, pier median unchanged); the gpu steps in one commit
(`4ce22db3`): compute texels re-read by written pages, GDS DMA transfers made by the queue,
diagnostic variables read once, no lock on a host read with nothing in flight, one send a
submission, live-read draws sent once, the renderer's maps off SipHash, the lane pool and rings a
frame's size, sixteen wave runs. Disproved and not landed: a label waiting only for the runs before
it; a lane dispatch landing only the labels its ranges reach (9 ms worse). The lead re-ran fmt,
workspace clippy, the workspace tests (6906/0, no device) and the style test on the merged tree.
What bounds the frame now, by the wave: draw CPU about 45 ms (1,415 draws at about 34 µs), the
wait for the recorder before dispatches 10 ms, the wait for labels' batches 10 ms, the guest's own
render thread 42 ms, device work 48 ms. Open: each gpu step's own share was not measured; the nap
mechanism is inferred; two submits a frame where there were five, cause not found; every walk,
the base too, ends `failed` in `result.json` on `os: mutex unlock refused 0x80020001` (32 lines at
start-up) and MoltenVK's `MTLCounterSampleBuffer` messages. Slips reported: the wave stopped at
94.5 ms with named costs left because its context ran out; the gpu steps are one commit; one
heredoc append to the wave doc.

**`origin/gameplay-60fps` merged into `macos`, 2026-12-11 (`c768e52b`, 15 commits, no
conflicts).** It brings W-FLWIN (First Light on Windows, `docs/waves/FLWIN.md`): images and their
memory kept for the next image made the same way (`resources/image_pool.rs`, `memory_pool.rs`;
on every host), a lane dispatch's small ranges copied by choice on a discrete card only
(`wave_lane_copy_plan.rs`; the Mac's GPU is not one), SPIR-V the validator takes (a 64-bit highest
bit from two halves, the front face declared once, float views not known past their block), the
wave model's own views of guest sections, an adaptive mutex's relock by its owner answered
`EDEADLK` in the lift runner, `__cpuid_count` lvalues. The lead read the source changes and ran
fmt, workspace clippy, the workspace tests (7215/0, no device) and the style test on the merge.
Not run on the Mac: the device suite and a game walk with the image pool (FPS2-FL takes the merge
into its branch and reports). The runner and translator changes need the game image rebuilt.

**FPS2-FL, 2026-12-11 (merged; `docs/waves/FPS2-FL.md`).** First Light's pier: 96.0 ms at the
wave's base (`f2-1-base`), 61.1 ms at its end (`f2-8-final`); 67 ms on the lead's acceptance walk
(`acc2-fps2`, load average 1.6; the wave saw the same 67 ms level in two of its runs; the walk
back after the pier about 65 ms; picture compared by the lead). Most of the drop is the merge of
`gameplay-60fps` (the image and memory pools): one step alone measured 91.65 ms before that merge
and 61.45 ms after. The wave's own: put-off end-of-pipe labels land from a `gpu-labels` thread
when their batch and the runs before them are done (about 4 ms at the pier); a lane dispatch that
only reads a put-off label has the queue write the word ahead (no drop at the pier, about 10 ms in
the walk back, on few runs); step 1 (lane dispatches send live-read draws only where they store)
showed no drop and is switched off, its plumbing left in. The lead re-ran fmt, workspace clippy,
the workspace tests (7221/0) and the style test. The submit thread still bounds the frame and is
never idle: draws 38 ms a frame over about 1,425 draws, dispatch waits 13%, present 4%. Open:
`label_ahead` has no device test; device time a frame not measured since the merge; why the pier
sits at 61 or 67 ms from run to run; `os: mutex unlock refused` still printed at start-up (32
lines) so every walk ends `failed`; `lift thread halted thread=1 … rip=7fff000000000048` at quit,
also in runs before this wave; step 1's leftover plumbing. Slips reported: steps not one commit
each; twenty wait loops left running (`until ! pgrep -f` matched its own shell), stopped by the
lead by PID.

**FAULT-FL (2026-12-11, merged `d973308c`; roadmap WP6's fault triage; `docs/waves/FAULT-FL.md`).**
The three faults that made every First Light walk end `failed`. (1) `os: mutex unlock refused`:
the title relocks an error-checking mutex it holds (EDEADLK), unlocks in the inner function, and
its outer unlock is EPERM; the console answers the same (FreeBSD libthr; reference-matched
shadPS4 `mutex.cpp`), the answers are unchanged, and that one sequence is no longer reported as a
lost owner (`os/src/startup_mutex/object.rs`); any other refused unlock still is. (2) `lift
thread halted thread=1` at quit: main ended by the host inside an import is not a halt of its
own (`runner_macos_c/entry.rs`, `transport.rs`). (3) MoltenVK's `MTLCounterSampleBuffer`
errors: Commands share timestamp query pools on macOS (`resources/timestamp_pools.rs`). Lead's
gates on `f5302917`: fmt 0, clippy 0, workspace tests 7,426/0, style 0. Lead's walks: the first
in the wave's folder ended `failed` on two `game capture unavailable: no retained game frame`
(cold cache), none of the three faults; the second, `acc-fault2`, ended `"success": true` with no
runtime faults, pier 62.2 ms, picture as the base's. The wave's agent was stopped by the owner
before its final walk; the lead finished acceptance. Open: the capture fault on a cold cache; the
Windows runner's own copy of the watch (`runner_transport_c/sync.rs`) prints the refusal for the
same sequence; `VK_INCOMPLETE` pipeline-cache lines at a run's end (not scanned); longer routes
not run.

**Second merge of `origin/gameplay-60fps` (2026-12-11, at `874e833e`, 30 commits: W-FLWIN rounds
2 to 4).** Brings the read pool by size class, lane ranges bound in place across the import
grid, one scratch slot for a range bound twice, compute programs keyed by number, fine timers
only with `PSXRS_LIFT_PROGRESS=2`, the device-fault record, a host-stopped run ending clean,
and the Windows-only write-watch and mimalloc changes. One conflict, the imports of
`renderer/compute_state.rs` (theirs taken, less `os::GuestAccess`, which `macos`'s signature no
longer uses). Lead's gates on the merged tree: fmt 0, clippy 0, workspace tests 7,542/0, style
0; binary and First Light image rebuilt in the main tree. Walks: `acc-merge2` (cold modules,
load 8.3) ended `failed` on two `game capture unavailable` lines, pier 58.7 ms; `acc-merge2b`
(load 4.6) ended `"success": true`, no runtime faults, pier median 58.5 ms (windows 58.0 to
69.2), picture as before. The pier was 62.2 ms on the same day's `acc-fault2` before the merge;
one run each side, so the 3.7 ms is not an interleaved A/B.

**DEV3-FL (2026-12-11, roadmap WP4; branch `dev3`, merged with DEV4-FL below; `docs/waves/DEV3-FL.md`).**
No reduction in device time: 34.1 ms a frame by encoder unions against 16.7 ms. Step A (lane
dispatches recorded together) and step B (a thread leaves a loop where its lane bit is clear;
254 exits in 289 loops) both disproved by Metal traces of the running game and reverted; step
B's gain existed only on a blank-input bench (WP4's falsifier). Kept: `PSXRS_DIAG_PASS_LIST`
(`cd218c29`). Named for the next wave: render passes 18.8 ms, five passes 9.8 ms of it, two
single draws of a 42,648-word pixel module 1.9 to 2.4 and 4.9 to 5.5 ms; the lighting lane
9.2 ms; neither timed with the game's real inputs yet.

**DEV4-FL (2026-12-11, roadmap WP4; branch `dev3`, merged with DEV3-FL's diagnostic;
`docs/waves/DEV4-FL.md`).** The device's frame is still 33.6 to 34.7 ms against 16.7. Kept:
`PSXRS_DIAG_MODULE_SWAP` (`98661b1b`, a hand-edited module run in the game with its real
inputs) and `0ebc9f63` (a barrier the translator adds names workgroup memory alone): the
lighting lane 9.3 to 8.85 ms in six of six traces; the device's union at an equal pass count
34.00 and 33.59 against 34.36 and 33.82 ms, one walk each side; frame time not lower. WP4's
gate is met for the encoder and only weakly for the whole scene; kept because nothing got
slower and the pictures match by eye (bit-exact outputs unproven). Disproved with real inputs:
loop turns, branches put back (lighting kernel and the heaviest pixel module), fewer barriers
(any one group barrier costs about 2.5 ms, the other sixteen about 1 ms). Lead's gate on
`0ebc9f63`: fmt, clippy, 7,588 tests with 0 failed, style; walk `acc-dev4` (same binary)
`"success": true`, no runtime faults, pier windows at two levels again (about 59.7 and
64.3 ms), picture as before. Left for WP4: render passes 18.6 to 19.3 ms (no draw record or
bench exists), the lighting dispatch's 2.5 ms (cut at its last barrier) and 5.4 ms of
straight-line work, one-group dispatches 4.4 ms, image copies 3.6 ms.

**Third `gameplay-60fps` merge (2026-12-11; `origin/gameplay-60fps` at `15328f22`, the W-FLWIN
stall and draw waves, `docs/waves/FLWIN-STALL.md`, `FLWIN-DRAW.md`).** No conflict. Read by
the lead: the two wave docs and the two mechanisms that also run here, imports ahead
(`render/guest_prefetch.rs`) and the upload slots (`render/texture_uploads.rs`: on this host
each upload is still waited for); the rest was not read line by line. Lead's gate on the
merged tree: fmt, clippy, 7,639 tests with 0 failed, style; binary and image rebuilt. Walk
`acc-merge3` (cold module store) ended failed on the known `game capture unavailable: no
retained game frame`; `acc-merge3b` on the same binary `"success": true`, no runtime faults.
Pier windows 21 to 40: 55.3 to 56.1 ms in 19 of 20 in both walks (one level, not two), against
58.5 ms on `acc-merge2b` and 59.7 and 64.3 ms on `acc-dev4`; one binary each side, not an
interleaved A/B, and the render-pass wave's builds ran beside them. `016-pier` beside
`acc-merge2b`'s: the same picture.

**FPS3-FL closed, not merged (2026-12-11, roadmap WP3; branch `fps3` kept as the record,
`docs/waves/FPS3-FL.md` there).** Step 1 (`2121f1ff`, a draw's request) conflicts with the
third merge's draw wave in `bound.rs`, `draw_looks.rs` and `pool.rs`, which covers the same
ground (copied buffers kept through the write watch, one `Shared` a distinct module); dropped.
Step 2 (`15c599c1`, the command thread looks for its next job before it sleeps) was carried
alone onto `17a9f472` (gates passed: 7,642 tests, 0 failed) and walked beside the base on one
image, back to back: step 55.9 ms (`fps4-a`, windows 55.6 to 56.4, load 4.7), base 56.7 ms
(`fps4-b`, 56.2 to 57.3, load 4.6), and the same base 55.8 ms an hour before (`acc-merge3b`).
The step is inside the base's own spread, so by its own falsifier (the pier's median does not
fall) it is not kept; its cost was a core kept busy. The wave's 1.9 ms was measured on
`8f471196`, before the draw wave.

**DEV5-FL (2026-12-12, roadmap WP4; branch `dev5`, merged; `docs/waves/DEV5-FL.md`).** By the
wave's traces at 285 and 345 s: render passes 19.18 and 18.63 to 14.26 and 14.53 ms, the
lighting lane 8.84 and 8.71 to about 7.7, image copies 3.60 and 3.51 to 3.25 and 3.31, the
device busy 34.25 and 33.25 to 29.14 and 29.45 ms a frame (budget 16.7). Kept: a draw record
and replay bench (`21486deb`; within 6% a draw of the game, used for differences of 15% or
more); one `OpArrayLength` a buffer at entry and each buffer load in a block entered only
inside its range (`a7f3082e`, every module of every stage; bench colour digests equal); a
depth target a draw only tests against keeps its copy (`f7a0af20`); a draw that samples a
shared copy of its depth continues the pass (`5d498c35`). Lead's gate, with `macos`
(`03c54a81`) merged in and one test of the wave's fitted to the merged `StreamBytes`: fmt,
clippy, 7,732 tests with 0 failed, style. Walks back to back, each `"success": true` with
no runtime faults, pier windows 22 to 40: the wave 49.7 to 50.3 (cold), 49.5 to 50.3 and
49.7 to 50.7 ms; `macos` between them 54.8 to 55.6 ms (`acc-dev5-base`). Sheets of
`acc-dev5-b` and `acc-dev5-base` read side by side: title, loading, both faces, the pier;
the same. Open from the wave: the pass step joined 17 passes a frame where about 9 were
expected, the others not named; five `platform::render` device tests fail on MoltenVK and
were not run on the base; `PSXRS_DIAG_DRAW_BURST` did not help and is still in the code;
KosmicKrisp not run. Next, named by the wave: stores, atomic updates and guest or shared words
still use the two-select guard (the lighting lane and the dispatches).

**Fourth `gameplay-60fps` merge (`0d648f14`):** W-FLWIN write-back, reference and binding-thread
waves (`docs/waves/FLWIN-BACK.md`, `FLWIN-REF.md`, `FLWIN-BIND.md`): a draw's reads on a
binding thread, device-kept lane copies, `fragmentStoresAndAtomics` and
`vertexPipelineStoresAndAtomics` on where supported. Clean merge; fmt, clippy, 7,821 tests with
0 failed, style. Pier windows 22 to 40: 50.3 and 51.1 ms against 49.5 to 50.7 before, so no
change on the Mac (its limit is not the command thread). The lead ran these gates and two
walks while DEV6-FL waited on the machine; the owner objected, and later merges of this kind go
to the running agent.

**MOV-FL (merged):** First Light's movies stuttered because VideoToolbox returns pictures in
decode order and the game shows each as it arrives: before, about two picture changes in three
went backward or skipped ahead (boot film 128 / 120 / 118 forward / backward / skip; cutscene
550 / 519 / 524). `videodec::in_display_order` reads the H.264 headers (SPS, VUI, picture order
count) and holds back the stream's reorder depth; after, 365 / 0 / 1 and 1,592 / 0 / 1 (the one
skip is each film's last picture, never sent by the game). The flush call now reads its own
arguments, so the end of each film is no longer lost. Frame intervals unchanged (about 33 ms
median). 17 new tests, an opt-in test on the real cutscene file; the wave's gates on its final
tree, which merges into `macos` with no change of base: fmt, clippy, 7,839 passed 0 failed,
style. Second Son's films play through the new path. Open: the remaining 0.1 to 6% of frames
shown twice or skipped follow the flip completing on present rather than on the vblank
(`video_out_flip/pacing.rs`); audio not heard; MMCO 5 and interlaced streams not handled.

**DEV6-FL (merged):** the first agent was stopped by the owner after steps 1 to 5 (store and
atomic guard forms disproved; the small dispatches' cost is their bodies; the cut designed);
a fresh agent took over on the merged base and built three changes, each checked by one trace
walk. (1) The lighting kernel cut at its last barrier into two dispatches: the first half
stores the values the second needs and the group's shared memory to a kept buffer (577 MB,
1 GiB rounded), the second runs with no barrier; lane plus joined encoder 11.9 to 10.3 ms; light
lists hold the same indices in another order (atomic append order), all else identical.
(2) A colour target a draw masks off keeps its copy: image copies 3.3 to 3.05 ms.
(3) Lane loads at a constant dword the binding holds are unguarded: lane −0.2 ms, the frame
within the walks' spread. Native subgroup forms not built (already used; 64-lane waves on a
32-wide subgroup need the exchange). Whole device frame 28.9 to 26.8 ms; pier 50.7 to 49.5 ms;
picture within base-to-base difference. Lead's gate on `macos` with MOV-FL merged: fmt,
clippy, 7,874 passed 0 failed, style. Slips: the agent rewrote files with `sed -i` and a
python one-off against the editing rule; the lead did the same for two roadmap lines (MOV-FL).
Open: the cut's buffer memory pressure; whether a later draw depends on light-list order.

**REC-FL (merged):** WP3. Base walk (`sample` at the pier): the command thread is the only one
with no idle time (17.9 ms busy, 30.6 waiting, `bind-waits` 11.0 of it on the binding thread,
26.4 busy); recorder 22.7, guest render thread 24.9. Kept: a batch's `vkQueueSubmit`
(MoltenVK's encoding) on a gpu-submit thread, its place in the queue order reserved on the
recorder; recorder 22.7 to 17.7 ms, pier 49.1 to 48.4 ms, GPU frame 27.15 to 26.67, picture
unchanged. Encoding on worker threads is not possible here: MoltenVK's prefill is off on a
device with update-after-bind, and with it on one-time buffers submit empty. Reverted with
numbers: the pipeline resolved once as a draw is queued (recorder pipeline 1.68 to 0.27 ms, pier
unchanged); equal binds skipped plus the pixel set pushed (`VK_KHR_push_descriptor`): the
device hung about 15 s into the walk, half not bisected, not retried (at most 0.5 ms on a
thread that does not set the frame). The wave's gates on its final tree, merged with no change
of base: fmt, clippy, workspace tests, style. Slip: one `sed -i` on `driver_settings.rs`,
discarded with the prefill code, in no commit.

**BIND-FL (merged):** WP3, with `gameplay-60fps` round 3 merged in (FLWIN-REF R7 kept: unchanged
pipeline, scissor and blend not bound again in a pass). Pier 49.4 to 45.7 ms (repeat 45.9).
(0b) The R12 diagnostic named every packet on the command thread (14.7 ms a frame); a packet is
named only when retirements are counted: command thread 33.4 to 18.3 ms busy, pier 48.5.
(1) The binding thread in two pipelined stages, `gpu-looks` (first pass, batched looks) and
`gpu-binds` (reads, binds, hand-off), stream order, a 512-draw queue, drains wait on both:
bind-waits 12.0 to 7.0 ms a frame, pier 45.9. Reverted with numbers: one look per armed texture
range per frame (23.1 M uses took a kept answer, the pier unchanged: asking the guard costs what
the Mac's look did); docs/09 §6.2 left as it was, the code in `fa46f612`. Indirect draws on the
device not the pier's (0.3 ms). Wave's gates on its final tree, merged with no change of base:
fmt, clippy, 7,936 passed 0 failed, style; watch check 0 disagreements. Open: `bind-final`
ended on `lift guest halted (exit 1)` at quit after all steps (seen before, `g9-walk`; the
repeat was clean); no thread is near full (busiest 24 to 26 of 45.7 ms), the frame is a chain
of waits: 11.2 ms a frame on sent batches, 7.3 on binding drains.

**WAIT-FL (merged):** WP2. Four wait removals each moved the wait and left the frame (pier
45.5; 46.1, 45.9, 45.7, 46.6), reverted with numbers: a dispatch not draining earlier draws, a
wave dispatch's labels queued ahead, image wave dispatches sent unwaited, a per-run retirement.
A gap diagnostic (`PSXRS_DIAG_GPU_GAPS=1`) then showed the device idle about 19 ms a pier frame
in ~0.5 ms gaps, one before nearly each of ~47 `vkQueueSubmit` calls a frame, Metal's queue
thread in the kernel submit. Kept: reserved submissions joined into one `vkQueueSubmit` with
several command buffers, each proved by the last one's fence (MoltenVK signals the timeline
before its completion handlers read the query pools); a run reserved while the device is busy
held and sent with the next batch, never while a thread waits on it (`command_waiters.rs`); no
order lock held while MoltenVK encodes. Submits 47 to 21.5 a frame, device idle 19.5 to 16.4 ms,
pier 45.5 to 43.8 ms; pier capture matches the base (lead read both). The wave's gates on its
final tree, merged with no change of base: fmt, clippy, workspace tests, style; final walk with
`PSXRS_WATCH_CHECK=1` 0 disagreements. Open: batch-waits rose 2.7 ms (a waited batch waits for
the group's fence; next: prove by timeline, wait for the fence only before reuse); the image
dispatch's drain (4.6 ms a frame) not moved to the recorder; 69 opt-in device tests fail on
MoltenVK on the base and every change alike. Slips: three `sed -i` edits; a `git checkout --
crates` over uncommitted work.

**FEED-FL (merged, no frame change):** WP2. Pier 45.0 to 44.8 ms (same path; within the walks'
spread). Reverted with numbers: a joined batch proved by its timeline value (three forms: 47.2,
46.8, 45.0 ms; the timeline only answers the completion handlers' latency earlier, which is not
on the frame's path); image wave dispatches made later in stream order (never applied: the
pier's drain is one lane-path dispatch a frame waiting for about 985 draws, 3.9 ms of the 7.3 ms
bind-waits; the wave dispatches with images write guest memory). Kept: WAIT-FL's hold and join
chosen once from the driver (`driver_settings::joins_submissions`), on for MoltenVK only, the
pre-WAIT-FL submit path elsewhere, for Windows (RTX 5090: 29.4 to 29.7 fps with both, 31.8 to
32.2 with neither). Merged in: `gameplay-60fps` wave-flmovie (Media Foundation sceVideodec on
Windows, `VideoDecoder::display_order()`). Gates: fmt, clippy, workspace tests (one style
failure, fixed by a comment-only change, style test then passed). Next named: the lane-path
dispatch made later behind the binding stages. Owner, same day: reference code is ported (GPL
included), psxrs stays MIT, no credit steps; ISSREF (study of an outside Second Son Mac port)
planned and reviewed.

**ISSREF (merged):** a port of an outside Second Son Mac port's working pieces
(docs/waves/ISSREF.md; plan reviewed by the lead and, for Windows regressions, by the
gameplay-60fps lead, section 9). Pier 44.9 to 38.9-39.4 ms. Kept: psxrs's own MoltenVK 1.4.2
with the reference's patches plus a render-encoder fence chain (`scripts/build/moltenvk_mac.sh`,
output `build/moltenvk/`; **runs select it with
`VK_DRIVER_FILES=$PWD/build/moltenvk/MoltenVK_icd.json`**; the SDK driver stays the fallback and
every patched behaviour switches on only when the device reports this build); prefill for PS4
titles with update-after-bind off on MoltenVK (43.7); concurrent lane dispatch on MoltenVK
(41.6; device busy 27.4 to 23.5 ms); two frames in flight for First Light through a per-title
patch table of five hooks, refusing by name on a byte mismatch, on by default on the Mac
(40.9), with the Windows `lx_hook` route from gameplay-60fps (`wave-flhook`) merged in; labels
landed by event with a polling thread on MoltenVK (40.1; end-of-pipe waits 1.4 s to 0 per 10 s);
the fence chain in place of the per-submission timeline wait (39.6); the GPU P-state
diagnostic (`PSXRS_DIAG_GPU_PSTATE=1`; state 8 of 15 is this GPU's normal point at the pier).
Reverted: the clock filler (no clock gain, 1 ms slower forced on). Off by default, kept for the
Windows A/B: the lane-path dispatch made later (8b; 47 to 50 ms on, the looking thread 85 % busy
and the clock down to state 5). Unfinished on `issref-item6-wip` (`53bd15bf`, pushed):
framebuffer fetch (29 % of target reads are own-pixel; MoltenVK refused the pipelines, an
input-attachment index naming no colour format). Not done (section 11): item 8 (no read-backs at
the pier), the gameplay gaps (OpArrayLength, vertex-loop cap, targetless draws, in-wave buffer
exchange, fast-cleared depth, NaN guard), 7, 10, 9. The wave's gates on its final tree,
merged with no change of base: fmt, clippy, 8,482 passed 0 failed, style. The patched MoltenVK
fails no device test the SDK passes. Slips: one `sed -i`; a test build and one stale-binary walk
outside the rules; two files over the line limit until the final gate. Owner stopped the wave
at about four hours.

**8b reverted:** the lane-path dispatch made later lost on Windows too (bus 04 pier 33.3 to
31.8 fps with it on; bind waits per draw 3.2 to 11.1 µs), so its four commits are reverted on
`macos`, with `binds_late.rs` from the wrap-up's line split. The gpu crate matches its pre-8b
tree apart from one shortened doc comment.

Process: each wave merges into `macos` only after the lead (§7) re-runs its gate independently.

**Combined Mac verification (closed)**: detached `28c98ed4`, no GPU or game.
CPU gates sequential, 600 s each, all passed (9067 tests, 41 ignored).
PIDs and results in `docs/waves/FLMAC-VERIFY.md`:

```sh
cargo fmt --all --check
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```
