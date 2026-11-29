# 01 - Plan

psxrs: a standalone, clean Rust implementation that relinks PlayStation 4 and PlayStation 5 executables
into native Windows programs — the run-in-place model — with reimplemented system libraries, a
PM4/GCN-and-RDNA Vulkan GPU stack, and the nxrs launcher driving it at the end. Sources:
docs/02-PS4-RECOMP-STUDY.md (the nxrs study this plan was born from, kept verbatim as the record),
docs/00 (rules), docs/04 (how work is delegated), docs/05 (the ledger of slices).

## 0. Where the decisions stand (2026-11-29)

| Question | Now | From |
|---|---|---|
| Inside nxrs or separate | **A separate project**, porting pieces from nxrs; no git or path dependency on nxrs | docs/02 §0, §6.2 |
| Fork or clean | **A clean implementation**; rps5e, AnyPS5, PS4Recomp, shadPS4 and pkg-to-anyps5 are references | docs/02 §0 |
| CPU path | **C-lift**: the guest's x86-64 is lifted to C (nxrs's techniques — registers in locals, lazy flags, jump-table solving, resumable functions) and compiled by the bundled toolchain into the code DLL, native and wasm-capable. The L-waves (docs/02 §5.3, L0–L5) are the CPU lane. **Run in place was set aside** (owner, 2026-11-29): the AnyPS5 branch test reached only a black screen, so its precedent is not accepted; the C-lift also serves the Web target and follows the proven nxrs shape. Run in place may return later as a measured fast path for PS5 native (docs/02 §5.3.4) | the 2026-11-29 run-in-place decision; docs/02 §5's one-line dismissal of C |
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

1. **Run in place is proven at product shape on real retail PS4 code on Windows** — relink, boot, GPU
   stack, pad, filesystem. psxrs's CPU-path risk is retired; what remains is HLE breadth and the PS4 GPU
   (GNM) work, which psxrs must do itself either way.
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
| **P1** (shell) | probe for folders + both packages unified; `front` window (`show`); `config` ini | `info` on all three owner inputs; `show` opens the window with each icon (PrintWindow captures) |

**X-steps (running a game).** From docs/02 §6.2, adjusted to the run-in-place decision:

| Step | Proves | Verified by |
|---|---|---|
| **X1 Probes** | the PS4 address layout reserves on Windows before the GPU driver; a sysv64 call and callback; an `fs:` trampoline on a synthetic ELF | probe output; unit tests |
| **X2 Census** | a real title's folder opens offline: ELF, PRXs, imports, functions, patch sites by class | `psxrs-build info` extended, or a `census` verb |
| **X3 Shader spike** | slice 1, the 4-instruction compute shader, GCN gfx7 encodings: decode → IR → SPIR-V → Vulkan dispatch over 64 threads | buffer reads 0..63; timed → the shader estimate |
| **X4 Headless boot** | the rewritten image runs to `main` with an import trace | the trace |
| **X5 Kernel/libc** | to `sceVideoOutOpen` and the first flip, headless | the trace |
| **X6 First frame** | PM4 executor + present in the window | a capture of the first frame |
| **X7 Shaders** | slice 2 (full-screen copy), then the title's first real shaders | logos and menu |
| **X8 Audio, pad, movies, saves** | menu navigation with sound and movies | harness run |
| **X9 Gameplay** | first controllable gameplay at the FPS goal | harness run |
| **X10 Launcher** | psxrs builds and plays from the nxrs launcher; docs/03 written | launcher-side tests; a build through it |

PS5's X2/X3 run beside PS4's (RDNA2/wave64 encodings, `param.json`, the FIH container) — both consoles
from day one, PS4 first.

## 3. Wave plan (the order work is delegated in)

One wave = one slice or step, its own doc in `docs/waves/`, its own branch, per docs/04. Lanes that can
overlap are marked. **PS4 pkg extraction goes first** (owner, 2026-11-29): the owned PS4 input is a
`.pkg`, so nothing else can start until it reads.

| Wave | Slice/step | Depends on | Notes |
|---|---|---|---|
| **W-PKG4** | PS4 fake-package extraction: `\x7FCNT` container, DK3/image-key chain, AES-XTS, PFSC/zlib, inner PFS; `info` + `list` verbs | — | **in progress now**; owns the shared readers (`bytes`, `cnt`, `sfo`, `pkg`) |
| **W-PKG5** | PS5 package extraction: FIH + NAPS (two placements) + inner + Kraken (memcpy, Huffman) + param.json + SELF unwrap | W-PKG4 (shared readers) | verified against the GTA VI pkg ↔ folder oracle |
| **W-P1** | probe unified for folders + both packages; window (`show`); config | W-PKG4, W-PKG5 | the launcher-facing shell |
| **W-KRAKEN** | full Kraken (tANS, RLE, recursive), parallel decode, read-in-place VFS | W-PKG5 | throughput vs pkg-to-anyps5's 55 MB/s per thread |
| **W-L1** | lifter: integer core (GPR, ALU, lazy flags, branches, calls, jump tables, dispatch) | — | differential oracle is free (this host is x86-64); can start beside the package waves |
| **W-L2** | lifter: SSE/AVX/F16C/SSE4a, x87, MXCSR; the wasm SIMD128 lowering | W-L1 | per-opcode differential against the host CPU |
| **W-L3** | lifter: exceptions and setjmp (resumable functions) | W-L1 | C++ throw/catch fixture |
| **W-X2** | census (PS4 eboot; PS5 beside) | W-PKG4 or a folder dump | offline only |
| **W-X3** | shader spike (GCN slice 1: decode → IR → SPIR-V → dispatch) | — | can start beside the package waves; needs no game |
| **W-X4** | headless boot to `main` (lifted C) | W-L1/L2, W-X2 | the first end-to-end run |
| **W-X5** | kernel/libc to first flip, headless | W-X4 | the long HLE lane starts |
| **W-X6** | PM4 executor + first frame | W-X5, W-X3 | |
| **W-X7** | real shaders | W-X6 | slice 2 first |
| **W-X8** | audio, pad, movies, saves; harness port | W-X7 | `play.py`-style harness lands here |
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
- **Q12. The lifter**: deferred with the Web target (§0 above).
