# M5b — the single-process runner (macOS Model 2)

Status: complete on branch `m5b` (base `29378d0a`, `macos` merged in at `7d384396`), for the
lead's review; §5–§7 are this wave's close-out. This is the macOS arm of the runner
rewrite: the Windows two-process runner (`lift-image.exe` + `lift-run` protocol) becomes a single
process in which the player `dlopen`s `lift-image.dylib` and runs First Light's guest code in
place, docs/13 §3.3 (Model 2, the recommendation), against the §3.1 per-file table.

## 1. What is built

The Windows runner stays byte-for-byte as it is; every Windows primitive it uses gains a macOS
mapping, and `lift-run` gains a macOS single-process path. Windows CI behaviour is unchanged.

| Windows primitive (§3.1 table) | macOS mapping |
|---|---|
| `main` (runner `runner.rs`) | a C-ABI `int lx_runner_run(const LxHost*, LxGuestCalls*)` the Rust player calls after `dlopen` |
| `windows.h` `CRITICAL_SECTION` / `CONDITION_VARIABLE` | `pthread_mutex_t` / `pthread_cond_t` |
| `TlsGetValue` / `TlsSetValue` / `TlsAlloc` | a `pthread_key_t` (one key, the `ThreadContext` pointer) |
| `Interlocked*` (`Increment`/`Decrement`/`Exchange`/`CompareExchange`/`Or`/`And`, 32/64) | C11 atomics via `__atomic_*` builtins |
| `YieldProcessor`, `SwitchToThread` | `sched_yield` |
| `VirtualAlloc2` + `MEM_RESERVE_PLACEHOLDER` reservation | `mach_vm_allocate(…, VM_FLAGS_FIXED)` at the guest base |
| `VirtualAlloc(MEM_COMMIT)` / `VirtualFree(MEM_DECOMMIT)` | `mprotect(PROT_READ\|WRITE)` / on UNMAP an anonymous re-map (`mach_vm_allocate(…, VM_FLAGS_FIXED\|VM_FLAGS_OVERWRITE)`, zeroed) |
| section model (`CreateFileMapping`/`MapViewOfFile3`, `views.rs`) | none — one address space; the device imports the in-process window pointer (`§4.1`) |
| `_beginthreadex` / `WaitForSingleObject` | `pthread_create` (detached/joinable) / `pthread_join` |
| `WaitOnAddress` / `WakeByAddress*` (F6 `sync.rs`) | `os_sync_wait_on_address` (**macOS 14.4+**) — **recorded choice below; not used yet on the first run** |
| `AddVectoredExceptionHandler` + `VirtualProtect` write tracking | `sigaction(SIGBUS, SIGSEGV)` handler naming a genuine guest fault (RVA, thread) and re-opening armed pages |
| `ReadProcessMemory` / `NtWriteVirtualMemory` / `NtGetWriteWatch` (`guest_process.rs`) | in-process reads/writes of the guest window (deleted layer, §3.3 point 1) |
| import transport (pipes / slots) | a C→Rust callback implementing `lx_host_import` over the `os` registry |
| `GetTickCount64` / `QueryPerformanceCounter` (deadline clocks) | `clock_gettime(CLOCK_MONOTONIC)` |

### 1.1 Reservation

- **Base** `0x100_0000_0000` (`constants/guest.rs BASE`), **size** the manifest's guest *span*
  (`runtime.guest.span`), so the AMM window past the window is mappable (`os::mapper`). Reserved
  once with `mach_vm_allocate(…, VM_FLAGS_FIXED)`, which fails instead of replacing (macOS has no
  `MAP_FIXED_NOREPLACE`). A failure stops by name with the address and size.
- No fixed image base for the dylib: 0x180000000 (the Windows `IMAGE_FLAGS`, `toolchain.rs:28-29`)
  lies inside arm64's dyld shared region (docs/13 §0.2); the image is PIE.

### 1.2 Commits and page granularity

- `MAP_PAGE` (`constants/guest.rs:27`) is already 16 KiB; all guest operations are 16 KiB
  granular, so no guest page granularity is lost. `WATCH_PAGE` (`:13`, 4 KiB) is the write-watch
  report granularity and is **not widened**: see §4 (the write-watch is not part of the first run).
- Commit is `mprotect(PROT_READ|PROT_WRITE)` over a committed anonymous range; UNMAP re-maps the
  range fresh (zeroed — never `MADV_FREE`, which does not promise zero, `runner_image_c.rs:25-27`).

### 1.3 Imports and guest calls

- **C→Rust** (`LxHost` table, one function pointer): `host_import(index, Cpu*, thread, caller,
  *value, *integer)`. The Rust side reads the guest registers from `runtime::Cpu` (repr-C, laid
  out to match `psxrs_cpu.h`, docs/13 §2.1-E) and guest memory in-process, and serves `index`
  through the `os` registry (`BoundImport`/`call_bound`, the same `serve::serve` the Windows path
  uses).
