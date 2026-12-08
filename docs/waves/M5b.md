# M5b — the single-process runner (macOS Model 2)

Status: in progress. Branch `m5b`, base `29378d0a`. This is the macOS arm of the runner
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

- `crates/build/src/lift/runner_platform_c.rs` (new) — the macOS leaf definitions (`lx_platform.h`
  text emitted into `runner.c`).
- `crates/build/src/lift/runner_c.rs`, `runner_image_c.rs`, `runner_transport_c.rs`,
  `runner_c/{fault,halt,track}.rs`, `runner_transport_c/sync.rs` — `#if defined(_WIN32)` guards
  around the Windows leaves they carry.
- `crates/build/src/lift/runner.rs` — `main` → `lx_runner_run` on macOS.
- `crates/build/src/lift/generate.rs`, `toolchain.rs` — emit and link the runner on macOS.
- `crates/build/src/cli/lift_run/single_process.rs` (new) — dlopen, the import callback, the
  in-process `Args`/`GuestAccess`/`GuestSections`/`GuestMapper`, and the stop report.
- `crates/build/src/cli/lift_run.rs` — `execute` dispatches to `single_process` on `#[cfg(not(windows))]`.
- `crates/gpu/src/services/platform/guest_import_calls.rs` — macOS `map_view`/`unmap_view`.
- `crates/build/Cargo.toml` — `runtime` dependency (for `runtime::Cpu`).
- `crates/build/tests/{lift_memory,lift_protect,lift_fault,lift_child_end}.rs` — macOS arms.

## 4. Explicitly not on the first run (honest capability gaps)

- **Write-watch** (`os::GuestAccess::watch`/`written_since`): macOS answers `unknown()`/`None`
  ("memory without a write watch doesn't know", the documented contract), so the GPU texture-skip
  reads surfaces fully. Correct, not faked. The mprotect push model (`track.rs`) is the next step.
- **F6 mutex/condition fast path, Gnm/AGC packet fast path, import slots, the pipe protocol, the
  shared tracking block** — all Windows-only, none emitted on macOS; the `os` registry answers
  those calls directly.
