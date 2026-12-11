# 13 — macOS (Apple-silicon) port plan

> Historical planning baseline, with recorded amendments. Future-tense inventories
> below are not today's missing-work list. For current execution/integration state
> and resume commands use `19-MACOS-HANDOFF.md`; for the audited remaining roadmap
> use `18-MACOS-GAMEPLAY-ROADMAP.md` and its execution update.

Status: plan, fourth revision — **reviewed and revised 2026-12-08** on the `macos` branch (base
`2153924d`). Every psxrs claim carries a `path:line` citation re-read from this tree for this
revision; osxrs facts are marked **[osxrs]** and cited by path (MIT, read-only).
The review re-ran the compile baseline (`cargo check --workspace --all-targets --keep-going`), ran
`vulkaninfo` against both installed Vulkan drivers, and probed the Mac's VM, signals and clang with
throwaway C in a scratch folder (§0.2). A capability is not claimed until a milestone's own run
produces it; anything not yet measured is named an **open question**. The plan states scope, risk
and exit gates only; it carries no time estimates. **§5 was restructured on 2026-12-08** (owner
decision) into three Lane-A phases, each ending in a visual exit; the milestone IDs (M0, M1a, …)
are kept as track IDs inside them. **Also on 2026-12-08 (owner decision), every Windows
dependency was removed:** the port depends on nothing but this Mac. The Windows recorder is
replaced by Mac-only references (§2.4, Q-M16), and B-0 is re-based on Lane A run on the Mac
(§5.2). Windows behaviour and its CI stay protected (§0 non-goals); that protects Windows and is
not a Mac dependency. **Later on 2026-12-08 (owner decisions, §0.3):** the macOS floor is 14.4
(D-M5); psxrs never uses Rosetta (D-M16b); M5c's x87 work is done only for forms the census
finds; and every test gate was audited against "the goal is working games" (D-MT, §5.4).

## 0. Goals, lanes, non-goals, and what the previous drafts got wrong

**Goal.** Every psxrs crate builds and passes its tests on Apple-silicon macOS with the same
guest-visible behaviour as the Windows build. That behaviour is checked on this Mac alone
(§2.4); no Mac step needs a Windows machine, run or recording. Two lanes:

- **Lane A — the C lift (PRIMARY, first).** `translator` + `runtime` lift x86-64 to C; `build`
  compiles it with Apple clang for arm64; the result runs against `os` (system libraries) and `gpu`
  (Vulkan on Metal: MoltenVK default, KosmicKrisp fallback; §0.3, D-M6 as revised by M7) behind one `Args` boundary
  (`crates/os/src/args.rs:75`).
- **Lane B — run-in-place (SECOND).** `relinker` + `runtime_native`: build-time lowering and PE
  output, executed on an x86-64 host. On arm64 it cannot run as written; §5.2 is the honest plan
  with milestones and acceptance, not a dismissal.

**Non-goals.** No Web/wasm lane; no Developer ID/notarisation (ad-hoc signing only); no change to
Windows behaviour or the Windows CI job; no delta patches; no
extra-PS5 library beyond a target's needs; no DLC (both titles have a sibling `DLC/` folder; it is
out of scope unless the owner adds it, Q-M11). macOS is additive. The **launcher** (`launcher/`, its
own workspace) is in scope (§4.8): a Mac without it has no game library. All repo rules apply from
the first macOS commit (`AGENTS.md`, `docs/00`): 200/250-line limits, `unsafe` only in
`services/platform`, no silent stubs, errors naming file/offset/field, no per-file attribution
headers. Each milestone below is a wave under `docs/04` (a brief, `docs/waves/<id>.md` before code,
its own branch, ledger rows for every `reference-matched` value it introduces).

**Test subjects** (read-only folder dumps, confirmed on disk; §6 for the built layout):

| Title | Base | Patch |
|---|---|---|
| inFAMOUS First Light | `/Users/chris/games/inFAMOUS-First-Light/CUSA00575` | `CUSA00575-patch` |
| inFAMOUS Second Son | `/Users/chris/games/inFAMOUS-Second-Son/CUSA00223` | `CUSA00223-patch` |

Each holds `eboot.bin`, `sce_sys/`, `sce_module/`; `package::probe` takes the folder path
(`crates/package/src/services/probe.rs:17` dispatches on `is_dir()`). **The dumps are not
pristine:** `CUSA00223/` already holds a `psxrs.ini` and a `run.log` ("psxrs shell
started/closed", dated 2026-11-29), because `show` on a folder writes its ini and log *into the
source folder* (`crates/front/src/lib.rs:86-94` `data_dir` returns the folder itself;
`services/session.rs:68,92`).
Leave those two files for the owner to decide on (do not delete them in a wave), and never run
`show`/`play` with a dump folder as the data folder again (M3 fixes this first, Q-M8).

### 0.1 What the previous drafts got wrong (so this revision is not those)

1. **"The only host-ISA-specific emitted text is rdtsc/rdtscp/cpuid" is false.** The first
   revision's §3.1 said exactly that. The accurate, complete list is §2.1 and has **three**
   categories, two of which the drafts missed entirely:
   - `lx_segment_selector` in `crates/translator/src/c_remaining.rs:45-47` is an **unguarded** x86
     `mov %es/%cs/%ss/%ds` inline-asm helper, reached by the Rust side
     `lower_misc.rs:70` (`segment_trap`). `emit.rs:24` concatenates `REMAINING_HEADER`
     unconditionally, and the helper is **out of line** in a package (`c_runtime.rs:51-52`,
     `OUT_OF_LINE`), so its body is compiled into `psxrs_runtime.c` at **every link**: on arm64
     every package link fails at assembly. In the standalone header it is a `static inline` that
     fails only in objects that call it. Verified 2026-12-08 with Apple clang 21: an unused copy
     compiles with warnings, `-fsyntax-only` passes **even when it is called**, and `-c` on a
     caller fails (`unknown token in expression`). So a syntax-only check cannot prove the header.
   - The x87 emulation copies **10 bytes into and out of a host `long double`**
     (`c_x87.rs:21-43`, and its `#else` libm path `c_x87_math.rs:22-35`); on arm64 `long double`
     is **8 bytes** (a `double`), so this is a **correctness** bug (precision lost, out-of-bounds
     copy) — not a portability nicety.
2. **osxrs "compiles for arm64" means "compiles a trimmed portable *subset*", not "psxrs is
   ported".** osxrs's `PROVENANCE.tsv` maps only **five** of psxrs's 21 `c_*.rs` files (13 of
   them are header text that `emit.rs:12-29` concatenates)
   (`c_header`, `c_memory`, `c_simd`, `c_convert`, `c_permute`) into one `lx_runtime.h`; it does
   **not** carry `c_remaining.rs` (the segment selector), `c_x87.rs`/`c_x87_math.rs`, `c_fp_fast`,
   `c_fma_fast`, `c_lane_ext`, `c_mxcsr`, `c_pcmpstr` **[osxrs: `PROVENANCE.tsv`]**. It also stops
   by name on `rdtsc`/`rdtscp`/`cpuid` and segment moves
   **[osxrs: `crates/translator/src/services/lower_misc.rs:43`]**. So the previous draft's §1
   "the translator is a shared, already-ported asset" under-stated the gap: psxrs's translator has
   **three** more host-specific items than osxrs carries, and they are exactly the three this plan
   fixes (§2). Never say "executes on arm64" about either of them: osxrs's own recovery plan states
   "No generated C has executed on Apple silicon" **[osxrs: `docs/08-RECOVERY-PLAN.md:361`]**; the
   correct verb is "compiles for the portable lane, execution replay pending".
3. **The "1.89 µs watch" cost is not `docs/12 §1`.** The number is a write-watch *report* cost,
   recorded in the code: `crates/build/src/constants/guest.rs` (`WATCH_MERGE_GAP_PAGES` comment:
   "64 more pages cost a report 0.2-0.45 us against 1.89 us for a second call"). `docs/12` is the
   RPS5E audit + A1/A2/A3 plan, not a performance table.
4. **The CLI has no default outdir at all.** `--outdir` is mandatory
   (`crates/build/src/cli/build_args.rs:55`, `outdir.ok_or(None)?`); `target/packages/<name>` is a
   README/`AGENTS.md` convention, not a baked default. The `games/` fix makes `games/` the
   *default*, which is a change to `--outdir` handling, not a move of an existing default (§6).
5. **The manifest has no `patch` field.** `crates/build/src/lift/model.rs:52-54` records only a
   single `source: String`. The previous draft's "patch = …" layout implies a field that does not
   exist; §6 states it as an item to add.
6. **`counters.rs` is a compile blocker by `std::arch::x86_64`**, not by the `_rdtsc` name alone:
   `read_tsc` and `tsc_frequency` are **unconditional** (`crates/os/src/services/platform/counters.rs:9-32`,
   declared by the **unconditional** `mod counters;` at `platform.rs:11`). The `build` crate has a
   twin the earlier drafts missed: `thread_sample::ticks()` calls `core::arch::x86_64::_rdtsc()`
   unconditionally (`crates/build/src/services/platform/thread_sample.rs:158-165`, exported at
   `platform/mod.rs:37`).
7. **Measured baseline (re-run 2026-12-08, `cargo check --workspace --all-targets --keep-going`,
   rustc 1.100.1, `aarch64-apple-darwin`).** Exactly two crates fail with their own errors:
   `front` (4: `metrics.rs:34:50,40:46,47:40` `process`, `session.rs:77:26` `pipe`, both configured
   out) and `os` (3: `counters.rs:11:25,15:30,23:27`, `std::arch::x86_64`). `package`, `config`,
   `input`, `shader`, `loader`, `runtime`, `translator` and `relinker` check clean (one warning:
   `translator` declares `runtime` as an **unused dependency**). `cli`/`build`, `gpu` and
   `runtime_native` are **not checked at all** — they depend on `front`/`os` — so their blockers
   below are *read from the source, not measured*: `gpu` `present/swapchain.rs:7` (`use windows_sys`
   at file scope; `windows-sys` is a Windows-only dependency), `build` `lift/cpu_level.rs:10-17`
   (`is_x86_feature_detected!` does not exist on aarch64) and `thread_sample.rs:162`. Not blockers:
   `present_support.rs:19` (`ash::khr::win32_surface` is generated for every target; it fails at
   *run* time, §4.2), `lift/relink/replace.rs:20-24` (already `#[cfg(windows)]`), `input` (pad
   sources `#[cfg(windows)]`-isolated, §4.3/M4) and `runtime_native` (`services.rs:3` gates
   `mod platform`; refuse arms at `services.rs:37`, `runtime.rs:153`, `runtime_real.rs:48`). The
   Rust-side passes say nothing about the emitted C: the §2.1 items are string literals that
   `cargo check` never compiles; they surface only in M1a's arm64 compile.

### 0.2 Facts measured on the target Mac for this revision (2026-12-08)

The machine: Apple M2 Ultra, 64 GiB, macOS 27.2.1, Xcode SDK 27.2, Apple clang 21.0.0, rustc
1.100.1 (`aarch64-apple-darwin` only), `spirv-tools` 1.4.363 (Homebrew), Vulkan SDK 1.4.363 in
`~/VulkanSDK` with **two** drivers: MoltenVK 1.4.2 and LunarG's KosmicKrisp. Each fact below came
from a run, not from memory; the throwaway C lived in the session scratch folder, not the repo.

| Fact | Consequence for the plan |
|---|---|
| Page size 16 KiB (`pagesize`) | the guest's 4 KiB `WATCH_PAGE` (`constants/guest.rs:13`) cannot be an `mprotect` unit; `MAP_PAGE` 16 KiB (`:27`) can (§3.3) |
| `MAP_FIXED_NOREPLACE` is not defined in the SDK | reserve with `mach_vm_allocate(VM_FLAGS_FIXED)`, which fails instead of replacing; it reserved 32 TiB at `BASE` 0x100_0000_0000 (§3.3) |
| `mach_vm_allocate` fixed at 0x1_8000_0000 → "no space available"; libSystem lives at 0x18a3d2d7c | the Windows lift image base 0x180000000 (`toolchain.rs:28-29`) is inside the dyld shared region on arm64; never pin a Mach-O there |
| A write to a `PROT_READ` or `PROT_NONE` page raises **SIGBUS**, not SIGSEGV | the write tracker and fault report must handle both signals |
| `sizeof(long double)` is 8, `LDBL_MANT_DIG` 53 | confirms §2.1-C |
| Apple clang `-O2` turns `a*b+c` into `fmadd`; `-ffp-contract=off` gives `fmul`+`fadd` | `-ffp-contract=off` is mandatory in the arm64 `FLAGS` (§8) |
| `__rdtsc()` → "call to undeclared function" (an error in C99+) | confirms §2.1-A |
| Rosetta 2 is **not installed**; `arch -x86_64 /usr/bin/true` → "Bad CPU type" | there is no x86 oracle on this Mac, and psxrs never uses Rosetta (D-M16b): the references are Mac-only (software, specification and plan-defined values, §2.4) |
| `getrusage` has no `RUSAGE_THREAD`; `CLOCK_THREAD_CPUTIME_ID` exists | per-thread CPU time uses the clock, not `getrusage` (§4.1) |
| `CGWindowListCreateImage` is `SCREEN_CAPTURE_OBSOLETE(10.5,14.0,15.0)` (`CGWindow.h:274`) | window capture is the in-process read-back over the control socket (§4.4); `screencapture` is never used (docs/00 §5) |
| `vulkaninfo` (both drivers): integrated GPU, no `VK_EXT_pci_bus_info`; `VK_EXT_external_memory_host` with `minImportedHostPointerAlignment` 0x4000; `VK_KHR_buffer_device_address`; instance `VK_EXT_metal_surface`, `VK_EXT_surface_maintenance1`, `VK_KHR_portability_enumeration`; device `VK_EXT_swapchain_maintenance1` | Q-M3's extension question is answered (§4.2); behaviour on the guest window is still unproven |
| MoltenVK lacks `VK_EXT_depth_clip_enable`; KosmicKrisp has it. Both: `geometryShader` and `pipelineStatisticsQuery` false, no `VK_EXT_mesh_shader` | `gpu`'s device creation fails on MoltenVK as written (`context.rs:133-139`); rectangle lists refuse by name on both (§4.2, Q-M6) |
| MoltenVK is a portability driver (`"is_portability_driver": true` in its ICD JSON) | without `VK_KHR_portability_enumeration` and its create flag the loader hides it (`context.rs:76-80`, `device_order.rs:66-69` set neither) |
| `libSceAjm` and `libSceVideodec` appear as strings in both titles' `eboot.bin` | the earlier "neither title imports AJM" is unsupported; `os` has AJM only under `ps5_hle/ajm` and no Videodec at all (§4.1, §9) |

### 0.3 Decisions recorded 2026-12-08 (owner)

- **Branch flow (D-M15, was Q-M15).** macOS waves merge into the `macos` branch; `macos` merges into
  `gameplay-60fps` only when all macOS work is complete, the Phase-3 visual exit is met, and the
  Windows CI job is green. Nothing merges into `main` except through `gameplay-60fps`, per
  `AGENTS.md`.
- **Packaging (D-M2, was Q-M2).** A bare Mach-O player through Phases 1 and 2; a minimal ad-hoc-signed
  `.app` lands in Phase 3, alongside the launcher track (ML) — not before.