- **Rust→C** (`LxGuestCalls` table, returned by `lx_runner_run`): `spawn`, `join`, `detach`,
  `set_exit_hook`, and `call_function` (a library calling back into the title runs on the calling
  thread, the slot semantics). These back `os::Args::guest_call` without a pipe.
- The F6 in-image mutex/condition fast path, and the Gnm/AGC in-image packet paths, are **not**
  emitted on macOS; those NIDs are answered by the `os` registry, which blocks for real in
  host-side condvars (`startup_sync.rs`). Correct, un-optimised (see §4).

### 1.4 The GPU's guest sections

`gpu::GuestImports` consumes `os::GuestSections` (`os/src/graphics_host/sections.rs`). The macOS
source is the in-process guest window: each `GuestSection` is a window range, `open` hands the
device the in-process pointer, and `map_view`/`unmap_view` in
`crates/gpu/src/services/platform/guest_import_calls.rs` gain macOS arms that return the pointer
directly (no mapping). `VK_EXT_metal_objects` + `newBufferWithBytesNoCopy:` stays the contingency
(docs/13 §3.3): not built here, recorded.

## 2. Choices recorded

1. **`os_sync_wait_on_address` vs a condition table (docs/13 §3.1 `sync.rs:117`).** The plan
   prefers `os_sync_wait_on_address` (macOS 14.4+), else a futex-like condition table. Neither is
   on the first run's path (F6 is not emitted yet, §1.3), so this wave builds neither; the choice
   is recorded: use `os_sync_wait_on_address` behind `__builtin_available(macOS 14.4, *)` on the
   target Mac (macOS 27.2.1, docs/13 §0.2), with the condition table as the older-macOS fallback,
   when F6 lands (a later wave). Not part of M5b's acceptance.
2. **Page widening.** `MAP_PAGE` (16 KiB) is the guest granule and is unchanged. `WATCH_PAGE`
   (4 KiB) stays 4 KiB because the write-watch tracker that uses it is not ported in this wave
   (§4); widening it would be a lie either way. Guest memory faults are reported at the 16 KiB
   page the fault is in (never under-reported).
3. **One emitted body, platform-gated.** The runner stays one source, with the platform seam at
   the *leaf* functions (locks, atomics, threads, memory, signals, clock), not a second parallel
   runner; the shared body (`load_one`/`bind_imports`/`setup_tls`/`lx_data`/dispatch/traces) stays
   shared, matching the translator's `LX_NATIVE_X86` idiom.

## 3. Expected files

As landed (the first draft planned one `runner_platform_c.rs` with `#if` guards in the Windows
files; the Windows runner was instead left untouched and the macOS C is its own text):

- `crates/build/src/lift/runner_macos_c.rs` (HEADER, IMAGE) and `runner_macos_c/{transport,
  entry,cpu}.rs` — the macOS runner's C; `cpu.rs` is §5's helpers. `runner_macos.rs` assembles it.
- `crates/build/src/lift/runner.rs`, `toolchain.rs` — `source` dispatches to `runner_macos` and
  the dylib link on macOS.
- `crates/build/src/services/platform/lift_image.rs` + `lift_image/calls.rs` (new) — `dlopen`
  (with `dlerror`), symbol resolution, the import callback, and safe calls into the image. Every
  `unsafe` of the single-process run is here (docs/00 §2).
- `crates/build/src/cli/lift_run/single_process.rs` + `single_process/{access,guest_call,
  import_args}.rs` (new, safe) — the run, the in-process `Args`/`GuestAccess`/`GuestSections`/
  `GuestMapper`, and the stop report.
