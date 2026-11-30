# 01 - Plan

psxrs: a standalone, clean Rust implementation with two CPU backends for PlayStation 4 and PlayStation
5 games: **x86-64 → C lift** (primary, native and Web-capable) and **run in place** (secondary native
fast path). Both share reimplemented system libraries, a PM4/GCN-and-RDNA Vulkan GPU stack, the same
front/harness contract, and the nxrs launcher at the end. Sources:
docs/02-PS4-RECOMP-STUDY.md (the nxrs study this plan was born from, kept verbatim as the record),
docs/00 (rules), docs/04 (how work is delegated), docs/05 (the ledger of slices).

## 0. Where the decisions stand (2026-11-29)

| Question | Now | From |
|---|---|---|
| Inside nxrs or separate | **A separate project**, porting pieces from nxrs; no git or path dependency on nxrs | docs/02 §0, §6.2 |
| Fork or clean | **A clean implementation**; rps5e, AnyPS5, PS4Recomp, shadPS4 and pkg-to-anyps5 are references | docs/02 §0 |
| CPU paths | **C-lift is primary**: nxrs's techniques (registers in locals, lazy flags, jump-table solving, resumable functions), compiled native and wasm. **Run in place is a secondary native backend** in separate relinker/runtime crates: build-time AMD lowering and Windows PE output, with runtime TLS/red-zone/SIGILL support. Both use one HLE `Args` boundary, GPU, front and harness; both are tested on the same title/scenario. A title can build either or both | owner, 2026-11-29; docs/02 §5.3.4 |
| Consoles | **Both from day one**; PS4 first for the GPU, PS5 alongside where it costs little | docs/02 §0 |
| Shaders | Our own GCN/RDNA → SPIR-V, one IR with a per-generation decoder (the AnyPS5 design) | docs/02 §0 |
| Licence | MIT; the two fake-package RSA keys as source constants in our own layout | docs/02 §12.5 |
| Style rules | nxrs's launcher rules on every psxrs crate from the first commit; docs numbered from 00 | docs/02 §12.1 |

## 0.1 What the AnyPS5 test changed (2026-11-29)