- **Vulkan driver (D-M6, was Q-M6; revised by M7, lead, 2026-12-08).** **MoltenVK is the default;
  KosmicKrisp is the supported fallback**, not a second-class path. One driver serves a whole run
  (one Vulkan device; never a driver per pipeline). The device suite runs against both (§4.2), any
  driver gap is reported for both, and code must not special-case either driver in a way that
  degrades the other. *Why revised:* the M7 wave model's gfx7 compute modules are large (about
  20k–112k SPIR-V words after the M7 size reduction). KosmicKrisp's Metal compiler service dies
  building the largest: Second Son's `47a670fd` (111,573 words) fails pipeline creation with
  `VK_ERROR_…` -1000012000 after **about 66–75 s** ("Failed to create MTLLibrary: Compilation
  failed due to an interrupted connection: XPC_ERROR_CONNECTION_INTERRUPTED"), and `9c58aa06`
  took 43 s; MoltenVK builds the same modules in **about 4–4.7 s**. With MoltenVK both titles run
  to their named stops (First Light 419 flips, Second Son 670, past its §11.4 stop); evidence in
  `docs/waves/M7.md` §12. Was: KosmicKrisp default, MoltenVK fallback.
- **SoftFloat (D-M16, was Q-M16 part 1; owner, 2026-12-08).** Berkeley SoftFloat 3e
  (BSD-3-Clause) may be vendored as a **test-only** x87 reference: under the test's `data/`,
  credited in `LICENSES/`, never linked into a lifted image. This is a **permission, not an
  obligation**: SoftFloat is vendored only if M5c's census finds x87 forms on the titles' code
  (§5.1 M5c).
- **Rosetta is not used (D-M16b, was Q-M16 part 2; owner, 2026-12-08).** psxrs never uses
  Rosetta 2: not as a runtime backend, not as a test oracle, not as an optional widening. Every
  Mac reference is §2.4's software, specification or plan-defined value.
- **macOS minimum is 14.4 (D-M5, was Q-M5; owner, 2026-12-08).** 14.4 is what the code needs
  (`os_sync_wait_on_address`). The Rust binaries (root workspace and `launcher/`) get it from
  `MACOSX_DEPLOYMENT_TARGET = "14.4"` in each workspace's `.cargo/config.toml` `[env]` (Cargo has
  no per-target `[env]`; only macOS targets read the variable, so Windows builds are unchanged).
  The lifted `lift-image.dylib` gets it from `-mmacosx-version-min=14.4` in the macOS arm64 `FLAGS`
  (`crates/build/src/lift/toolchain.rs`; the value is `constants/compile.rs`
  `MACOS_VERSION_MIN`), so it holds when `psxrs-build` runs outside Cargo. The `.app`'s
  `LSMinimumSystemVersion` was already 14.4 (`launcher/src/constants/bundle.rs`). Before this,
  `psxrs-build` declared `minos 11.0` and `lift-image.dylib` `minos 27.2` (the SDK's).
- **Test gates serve working games (D-MT; owner, 2026-12-08).** The goal is working games. A test
  earns its place only if it catches a bug a running game would not pinpoint (subtle maths or
  rounding, thread races, the runner's memory and fault handling) or protects something that
  already works from silently breaking (including "the build still compiles on both
  platforms"). Tests that restate the obvious, duplicate what a phase's visual exit already
  proves, or exist for their own sake are cut or folded into that visual exit. §5.4 is the audit.
- **Lane B is in scope (D-M14, was Q-M14; owner, 2026-12-08).** The goal (§0) covers both lanes;
  Q-M14 asked whether Lane B was wanted, which the goal already answered. B-1…B-4 depend only on
  their predecessors and B-0 passing, not on an owner decision.

---

## 1. The Windows-coupled surface, crate by crate and file by file

The root workspace has **no** `#[cfg(unix)]` and **no** `#[cfg(target_os = "…")]` anywhere
(checked: `rg 'cfg\(unix\)|cfg\(target_os' crates` returns nothing). Coupling is expressed four
ways: `[target.'cfg(windows)'.dependencies]` (in `front`, `input`, `runtime_native`, `os`, `build`,
`gpu`; **not** `package`, `config`, `shader`, `loader`, `runtime`, `translator`, `relinker`),
`#[cfg(windows)]` module gating, unconditional `std::arch::x86_64`/`windows_sys` use in files
never ported, and **Windows file names baked into strings** (`lift-image.exe`, `psxrs-lift-run.exe`,
`<name>.exe`, `lift-part-NN.dll`, `bin/clang.exe`; §4.6). The **launcher** is the exception to the
first sentence: it has `#[cfg(unix)]` arms, but they are Linux-only (§4.8). CI runs
`windows-latest` only (`.github/workflows/ci.yml:11,29`).

### 1.1 Already portable (no macOS backend needed)

| Crate | Evidence | Needs |
|---|---|---|
| `package` | deps `aes/sha2/hmac/rsa/flate2/serde_json`; no `cfg(windows)` | nothing |
| `config` | pure `std` | nothing |
| `shader` | `memchr`/`rspirv`, emits SPIR-V | the validator is a *tool* dependency (§7) |
| `loader` | `iced-x86`/`serde`/`sha2`, pure Rust | nothing |
| `runtime` | generated-C ABI data model in Rust; no OS code; `translator` lists it but does not use it (cargo's unused-dependency warning) | nothing: the §2.2 helper prototypes are emitted C text (`translator`), their bodies runner C (`build`) |
| `translator` (Rust) | emits C text; the Rust itself is portable | §2.1's fixes + §2.3's extraction |
| `relinker` (Rust) | pure byte manipulation; no target deps | the *output/lowering* is x86-64 (§6) |

### 1.2 Need a new macOS `services/platform` backend

| Crate | Windows-only files | What they use | macOS replacement (§4) |
|---|---|---|---|
| `os` | `services/platform.rs` gates `audio*`, `disk`, `local_time`, `media*`, `random`, `socket*`; `counters` is **unconditional** (`platform.rs:11`) | `waveOut` (`audio.rs`), Media Foundation COM, `BCryptGenRandom`, `GetDiskFreeSpaceExW`, `GetTimeZoneInformation`, Winsock, `std::arch::x86_64::{_rdtsc,__cpuid}` (`counters.rs:11,15,23`) | CoreAudio; AVFoundation/VideoToolbox; `getentropy`; `statfs`; `localtime_r`/`CFTimeZone`; BSD sockets; `mach_absolute_time` + `mach_timebase_info` |
| `front` | every file in `services/platform/` (`mod.rs`, all `#[cfg(windows)]`); `lib.rs:86-94` `data_dir` (portable, but writes into a folder source) | Win32 window/message loop/DPI, `PrintWindow`, named pipe | AppKit window + `NSEvent` drain; capture; Unix-domain-socket control pipe (§4.4) |
| `input` | `services/monitor/{sony_pads,xinput_pads}.rs` (`monitor.rs:6-9`), `services/platform/{hid_device,hid_discovery,xinput}.rs` | HID/XInput | GameController + IOHID; AppKit kbd/mouse (§4.3). **Compiles today** (pad sources are `#[cfg(windows)]`-isolated); this is runtime-only, not a compile blocker |
| `gpu` | `present/swapchain.rs` (compile), `present_support.rs` (run time), `guest_import_calls.rs`, `context.rs:76-80,133-139` + `device_order.rs:66-69` (instance/device creation, run time) | `ash::khr::win32_surface`, `VK_EXT_external_memory_host` over pagefile sections; no portability enumeration; `VK_EXT_depth_clip_enable` required | MoltenVK or KosmicKrisp + `VK_EXT_metal_surface`; in-process window import (§4.2) |
| `build` | `services/platform/*` (`job`, `guest_process`, `guest_view*`, `process_modules`, `slots`, `tracking*`, `ticker`, `thread_sample` — `ticks()` unconditional x86 at `:158-165` —, `cpu_time`, `memory`), `cli/lift_run/**`, `cli/relink.rs`, `lift/cpu_level.rs`, `lift/toolchain*.rs`, the emitted runner (§3.1), every `.exe`/`.dll` name (§4.6) | Job objects, `ReadProcessMemory`/`NtWriteVirtualMemory`/`NtGetWriteWatch` (`guest_process.rs:87,108,137`), named sections/events, thread sampling, llvm-mingw | POSIX process groups/`setrlimit`, `task_info`, Apple clang → Mach-O — and the single-process model (§3) |
| `translator` (C) | `c_remaining.rs`, `c_x87*.rs`, `c_convert.rs`, `c_header.rs` (`lx_cas16`), `lower_misc.rs` | the ungated/emitted items in §2.1 | §2.2 fixes |
| `launcher` (own workspace) | `services/platform/linux_process.rs` (the `cfg(unix)` arm), `constants/engine.rs:16` | `/proc`, `SYS_pidfd_open` (absent from `libc`'s Apple module), `lift-image.exe` | `proc_pidpath`/`proc_listpids`, `kill`, process groups (§4.8) |
| `scripts/` | `play_control.py:58`, `host_window_*.py`, `build/build.ps1:35`, `build/cache.ps1:26-27` | `\\.\pipe\…`, Win32 `ctypes` (`PrintWindow`), an MSVC-host check, Windows-only target triples | Unix socket client, a Mac capture helper, a Mac release lane, `aarch64-apple-darwin` in prune (§4.9) |

### 1.3 Windows-only by construction

| Crate | Why | Evidence |
|---|---|---|
| `runtime_native` | x86-64 + Windows host substrate; **compiled out on macOS** — the whole `mod platform` is `#[cfg(windows)]` (`services.rs:3`) with a `#[cfg(not(windows))]` refuse-by-name arm in `run_native_probe` | the x64 `asm!`/`extern "sysv64"` live under `services/platform/abi.rs:6,21,68-90`, all `cfg(windows)`-gated, so no compile error on arm64 — only a transitive failure via `os` |
| `relinker` (output) | the Rust parses/rewrites portably, but emits **PE**, lowers **AMD-only** and `fs:`-TLS, and fixes a **red zone** | `pe.rs`, `lower.rs`, `sse4a.rs`, `red_zone.rs`, `constants.rs` (`IMAGE_BASE 0x140000000`, `RED_ZONE_BYTES 128`) |

### 1.4 The boundaries that are already portable

- **`Args`** — `crates/os/src/args.rs:75` (`pub trait Args`). Both backends implement it; no HLE
  function branches on a backend. Pure Rust.
- **`FrontHost`** — `crates/front/src/model/host.rs:4` (`pub trait FrontHost`). Names no console.
- The `front`/`build` console neutrality and the `\x7FCNT` shared reader are unchanged.

---

## 2. The translator: complete host-ISA inventory, portable fixes, and the shared ISA core

This is the correction that matters most. §2.1 is the **complete** list (every `__asm__` /
intrinsic site in `c_*.rs` and every host-intrinsic in the Rust lowerings was grepped and read);
§2.2 is the portable fix for each; §2.3 is the extraction plan; §2.4 is how arm64 semantics are
checked without an x86 CPU.

### 2.1 The complete inventory

**A. Emitted guest-body intrinsics — unguarded, fail to compile on arm64 (3 sites).** These are
in the *per-instruction* C text, not the header, so they appear only where the guest uses the
instruction, and they reference x86 builtins that do not exist on arm64:

| Site | Emits | x86-only dependency |
|---|---|---|
| `crates/translator/src/lower_misc.rs:33` (`Rdtsc`) | `__rdtsc()` | x86 intrinsic |
| `crates/translator/src/lower_misc.rs:36` (`Rdtscp`) | `__builtin_ia32_rdtscp(&k)` | x86 builtin |
| `crates/translator/src/lower_misc.rs:40` (`Cpuid`) | `__cpuid_count(...)` | x86 builtin; `<cpuid.h>` is `#include`d only under `LX_NATIVE_X86` (`c_memory.rs:22`) |

**B. Unguarded header inline-asm — fails every arm64 package link (1 site).**
`lx_segment_selector` in `crates/translator/src/c_remaining.rs:45-47`
(`__asm__ volatile("mov %%es/%cs/%ss/%ds")`) has no `#if defined(LX_NATIVE_X86)` guard. It is
included unconditionally (`emit.rs:24` concatenates `REMAINING_HEADER`), and is referenced by the
Rust `segment_trap` → `write(…, "lx_segment_selector({index})")` at `lower_misc.rs:70`. In a
package it is listed `OUT_OF_LINE` (`c_runtime.rs:51-52`): `psxrs_cpu.h` carries a prototype and
`psxrs_runtime.c` (`package_runtime()`, `c_runtime.rs:66-69`, compiled at every link) carries the
body, so the assembler rejects it on every arm64 link whether or not the guest has a segment move.
The failure happens at assembly, not parsing (§0.1 item 1), so only a `-c` compile finds it.

**C. Correctness bug — compiles on arm64 but silently loses the x87 value (5+ sites).** The x87
emulation keeps an 80-bit extended value as the 10-byte `X87Register { significand, exponent_sign,
reserved }` (`c_header.rs:26-28`) but moves it through a host **`long double`**, which is 8 bytes
on arm64:

- `c_x87.rs:21-22` `lx_x87_get` `memcpy(&v, &registers[slot], 10)` into `long double v` → out-of-bounds;
- `c_x87.rs:25-26` `lx_x87_set` `memcpy(&registers[s], &v, 10)` out of `long double v`;
- `c_x87.rs:32-35` `lx_x87_value` memcpy 10 bytes into `long double`; `:40-43` `lx_x87_operand`,
  whose `memcpy((uint8_t*)&v+8,&sign,2)` (`:43`) **writes two bytes past** an 8-byte `v`;
- `c_x87.rs:54` `fstp m80` copies 10 bytes *from* `&v` (reads past it); `:45-49` the integer stores
  compare against `9223372036854775807.L`, which rounds to 2^63 in a `double`, so 2^63 converts
  out of range (undefined behaviour) instead of storing the integer indefinite;
- `c_x87_math.rs:22-35` the `#else` (non-x86) branch uses `sqrtl/scalbnl/frexpl/remainderl/fmodl/
  sinl/cosl` on `long double` → double precision on arm64;
- `c_convert.rs:3,18-19` `lx_round_value` uses `long double` + `truncl/floorl/ceill/nearbyintl`.
  Here `double` is exact for the SSE sources (`float`/`double`), so the only defect is the same
  2^63 boundary at `:19` (`(long double)INT64_MAX`): a small fix, not part of the 80-bit work.

**C2. Correctness bug — compiles on arm64 but is not atomic (1 site).** `lx_cas16`'s `#else`
(`c_header.rs:152-155`) emulates `lock cmpxchg16b` with two loads and two stores, so two guest
threads can both "win". Lock-free code in a multithreaded title relies on it. arm64 has a 16-byte
CAS (`CASP`, FEAT_LSE; `sysctl hw.optional.arm.FEAT_LSE` = 1 on this Mac): the fix is
`__atomic_compare_exchange_n` on an aligned `unsigned __int128`, and an unaligned operand stops by
name (Windows' `lock cmpxchg16b` faults on one too). `lx_cas` (`:136-137`) is atomic, but an
operand that crosses a 16-byte boundary faults on arm64 even with FEAT_LSE2, where x86 performs a
split lock; it needs the same by-name stop. The portable loads and stores are acquire/release
(`c_memory.rs:52-58`), which is what x86's ordering needs; their cost is unmeasured (§9).

Note the x87 **asm** sites themselves (`fsqrt/fscale/fxtract/fprem/fsin/fsincos` in
`c_x87_math.rs:5-21`; `fnclex/fnstsw/fnstcw/fldcw` in `c_x87.rs:9-18,58-64`) *are* correctly
guarded by `#if defined(LX_NATIVE_X86)` with a `#else`; they are not the bug. The bug is that the
*data path underneath the `#else` branch is broken on arm64.

**D. The rest — guarded, so portable (the exhaustive remainder of the survey), to record that the
check was complete and what must stay guarded after the fix:**

| Header | Guarded sites | Form |
|---|---|---|
| `c_memory.rs:47-66,74-87` | `_mm_pause`, `__m128i` 16-byte load/store | `LX_NATIVE_X86` `#else` uses `__atomic_*`/`__atomic_thread_fence`; `LX_NATIVE_X86` defined at `:20-24` |
| `c_mxcsr.rs:8-17` | `_mm_setcsr`/`_mm_getcsr` | `#else` = no-op; host MXCSR is loaded by the runner (`runner_image_c.rs:58-60`). On the portable lane the guest's MXCSR is honoured by the helpers instead: `lx_vec_fp` sets the rounding mode and folds the flags around every call (`c_simd.rs:150-165`) and DAZ/FTZ are applied in C. That is correct but costs an `fesetround` pair per SSE operation (§9), and NaN results are canonical quiet NaNs keeping only the sign (`lx_nan32/64`, `c_simd.rs:120-125`), not x86's propagated payload |
| `c_header.rs:132-156` | `lock cmpxchg`, `lock cmpxchg16b` | `#else` = `__atomic_compare_exchange_n` / plain two-word CAS — the latter is **not atomic** (§2.1-C2) |
| `c_pcmpstr.rs:50-72` | `_mm_cmpestr*`/`_mm_cmpistr*` | `#if LX_NATIVE_X86 && __SSE4_2__`; `#else` forwards to `lx_pcmpstr_generic` (runtime text only) |
| `c_fma_fast.rs:5-35` | `vfmadd` asm | `#else` = scalar `lx_vec_fma` |
| `c_fp_fast.rs:32-75` | `__m128`/`_mm_*`, AVX/SSE exact add-mul | `#elif LX_NATIVE_X86`; on arm64 the `lx_ps`/`lx_addps` macros and the `LX_DEFINE_BIN` block (`:77-113`) are **undefined/absent**, so the emitter's native fast path must select the portable lane |
| `c_lane_ext.rs:47-58` | `vmaskmovps/pd` | `#else` = per-lane checked loop (`:59-61`) |
| `c_permute.rs:53-64,82-93,100-117` | `cmpss/cmpps`, `hadd*`, `round*` | `#else` = C truth/`nearbyintf` code |
| `c_simd.rs:40-50` | `comiss/ucomiss` | `#else` = C compare (`:51-57`) |
| `c_convert.rs:10-17,42-51` | `cvttss2si/cvtps2dq` | `#else` = C rounding (`:18-20,52-64`) |
| `c_crypto.rs` | none | written portably by design (`c_crypto.rs:1-6`), no intrinsics |

**E. The `Cpu` ABI is portable.** `_Static_assert(offsetof(Cpu, ymm)==192, …)` etc.
(`c_header.rs:50-52`) are integer offsets; `Cpu`/`X87State` contain no `long double`
(`c_header.rs:36-49`), so the `long double` bug does not disturb the ABI — only the x87 *value*
semantics.

### 2.2 The portable fix for each, and what the guest observes on arm64

The principle throughout: keep a **single emitted body for every host**, and move whatever the
host must provide into three small runtime helpers the **runner** defines (the same split already
used for `lx_host_import` / `lx_guest_call`).

1. **rdtsc / rdtscp / cpuid → `lx_tsc()` / `lx_tsc_aux()` / `lx_cpuid()`.** Add to the emitted
   header (`translator`'s C text) and remove the intrinsics from `lower_misc.rs:33,36,40`:
   - Under `#if defined(LX_NATIVE_X86)` the header defines them `static inline` from `__rdtsc`/
     `__builtin_ia32_rdtscp`/`__cpuid_count`, so Windows' generated code stays an inline
     instruction (no new call per `rdtsc`) and today's behaviour is preserved.
   - `#else`, the header declares them and the **runner** defines them (as it already defines
     `lx_host_import`). The arm64 runner reads `mach_absolute_time()` (on Apple silicon the
     timebase is 125/3, a 24 MHz counter, so one tick is 41.7 ns) and reports the frequency as
     `1e9 * denom / numer`; `lx_tsc_aux` returns the processor number the guest reads in `ecx`
     (Windows reports the current core's; arm64 user code has no equivalent, so a fixed value,
     recorded `reference-matched`); `lx_cpuid` answers a fixed console-shaped leaf table.
   - **One clock everywhere.** The lifted `rdtsc`, `os`'s `read_tsc`/`tsc_frequency`
     (`counters.rs:9-32`, behind `sceKernelReadTsc`/`sceKernelGetTscFrequency`) and `build`'s
     `thread_sample::ticks()` must read the same counter at the same rate, or a guest that
     divides one by the other measures time wrongly. Q-M10 asks whether to expose the 24 MHz
     rate or scale it to a console-like rate.
   - The header text changes, so every object's key changes: raise `ABI_VERSION`
     (`c_runtime.rs:8-10`) in the same commit, and add the helpers to `OUT_OF_LINE` only on the
     `#else` side (items under a conditional stay in the header, `c_runtime.rs:123-128`).
   - **Guest must observe:** a monotonic counter with a plausible rate, a stable processor id, and
     the *feature* decisions the console (PS4 = AMD Jaguar, PS5 = Zen 2) would report. Mark all
     three **`reference-matched`** (no console crystal is available; the values are defensible
     re-implementations). **Open question:** which CPUID leaves the two inFAMOUS titles read is
     unmeasured (no census yet) — M5c's census records them, and a leaf the synthetic table
     cannot justify is built from the console's family/model and recorded in the ledger
     (`docs/05`, HLE provenance) like every other `reference-matched` value. Note
     the parity caveat explicitly: today's Windows lift answers CPUID from the *host* CPU, so
     register values already differ across Windows machines; "match Windows" means "reach the same
     lifted code path", which the synthetic table preserves, and byte-equal CPUID is **not** claimed.

2. **`lx_segment_selector` → fixed selector values (or a runner helper).** On x86 the lifted code
   stores the host's own selectors (`mov %es/%cs/%ss/%ds`; `lower_misc.rs:55-57` says why:
   `getcontext` saves CS and SS this way). On arm64 there are no segment registers. Guard the
   helper `#if defined(LX_NATIVE_X86)` and give the `#else` side fixed values. **Which values is an
   open question (Q-M7):** the x86-64 psABI fixes none. Today's Windows lift reads the Windows
   host's user selectors (`CS = 0x33`, `SS = 0x2b`; DS/ES are 0x2b there too), so those keep
   Windows parity. The console's own values are unmeasured. Its kernel is FreeBSD-derived, where
   user `CS` is 0x43 and `SS/DS/ES` are 0x3b, but that is an inference, not a measurement. Default
   to Windows parity, record it `reference-matched` with that reason, and change it only on
   console evidence. Loading segment registers and `fs`/`gs` remain traps (`lower_misc.rs:58-64`
   already traps everything not ES/CS/SS/DS).

3. **x87 on arm64 → a software 80-bit value.** The `X87Register` struct already carries the 10-byte
   extended value (`c_header.rs:26-28`); the fix is that the *arithmetic* must compute in 80-bit
   rather than through a host `long double`. Concretely: replace the `long double` data path with a
   software pair (`significand` + `exponent_sign` free functions for add/sub/mul/div/sqrt/fmod/
   remainder/sin/cos and 80-bit↔{i16,i32,i64,float,double} conversion), keeping the `#else`
   branches' observable behaviour. This is **real work** and is the single largest translator-side
   item, not a one-line guard. **Guest must observe:** identical x87 stack/status/rounding to the
   x86 host. The x86 path **cannot run on the Mac** (no x86 CPU; psxrs never uses Rosetta,
   D-M16b), so the oracle is a software 80-bit reference used only by tests (SoftFloat `extF80`,
   §2.4). Mark the arm64 implementation **`reference-matched`** against it until a console
   oracle says otherwise.
   **Driven by the census, not assumed:** the out-of-bounds copies were fixed first and
   unconditionally (M1a; the interim `#else` stops by name on any x87 value it cannot hold
   exactly, which "no silent stubs" allows; silently losing precision is not). The 80-bit
   arithmetic, its tests and vendoring SoftFloat happen **only for the x87 forms the census finds
   on the titles' code** (the `census` verb and `form_census`,
   `crates/translator/tests/form_census.rs`; M5c's first step). If the census finds none, that
   work is dropped and recorded as not needed; the by-name stop stays as the guard.

4. **Keep `LX_NATIVE_X86` gating as it is** for §2.1-D's items; do not touch them. After the fix,
   add an **arm64 compile** to the acceptance (below), so portability is *proven* by
   compiling the emitted C for arm64 — not assumed.

5. **`lx_cas16` → `CASP`; unaligned atomics stop by name** (§2.1-C2), with a two-thread
   contention test that fails on today's `#else`.

6. **Floating point on the portable lane.** `-ffp-contract=off` in the arm64 `FLAGS` (§0.2, §8);
   the canonical-NaN deviation (§2.1-D, `c_mxcsr` row) is recorded in the ledger as a known
   portable-lane difference, and is widened only if a title's behaviour depends on NaN payloads.
   No test pins the deviation (D-MT: a test asserting a known difference catches nothing).

**Acceptance (M1a, M5c).** Fixtures that lift and run `rdtsc`/`rdtscp`/`cpuid` and contended
`cmpxchg16b`, checked against the Mac-only references (§2.4): the clock's monotonicity and rate,
the CPUID table's register encoding, the `cmpxchg16b` specification table and the
zero-lost-updates count; and, **only for x87 forms the census finds**, SoftFloat `extF80`. The
fixed segment-selector values are not asserted (a constant stored into a saved context; D-MT).
Also an Apple clang `-target arm64-apple-macos -c` compile (not `-fsyntax-only`, which cannot see
inline asm, §0.1) of: the standalone `runtime_header()`; `package_header()` +
`package_runtime()` (`c_runtime.rs:60-69`, what every link compiles); and a generated chunk that
calls every helper. All must be clean under `-Werror` for the asm-operand warnings. The compile
step proves the C is ISA-clean; the reference step proves the semantics match what §2.4 can
show on a Mac.

### 2.3 The shared ISA-core crate (adopt osxrs's reuse recommendation, after R1)

osxrs already recommends the shared-crate step, gated on its R1 replay
**[osxrs: `docs/08-RECOVERY-PLAN.md:369` — "Sharing the ISA core is recommended only after R1"]**.
Concretely:

- Extract into one independently-versioned crate (working name `isa-core`): `decode`, `operand`,
  `flags`, `simd_operand`, the `lower_*`/`simd_*` bodies, `tables`/`table_bound`/`table_path`,
  `emit*`, and the generated-C helper text of §2.1-D (the portable, guarded headers). osxrs's
  `PROVENANCE.tsv` maps only a **subset** of that set (32 translator files and 5 headers):
  among others psxrs's `x87`, `flag_live`, `flag_scan`, `lower_bmi`, `lower_bmi2`, `lower_cache`,
  `emit_trace` and seven `simd_*` files
  (`simd_crypto`, `simd_integer_ext`, `simd_lane_ext`, `simd_mask`, `simd_move_ext`,
  `simd_permutation_ext`, `simd_remaining`) have no osxrs counterpart. So the extraction is
  psxrs's file set, with osxrs adopting the rest, not a merge of equals.
- **It is not on the macOS critical path.** Nothing in the three phases needs the extraction; it
  is gated on osxrs R1 (outside this repo) and on an owner decision about a cross-repo dependency
  (Q-M12).
  It is therefore M1b, in §5.1's backlog, separate from the arm64 compile proof (M1a) that M5a
  does need.
- Keep **out**: the runner (`build`), the HLE import table, the dispatch table's `lx_host_import`
  binding, and §2.1-A/B/C's host-specific items — those become per-repo runner helpers, not crate
  text. Do **not** share `lx_runtime.h` as one opaque blob before behaviour is proven: split it
  into a shared portable-helper include plus a per-repo ABI shim (osxrs's own plan flags the
  duplicate-maintenance risk as immediate).
- Version and consume it as a path or git dependency in both repos. Until it lands, psxrs's
  translator is the working copy and osxrs's is the portable reference — never the reverse.
- **Claim nothing more than the code shows:** the shared core "compiles for the portable lane";
  neither repo has executed it on arm64 (osxrs R1 pending), so the arm64-header compile is the
  shared crate's own acceptance, not a runtime claim.

### 2.4 The oracle on a Mac: Mac-only references (owner, 2026-12-08)

Today every executed check compares lifted C against **the same x86 bytes run on the host CPU**:
`host_compare.rs:3-10`, `form_compare/main.rs:3-10`, `family_oracle.rs`, `memory_order.rs`,
`executed_*.rs` (all under `crates/translator/tests/`). They are opt-in (`PSXRS_LIFT_PROBE`) and
name llvm-mingw's `clang.exe` by Windows path (`executed_lowerings.rs:13`). On the Mac none of
them can run as written, because there is no x86 CPU, and psxrs never uses Rosetta (§0.2,
D-M16b). The owner ruled out a
Windows recorder: **the port depends on nothing but this Mac.** Each kind of semantics therefore
gets a reference that runs here, chosen by what the check actually needs:

- **`rdtsc`/`rdtscp`/`cpuid`/segment selectors: the plan defines the expected values; nothing
  is measured.** §2.2 items 1–2 replace host reads with a Mach clock, a fixed processor id, a
  fixed console-shaped CPUID table and fixed selectors (Q-M7). The tests assert what a running
  game would not pinpoint: the clock's monotonicity and that its rate is the one `os` reports
  (one clock, §2.2 item 1), and the CPUID table's register encoding (vendor order, family and
  extended family, feature bits), where a wrong bit silently sends the game down another path.
  The selectors are fixed constants stored into a saved context and are not asserted (D-MT).
  No x86 run could check any of them: today's Windows answers come from *that* host's CPU
  (§2.2 item 1's parity caveat), so there is nothing to record. The values are
  `reference-matched` in the ledger.
- **x87: a software 80-bit reference, used only by tests.** The candidate is Berkeley SoftFloat
  3e (BSD-3-Clause; its `extF80` type covers add/sub/mul/div/sqrt/remainder, round-to-integer
  and the integer/`float`/`double` conversions, under every x87 rounding mode and 64/53/24-bit
  precision control). It runs as plain C on arm64, so it is a Mac-only oracle for the §2.2 item 3
  path: the same inputs go through the lifted C and through SoftFloat, compared on the 80-bit
  value, the stack/tag state and the status flags. It is a **test** dependency only (vendored
  under the test's `data/`, credited in `LICENSES/`), never linked into a lifted image; adding it
  is permitted (D-M16, §0.3) and happens **only if M5c's census finds x87 forms on the titles'
  code**, and then only for those forms. If the census finds none, no x87 tests are written and
  SoftFloat is not vendored. **Its limits, stated:** SoftFloat has no transcendentals (`fsin`/`fcos`/`fptan`/
  `fpatan`/`fyl2x`/`f2xm1`), and real x87 results for those are implementation-specific, so
  there is no Mac reference for them. Each one the census (M5c) finds on a title's path is
  either implemented from SoftFloat primitives and marked `reference-matched` with that reason,
  or stops by name. Nothing is claimed for them beyond that.
- **`cmpxchg16b`: a specification check plus a contention test.** The single-thread result
  (compare, exchange, `ZF`, `RDX:RAX` written back on a miss) is defined by the instruction's
  specification and asserted from a small table. Atomicity is what the arm64 fallback can break
  (§2.1-C2), and no recording could show it: a two-thread contention test counts lost updates
  over a fixed number of iterations and must find zero. It fails on today's `#else` and passes
  with `CASP`.
- **The integer, flag and SIMD families (`host_compare`, `family_oracle`, `executed_*`): the
  C they emit is ISA-neutral C11, so the Mac checks what can differ between ISAs.** The C text is
  fixed by the `generated_c` goldens, which are host-independent. Strictly conforming C computes
  the same result on x86-64 and arm64, so a difference can come only from undefined or
  implementation-defined behaviour, FP contraction, NaN handling, or the §2.1 host items. On the
  Mac the harnesses' *lifted* side therefore runs over their edge and random inputs:
  1. under `-fsanitize=undefined,float-cast-overflow` (checked to work on this Mac's clang),
     with zero reports;
  2. with `-ffp-contract=off` (§0.2);
  3. with the canonical-NaN deviation recorded in the ledger, not pinned by a test (§2.2 item 6).
  Implementation-defined choices that would matter are the same on both targets here: `char` is
  signed on Apple arm64 (`__CHAR_UNSIGNED__` is undefined, measured), signed right shift is
  arithmetic in clang on both, and `int` and pointer widths match. Where a harness case today
  takes its expected value from the x86 run, the Mac run takes it from the case's own definition
  in `data/` (the instruction's specified result), reviewed like code. **This is weaker than an
  executed x86 oracle**, and the plan says so: it proves "the same C, without UB, on a
  conforming compiler", not "the same as silicon". The x86-run oracle remains whatever
  Windows CI already runs; it is no longer a prerequisite of any Mac step. The gap is accepted:
  psxrs never uses Rosetta, neither as a test executor nor as a runtime backend (D-M16b).
- **Compiler seam.** One discovery for these tests (`PSXRS_CC`, else `xcrun --find clang` on
  macOS, else the llvm-mingw path), replacing the per-test `CLANG` constants, so the same test
  names run on both hosts.
- osxrs's pending R1 replay **[osxrs: `docs/08-RECOVERY-PLAN.md:361`]** is a separate effort;
  nothing is shared until both sides have run it. Lane B's B-0 uses the same Mac-only references
  (§5.2).

---

## 3. The runner and the topology decision

The generated C is portable (§2). The program that *hosts* it — reserve the guest window, map the
modules, bind imports, set up TLS/stacks, dispatch, serve imports, and expose memory to the GPU —
is not. It is the largest Lane-A work item and a host rewrite, not a translator edit.

### 3.1 What the runner is on Windows (two processes)

The runner is emitted C (`crates/build/src/lift/runner_c*.rs`,
`lift/runner_transport_c/*.rs`), compiled by llvm-mingw clang and linked with the chunks into
**`lift-image.exe`** (`toolchain.rs:135-160`, output at `constants/relink.rs` `IMAGE`). It is
per-host from the first line (`runner_c.rs:5` `#include <windows.h>`):

| File | Windows primitive |
|---|---|
| `runner_c.rs:5,29-38` | `windows.h`; `CRITICAL_SECTION`/`CONDITION_VARIABLE`, `TlsGetValue`, `Interlocked*` |
| `runner_image_c.rs:16-27` | `VirtualAlloc(MEM_RESERVE|MEM_WRITE_WATCH)` reserve; `VirtualAlloc(MEM_COMMIT)`/`VirtualFree(MEM_DECOMMIT)` |
| `runner_image_c.rs:57-60` | `__thread`, `_mm_getcsr`/`_mm_setcsr` (host MXCSR) around `lx_dispatch` |
| `runner_c/views.rs:41-45,79-84` | `VirtualAlloc2` + `MEM_RESERVE_PLACEHOLDER`; `CreateFileMappingA(SEC_COMMIT)` + `MapViewOfFile3` per commit (the **section** model) |
| `runner_transport_c/slots.rs:19-37` | `OpenFileMappingA`/`MapViewOfFile`/`OpenEventA`, `QueryPerformanceCounter`, `WaitForSingleObject` (protocol-2 import slots) |
| `runner_transport_c.rs`, `runner_c/halt.rs`, `runner_transport_c/{sync,yields,self_id,gnm,agc}.rs` | guest and service threads by `_beginthreadex`; `Sleep`, `SwitchToThread`, `GetTickCount64` |
| `runner_transport_c/sync.rs:117` | `WaitOnAddress` loaded from `api-ms-win-core-synch-l1-2-0.dll` (the guest's address waits) → `os_sync_wait_on_address` (macOS 14.4+) or a futex-like condition table |
| `runner_c/track.rs`, `runner_transport_c.rs` | `AddVectoredExceptionHandler` + `VirtualProtect`: the runner's own write tracking and fault catch — the existing push model §3.3 ports to `mprotect` + SIGBUS/SIGSEGV |
| `runner_c/fault.rs`, `runner_unwind_c.rs` | fault and lost-transfer reports via `ReadProcessMemory` on itself and `WriteFile` |
| `runner_image_c.rs:28`, `views.rs:41` | `GetModuleFileNameA` (run root), `GetModuleHandleA("kernelbase.dll")` |

The player spawns `lift-image.exe` as a **separate process**
(`cli/lift_run/lift_protocol/image.rs:41` `Command::new(root.join("lift-image.exe"))`). The host
reaches the guest three ways:

1. **Memory** — `build/src/services/platform/guest_process.rs:87,108,137`:
   `ReadProcessMemory`, `NtWriteVirtualMemory`, `NtGetWriteWatch` (one syscall per guest range).
2. **Imports** — text over pipes, or the shared-memory **slot** protocol
   (`runner_transport_c/slots.rs`; host side `services/platform/slots.rs`,
   `cli/lift_run/lift_protocol/slot_workers.rs`).
3. **GPU reads guest memory by address** — the runner maps each commit as a pagefile **section**
   and logs it (`runner_c/views.rs`); the host mirrors those sections into its own address space
   (`build/src/services/platform/guest_view*.rs`) and hands them to the device.

### 3.2 The GPU path (why the section model exists)

`gpu::GuestImports` imports, per 2 MiB, a host pointer through **`VK_EXT_external_memory_host`**:

- `crates/gpu/src/services/platform/guest_imports.rs:47-52` — refuses by name on a device without
  `guest_addresses` (= `VK_EXT_external_memory_host` + `bufferDeviceAddress`).
- `crates/gpu/src/services/platform/guest_import_calls.rs:129-174` — `import` calls
  `get_memory_host_pointer_properties_ext` + `ImportMemoryHostPointerInfoEXT` with
  `HOST_ALLOCATION_EXT`; `:32-65` `map_view` maps a section view with `MapViewOfFile3`.

### 3.3 Two models for macOS — recommendation: single process

**Model 1 — keep two processes.** The guest becomes a Mach-O child; the player reads/writes via
`task_for_pid` + `mach_vm_read_overwrite`/`mach_vm_write`; guest memory is shared as Mach memory
entries or `shm_open` regions the device imports; the slots become a `shm_open` region + Mach ports.

**Model 2 — one process (the osxrs model).** The lifted C links **into the player executable**; the
guest window lives in the player's address space; the import boundary is an ordinary in-process
C→Rust callback. osxrs's whole design is this (its build links lifted C with the app's `runtime`,
`os`, `gfx`, `front` **[osxrs: `docs/00` §1, `docs/06-DECISIONS.md` D-04/D-28]**).

**Recommendation: Model 2 (single process) for macOS.** Reasons tied to this code:

1. **No cheap unprivileged cross-process read on macOS.** `guest_process.rs`'s whole mechanism is
   `ReadProcessMemory`/`NtWriteVirtualMemory`/`NtGetWriteWatch`. The macOS equivalents
   (`task_for_pid` + `mach_vm_*`) need the target's task port (code-signing/entitlement friction),
   are slower per call, and **there is no write-watch** — `NtGetWriteWatch` has no direct Mach
   analogue, so the dirty-page tracker (the write-watch the whole texture-skip path runs on) would
   have to be rebuilt (`mprotect` + a SIGBUS/SIGSEGV handler) anyway. The single-process
   model deletes the entire `guest_process`/`guest_view*` layer rather than porting a known-slow
   mechanism to a host where it is slower and harder.
2. **The device wants host pointers, not a foreign process.** `import` (`guest_import_calls.rs:129`)
   imports a pointer mapped *in the calling process*. One address space removes the
   section-mirroring hand-off (`guest_view.rs`, `guest_view_sections.rs`, `guest_view_map.rs`).
3. **The identity/window model is in-process already.** The guest window is reserved at a fixed
   base (`crates/build/src/constants/guest.rs` `BASE = 0x100_0000_0000`; PS4 window 256 GiB, PS5
   window 1 TiB / span 8.5 TiB in `relinker/src/constants.rs` `GUEST_PS4`/`GUEST_PS5`) and committed
   lazily; reserving it in one address space is no harder than osxrs's fixed reservation.
4. **The compile model is unchanged.** The runner stays emitted C; only its `main` becomes a C-ABI
   `lx_runner_run(...)` the Rust player calls, and import dispatch becomes a C→Rust callback. `Args`
   is unchanged in type; only the transport changes from pipes/slots to a direct call. **The image
   is a dylib the player loads, not a new executable.** The player is a byte copy of
   `psxrs-build` (`cli/build.rs:105-109`), so the lifted code cannot be linked *into* it per
   game. Link it as `lift-image.dylib` (`MH_DYLIB`), `dlopen` it from the player, and hand it a
   table of host callbacks at `lx_runner_run`. That keeps `relink` (`docs/03` §8) relinking one
   artifact, as it does `lift-image.exe` today. arm64's `bl` reaches ±128 MiB and `adrp` ±4 GiB;
   the linker inserts branch islands for the first, and a single image above 4 GiB is the trigger
   for §4.6's fallback to parts.
5. **What is given up is containment, and it is small.** A guest fault would take down the player,
   but the lifted code bounds-checks every access (`lx_range`, `c_header.rs:117-120`) and halts by
   name, and a generated-code bug in a sibling process is no more survivable than one in the HLE.
   Keep a per-thread signal handler that names the fault RVA and thread.

**What Model 2 must build:**

- **Reservation.** The guest window at `BASE` via `mach_vm_allocate(…, VM_FLAGS_FIXED)` (or
  `mach_vm_map`), which fails instead of replacing. macOS has no `MAP_FIXED_NOREPLACE`, and plain
  `MAP_FIXED` silently replaces. Measured: a 32 TiB fixed reservation at 0x100_0000_0000 succeeds
  (§0.2), so the PS5 8.5 TiB span fits. A failure stops by name with the address and size.
- **Commit/decommit** via `mprotect`, and on UNMAP a fresh anonymous mapping over the range
  (`mach_vm_allocate` with `VM_FLAGS_FIXED|VM_FLAGS_OVERWRITE`), because `runner_image_c.rs:25-27`
  promises "the pages come back zero" and `MADV_FREE*` does not; all in 16 KiB host pages.
  Any guest operation finer than 16 KiB (the 4 KiB `WATCH_PAGE`, `constants/guest.rs:13`) is either
  widened (tracking may over-report, never under-report) or refused by name; `MAP_PAGE` is already
  16 KiB (`:27`).
- **Imports** as a C→Rust callback implementing `lx_host_import` over the `os` registry.
- **Dirty pages** as `mprotect(PROT_READ)` plus a SIGBUS/SIGSEGV handler (§0.2: macOS raises
  SIGBUS for these) that marks and re-opens the page. This is the docs/12 F2 push model, and the
  Windows runner already does it in-process with `VirtualProtect` + a vectored handler
  (`runner_c/track.rs`), so this is a port of an existing mechanism, not a new design. The fault
  path must also name a genuine guest fault (RVA, thread) and must not swallow the host's own
  faults.
- **GPU.** The device imports the in-process window pointer. MoltenVK and KosmicKrisp both
  advertise `VK_EXT_external_memory_host` (alignment 16 KiB, §0.2). The open part is whether an
  import over a `mach_vm_allocate` region behaves (coherence, the 2 MiB pieces, decommit while
  imported); `VK_EXT_metal_objects` + `newBufferWithBytesNoCopy:` stays the contingency (§4.2,
  §9 risk 1).
- **Image base.** No fixed base for the Mach-O image: `IMAGE_FLAGS`' 0x180000000
  (`toolchain.rs:28-29`) lies inside arm64's dyld shared region (§0.2); the image is PIE and the
  guest window, not the image, is what needs a fixed address.

**Adopt Model 1 only if** the single-process C→Rust callback boundary proves impossible (e.g. the
Rust runtime cannot call into the C runner without UB). That is the falsifier, not a default.

---

## 4. Each crate's macOS backend

### 4.1 `os` — CoreAudio, AVFoundation/VideoToolbox, BSD sockets, Mach, counters/disk/time

- **Counters (compile blocker).** `platform.rs:11` declares `counters` unconditionally; `read_tsc`
  and `tsc_frequency` use `std::arch::x86_64::{_rdtsc,__cpuid}` unconditionally
  (`counters.rs:9-32`). Target-gate and add arm64 arms: `read_tsc` = `mach_absolute_time()`,
  `tsc_frequency` = `1e9 * denom / numer` from `mach_timebase_info` (so `sceKernelGetTscFrequency`
  is `reference-matched`; §2.2 item 1's one-clock rule applies); `cpu_times` (already
  `#[cfg(not(windows))]`-refusing at `:66-70`) becomes `getrusage(RUSAGE_SELF)` for the process
  and `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` (or `thread_info(THREAD_BASIC_INFO)` for the
  user/system split) for the thread. macOS has no `RUSAGE_THREAD` (§0.2).
- **Audio.** Replace `waveOut` (`audio.rs`) with a CoreAudio `AudioUnit` behind the existing
  `AudioHost`/`AudioSink` (`crates/os/src/audio_out.rs`); keep the `audio_gone` silent-fallback
  contract (`platform.rs:98-115`), which is already `cfg`-split.
- **Movies.** `media_host` has a `#[cfg(not(windows))]` refuse arm (`platform.rs:77-91`); macOS arm
  = `AVAssetReader`/`VTDecompressionSession` (H.264→NV12, AAC→PCM), a codec it cannot decode
  refuses by name (no silent stub).
- **Sockets.** `sockets.rs` is Winsock; macOS = BSD sockets over `std::net`/`poll`, and
  `sockets_absent.rs` (already wired at `platform.rs:30-32`) has the BSD `EOPNOTSUPP = 45` shape.
- **Random/Disk/Time.** `random.rs` (`BCryptGenRandom`) → `arc4random_buf` (or `getentropy`,
  which takes at most 256 bytes a call; the caller's buffer is guest-sized), behind
  `ps5_random.rs:38-48`'s existing `cfg` split; `disk.rs` (`GetDiskFreeSpaceExW`) → `statfs`; `local_time.rs`
  (`GetTimeZoneInformation`) → `localtime_r`/`CFTimeZone`, making `host_zone`/`zone_offset_at`
  (currently refusing, `platform.rs:42-46,167-174`) real. Treat them as likely M6/M7 blockers,
  not polish: `host_zone` serves `gettimeofday` (`platform.rs:137-165`) and `free_bytes` the
  save-data paths (`:57-68`), and today's macOS arms refuse; the first run (M6) confirms which.
- **AJM and Videodec are cross-platform gaps that M7 depends on.** The earlier draft said neither
  title imports AJM, citing `docs/11`, which says nothing about inFAMOUS. Both titles' `eboot.bin`
  contain the strings `libSceAjm` and `libSceVideodec` (§0.2). `os` implements AJM only under
  `ps5_hle/ajm` (`codec_host()`, `platform.rs:50-55`, Windows-only), and has no Videodec HLE at
  all. The `census` verb settles which functions are imported (M5c's first step). If they are,
  the HLE lands platform-neutral and is tested on the Mac, and the macOS work is only the host
  decoder: AudioToolbox for AJM's codecs, VideoToolbox for Videodec's H.264. A codec with no host
  decoder refuses by name.

### 4.2 `gpu` — Vulkan on Metal (MoltenVK default, KosmicKrisp fallback; D-M6 revised by M7) + `VK_EXT_metal_surface`; guest memory

- **Instance and device creation (run time, before any surface).** MoltenVK is a portability
  driver, so the loader lists it only when the instance enables `VK_KHR_portability_enumeration`
  and sets `ENUMERATE_PORTABILITY_KHR`. Neither instance creation sets them (`context.rs:76-80`,
  `device_order.rs:66-69`), so on a MoltenVK-only Mac no device is found. A device that lists
  `VK_KHR_portability_subset` must also have it enabled (Vulkan spec), and `context.rs:137-139`
  does not. `context.rs:133-139` **requires** `VK_EXT_depth_clip_enable`, which MoltenVK 1.4.2
  does not offer (§0.2), so device creation fails there even after enumeration. It becomes an
  optional extension (KosmicKrisp has it; MoltenVK does not), with its draws refusing by name on
  a driver that lacks it (§0.3). Since M7 made MoltenVK the default, that refusal is the default
  path's known gap: a draw that needs depth-clip control stops by name there.
- **Which driver (resolved §0.3; revised by M7).** MoltenVK is now the default and KosmicKrisp
  the fallback (§0.3 has the evidence); the rest of this bullet is the original M3 survey.
  Originally: KosmicKrisp the default; MoltenVK a supported fallback, not second-class. The SDK ships both: MoltenVK (portability subset; no `depth_clip_enable`, no
  `logicOp`) and KosmicKrisp (conformant, has `depth_clip_enable`, `attachment_feedback_loop_layout`,
  `logicOp`; lacks `fragment_shader_barycentric` and `VK_EXT_metal_objects`). Neither has
  `geometryShader` or `pipelineStatisticsQuery`, so `rectangles` (`device_features.rs:173`) is off on
  both and rectangle-list draws stop by name (`device_extensions.rs:118-119`). Neither has
  `VK_EXT_mesh_shader` (optional, `device_extensions.rs:24`). M3 runs its device tests against both
  drivers and records the differences; feature gaps are reported per driver, and the default path
  targets KosmicKrisp's capabilities.
- **Surface.** `present_support.rs:16-30` names `ash::khr::win32_surface::NAME` and requires
  `surface_maintenance1`. That compiles on macOS (ash generates every extension for every target)
  and fails at run time with `SURFACE_REQUIRED`. macOS: `ash::ext::metal_surface::NAME`
  (`VK_EXT_metal_surface`; the `ash::mvk::macos_surface` module is the deprecated
  `VK_MVK_macos_surface`), created from the `CAMetalLayer*` handed across the front boundary.
  Both drivers advertise `VK_EXT_surface_maintenance1` and `VK_EXT_swapchain_maintenance1`
  (§0.2), so the strict check stays as it is. `present/swapchain.rs:7,22-30` is the compile
  blocker (`windows_sys`, `GetModuleHandleW`, `create_win32_surface`).
- **Device selection.** `device_order.rs` selects a *discrete* GPU by `VK_EXT_pci_bus_info` +
  `PSXRS_GPU_BUS` (`:28-52`); Apple's GPU is `INTEGRATED_GPU` with no PCI bus (§0.2), so
  `selected_index()` fails, and so does every opt-in GPU test (`tests/support/gfx10_device.rs:105`
  calls `Context::create_selected`). macOS: when no discrete GPU is listed, select the single
  integrated device (refuse by name if there are several), and restate the machine rules for the
  Mac: no buses, and one integrated GPU that also drives the display, under the Mac's own grant
  rule (`AGENTS.md`, "Machine rules on the Mac"). No Mac step uses the owner's Windows GPUs.
- **Guest memory.** Under Model 2 the sections collapse to an in-process window pointer, imported
  in 2 MiB pieces (`guest_import_calls.rs:129-174`; its "4 KiB aligned" comment at `:127-128`
  becomes 16 KiB, the drivers' `minImportedHostPointerAlignment`). The contingency is
  `VK_EXT_metal_objects` + `MTLBuffer` from `newBufferWithBytesNoCopy:` (MoltenVK only). The seam
  is the `os` trait `GuestSections` (`crates/os/src/graphics_host/sections.rs:16`) that
  `GuestImports` (a struct, `guest_imports.rs:30`) consumes, so a macOS source of sections fits
  without changing `GuestImports`' callers. A device that can do neither refuses by name
  (`guest_imports.rs:46-50` already does).
- **Call-site gating.** `guest_import_calls.rs` (`:32,67,73,84`) is already `cfg`-split with
  refusing non-Windows arms; `present/swapchain.rs` is not. `owned_sections.rs` exists but is
  **not declared** in `gpu`'s `platform/mod.rs`, so it is not a compile-surface item today; it
  becomes real only with the §3.3 section work.

### 4.3 `input` — GameController, IOHID, AppKit keyboard/mouse

`monitor.rs` isolates the concrete pad sources behind `#[cfg(windows)]` (`:6-9`), leaving the
portable `PadSource` trait (`:31-38`) and formats — **so `input` already compiles on macOS**; this
backend is runtime-only, not a compile item. New macOS sources: `gamecontroller_pads.rs`,
`iohid_pads.rs`, and AppKit keyboard/mouse feeding `formats/keyboard.rs` (there is no
`formats/query`; the formats are `keyboard`, `layout`, `rumble`, `scripted`, `sony*`, `xinput`).
The Sony report parsers (`formats/sony.rs`, `sony_motion.rs`, `sony_output.rs`) are portable byte
functions, so an IOHID source that reads raw DualShock 4/DualSense reports reuses them unchanged,
touchpad and motion included, keeping byte parity with the Windows path; GameController exposes
the same inputs through its own object model, which would need a second mapping. Which source wins
when both see a pad is a M4 decision recorded in its wave doc. The Obj-C lives in the
adapter dylib (§4.5); `input` consumes a C-ABI table **[osxrs D-10]**.

### 4.4 `front` — AppKit window/event loop/capture/control socket/metrics

- All of `services/platform/` is `#[cfg(windows)]` (`mod.rs`); `run`/`prepare_test_run` refuse on
  non-Windows (`mod.rs:53-73`). Two non-Windows **compile errors** exist today:
  `services/session.rs:77` calls `platform::pipe::start`, and `services/metrics.rs:34,40,47` call
  `platform::process::cpu_seconds`/`private_mb`. M0 makes these real, not deleted.
- **Data folder first.** `data_dir` (`lib.rs:86-94`) makes a *folder* source its own data
  folder, so `show <dump>` writes `psxrs.ini`/`run.log` into the dump. That has already happened
  (§0, `CUSA00223/`). Before any M3 run, a folder source's ini and log go to a writable per-title
  folder instead (Q-M8 picks where; `games/<name>/` matches §6). This is platform-neutral and
  changes Windows too, so it is its own commit with a test.
- macOS mirrors of the Windows set: `window.rs` (NSApplication/NSWindow), `message_loop.rs` (an
  `NSEvent` drain in place of `GetMessageW`), `title.rs`/`icon.rs`, `sizing.rs`/`fullscreen.rs`,
  `capture.rs`, `process.rs` (`task_info`/`proc_pid_rusage`).
- **Capture, window-only.** `CGWindowListCreateImage` is obsoleted in macOS 15 (§0.2), so it is
  not an option. Use the in-process path: read back the presenter's last image, which needs no
  permission and is exactly the window's content (the Windows `PrintWindow` rule, "the window,
  never a screen copy", is met by construction). Window chrome (title bar) is the one thing it
  lacks. `screencapture` is never used, in any form (docs/00 §5); capturing chrome through
  ScreenCaptureKit would need the Screen Recording permission (a TCC prompt tied to the launching
  terminal for a bare binary) and is not done without an owner decision. The backing scale is 2× on
  Retina, not this machine's 3×; captures and `sizing.rs` must distinguish points from pixels.
- **Control pipe.** `constants/control.rs:1` is `\\.\pipe\psxrs_ctl_`; macOS replaces
  `services/platform/pipe.rs` with a Unix-domain socket `<run dir>/psxrs_ctl_<pid>.sock`, keeping
  the exact grammar in the portable `services/control.rs`. `sun_path` holds 104 bytes on macOS
  (`sys/un.h`), and `games/<name>/<name>_data.host/` under a home folder can exceed that, so an
  over-long path falls back to a short fixed folder (`/tmp/psxrs/psxrs_ctl_<pid>.sock`, created
  0700) and the run log names the path used. Clients find it by PID either way. The Python
  clients (`scripts/play_control.py`, `scripts/play.py`) switch transport in the same wave
  (Q-M4, §4.9).
- **Help window.** An owned `NSPanel`/`NSWindow`; `FrontHost` (`model/host.rs:4`) is unchanged.

### 4.5 AppKit/Obj-C behind a thin C-ABI adapter dylib

Adopt the **[osxrs D-09]** pattern: a plain Obj-C(++) dylib behind a C header (opaque handles, C
types, an error code per entry) owns NSApplication/NSWindow/CAMetalLayer/GameController. Build it
with plain clang (`-framework AppKit -framework Metal -framework QuartzCore -framework
GameController -framework IOKit`) on the Mac only. arm64 code must carry at least an ad-hoc
signature to run **[osxrs D-11]**; Apple's linker already ad-hoc signs every arm64 executable and
dylib it links, so no separate `codesign` step is needed for local runs. One is needed only after
a binary is modified post-link, or for an `.app` bundle's seal. The Rust `front`/`input` compile
against a headless stub elsewhere so the Windows CI job stays green. **Line limits:**
`style.rs` counts only `.rs` (`crates/build/tests/style.rs:88`), and its process-killing check
scans `rs c cpp h py ps1 yml` (`:73`). Add `m`, `mm` and `sh` to both in M0, so the adapter's
Obj-C and any Mac scripts are held to the same rules from their first commit.

### 4.6 `build` — Apple clang → Mach-O; toolchain discovery; doctor; cpuid/rdtsc

- **Toolchain.** `toolchain.rs:24` `FLAGS` = `-O3 -march=x86-64-v3 -DLX_GUEST_LINKED`;
  `:28-29` `IMAGE_FLAGS` = `--image-base,0x180000000` + `--disable-dynamicbase` (PE-only);
  `:116-122` resolves an llvm-mingw `clang.exe` (`toolchain/discovery.rs:5-27`: `PSXRS_LLVM_MINGW`,
  a bundled `toolchain/llvm-mingw`, then a hard-coded `D:\` path). macOS: discovery is
  `PSXRS_CC`, then `xcrun --find clang`; `FLAGS` for arm64 are `-O3 -ffp-contract=off
  -DLX_GUEST_LINKED` (no `-march=x86-64-v3`; the manifest's `cpu` records the level and
  `cpu_level.rs:22-30` already branches on `Some(other)`); and the image is a PIE `MH_DYLIB`
  (§3.3), with **no** fixed base (0x180000000 is the dyld shared region, §0.2). The cache key
  already includes the compiler identity (`toolchain/identity.rs:1-4`, `clang --version` without
  its install line) and the flags (`toolchain.rs:36-46`), so Windows and Mac objects never mix and
  an Xcode update rebuilds. `identity.rs:16` words its error "llvm-mingw clang"; make it neutral.
- **`cpu_level.rs` (compile blocker).** Uses `std::arch::is_x86_feature_detected!` unconditionally
  (`:9-18`); an arm64 package records `cpu: "arm64"` and the check is target-gated to a no-op for
  that level (Windows unchanged). An x86-64 package copied to the Mac, or an arm64 one to Windows,
  is refused by name by the same function.
- **`thread_sample::ticks()` (compile blocker).** `services/platform/thread_sample.rs:158-165`;
  on arm64 it reads the §2.2 item 1 clock.
- **File names (`.exe`/`.dll` everywhere).** `constants/relink.rs:20-21` (`IMAGE`,
  `HEADLESS`), `lift/toolchain.rs:136,155`, `toolchain/split_link.rs:15,34,43`,
  `toolchain/part_relink.rs:41`, `cli/lift_run/lift_protocol/image.rs:41`, `lift/publish.rs:7`,
  `cli/build.rs:107` (`<name>.exe`), `toolchain/discovery.rs:19` (`bin/clang.exe`), the words in
  `constants/words.rs:16-18,44` and `constants/play.rs:48`, and the launcher's
  `constants/engine.rs:16`. One host-suffix constant (`std::env::consts::EXE_SUFFIX` /
  `DLL_SUFFIX`) replaces them; `main.rs:27` already dispatches on the file *stem*, so a suffix-less
  `psxrs-lift-run` works. The Mac image is `lift-image.dylib`; there is no separate image process
  to name.
- **Parts/split-link.** `toolchain.rs:48-114` + `parts.rs` + `split_link.rs` split into
  `lift-part-NN.dll` because a PE can't exceed 2 GiB / 65,535 exports, and they lean on
  `llvm-dlltool.exe` (`split_link.rs:34`). Mach-O has neither limit, but arm64 has `adrp`'s ±4 GiB
  reach (§3.3): **first cut = one Mach-O dylib**, keeping `parts.rs`'s planning and falling back
  to several dylibs only if one exceeds that reach.
- **Runner.** §3.3's single-process host rewrite (`runner_c*.rs`, `runner_transport_c/*.rs`,
  §3.1's table, + host side).
- **`doctor`.** Check Apple clang + Xcode command-line tools (`xcrun --find clang`), a Vulkan
  loader and driver (the same instance creation `gpu` uses, so a missing portability flag shows
  here, not at play), and `sysctl(hw.memsize)`/`host_statistics64` (`services/platform/memory.rs:26`
  currently refuses). Same `ok`/`FAIL` exit-1 contract. Do not rely on `DYLD_LIBRARY_PATH`: macOS
  strips `DYLD_*` variables when it starts a protected system binary (a `/bin/sh` or `env` in the
  chain drops them). Find the loader by an explicit path (`PSXRS_VULKAN_LOADER`, then the bundle,
  then the SDK), and select the driver with `VK_DRIVER_FILES`.
- **`relink`/replace: compiles, but its guarantee does not hold.** `lift/relink/replace.rs:15-27`
  opens each file with `FILE_SHARE_DELETE` (already `#[cfg(windows)]`, `:20-25`) because on
  Windows that open *fails* while the game runs, which is how a relink refuses to replace a running
  game (`:13-14`, and the `SHARING_VIOLATION`/`USER_MAPPED_FILE` codes at `:29-31`). On macOS the
  open always succeeds and `rename` over a mapped dylib succeeds too, so a relink would silently
  replace a running game's image. The macOS arm needs its own running-game check (a lock file the
  player holds with `flock` for its lifetime; relink refuses by name while it is held), plus
  `rename` + `fsync` for the all-or-nothing replace, preserving `docs/03` §8's contract. Until
  then the macOS `relink` refuses by name.
- **Job objects.** `services/platform/job.rs` confines compilers in a Windows job (`:8`) and has a
  `#[cfg(not(windows))]` arm (`:59`). macOS: a process group plus `setrlimit` per child, and
  `killpg` on stop, never a kill by name.

### 4.7 `package`, `loader`, `config`, `shader`, `runtime`, `translator`

No macOS backend. `translator` gains the §2.2 lowering and header changes (and, in M1b, §2.3's
extraction); `runtime` needs nothing (§1.1). `shader` needs no code change, but its tests find
`spirv-val` only through `PSXRS_SPIRV_VAL` or a Windows path
(`crates/shader/tests/support/mod.rs:155-161`), so the Mac lanes set
`PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val`, or the validation silently does not run.

### 4.8 `launcher` — its own workspace, Linux-only `cfg(unix)` today

The launcher builds `eframe` with the `wgpu` renderer (`launcher/Cargo.toml`), which runs on
Metal, and its `build.rs` embeds the Windows icon/manifest only when the target is Windows. What
breaks on macOS is the process layer: `services/platform/mod.rs:19-24` maps every `cfg(unix)` to
`linux_process.rs`, which reads `/proc/<pid>/exe` (`:9,16`) and calls `SYS_pidfd_open`/
`SYS_pidfd_send_signal` (`:41-51`). `libc` has no such constants for Apple targets (checked in
libc 0.2.191), so the launcher **does not compile** on macOS. The fix is a `macos_process.rs`
selected by `cfg(target_os = "macos")`: `proc_listpids` + `proc_pidpath` for "which games are
running", `kill(pid, SIGTERM)` by PID, and process groups for builds (as `linux_process.rs:82-87`
already does). *At review time (2026-12-08) the working tree held uncommitted launcher changes
by someone else, not this review: `macos_process.rs` (`proc_pidpath`, `kill`), a shared
`unix_tree.rs`, and `mod.rs` split into `target_os = "linux"`/`"macos"`. That is the shape
described here. It is not counted as done until it is committed and passes ML's gate.* The
launcher's data folder is `dirs::data_local_dir()`
(`services/data_dir.rs:14`), which is `~/Library/Application Support` on a Mac. The default build
location is `<source folder's parent>/psxrs/<name>` (`model/build_layout.rs:17-24`,
`constants/engine.rs:26-27`), so a dump at `/Users/chris/games/inFAMOUS-First-Light/CUSA00575`
builds to `/Users/chris/games/inFAMOUS-First-Light/psxrs/<name>`, outside the dump but not under
§6's `games/` unless the user sets Build location. `PSXRS_IMAGE` (`engine.rs:16`) follows §4.6's
naming. Exit gate (ML, §5.1): `cd launcher; cargo test --locked` passes on the Mac, and a real
`psxrs` launch lists, builds (through the real `psxrs-build`) and starts First Light.

### 4.9 Scripts and the harness

- `scripts/play_control.py:58` opens `\\.\pipe\psxrs_ctl_<pid>`; on the Mac it connects to the
  §4.4 socket. `host_window_*.py` is Win32 `ctypes` (`host_window_win32.py`, `PrintWindow` in
  `host_window_capture.py:14,64`); its Mac sibling asks the player for an in-process capture over
  the control socket, so the harness never needs Screen Recording. `AGENTS.md`'s `py` launcher does
  not exist on macOS: the Mac lane is `python3` with `PYTHONDONTWRITEBYTECODE=1`.
- `scripts/build/build.ps1:35` throws unless the Rust host is `x86_64-pc-windows-msvc`, and
  `build/cache.ps1:26-27` lists only Windows triples, so prune never sees an
  `aarch64-apple-darwin` cache. PowerShell 7 runs on the Mac (`/usr/local/bin/pwsh` here), so the
  Mac release lane is a host branch in these scripts, not a second script family: the triple in
  prune's list, a Mac host check, `dist/psxrs` holding `psxrs-build`, the adapter dylib and the
  Vulkan loader + driver JSON (§8).
- Whether the harness transport change belongs to this port is Q-M4; this plan's answer is yes for
  `play_control.py` (M3 needs `status`/`quit` from a script) and later for the rest.

---

## 5. Lane A and Lane B milestones

$REPO = `/Users/chris/Projects/psxrs`; the dumps are read-only, outside the repo. The workspace
gate is `cargo test --workspace` (seconds-fast). Lane A is organised as **three phases, each
ending in a visual exit** (owner, 2026-12-08). The work inside them is **tracks**, which keep the
IDs used throughout this doc (M0, M1a, M2, M3, M4, M5a, M5b, M5c, M6, M7, ML). Every track lists:
goal, exact files, and runnable acceptance (on the Mac unless stated) with its **exit gate** (what
must be true, in countable terms). A phase's progress checklist is its tracks' exit gates, and its
visual exit is the only visual checkpoint. A track's own non-visual evidence is its **track
checkpoint**. A track is a wave (`docs/04`): its brief names the sources it owns. The dumps are
owned by one wave at a time, and no wave copies them or writes into them. GPU/window runs need a
grant under the Mac's restated machine rules (§9 risk 8). **Every gate below was audited
against D-MT (§0.3, "the goal is working games")**; what was cut or folded into a visual exit,
and why, is §5.4.

### 5.1 Lane A — the C-lift lane, in three visual phases

**A phase groups tracks by the visual exit they serve; it does not delay them.** A track starts
the moment its own "needs" (§5.3) have met their exit gates, whatever phase it is listed under,
and a phase's visual exit is checked when its last track lands. So Phase 2 and Phase 3 tracks run
during Phase 1 wherever their needs allow. For example, M4 starts right after M3, and M1a starts
on day one.

**Can start immediately (on this Mac alone; nothing else needs to be green first, and no
step anywhere in this plan needs a Windows machine, run or recording):**

- **M0** itself.
- **M1a's compiler seam and Mac-only references** (§2.4): the `PSXRS_CC`/`xcrun` discovery, the
  clock and CPUID-encoding tests (§2.4), the `cmpxchg16b` specification table, and the
  harnesses' lifted side under the undefined-behaviour sanitizer. `translator`, `runtime`,
  `loader` and `package` already check clean on the Mac (§0.1 item 7), so `cargo test -p
  translator` runs here without M0.
- **The x87 out-of-bounds fix and `lx_cas16` → `CASP`** (§2.2 items 3 first part and 5, part of
  M1a). They are `translator` C-text changes with Mac-only gates: the x87 copies are shown
  in-bounds by running the existing x87 cases under `-fsanitize=address`, and `lx_cas16` by the
  two-thread contention count (zero lost updates). An "x87 results equal the 80-bit reference"
  claim belongs to M5c, and is made only for x87 forms the census finds (D-M16 permits
  SoftFloat; it does not require it).

**Not immediate: Lane B's B-0** (§5.2). It needs Lane A's lifted code to build and run on the
Mac first, because Lane A is its reference. So it starts after M1a, not on day one.

#### Phase 1 — Window on screen

**Visual exit.** A 1280×720 window captioned `<title> - psxrs`, the `icon0.png`, a
`CUSA00575 01.00`-style details line; F11 toggles fullscreen (the Mac has no Alt+Enter
convention; Ctrl+Cmd+F is the system one, Q-M13); an in-process capture shows the Vulkan-on-Metal
clear colour; the window closes by its socket command and no process remains (kill by PID only);
the dump folder is byte-for-byte unchanged afterwards. The wave doc states whether the window was
observed directly or only through `status`.

**Tracks.** M0, then M3 (M3 needs M0). **In parallel during Phase 1:** M1a (from day one, above),
and, once M0 is green, M2 and M5a (Phase 2 tracks whose needs are met). Lane B's B-0 can begin
once M1a has met its gate.

##### M0 — workspace checks, lints and tests on macOS; a macOS CI job

**Goal.** `cargo check`, `clippy -D warnings` and `cargo test --workspace` pass on arm64, with
Windows-only crates compiled out and every non-Windows `services/platform` real or a refuse-by-name
stub. No gameplay. Windows behaviour and test counts unchanged.

**Exact changes (the compile fixes, in the order a green `cargo check` needs them — `front`
and `os` fail first and mask `build`/`gpu`/`runtime_native`, §0.1 item 7):**

1. `crates/front/src/services/metrics.rs:34,40,47` + `session.rs:77` — add non-Windows arms for
   `platform::process::{cpu_seconds,private_mb}` and `platform::pipe::start` (§4.4). The macOS
   control pipe is a Unix socket (real in M3); refuse-by-name is acceptable here at M0.
2. `crates/os/src/services/platform/counters.rs` + `platform.rs` — target-gate `std::arch::x86_64`,
   add `mach_absolute_time`/`mach_timebase_info` and process/thread CPU-time arms (§4.1).
3. `crates/build/src/lift/cpu_level.rs` (+ `lift/mod.rs`) — target-gate `is_x86_feature_detected!`;
   an arm64 package records `cpu:"arm64"` (§4.6). `services/platform/thread_sample.rs:158-165` —
   target-gate `ticks()` onto the same clock (§2.2 item 1).
4. `crates/gpu/src/services/platform/present/swapchain.rs:7,22-30` — gate the file-scope
   `use windows_sys` and the Win32 surface; add a `cfg(target_os = "macos")` refuse-by-name surface
   (real Metal = M3). `present_support.rs` compiles as is (§4.2); `guest_import_calls.rs` is
   already `cfg`-split.
5. `crates/runtime_native` — no source change expected: it is `#[cfg(windows)]`-compiled-out and
   blocked only transitively; confirm once `os` checks. `relinker`'s Windows-only *targets* are
   likewise gated, not rewritten.
6. **Whatever the unmasked crates report next.** `cli`/`build`, `gpu` and `runtime_native` have
   never been checked on the Mac (§0.1 item 7); the list above is read from source, and M0 is done
   when the compiler, not this list, says so. Expect `dead_code`/`unused_imports` from helpers whose
   only callers are `#[cfg(windows)]`; fix them by gating, never by `#[allow]`.
7. `crates/build/tests/style.rs:73,88` — add `m`, `mm`, `sh` (§4.5).

**Moved out of M0:** the translator's emitted-C fixes (`c_remaining.rs`, `lower_misc.rs`) are not
`cargo check` errors and change `ABI_VERSION`; they land in M1a with the compile proof that tests
them. **Not a compile item:** `input` already compiles (§4.3/M4).

- `.github/workflows/ci.yml` — add a `macos` job (§7). **Keep the Windows `check` and `launcher`
  jobs and their tests.**

**Acceptance (exit gate: every command exits 0 on the Mac, and the CI job is green).**
```sh
cd /Users/chris/Projects/psxrs
cargo check --workspace --all-targets --locked
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all --check
PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val cargo test --workspace --no-fail-fast
```
**Track checkpoint** (headless): the macOS CI job green beside
`windows-latest` on a branch push, and the Windows jobs' test counts unchanged.

##### M3 — `front` + the `gpu` clear path

**Goal.** A real AppKit window pumps `FrontHost`, and a Vulkan driver on Metal presents a cleared
frame.

**Exact changes.** `front::data_dir` stops writing into folder sources (§4.4, first); §4.4 AppKit
backend + Unix-socket control pipe + the Obj-C adapter (§4.5) + in-process capture;
`scripts/play_control.py`'s socket transport (§4.9); §4.2 portability enumeration,
`depth_clip_enable` made optional, `present/swapchain.rs` (`VK_EXT_metal_surface` from
`CAMetalLayer*`), `present_support.rs`, the `device_order.rs` integrated-device fallback. Guest
memory import is **not** here; it needs the M5b runner.

**Acceptance (exit gate: Phase 1's visual exit seen, `quit` leaves no process, the dump
unchanged, device tests pass on at least one driver with the other's differences listed).**
```sh
cargo run -p cli --bin psxrs-build -- show /Users/chris/games/inFAMOUS-First-Light/CUSA00575
# the dump folder must be unchanged afterwards: `ls -la` before and after, identical
printf 'quit\n'   | nc -U <rundir>/psxrs_ctl_<pid>.sock   # window closes; no process left
for d in MoltenVK_icd.json libkosmickrisp_icd.json; do
  VK_DRIVER_FILES=$HOME/VulkanSDK/macOS/share/vulkan/icd.d/$d PSXRS_VULKAN=1 \
    cargo test -p gpu --no-fail-fast; done
```
**Track checkpoint.** Phase 1's visual exit (above) is M3's checkpoint; M3 is done when that
exit is seen and the acceptance above passes.

#### Phase 2 — First frame

**Visual exit.** The window shows First Light's first real frame (logo/menu), not the clear colour:
the metrics count at least one guest flip, and a capture taken through the socket is not the clear
colour (M6's exit gate). No faked frame.

**Tracks.** M1a, M2, M5a, M5b, M5c, M6. **Parallel groups:** M1a from day one (§5.1 list); M2 and
M5a once M0 is green (M5a also needs M1a), alongside Phase 1's M3; then M5b and M5c in parallel
(M5b also needs M2 and M3); M6 last. M5c gates M6 only if the census lists x87/`cmpxchg16b` on
First Light's path.

##### M1a — the arm64 compile proof and the Mac-only references (needed by M5a and M5c)

**Starts immediately** (§5.1 list): everything here runs on this Mac alone. `--test
arm64_compile` needs only Apple clang and `translator`, which already checks clean on the Mac;
it does not wait for M0.

**Goal.** The emitted C is proven ISA-clean on arm64 by compiling it, and arm64 semantics are
checked on the Mac without an x86 CPU or any other machine (§2.4).

**Exact changes.** §2.2 items 1–2 in `translator` (`c_remaining.rs:45-47`,
`lower_misc.rs:33,36,40,70`, new header helpers under `LX_NATIVE_X86`/`#else`, `ABI_VERSION` +1);
the x87 out-of-bounds copies made safe (§2.2 item 3, first part); `lx_cas16` (§2.2 item 5); the
compiler seam, and a new `mac_reference` test holding §2.4's Mac-only references: the clock's
monotonicity and rate, the `cmpxchg16b` table and contention count, and the families' lifted
side under the undefined-behaviour sanitizer (the CPUID encoding is checked by the runner's
`runner_cpu` test, M5b).

**Acceptance (exit gate: all pass on the Mac; the emitted-C goldens change only where §2.2
says).**
```sh
cargo test -p translator
cargo test -p translator --test generated_c           # goldens: only rdtsc/cpuid/segment text moves
cargo test -p translator --test arm64_compile         # new: -c, -Werror, header + package_runtime
PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference   # new: §2.4's references
```
**Track checkpoint** (headless): the arm64 compile test and the `mac_reference` pass count
recorded in the wave doc (cases per reference kind, sanitizer reports = 0, lost updates = 0,
mismatches = 0 or each one named).

##### M2 — `os` backend

**Goal.** `os`'s host services do real work on macOS instead of refusing (§4.1).

**Exact changes.** §4.1 files behind the existing trait seams.

**Acceptance (exit gate: `cargo test -p os` passes; the former refusals do real work, which
M6/M7's runs show).**
```sh
cargo test -p os
```
Tests only where a running game would not pinpoint the bug (D-MT): the TSC is monotonic and its
frequency is the timebase's (one clock, §2.2 item 1); a loopback socket pair round-trips bytes
through `HostSocket` in the BSD `sockaddr` layout (online paths may never run in M6/M7); the
audio sink is taken at the device's real rate (opt-in, `PSXRS_AUDIO=1`; `sceAudioOutOutput`
paces a title). No test restates a host call (`free_bytes`, `host_zone`, `arc4random_buf`, a
thread's CPU time); the audio is heard in Phase 3's visual exit.

##### M5a — toolchain, Mach-O link, names, `doctor`

**Goal.** `doctor` reports a usable toolchain; `build` compiles and links an arm64
`lift-image.dylib` for First Light (it does not run yet).

**Exact changes.** §4.6: discovery, arm64 `FLAGS`, the dylib link (no PE flags, no fixed base),
the host-suffix constant for every `.exe`/`.dll` name, `cpu_level`, `doctor`, and `relink`'s
refusal until its running-game check exists. Also the folder-patch item (§6.3), which is
platform-neutral and is built and tested on the Mac with a synthetic two-folder fixture.

**Acceptance (exit gate: `doctor` exit 0, `@result ok`, and both binaries declare the D-M5
floor).**
```sh
cargo run -p cli --bin psxrs-build -- doctor                       # exit 0, every line ok
cargo run -p cli --bin psxrs-build -- build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --outdir games/FirstLight -o FirstLight --jobs 8 --machine       # @result ok ...
vtool -show-build target/debug/psxrs-build                          # minos 14.4
vtool -show-build games/FirstLight/FirstLight_data/lift-image.dylib # minos 14.4
```
The Mach-O type, the ad-hoc signature and the manifest's `cpu` are not checked here: M5b's
`dlopen` and `cpu_level::check` refuse by name if any is wrong (D-MT). The `minos` check stays
because a raised floor would run fine on this Mac and break only older ones. The folder-patch
fixture stays because a wrong layer runs the unpatched code without failing.

##### M5b — the single-process runner

**Goal.** The player `dlopen`s the image and runs First Light's guest code in-process (§3.3), with
imports served by `os`, the guest window reserved, tracked and imported by the device.

**Exact changes.** The runner rewrite (`lift/runner_c*.rs`, `runner_transport_c/*.rs`, §3.1's
table), the C→Rust import callback, the SIGBUS/SIGSEGV tracker and fault report, guest threads on
pthreads, address waits, and `gpu`'s in-process `GuestSections` source.

**Acceptance (exit gate: a synthetic guest round-trips; First Light runs until a *named* stop, and
the stop is an HLE/GPU gap, not a runner fault).**
```sh
cargo test -p cli --test lift_memory --test lift_protect --test lift_fault --test lift_child_end
cargo run -p cli --bin psxrs-build -- play games/FirstLight/FirstLight_data
```
The four tests exist today for the Windows runner (`crates/build/tests/`); each gains its macOS
arm under the same name (§7).

##### M5c — arm64 semantics: census, x87, the rest of §2.2

**Goal.** The titles' x87 and atomic forms behave as §2.4's Mac-only references say. The work
is sized by what the titles' code actually uses, not by the x87 instruction set.

**Exact changes.**

1. **Census first.** `census` both titles and record in the wave doc: every x87 form and every
   `cmpxchg16b` site on the titles' code (with counts), the `libSceAjm`/`libSceVideodec`
   imports, and the CPUID leaves the titles read (confirming M5b's table).
2. **x87 only for what the census finds.** For each x87 form listed: the 80-bit software path
   (§2.2 item 3), and `mac_reference` cases that check it against SoftFloat `extF80`, vendored
   for that purpose (D-M16 permits it). Each listed transcendental is implemented from SoftFloat
   primitives and marked `reference-matched`, or stops by name (§2.4). **If the census finds no
   x87 forms on the titles' code, no x87 tests are written, SoftFloat is not vendored, and the
   wave doc and ledger record the x87 work as not needed**; M1a's by-name stop stays the guard.
3. `cmpxchg16b` needs no new work unless the census finds a form M1a's table and contention
   test do not cover.

**Acceptance (exit gate: the census is recorded; for every x87 form it lists, `mac_reference`
mismatches = 0 and each transcendental is named as reference-matched or stopping; or, if it
lists none, the x87 work is recorded as not needed).**
```sh
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-First-Light/CUSA00575
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-Second-Son/CUSA00223
PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference   # x87 cases only if listed
```

##### M6 — Lane A boots First Light to its first frame

**Goal.** The C-lift lane runs First Light (CUSA00575) to a submitted flip.

**Exact changes.** Start from the static inventory, not from one stop per run. `psxrs-build
bringup <dump>` lists every imported function the registry does not implement, without running
the game (measured 2026-12-08: First Light 448 imported library:nid pairs, 320 covered,
**128 missing**; Second Son 402, 290, 112, and all 112 are among First Light's 128). By library:
libSceGnmDriver 68, libSceNet 15, libSceNpTus 8, libSceHttp 7, libSceVideodec 6, libSceAjm 4,
libSceVideoOut 4, libkernel 4, libSceNpScore 3, libSceNetCtl 2, libSceNpWebApi 2, and one each
in libSceDiscMap, libSceJson2, libSceNpManager, libSceRtc, libSceSaveData.

1. Run `bringup` on both dumps at the wave's start and record the lists in `docs/waves/M6.md`.
2. Implement in batches by library, real behaviour only (no silent stubs; a function with no
   defensible behaviour fails by name). Order: what First Light's boot path needs first
   (libkernel, VideoOut, DiscMap, SaveData, Rtc, then GnmDriver), then the rest.
3. Use `play` to confirm the order and catch what a static scan cannot (calls through data,
   `dlsym`-style lookups, missing behaviour inside an implemented function): run, read the named
   stop in `lift-run.log`, fix, repeat. No faked frame.
4. Re-run `bringup` after each batch; the wave doc records the missing count falling.

The list is an upper bound: online services (Np*, Http, Net) may never be reached on the way to a
first frame. Ajm and Videodec are confirmed imports and belong to M7 unless First Light's boot path
reaches them.

**Acceptance (exit gate: the metrics count at least one guest flip, and a capture taken through the
socket is not the clear colour).**
```sh
cargo run -p cli --bin psxrs-build -- play games/FirstLight/FirstLight_data
```
**Track checkpoint.** Phase 2's visual exit (above) is M6's checkpoint;
`games/FirstLight/FirstLight_data.host/run.log` / `lift-run.log` name the stop if it stopped.

#### Phase 3 — Gameplay

**Visual exit.** Both windows reach controllable gameplay (docs/11 §1, judged by the owner),
driven by a physical pad and by the keyboard, with the game's audio heard; a window capture per
title; the `scripts/play.py` report (which drives the control socket's `press`/`touch`) names
`lift`, the frame source, and the dimensions. This exit absorbs M2's audio check and M4's
socket and physical-input checks (§5.4).

**Tracks.** M4, ML, M7. **Parallel groups:** M4 runs from the end of Phase 1 (it needs only M3);
ML starts after M3 and builds after M5a, so both can be done during Phase 2. M7 starts at
M6 and is the phase's last track.

##### M4 — `input`

**Goal.** A real pad and keyboard drive the portable input model (§4.3).

**Exact changes.** §4.3 sources + the AppKit keyboard/mouse path through the adapter.

**Acceptance.**
```sh
cargo test -p input --no-fail-fast
```
The tests keep what play would not pinpoint: the Sony report parsers on scripted bytes and the
float→byte stick/trigger scaling. The socket `press`/`touch` and a physical pad are proven by
Phase 3's visual exit, not a separate checkpoint (§5.4). M4 needs only M3 (the adapter and the
socket), so it starts as soon as Phase 1 lands and runs in parallel with all of Phase 2. It is
listed under Phase 3 because M7 is the first track that needs it.

##### ML — the launcher on macOS (starts after M3; builds after M5a)

**Goal and gate.** §4.8: `cd launcher; cargo test --locked` and clippy pass on the Mac; the real
launcher lists the two dumps, builds through `psxrs-build` and starts a build (after M5a) without
writing into a dump.
**Track checkpoint.** The launcher window listing both dumps, with the dump folders unchanged
afterwards; its game start is seen as Phase 1's window.

##### M7 — both games to gameplay

**Goal.** First Light (CUSA00575 + `CUSA00575-patch`) and Second Son (CUSA00223 + `CUSA00223-patch`)
pass the owner's standard (docs/11 §1: past the intro, minutes of real movement, correct picture,
no crash).

**Exact changes.** Whatever M6 exposes: `sceGnm*`/`sceAgc*`, VideoOut/PM4, shaders, audio (M2),
input (M4), AJM/Videodec if the census lists them (§4.1), and the patch layering (§6.3).

**Acceptance (exit gate: docs/11 §1 for each title, judged by the owner, with a `scripts/play.py`
report per title naming `lift`).**
```sh
cargo run -p cli --bin psxrs-build -- build /Users/chris/games/inFAMOUS-Second-Son/CUSA00223 \
  --outdir games/SecondSon -o SecondSon --jobs 8
cargo run -p cli --bin psxrs-build -- play games/SecondSon/SecondSon_data
```
**Track checkpoint.** Phase 3's visual exit (above) is M7's checkpoint.

#### Backlog (not in any phase)

##### M1b — the shared ISA-core crate (optional; gated outside this repo)

**Goal.** §2.3's extraction, only after osxrs R1 has replayed and the owner accepts a cross-repo
dependency (Q-M12). Exit gate: `generated_c` goldens byte-identical before and after, and
`cargo test -p translator` unchanged on both hosts. Nothing in M2–M7 waits for it.

### 5.2 Lane B — run-in-place on macOS, an honest plan

**The premise, stated plainly.** The lane's whole point is that the host executes the guest's own
x86-64 in place, patching only what the host cannot run (AMD-only, `fs:`-TLS, ABI) and reading
identity memory, `fs` base and faults as x86-64. Build time (`relinker`) writes a **PE**
(`pe.rs`), an x86-64 `sse4a` sequence (`sse4a.rs`) and a red-zone copy (`red_zone.rs`); run time
(`runtime_native`) is Win64/SysV64 in `std::arch::asm!` (`abi.rs:6,21,68-90`) with a VEH fault
path (`services/platform/veh.rs`). On arm64 that premise is void. macOS has no PE loader on any
CPU, and x86-64 code of any format runs on Apple silicon only under Rosetta 2, which psxrs never
uses (D-M16b, §0.3; it is also not installed here, and macOS 27.2's own system binaries carry no
x86-64 slice, §0.2). So the lane must emit arm64 itself. `docs/01` §0 does not say "not emulation" (the
earlier draft cited it); it defines run-in-place as "build-time AMD lowering and Windows PE
output", which is the same conclusion. Lane B is a **separate track, outside
Lane A's three phases**: no Lane A phase exit waits for it. Each step waits only on what it truly
uses (§5.3), and all of it runs on this Mac. B-0 needs the Mac to build and run lifted code
first (M1a), because Lane A's lifted C is its reference. It needs no more than that: no `dylib`
link (M5a) and no runner (M5b), because the probe is one function linked into a test executable.
B-1 and B-2 go ahead once B-0 passes (the lane is in scope, D-M14). B-3 also reuses
`os`/`gpu`/`front`/`input` (M2, M3, M4) and Lane A's runner (M5b) to compare against.

**What is possible: B1 — a static x86-64→arm64 recompiler.** It reuses `loader` + the
import/relocation model + the `Args` HLE boundary (and, structurally, Lane A's decoder), but emits
arm64 machine code rather than C, and gets a Mach-O writer in place of the PE writer. It is **not**
a retarget of `relinker`; say so up front.

**B-0 — a bounded probe (one function, arm64, Mach-O).** Lift the corpus function Lane A already
lifts, but emit **arm64 bytes** for the few shapes it uses (integer ALU, a load/store, a
conditional branch, a call, a return), run it, and compare registers, flags and memory against
**Lane A's lifted C for the same bytes, compiled and run on the same Mac** over the same edge and
random inputs. That reference is the one the whole port already trusts, and its C has passed
M1a's Mac-only checks (§2.4): the same C text, no undefined behaviour, and specification-defined
expected values for these five shapes. The repo has no x86 interpreter to compare against, and
writing one would be a second CPU model to verify. The arm64 bytes go into an assembler file
(`.inst` words) that Apple clang assembles and links into the test executable. That needs no
Mach-O writer (B-1) and no writable-executable memory, which Apple silicon refuses without
`MAP_JIT`. Reuse `relinker/tests/static_lowering.rs`'s harness shape. **Acceptance (on the Mac
only):** zero field mismatches against Lane A's lifted result over the probe's cases, and zero
sanitizer reports on the lifted side (the reference must itself be free of undefined behaviour).
No `otool -tv` check: the probe executing and matching already proves arm64 ran (D-MT, §5.4).
This is the **falsifier**: if any of those five shapes cannot be made to match Lane A exactly,
Lane B is cut back to "shares only loader + HLE, the native backend is Windows-only", recorded as a decision,
not left ambiguous.

**B-1 — the arm64 instruction-selection backend.** New `relinker` output target: a `MachO` writer
(`LC_SEGMENT_64`, arm64, no `.pdata`), arm64 lowering for `lower.rs`'s classes. `fs:`-TLS becomes a
`TPIDR_EL0`/base-load access; `monitorx`/`mwaitx`/`clzero` have no arm64 analogue (nop-or-helper);
the red zone does not exist, so `red_zone.rs`'s plan is dropped. **Acceptance:** `cargo test -p
relinker` plus a synthetic ELF→Mach-O round trip that loads and runs; the x86-64 PE backend
stays green for Windows. (No `otool -hv`/`-tv` check: an image that loads and runs is valid;
§5.4.)

**B-2 — the arm64 host runtime.** Port `runtime_native`'s substrate to AAPCS64 + Mach: identity/
flagged-region mapping, TLS base, guest call/return thunks (AAPCS64), and the fault path (`sigaction`
with `SA_SIGINFO` rather than VEH) — the same shape as `abi.rs:68-90` but arm64. **Acceptance:**
the `runtime_native` model tests run on the Mac with an arm64 thunk; a synthetic guest call
round-trips the integer and FP arguments exactly.

**B-3 — bind Lane A's HLE and a title.** Point the arm64-recompiled guest at the same `Args`
registry and run one PS4 title. **Acceptance:** it reaches the same named boundary Lane A reaches,
per the same trace; differences are reported, never hidden (`docs/01` W-R3).

**B-4 — `--backend native|both` on macOS.** The CLI builds both lanes for a title; a `native` build
refuses by name on a host that cannot run it.

**Where B1 shares with Lane A** (`loader`, `runtime`'s `Cpu` ABI conceptually, `os`/`gpu`/`front`/
`input`, `Args`, the decoder). **Where it does not** (the emitter — arm64 bytes, not C; the Mach-O
writer; the ABI/TLS/fault substrate).

### 5.3 Dependencies, phases and the critical path

**Track dependencies.** A track starts when everything in its "Needs" column has met its exit
gate. Tracks whose needs are met at the same time run in parallel, whatever their phase.

| Track | Phase | Needs | Why | Acceptance (short) |
|---|---|---|---|---|
| M0 | 1 | — | nothing in `front`/`os`/`build`/`gpu` compiles before it | `check`/`clippy`/`fmt`/`test --workspace`; CI green |
| M3 | 1 | M0 | window, socket, device on Metal; the `data_dir` fix lands first | `show <dump>` leaves the dump unchanged; `nc -U`; `gpu` tests per driver |
| M1a | 2 | — (starts immediately) | `translator` checks clean on the Mac today; every reference is Mac-only (§2.4) | `--test arm64_compile`; `--test mac_reference` |
| M2 | 2 | M0 | `os` services | `cargo test -p os` (clock, sockets, audio pacing; §5.4) |
| M5a | 2 | M0, M1a | links the C that M1a made arm64-clean | `doctor`; `build … --outdir games/FirstLight -o FirstLight`; `minos 14.4` (D-M5) |
| M5b | 2 | M2, M3, M5a | the runner serves `os` imports and feeds the device | `lift_*` tests' macOS arms; `play` to a named HLE/GPU stop |
| M5c | 2 | M1a, M5a | census needs the CLI; x87 work (and SoftFloat, D-M16) only for forms the census finds | `census` recorded; `--test mac_reference` for listed x87 forms, or x87 recorded not needed |
| M6 | 2 | M5b; M5c if the census lists x87/`cmpxchg16b` on First Light's path | first frame | `play games/FirstLight/FirstLight_data`; ≥1 flip; non-clear capture |
| M4 | 3 | M3 | the adapter and the socket | `cargo test -p input`; `press`/`touch` and pad proven in Phase 3's exit |
| ML | 3 | M3 (socket for "running"), M5a (to build) | launcher + the minimal `.app` (PAK, §8) | `cd launcher; cargo test --locked` |
| M7 | 3 | M6, M4, §6.3 patch layering, AJM/Videodec if listed | gameplay | docs/11 §1 per title; `play.py` report |
| M1b | backlog | M1a, osxrs R1, Q-M12 | optional; nothing in any phase waits for it | goldens byte-identical |
| B-0 | Lane B | M1a (lifted code builds and runs on the Mac; Lane A is the reference) | falsifier | probe vs Lane A, zero mismatches, zero sanitizer reports |
| B-1 | Lane B | B-0 passed | Mach-O writer + arm64 ISel | `cargo test -p relinker`; ELF→Mach-O round trip runs |
| B-2 | Lane B | B-0 passed | arm64 host runtime | `runtime_native` model tests on Mac |
| B-3 | Lane B | B-1, B-2, M2, M3, M4, M5b | binds HLE + one title; compares with Lane A | title reaches Lane-A boundary |
| B-4 | Lane B | B-3, M5a | `--backend native\|both` | CLI builds both; `native` refuses by name when un-runnable |

**Phase summary.**

| Phase | Visual exit | Tracks | Parallel groups |
|---|---|---|---|
| 1. Window on screen | AppKit window `<title> - psxrs` with the icon and a Vulkan-on-Metal clear; dump unchanged | M0, M3 | Immediately: M0 ∥ M1a. After M0: M3 ∥ M2 ∥ M5a (once M1a). After M1a: Lane B's B-0. |
| 2. First frame | First Light's first real frame; ≥1 flip; non-clear capture | M1a, M2, M5a, M5b, M5c, M6 | M1a from day one; M2 ∥ M5a ∥ (Phase 1's M3); then M5b ∥ M5c ∥ (Phase 3's M4, ML); then M6. |
| 3. Gameplay | Both games controllable; one capture per title; a minimal ad-hoc-signed `.app` | M4, ML, M7 | M4 and ML can finish during Phase 2; ML owns the minimal `.app`; M7 last. |

**The critical path.** In tracks: M0 → M5a → M5b → M6 → M7, where M5a also needs M1a (started
on day one) and M5b also needs M2 and Phase 1's M3. In phases: Phase 1's M3 sits on that path
(M5b needs it), so the visual exits arrive in order 1 → 2 → 3, but no track waits for an exit
it does not need. M2, M5c and M4 must have met their gates before the step that needs them;
ML, M1b and Lane B are off the path.

### 5.4 Test-gate audit (D-MT; owner, 2026-12-08)

**The principle.** The goal is working games. A test, gate or acceptance item stays only if it
catches a bug a running game would not pinpoint (subtle maths or rounding, thread races, the
runner's memory and fault handling) or protects something that already works from silently
breaking (including "the build still compiles on both platforms"). Everything else is cut or
folded into its phase's visual exit. Tests already in the tree that the audit flagged as filler
were deleted on the owner's decision (2026-12-08); the list is in the ledger (docs/14).

| Item (where) | Verdict | Reason |
|---|---|---|
| `check --workspace --all-targets --locked`; `clippy -D warnings`; `fmt --check` (M0, §7) | kept | the build still compiles, lint-clean, on both platforms |
| `cargo test --workspace` with `PSXRS_SPIRV_VAL` (M0, §7) | kept | protects what works; without the variable SPIR-V validation is skipped silently |
| `psxrs-build contract` (M0) | cut | the launcher's fake-engine tests and ML's real launch exercise the contract |
| `doctor` exits 1 with named FAILs (M0) | cut | superseded by M5a's `doctor` exit 0 |
| macOS CI green beside Windows, Windows test counts unchanged (M0) | kept | a `cfg` slip can drop Windows tests silently |
| dump byte-unchanged after `show`/`build`/`play`/launcher (M3, M5a, ML) | kept | a write into a read-only dump is invisible in play |
| `nc status` (M3) | folded | Phase 1's capture already goes through the same socket |
| `quit` leaves no process (M3) | kept | a leaked process is invisible on screen |
| `gpu` device tests on both drivers (M3) | kept | D-M6: a fallback-driver gap does not show on the default driver's frame |
| `cargo test -p translator`, `generated_c` goldens (M1a) | kept | protects the emitted C from silent change |
| `arm64_compile` (`-c`, `-Werror`) (M1a, §2.2) | kept | inline asm fails only at `-c`; the C still compiles for arm64 |
| clock monotonic, rate = `os`'s (M1a, M2, §2.4) | kept | a mismatched rate mis-times the game without an error |
| CPUID register encoding (§2.4; `runner_cpu`, M5b) | kept | a wrong bit sends the game down another path silently |
| fixed segment-selector values asserted (M1a, §2.4) | cut | a constant stored into a saved context; the test restates the plan |
| canonical-NaN named case (§2.2 item 6, §2.4) | cut | pins a known deviation and catches nothing; the ledger records it |
| `cmpxchg16b` specification table (M1a) | kept | subtle: `ZF` and `RDX:RAX` written back on a miss |
| `cmpxchg16b` two-thread contention, lost updates = 0 (M1a) | kept | thread race |
| families under UBSan with `-ffp-contract=off` (M1a, §2.4) | kept | subtle maths and rounding |
| x87 copies in-bounds under ASan (M1a) | kept | memory error |
| x87 vs SoftFloat `extF80`; transcendentals named (M5c, §2.4) | kept, census-gated | subtle rounding, but only for forms the census finds; none found → dropped |
| census of both titles (M5c) | kept | sizes the x87/atomic/AJM/Videodec work |
| thread CPU time grows under a busy loop (M2) | cut | restates `clock_gettime`; feeds metrics only |
| `free_bytes` non-zero (M2) | cut | restates `statfs` |
| `host_zone` matches `localtime_r` (M2) | cut | compares the call with itself |
| `arc4random_buf` fills 4 KiB (M2) | cut | restates the call |
| "each former refusal has a test" (M2 exit gate) | cut | the refusals' real work shows in M6/M7's runs |
| loopback socket round trip in BSD layout (M2) | kept | `sockaddr` layout; online paths may never run in M6/M7 |
| a tone through `AudioHost` as a wave-doc artifact (M2) | folded | Phase 3's exit hears the game's audio; the opt-in pacing test stays (timing) |
| `doctor` exit 0 (M5a) | kept | the user's toolchain and driver diagnosis |
| `build` `@result ok` (M5a) | kept | the product |
| `file` (Mach-O arm64), `codesign -dv` (ad-hoc) (M5a) | cut | M5b's `dlopen` refuses by name otherwise |
| manifest `backend`/`cpu`, summary lines (M5a) | cut | `cpu_level::check` refuses a wrong `cpu` at play; the lines are output, not a check |
| `minos 14.4` on `psxrs-build` and `lift-image.dylib` (M5a, D-M5) | added | a raised floor passes on this Mac and breaks only older ones |
| folder-patch two-folder fixture (M5a, §6.3) | kept | a wrong layer runs unpatched code without failing |
| four `lift_*` tests' macOS arms (M5b) | kept | the runner's memory and fault handling |
| `play` to a named HLE/GPU stop (M5b) | kept | the run itself |
| ≥1 flip, non-clear capture (M6) | kept | Phase 2's visual exit |
| `cargo test -p input` (M4) | kept | report parsing and stick/trigger scaling (rounding) play would not pinpoint |
| `nc press`/`touch`; a physical button moves the state (M4) | folded | Phase 3's exit: `play.py` drives the socket and the owner plays with a pad |
| `cd launcher; cargo test --locked`, clippy (ML) | kept | protects what works |
| real launcher lists, builds, starts a game (ML) | kept | the product's own check |
| docs/11 §1 per title, `play.py` report (M7) | kept | the goal |
| B-0 zero mismatches vs Lane A; zero sanitizer reports | kept | the falsifier; the reference must be free of undefined behaviour |
| B-0 `otool -tv` | cut | the probe running and matching proves arm64 ran |
| B-1 `cargo test -p relinker`; ELF→Mach-O round trip; PE green on Windows | kept | format bugs; both platforms |
| B-1 `otool -hv`/`-tv` | cut | an image that loads and runs is valid |
| B-2 model tests; a guest call round-trips integer and FP arguments | kept | ABI subtleties |
| B-3 same named boundary as Lane A; B-4 `native` refuses by name | kept | the run; no silent stubs |
| macOS and `launcher-macos` CI jobs; cross-target checks (§7) | kept | both platforms still build and pass |
| `mac_reference` in the macOS job (§7) | kept | runs the subtle checks above |
| "every Windows-gated test gains a same-named macOS sibling" (§7) | cut | parity by name is for its own sake; a macOS arm only where it catches a Mac bug |
| dumps opt-in, GPU/window tests opt-in, window-only capture (§7) | kept | machine rules, not tests |

---

## 6. The `games/` output requirement

### 6.1 Why the current default is wrong

`--outdir` is **mandatory** today (`crates/build/src/cli/build_args.rs:55`); the README/`AGENTS.md`
convention is `target/packages/<name>`. The lean build scripts prune recognized Cargo caches under
`target/` and stage releases into `target/cargo-release` (`scripts/build/build.ps1:37`,
`scripts/build/prune.ps1:1-3`). **Correction:** the earlier draft said a game under `target/`
lives in a *recognized cache path*, so prune would delete it. It would not: prune considers only
`target/[<triple>/]<debug|release>/{incremental,.fingerprint,deps,build}` (and the owned
`cargo-release` stage) (`scripts/build/cache.ps1:15-47`); `target/packages/` is an unknown path
and is preserved. The real hazard is `cargo clean`, which deletes `target/` wholesale and knows
nothing of games; that is why `AGENTS.md` has to warn "never remove target wholesale (it also
holds games)". Games are user data and do not belong in a build-tool directory. The fix moves the
default **out of `target/`** to a configurable `games/` root, gitignored, overridable.

### 6.2 The fix

- Default `--outdir` to **`games/<name>`** when omitted and `-o <name>` is given
  (`PSXRS_GAMES_DIR` overrides the `games` root), replacing the current mandatory
  `outdir.ok_or(None)?`. Without `-o` the default is still refused by name, since there is no name
  to make a folder from. This is a change to the launcher contract's `build` verb (`docs/03` §3),
  so `docs/03` and the launcher's fake engine change in the same wave.
- Add `/games` to `.gitignore` beside `/target`, `/build`, `/dist` (`.gitignore:1-3`).
- `build` — with `--outdir <dir> -o <name>`, the package is `<dir>/<name>_data/` and the player
  `<dir>/<name>[.exe]` (`cli/build.rs:1-4,69-74,107`). So `games/FirstLight/FirstLight_data/`
  needs `--outdir games/FirstLight -o FirstLight`. `--outdir games -o FirstLight` would put
  `FirstLight_data/` directly under `games/`; the earlier draft's commands did that while drawing
  the nested layout.
- `relink` — `relink --outdir games/<name> -o <name>` refreshes in place from kept objects
  (`docs/03` §8).
- The player's data folder is the package folder's name plus `.host`, i.e.
  `games/<name>/<name>_data.host/` (`crates/build/src/cli/play.rs:42-46`, `constants/play.rs:64`;
  the launcher says the same, `launcher/src/constants/engine.rs:18-19`), not `<name>.host`.
- The launcher's `build_dir_for` (`launcher/src/model/build_layout.rs:17-24`) builds into
  `<Build location or source parent>/psxrs/<name>`; on a Mac the default Build location becomes
  `games/` (so `games/psxrs/<name>`, or drop the `psxrs` level for `games/`, Q-M1).
- Prune needs no preservation list for `games/`: it never enumerates outside `target/`. Add a test
  that pins that (`scripts/build/tests.ps1`), and add `aarch64-apple-darwin` to its triples
  (`cache.ps1:26-27`).

### 6.3 Exact layout for the two subjects (base + patch) — and the patch is a folder, not a package

```text
games/                                     # PSXRS_GAMES_DIR (default <repo>/games); gitignored
  FirstLight/                              # --outdir games/FirstLight -o FirstLight
    FirstLight                             # the player (Mach-O copy; FirstLight.exe on Windows)
    FirstLight_data/
      manifest.json                        #   backend "lift"; cpu "arm64";
                                           #   source = .../inFAMOUS-First-Light/CUSA00575
                                           #   patch  = .../CUSA00575-patch   (field to ADD, below)
      lift-image.dylib                     #   Mach-O arm64 dylib (lift-image.exe on Windows)
      psxrs-lift-run                       #   the headless runner (psxrs-lift-run.exe on Windows)
      runner.c, generated/, objects/, cache/
    FirstLight_data.host/                  # psxrs.ini, run.log, lift-run.log, metrics/
    FirstLight.build.log                   # written by the launcher (docs/03 §4)
  SecondSon/                               # --outdir games/SecondSon -o SecondSon (CUSA00223)
```

- **Base** is `manifest.source`, already recorded (`crates/build/src/lift/model.rs:52-54`,
  `#[serde(default)] pub source: String`).
- **Patch is a sibling *folder*, not a package.** `crates/package/src/services/overlay.rs`: `identity`
  (`overlay.rs:44-60`) returns `None` for anything that is not a `\x7FCNT`-magic *file*, so a
  folder patch is never layered, and `layers()` returns `[source]` (`overlay.rs:16-20`). The two
  subjects are **folder** dumps, each with a sibling `CUSA00xxx-patch` folder (it holds its own
  `eboot.bin`, `sce_module/`, `sce_sys/` and a `sce_discmap_patch.plt`). For packages, `layers()`
  is given the *patch* and finds its base among the siblings; the folder form should keep that
  shape (build the `-patch` folder; the base is the sibling whose title id matches) so the two
  paths share `overlay::base`. Wiring folder layering into the folder probe, and recording a
  `patch` field on the manifest, is an **explicit item** (M5a lists it; it is platform-neutral
  and is built and tested on the Mac with a synthetic two-folder fixture). It is not hidden and not
  pre-existing. Until it is present, M5a builds the base alone, and the patch is a required input
  of M7.

---

## 7. Test parity and CI

- **A `macos` job** (arm64 runner, `macos-latest`; the binaries' floor is 14.4 whatever the
  image, D-M5) runs
  `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`,
  `cargo test --no-fail-fast`, and installs the SPIR-V validator (`brew install spirv-tools`) **and
  sets `PSXRS_SPIRV_VAL=$(brew --prefix)/bin/spirv-val`**. The tests find the validator only through
  that variable or a Windows path (`crates/shader/tests/support/mod.rs:155-161`), so without it
  the validation is skipped silently. Mirrors `ci.yml:13,19-20`.
- **A `launcher-macos` job** beside it, from ML on: `cd launcher` and the same three commands
  with `--locked`, as the Windows `launcher` job does (`ci.yml:28-40`).
- **Cross-target checks without the other machine.** `cargo check --workspace --all-targets
  --target aarch64-apple-darwin` on Windows, and `--target x86_64-pc-windows-msvc` on the Mac,
  catch a `cfg` arm broken on the host you are not on. Every dependency here is pure Rust, so no
  foreign SDK should be needed; M0 confirms that and, if it holds, adds the step to both jobs.
  The Windows-side step protects the Mac build from Windows edits; no Mac gate waits on it.
- **The Mac reference lane (§2.4).** The macOS job runs
  `PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference` on its own; no other job
  produces its inputs. Its expected values change only in a reviewed commit, like code.
- **Keep the Windows `check` and `launcher` jobs and their tests** (`ci.yml:10-23,28-40`). macOS is
  additive; no Windows-gated test is deleted.
- **Windows-gated tests gain a macOS arm only where it catches a Mac bug** (D-MT, §5.4): the
  runner's memory and fault tests (`crates/build/tests/lift_*.rs`, M5b) do. Parity by test name
  is not a goal. The window tests
  (`crates/build/tests/{stop_panel_window,test_run_window,title_fps}.rs`) are covered by the
  visual exits; `crates/runtime_native/tests/windows_*.rs`
  and `crates/relinker/tests/native_package.rs` get Mac counterparts only through Lane B's own
  gates (B-1, B-2). A test that exists only on Windows stays Windows-gated and is **never**
  silenced.
- **Real dumps stay opt-in.** On the Mac only `PSXRS_DUMP_PS4_FOLDER` applies, pointed at Second
  Son's `CUSA00223` (the title `crates/loader/tests/dump_tests.rs` asserts); `PSXRS_DUMP_PS4`/
  `PSXRS_DUMP_PS5` assert Windows-side titles and stay unset (`docs/00` §5). Never copy the dumps
  into the repo.
- **A window is verified by the in-process capture over the control socket, never a screen copy**
  (`docs/00` §5), closed with the socket's `quit` and its PID checked gone; reports distinguish
  direct visual observation from process/control-status checks.
- **GPU and window tests stay opt-in** (`PSXRS_VULKAN=1`,
  `crates/gpu/tests/support/gfx10_title.rs:95-105`) and run on the owner's Mac under the Mac's restated machine rules (§9 risk 8), not in hosted CI.
  GitHub's hosted macOS runners give no usable GPU, so window/Metal verification needs the
  physical Mac or a self-hosted runner on it **[osxrs D-12]** (Q-M9).

---

## 8. Toolchain

- **Rust.** `rustup` stable `aarch64-apple-darwin` (1.100.1 here); workspace edition 2024. The
  launcher declares `rust-version = "1.95"` (`launcher/Cargo.toml`).
- **macOS floor 14.4 (D-M5).** `MACOSX_DEPLOYMENT_TARGET = "14.4"` in `.cargo/config.toml` and
  `launcher/.cargo/config.toml`; `-mmacosx-version-min=14.4` in the lift's macOS `FLAGS`
  (`constants/compile.rs` `MACOS_VERSION_MIN`). Checked with `vtool -show-build` (`minos 14.4`).
- **C/C++/Obj-C.** Xcode command-line tools (`clang`, `codesign`; Xcode 27's `metal` lives in a
  downloadable Metal toolchain, and psxrs compiles no `.metal` source, so it is not required). The
  adapter dylibs build with plain clang (§4.5 frameworks); the lift lane compiles generated C with
  Apple clang. **`-ffp-contract=off` is mandatory**: Apple clang fuses `a*b+c` into `fmadd` at
  `-O2` by default (§0.2). osxrs records the same rule **[osxrs: `docs/07-GAPS-AND-REMEDIATION.md`
  G-18; `docs/00` §1; D-30]**.
- **Vulkan.** The loader is `libvulkan.1.dylib` and the drivers are ICDs:
  `libMoltenVK.dylib` + `MoltenVK_icd.json`, or KosmicKrisp + `libkosmickrisp_icd.json` (both in
  the Vulkan SDK, `~/VulkanSDK/macOS/{lib,share/vulkan/icd.d}` here). `ash::Entry::load()` looks
  for the loader by name; `doctor` and the player instead load it by explicit path
  (`PSXRS_VULKAN_LOADER` → the bundle → the SDK, via `Entry::load_from`) and choose the driver
  with `VK_DRIVER_FILES`, never `DYLD_LIBRARY_PATH` (§4.6). `vulkaninfo` from the SDK is the manual
  check.
- **Pipeline.** llvm-mingw clang→PE (`toolchain.rs:116-161`) becomes Apple clang→Mach-O arm64
  dylib; cache keys change with compiler identity and flags (`toolchain/identity.rs`,
  `toolchain.rs:36-46`).
- **No cmake/ninja** for psxrs itself; revisit only if a vendored decoder is added for movies.
- **Packaging.** A bare Mach-O player through Phases 1 and 2; a minimal ad-hoc-signed `.app` lands
  in Phase 3 alongside ML (§0.3, **[osxrs D-11]**). Local arm64 binaries are already linker-signed
  ad hoc (§4.5). The
  release lane (`scripts/build/build.ps1`, §4.9) stages `psxrs-build`, the adapter dylib, the
  Vulkan loader and the chosen driver with an ICD JSON whose `library_path` is relative, so a
  `dist/psxrs` folder runs without the SDK installed.

---

## 9. Risks and open questions

**Risks (highest first).**

1. **The GPU on Metal (the highest).** Narrowed by this revision's `vulkaninfo` (§0.2): the
   extensions the guest-memory path needs are advertised by both drivers, so the earlier
   "MoltenVK may lack `VK_EXT_external_memory_host`" is no longer the risk. What remains is
   unproven *behaviour*: importing 2 MiB pieces of a `mach_vm_allocate`d window, coherence with
   CPU writes, and decommit while imported (§3.3). On top of that, `gpu`'s device creation needs
   changes before anything runs (portability enumeration; MoltenVK lacks the required
   `VK_EXT_depth_clip_enable`, §4.2), and some draw classes refuse on both drivers (rectangle
   lists: no geometry shader). The shader path's SPIR-V→MSL translation inside the driver is a new source
   of differences that the Windows device suite has never exercised; the M3 device tests per driver
   are the first measurement. Falsifier: if neither driver imports the window correctly, the
   contingency is `VK_EXT_metal_objects` + `MTLBuffer` (MoltenVK only), a structural change to
   `guest_imports`.
2. **The runner rewrite** (§3.3) is the largest Lane-A item. The single-process C→Rust callback
   boundary is the riskiest design choice, and the Windows code cannot tell how far it reaches.
   §3.1's table is its inventory.
3. **No x86 oracle on the Mac** (§2.4). The port depends on nothing but this Mac, so arm64
   semantics rest on Mac-only references: plan-defined values, a software 80-bit reference,
   specification tables, contention counts, and "the same C without undefined behaviour" for
   the integer/flag/SIMD families. That last is weaker than an executed x86 oracle. A semantic
   difference that is defined C but disagrees with silicon (a wrong lowering that was also wrong
   on Windows) is not caught here. The gap is accepted: psxrs never uses Rosetta (D-M16b), and
   the visual exits are where such a difference shows.
4. **Memory model and atomics** (§2.1-C2). `lx_cas16` is not atomic today on the portable lane;
   split-line atomics fault on arm64; every guest access is acquire/release, with unmeasured cost.
   A multithreaded title can fail intermittently rather than by name. The contention test and the
   by-name stops are M1a items.
5. **The x87 80-bit software path** (§2.2 item 3) is real numerical work, done only for the
   forms M5c's census finds; those must match the SoftFloat `extF80` reference (D-M16), and the
   transcendentals have no Mac reference at all (§2.4). If the census finds none, the risk is
   closed as not needed.
6. **Portable-lane FP cost.** Every SSE operation through `lx_vec_fp` sets and restores the
   rounding mode and tests flags (`c_simd.rs:150-165`). It is correct but unmeasured; 60 fps
   (docs/09) on the Mac is not claimed by this plan.
7. **CPUID/rdtsc/segment-selector semantics** are `reference-matched`; which CPUID leaves the two
   titles read is unmeasured; the selector values (Q-M7) and the TSC rate (Q-M10) are decisions.
8. **Windows machine rules do not transfer verbatim** — `PSXRS_GPU_BUS`/bus grants
   (`device_order.rs`), the waveOut/Media Foundation audio path, named pipes, `PrintWindow`,
   `taskkill` by PID, `py`. docs/00 §4, §5 and §7 state the Mac form of each (`AGENTS.md` is the
   short form): one integrated GPU that also drives the display, kill by PID with `kill`,
   `python3` by path, in-process capture through the socket. Every Mac step uses those rules and this Mac's GPU only,
   never the owner's Windows GPUs or their bus grants.
9. **Cross-platform HLE gaps on the M7 path.** `libSceAjm` (PS4 side) and `libSceVideodec` are
   likely imported (§0.2) and not implemented for PS4; that work is not macOS-specific but blocks
   M7 on every host.
10. **The folder-patch gap** (§6.3) — the two subjects are folder dumps with a sibling patch
    folder; `overlay.rs` layers patch *packages* only.
11. **macOS permissions (TCC).** Screen Recording (only if the harness captures chrome) and, for a
    bare binary, prompts attached to the launching terminal (Q-M2). The in-process capture avoids
    the first; an `.app` gives the second a stable identity.
12. **Lane B is a recompiler, not a retarget** (§5.2); B-0 is the falsifier.

**Open questions.**

- **Q-M1.** An osxrs-style `games/<id>/` *profile* system (beside the build-output root) is not
  requested and is not assumed; only the build-output root is in scope. Sub-question: does the
  launcher's `psxrs/` level (`launcher/src/constants/engine.rs:26-27`) stay under `games/`?
  **Resolved by ML (`2273c19f`):** on macOS the launcher builds to `<Build location or games/>/<name>`
  with no `psxrs/` level (`launcher/src/model/build_layout.rs`); Windows keeps `psxrs/`.
- **Q-M2 — resolved §0.3.** Bare Mach-O through Phases 1–2; a minimal `.app` in Phase 3 alongside ML.
- **Q-M3 — answered 2026-12-08 (§0.2).** Both drivers advertise `VK_EXT_external_memory_host`
  (alignment 16 KiB), instance `VK_EXT_surface_maintenance1` and device
  `VK_EXT_swapchain_maintenance1`; MoltenVK also `VK_EXT_metal_objects`. What stays open is
  behaviour (§9 risk 1), which M3/M5b measure.
- **Q-M4.** Does the harness socket-transport change belong to this port or a follow-up? This plan
  takes `play_control.py` into M3 (§4.9); the rest of `play.py`'s Mac lane is the owner's call.
- **Q-M5 — decided (D-M5, §0.3; owner, 2026-12-08): macOS 14.4.** The history follows. The
  measured machine is macOS 27.2 /
  Xcode SDK 27.2; `os_sync_wait_on_address` needs 14.4 (§3.1), `getentropy` 10.12. The proposal is
  macOS 14.4 as the floor, with CI on the newest hosted image. **Measured 2026-12-08 (M5b):** no
  floor is pinned anywhere. `psxrs-build` declares `minos 11.0` (Rust's arm64 default), but
  `lift-image.dylib` declares `minos 27.2` (Apple clang defaults to the SDK; `toolchain.rs` passes
  no `-mmacosx-version-min`), so a built game loads only on macOS 27.2+ today. Nothing built yet
  needs more than the toolchain's defaults (`os_sync_wait_on_address` is not used, `M5b.md` §2 item 1).
  The owner chose 14.4; it landed as one flag in `toolchain.rs` plus `MACOSX_DEPLOYMENT_TARGET`
  for Cargo (§8), and a rebuilt `psxrs-build` and First Light `lift-image.dylib` both declare
  `minos 14.4`.
- **Q-M6 — resolved §0.3 (revised by M7).** MoltenVK default; KosmicKrisp a supported fallback, not second-class (was the reverse until M7's compute modules broke KosmicKrisp's Metal compiler). M3 runs both.
- **Q-M7.** The segment selector values on arm64: Windows parity (0x33/0x2b, the proposal) or the
  FreeBSD-derived console values (0x43/0x3b, unmeasured)? Either is a fixed value written into
  the plan and asserted by `mac_reference`; neither needs a Windows run. **Settled 2026-12-08
  (M5b, by docs/04 §6 — the plan answers it):** §2.2 item 2 already fixes the rule: Windows parity,
  `reference-matched`, changed only on console evidence. None exists, so 0x33/0x2b stand. The census
  supports leaving it there: First Light's lifted C reads a selector at 15 sites (5 chunks), and
  every one only *stores* it into a saved context (e.g. `+0xe8`/`+0x100`, CS/SS). A load into a
  segment register already traps by name (`lower_misc.rs:58-64`), so the value never reaches the
  CPU again. Reopen only if a title compares a saved selector or console evidence arrives.
- **Q-M8.** Where does a folder source's `psxrs.ini`/`run.log` go once `data_dir` stops writing into
  the dump (§4.4), and what happens to the two files already in `CUSA00223/`? **Destination
  settled by M3** (`c8cab140`: a sibling `<source>.host`). The M5b `play` runs of First Light
  wrote only to `games/FirstLight/FirstLight_data.host`, and the dump listing matched before and
  after. What remains is the owner's housekeeping: `CUSA00223/psxrs.ini` (48 B, 2026-11-29 14:10)
  and `CUSA00223/run.log` (78 B, 14:13) predate the fix. Agents never write into a dump, so only
  the owner can delete them. Recommendation: delete both.
- **Q-M9.** Is a self-hosted runner on the owner's Mac wanted for window/GPU checks, or do those
  stay manual under a GPU grant?
- **Q-M10.** Expose the Mac's 24 MHz counter as the guest TSC rate, or scale it to a console-like
  rate (coarser steps, same monotonicity)?
- **Q-M11.** The sibling `DLC/` folders: out of scope (the default here) or a later milestone?
- **Q-M12.** A cross-repo `isa-core` dependency between psxrs and osxrs (M1b): wanted, and as a
  path, git or published crate?
- **Q-M13.** The Mac fullscreen chord: keep F11 only, or add the system's Ctrl+Cmd+F? Windows'
  Alt+Enter has no Mac equivalent.
- **Q-M14 — decided (D-M14, §0.3):** Lane B is in scope; the goal already said so.
- **Q-M15 — resolved §0.3.** macOS waves merge into `macos`; `macos` merges into `gameplay-60fps`
  when macOS work is complete, the Phase-3 exit is met, and Windows CI is green.
- **Q-M16 — both parts decided (owner, 2026-12-08).**
  1. **SoftFloat (D-M16, §0.3): permitted.** Berkeley SoftFloat 3e (BSD-3-Clause) may be
     vendored as a **test-only** x87 reference (under the test's `data/`, credited in
     `LICENSES/`, never linked into a lifted image). A permission, not an obligation: it is
     vendored only if M5c's census finds x87 forms on the titles' code.
  2. **Rosetta (D-M16b, §0.3): not used.** psxrs never uses Rosetta 2, as a test executor or as
     a runtime backend. §2.4's "same C, no UB" is the Mac's reference for the integer/flag/SIMD
     families, and the gap to executed x86 is accepted (§9 risk 3).

**What this plan does not claim.** That the lift lane already runs on a Mac; that Lane B is portable
or small; that either Vulkan driver can import and keep coherent the guest window (advertised, not
measured); that osxrs's translator has executed on arm64 (pending replay); that a window/Metal path
exists; that the titles reach 60 fps on the Mac; or that `cli`/`gpu`/`runtime_native` have no
compile errors beyond those read from source. Those are the milestones' exits, not inputs.