- `crates/build/src/cli/lift_run/families.rs` — the macOS local-data folder (§6.4).
- `crates/build/src/cli/lift_run.rs` — `execute` dispatches to `single_process` on `#[cfg(not(windows))]`.
- `crates/gpu/src/services/platform/guest_import_calls.rs` — macOS `map_view`/`unmap_view`.
- `crates/build/Cargo.toml` — `runtime` dependency (for `runtime::Cpu`).
- `crates/build/tests/{lift_memory,lift_protect,lift_fault,lift_child_end}.rs` — macOS arms;
  their guests are `tests/guests/macos/*.c` (C dylibs with the runner's ABI, `image.h`).
- `crates/build/src/lift/tests/runner_cpu.rs` (new) — §5's helpers compiled and run.
- Splits for the 200-line limit (moved whole, no behaviour change): `lift/stage.rs` (one build
  stage, from `lift/mod.rs`), `lift/toolchain/runner_object.rs` (the macOS `runner.o`),
  `cli/lift_run/backend_run.rs` (the two platforms' runs and their output, from `lift_run.rs`),
  `cli/lift_run/lift_protocol/run.rs` (the Windows two-process run), `lift_image/serve.rs` (the
  import callback), and `runner_c::write_hosts` (Windows-only, from `runner.rs`).

## 4. Explicitly not on the first run (honest capability gaps)

- **Write-watch** (`os::GuestAccess::watch`/`written_since`): macOS answers `unknown()`/`None`
  ("memory without a write watch doesn't know", the documented contract), so the GPU texture-skip
  reads surfaces fully. Correct, not faked. The mprotect push model (`track.rs`) is the next step.
- **F6 mutex/condition fast path, Gnm/AGC packet fast path, import slots, the pipe protocol, the
  shared tracking block** — all Windows-only, none emitted on macOS; the `os` registry answers
  those calls directly.

## 5. The CPU helpers (`lx_tsc`, `lx_tsc_aux`, `lx_cpuid`)

M1a left the translator's non-x86 `#else` side declaring these for the runner to define; the
macOS runner had no definitions, so `dlopen` failed with `symbol not found in flat namespace
'_lx_cpuid'`. They are `runner_macos_c::CPU`:

- `lx_tsc` is `mach_absolute_time()`: the same 24 MHz clock `os::read_tsc`/`tsc_frequency`
  report, so the guest's `rdtsc` and the HLE's TSC frequency agree. `lx_tsc_aux` is 0 (one
  processor id, as `rdtscp`'s `TSC_AUX` on a single-socket console).
- `lx_cpuid` is a table of the console's leaves (AMD Jaguar, family 16h; `reference-matched`
  against AMD's family-16h documentation, not measured on a console). The table holds the leaves
  First Light reads. Census of the lifted C: 4 `cpuid` sites, all in `f_14094bc90`
  (`chunk_00085.c`), reading leaves 0, 1, 0x80000000 and 0x80000006. Leaf 1's SSE/SSE2/SSE3/SSSE3
  bits are tested, and 0x80000006's L2 line size (64) and size (2048 KB). The L2 TLB words are not
  modelled and read 0.
- A leaf outside the table is not answered with invented values: it reads zeros, prints `lift
  cpuid stopped: leaf … is not in the console's table`, and halts the thread with **class 12**
  (the `lx_cas16` class-11 pattern), so the run names it.
- `lift/tests/runner_cpu.rs` compiles the helpers with a harness and checks every table value, the
  subleaf's irrelevance, the class-12 stop and its message, and the clock.

## 6. Defects found and fixed on the way to the named stop

1. `single_process::dlopen` said only "could not be loaded"; it now gives `dlerror()`'s reason
   (and `dlsym`'s for a missing export).
2. The import callback held the run's lock through the whole import. Any second guest thread's
   import would have deadlocked; it now copies the answer function out and drops the guard.
3. A failed import did not call `registry.stop_lifecycle()`, as Windows does. Without it a fault
   run never ends (`lift_fault` hangs past 30 s with it removed); restored.
4. Module paths in the image (`modules/0000.image`) were relative to the player's cwd (exit 3);
   the runner now resolves them beside the image (`dladdr`), and the image is opened by absolute
   path.
5. The startup-boundary continuation was read from `PSXRS_X5_CONTINUE`, which an in-process run
   never sets; `lx_runner_run` now takes `continuing` as an argument.
6. Save and temp folders needed `LOCALAPPDATA`; macOS uses `~/Library/Application Support`
   (`families::local_data`). The first run created `psxrs/{data,temp,download}/CUSA00575` there.
7. The run's `unsafe` moved to `services/platform/lift_image` (docs/00 §2). `unreachable!` in
   the guest-call path was replaced by errors.
8. Four cli unit tests asserted the Windows runner's text through `runner::source`. They now
   assert the macOS form where the property is shared (dispatch-state stores, the span
   reservation); the pipe-protocol version test is Windows-only. `lift_protocol::transit` is
   `pub(crate)` again on Windows (the `round_trip` test imports it).

## 7. Verification

- `play games/FirstLight/FirstLight_data` (final code, PID 46875) stops by name after runtime
  init (an earlier run served 1468 imports to the boundary `main-after-runtime-init:0x14030ca70`):
  `lift import failed: library=libSceDiscMap function=fJgP+wqifno nid=fJgP+wqifno thread=1
  caller=0x148334510 reason=Unimplemented …: no sourced implementation`. `lift-run.log`:
  `psxrs-build: lift guest stopped at Unimplemented libSceDiscMap:fJgP+wqifno:fJgP+wqifno: no
  sourced implementation`. Control socket: `frame 0`, `gpu_state not initialized`, the stop as
  `runtime_state`. Quit through the socket; the process exited. The dump listing was unchanged.
- `cargo test -p cli`: unit 106/0, `lift_memory`/`lift_protect`/`lift_fault`/`lift_child_end`
  1/0 each, `style` 2/0, the rest green. clippy `-D warnings` and `fmt --check` clean. `cargo
  check --target x86_64-pc-windows-msvc -p cli --all-targets` builds with no warning from this
  wave (four predate it, from M5a).
- Not reached: the GPU (MoltenVK) and any frame. Whether guest threads linger after a stop is not
  checked.