Before this repo existed, the study's lead took the owner's own dumps through released and branch AnyPS5
(Limbo's stack, `ps4/limbo-gpu` at `4562537`, Windows). Result for **inFAMOUS Second Son (CUSA00223)**,
a retail PS4 dump, on Windows:

- converts fully (Linux output unmodified; Windows output needs upstream's one-line acceptance of PS4's
  fixed-base ELF type in `WindowsLoadImage`);
- the PS4 system libraries build on Windows (368 `.prx`, GCC required for the libs: they use GCC's
  `__builtin_sysv_va_*`; the relinker builds fine with clang);
- the relinked game **launches, loads the full PS4 library stack, opens a Vulkan window on the RTX 5090,
  connects a DualSense, compiles shaders, and loads its own archives**;
- then stops at `sceGnmMapComputeQueue` / `sceGnmDingDong` — PS4 GNM compute queues are not implemented
  upstream yet. With no-op stand-ins the title runs until it waits on a compute-raised label, then hangs
  or exits cleanly. Black screen: no flip is ever submitted.

Consequences, recorded as facts:

1. **Run in place reached product shape but not a playable frame on this title** — relink, boot, GPU
   stack, pad and filesystem worked; GNM compute queues did not. It is therefore retained as a tested
   secondary backend, not accepted as the only CPU path.
2. **The frontier is shared**: every gap found is a gap psxrs would also hit. Upstreaming fixes and
   watching AnyPS5's PS4 stack is part of psxrs's plan, not a distraction from it.
3. Concrete upstreamable findings from that session (candidate contributions): the Windows
   fixed-base-ELF acceptance, `libSceGnmDriver.prx`'s Windows import table still carrying `_nid_postfix`
   names (no Windows run of it upstream ever loaded it — their PS4 runs are Linux), the missing
   `libSceGnmDriver_padebug.prx` file name, PS4 `VideoOutColorSettings` size (8 bytes) in the `_`
   wrappers, and `sceGnmMapComputeQueue`/`sceGnmDingDong`.

## 1. The shape

```
crates/
  package/   consoles' containers and metadata → Game          (PKG4 first, then P2–P3)
  front/     window, log, ini, capture                          (P1; input at X8)
  config/    the per-game ini                                   (P1)
  build/     psxrs-build: CLI; later compile and link           (PKG4; X4+)
  loader/    SELF→ELF, PRXs, NIDs, relocations, census          (X2+)
  translator/ the x86-64 → C lifter (L-waves)                    (L1+)
  runtime/   lifted-C runtime: Cpu, dispatch, threads, memory    (L1+)
  relinker/  run-in-place backend: x86 patching, PE output, NID imports  (R1+)
  runtime_native/ identity memory, sysv64 bridge, TLS/red-zone/SIGILL    (R0+)
  os/        libkernel, libc, Sce* libraries, VFS, saves; pad, audio, movies (X5+)
  gpu/       PM4 executor, Vulkan (ash), tiling, present        (X6+)
  shader/    GCN (gfx7) and RDNA (gfx10) decoders → one IR → SPIR-V   (X3+)
```

Pieces ported from nxrs are copied once at a recorded commit (a `PROVENANCE.tsv` row each; no git or path
dependency). Everything else is written new against the references.

## 2. The slices

**Package lane (PS4 and PS5).** Nothing runs a game until both consoles' packages read. Shared readers
(`bytes`, `cnt`, `sfo`, `pkg` container) are owned by the PS4 wave; the PS5 wave builds on them at merge.
Full file lists: docs/02 §12.3–12.4.

| Slice | Builds | Verified by |
|---|---|---|
| **PKG4** (PS4) | `bytes` + `cnt` (the shared `\x7FCNT` reader) + `sfo` + `pkg` container + `crypto/` (DK3 keyset, image-key chain, FakeKeyset → EKPFS, HMAC PFS keys, AES-XTS sectors) + `pfsc` (zlib blocks) + `pfs_inner` (inodes, dirents, tree) + `selfelf` unwrap; `build info <pkg>` + `list <pkg>` | on the owner's Senran Kagura dump: `info` prints PS4, `CUSA03235`, title, version, content id; `list` names every inner file including `eboot.bin`; `eboot.bin` reads and unwraps to a plain ELF; a retail package (bad DK3/FakeKeyset decrypt) is refused by name |
| **PKG5** (PS5) | `fih` + `naps` (two CblockInfo placements) + `inner` (tail superblock search) + `kraken` (memcpy, Huffman) + `param_json`; reuses `cnt`, `selfelf`, `pfs` core | on the owner's GTA VI dump: `info` prints PS5, `PPSA38500`, title, version; `list` names every file; every listed file hash-equal to the owner's extracted folder; `source\eboot.bin` byte-equal (SHA-256) |
| **KRAKEN-FULL** | tANS, RLE, recursive entropy; parallel decode; read-in-place VFS backend | every GTA VI file decodes hash-equal; throughput vs pkg-to-anyps5's 55 MB/s per thread |
| **P1** (shell + harness) | unified package/folder probe; nxrs-parity front: window, ini, `run.log`, keyboard/pads, control pipe, metrics/stats, captures, help, graceful exit; the same scenario/report harness contract as nxrs (`play.py`, `scenarios.toml`, `report.md`, contact sheets, route checks, anomaly timeline, `--faults`) | `info` on all owned inputs; `show` captures; shell scenario drives control/input, captures sheets and produces a report with the same fields as nxrs |

**X-steps (running a game).** Both CPU backends feed the same HLE/GPU/front boundary:

| Step | Proves | Verified by |
|---|---|---|
| **X1 Probes** | the PS4 address layout reserves on Windows before the GPU driver; a sysv64 call and callback; an `fs:` trampoline on a synthetic ELF | probe output; unit tests |
| **X2 Census** | a real title's folder opens offline: ELF, PRXs, imports, functions, patch sites by class | `psxrs-build info` extended, or a `census` verb |
| **X3 Shader spike** | slice 1, the 4-instruction compute shader, GCN gfx7 encodings: decode → IR → SPIR-V → Vulkan dispatch over 64 threads | buffer reads 0..63; timed → the shader estimate |
| **X4 Headless boot** | lifted C runs to `main`; the secondary run-in-place backend does the same through the identical HLE `Args` boundary | traces for both backends |
| **X5 Kernel/libc** | to `sceVideoOutOpen` and the first flip, headless | the trace |
| **X6 First frame** | PM4 executor + present in the window | a capture of the first frame |
| **X7 Shaders** | slice 2 (full-screen copy), then the title's first real shaders | logos and menu |
| **X8 Audio, pad, movies, saves** | menu navigation with sound and movies | harness run |
| **X9 Gameplay** | first controllable gameplay at the FPS goal | same harness scenario on C-lift and run-in-place where supported; backend named in report |
| **X10 Launcher** | psxrs builds and plays from the nxrs launcher; docs/03 written | launcher-side tests; a build through it |

PS5's X2/X3 run beside PS4's (RDNA2/wave64 encodings, `param.json`, the FIH container) — both consoles
from day one, PS4 first.

## 3. Wave plan (the order work is delegated in)

One wave = one slice or step, its own doc in `docs/waves/`, its own branch, per docs/04. Lanes that can
overlap are marked. **PS4 pkg extraction goes first** (owner, 2026-11-29): the owned PS4 input is a
`.pkg`, so nothing else can start until it reads.

| Wave | Slice/step | Depends on | Notes |
|---|---|---|---|
| **W-PKG4** | PS4 fake-package extraction | — | merged; docs/waves/PKG4.md |
| **W-PKG5** | PS5 package extraction | W-PKG4 | merged; docs/waves/PKG5.md |
| **W-P1** | unified probe + **nxrs-parity front and harness** | W-PKG4, W-PKG5 | merged; shell/control/metrics/capture/input/report parity verified |
| **W-KRAKEN** | full Kraken, parallel decode, read-in-place VFS | W-PKG5 | merged; synthetic codec coverage + real package VFS/hash subset |
| **W-L1** | lifter integer core | — | merged; generated C differential + benchmark |
| **W-L2** | SIMD/FP/x87/MXCSR and wasm SIMD shape | W-L1 | merged; real census gate and specialized native fast paths |
| **W-L3** | exceptions/setjmp (resumable functions) | W-L1 | merged; explicit guest unwind and generated-C fixture |
| **W-R0** | run-in-place probes: address, sysv64, TLS, red zone, VEH | — | merged; synthetic Windows probes |
| **W-R1** | native relinker: ELF/PRX→PE, offline rewriting, NID manifests | W-R0, W-X2 | merged; synthetic executable + real conversion only, no real-title boot claim |
| **W-R2** | native runtime substrate: mapping, threads, TLS, dispatch/faults | W-R1 | merged; repeated synthetic package execution only |
| **W-R3** | backend parity: `--backend lift|native|both`, shared `Args`, build output and harness reporting | W-L2, W-R2, W-X5 | same title/scenario through both; differences reported, never hidden |
| **W-X2** | shared loader/census | W-PKG4 or a folder dump | merged; all four owned sources measured |
| **W-X3** | GCN/RDNA compute shader vertical slice | — | merged; SPIR-V + GPU 1 dispatch verified |
| **W-X4F** | shared `os` Args/NID/trace/startup foundation and build grammar | W-L1, W-R2, W-X2 | merged; no real boot claim |
| **W-X4-LIFT** | production C chunks/cache/link/runner | W-L3, W-X4F | report: G7 closed; real deterministic build and named shared-OS stop |
| **W-X4-NATIVE** | real import binding and startup metadata | W-R2, W-X4F | blocked: 421 host imports plus process/PRX/TLS/main metadata (G8) |
| **W-X4** | parity/main boundary | W-X4-LIFT, W-X4-NATIVE | both backends reach proven `main`/post-runtime boundary with comparable traces |
| **W-X5A** | startup memory/TLS/libc/sysmodule/synchronization HLE | W-X4 | merged; real trace reaches pthread create |
| **W-THREAD** | dual-backend guest-thread/callback transport | W-X5A | independent lift Cpu contexts + async import routing; native host-thread parity |
| **W-X5** | kernel/libc/startup HLE substrate | W-THREAD | merged; real trace crossed threads, sync, time, NP, system/user service, dialog, net and savedata with teardown proven; first flip re-scoped to W-X6 |
| **W-BRINGUP** | DUMPS per-title bring-up with the fix loop: enumerate `P:\Games\PS4\DUMPS` at run time, census each title, statically diff its import inventory against the HLE registry, implement missing HLE with per-function unit tests, then run the title for real and fix what the run exposes; repeat until the title's boundary is the GPU, not missing HLE | W-X5 | every title either boots to a GPU-side boundary or has a named structural failure being fixed in-wave; no hardcoded title list; fast inner loop per docs/04 §4 |
| **W-X6** | VideoOut HLE and PM4 executor to the first real flip | W-BRINGUP, W-X3 | |
| **W-X7** | real shaders | W-X6 | slice 2 first |
| **W-X8** | audio, physical pad, movies and saves through the existing P1 harness | W-X7 | closes physical-pad evidence gap; harness already exists |
| **W-X9** | gameplay | W-X8 | fix waves follow |
| **W-X10** | launcher integration + docs/03 | W-X9 | nxrs-side wave |
| **W-L4** | web lane (emcc, wasm64, workers) | W-L2, W-X5 | only when the owner wants Web Play |

Deferred until the owner asks: PS5 updates/DLC and delta patches; Pro modes. The lifter measurement wave
L0 is folded into W-L1 (the first hot-set timing comes out of the differential harness).

## 4. Open questions

- **Q4. Data**: copy `/app0` into the build folder (the nxrs rule) or read it in place? PS4 folders are
  tens of GB; reading in place avoids copies. Leans in place; decided at X5.
- **Q5. The first gameplay title**: Senran Kagura Estival Versus is the owned PS4 input and the P4
  vehicle; whether it is the first gameplay target (vs a title with known-good references) is decided
  before X9.
- **Q10. psxrs over AnyPS5**: answered by direction — our stack (Rust, the nxrs launcher and harness,
  MIT, control), with upstream fixes contributed where cheap. Revisited at X6: if AnyPS5 runs the owner's
  titles well by then, psxrs's scope can shrink to the launcher integration.
- **Q12. CPU backends**: answered — C-lift primary, run in place secondary; both are modular and tested.
