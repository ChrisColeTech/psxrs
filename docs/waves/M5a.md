# M5a — the `build` toolchain on macOS: Apple clang → arm64 Mach-O dylib

Wave doc (docs/13 §4.6, §5.1 M5a). Branch `m5a`, base `2c38ef63`. The goal: `doctor` reports a
usable toolchain and `build` compiles and links an arm64 `lift-image.dylib` for First Light. The
image does **not** run yet — the single-process runner rewrite is M5b. macOS is additive: the
Windows llvm-mingw discovery and the PE `lift-image.exe` output stay intact (gated on `cfg`).

## What changed

| Item | Files | Details |
|---|---|---|
| Toolchain discovery | `crates/build/src/lift/toolchain.rs`, `lift/toolchain/discovery.rs`, `lift/toolchain/clang_command.rs` | On macOS `clang()` resolves `PSXRS_CC`, else `xcrun --find clang` (`discovery::apple`); the compile/link run through `clang_command::command`, which sets `SDKROOT` (the direct `xcrun --find` path has none, so `<string.h>` is not found without it). The Windows `discovery::resolve` (llvm-mingw: `PSXRS_LLVM_MINGW`, bundled `toolchain/llvm-mingw`, `D:\…`) is unchanged and `#[cfg(windows)]`-gated. |
| arm64 flags | `lift/toolchain.rs` | `FLAGS` is target-gated: x86-64 keeps `-O3 -march=x86-64-v3 -DLX_GUEST_LINKED`; elsewhere (arm64) `-O3 -ffp-contract=off -DLX_GUEST_LINKED`. `-ffp-contract=off` is mandatory (docs/13 §0.2: Apple clang `-O2` turns `a*b+c` into `fmadd`). |
| dylib link | `lift/toolchain.rs` | On macOS the image links as `-dynamiclib` (PIE `MH_DYLIB`) from the chunk objects and the runtime, with **no** PE `IMAGE_FLAGS` and **no** fixed base (0x180000000 is inside arm64's dyld shared region, §0.2). The runtime is compiled with `LX_PART` so it carries `lx_guest_base`/`lx_guest_bound` (on Windows the runner defines them; on macOS there is no runner yet). The runner (`runner.c`, Windows-only) is not linked; `lx_host_import`/`lx_trace_instruction` resolve at load (`-undefined,dynamic_lookup`). |
| host-suffix names | `constants/host.rs` (new), `constants/relink.rs`, `lift/publish.rs`, `cli/build.rs`, `cli/relink.rs`, `lift/relink/mod.rs` | One `EXE_SUFFIX` (`std::env::consts`) names the outputs. The image is `lift-image.exe` on Windows, `lift-image.dylib` elsewhere; the headless runner is `psxrs-lift-run[.exe]`; the player is `<name>[.exe]`. |
| first cut = one dylib | `lift/toolchain/parts.rs` | `plan()` returns no parts off-Windows (Mach-O has neither the 2 GiB nor the 65,535-export limit; `adrp`'s ±4 GiB reach is the fallback trigger, §4.6). `split_link.rs`/`part_relink.rs` stay the Windows path. |
| `doctor` | `cli/doctor.rs`, `services/platform/memory.rs`, `services/platform/vulkan.rs` (new), `constants/words.rs` | Reports Apple clang + Xcode CLT (`xcrun --find clang` + `clang --version`), free memory via `sysctl(hw.memsize)`/`host_statistics64`, and a Vulkan loader + portability driver (MoltenVK, selected with `VK_DRIVER_FILES`). Same `ok`/`FAIL` exit‑1 contract. |
| compiler confinement | `services/platform/job.rs` | On macOS a process group (`setpgid(0,0)`; children inherit, `killpg` never by name) and `setpriority` for below-normal, the analogue of the Windows job object (§4.6). The Windows path is unchanged. |
| FP portable lane | `translator` `c_fp_fast.rs`, `c_simd.rs` | The emitted SSE packed/scalar float ops (`lx_add_ps128`, …) had no arm64 definition; `c_fp_fast.rs` gains a portable `#else` that forwards them to `lx_vec_fp`, and `lx_fp32`/`lx_fp64` now take the sqrt operand (`b`), matching `sqrtss`/`sqrtsd`. The emitted C is unchanged (goldens stay host-independent). |
| `cpu_level` | `lift/cpu_level.rs` | Already records `cpu: "arm64"` off-x86-64 and `check` accepts it (M0); no change needed, the unit test already covers it. |
| `relink` refusal | `cli/relink.rs`, `constants/relink.rs` | On macOS `relink` refuses by name (after argument checks) before any work: an open + `rename` over a mapped dylib succeeds there, so the running-game check (a `flock` lock file, M5b) is missing. Windows path unchanged. |
| neutral identity error | `lift/toolchain/identity.rs` | `identity`'s `clang --version` error no longer says "llvm-mingw clang" (only "clang"). |
| folder patch (§6.3) | `package` `services/folder.rs`, `services/overlay.rs`, `formats/overlay.rs`, `services/executables.rs`; `build` `lift/model.rs`, `lift/mod.rs` | `overlay::layers` now layers **folders** (a sibling `-patch` folder whose `param.sfo` CATEGORY is `gp` with the matching `TITLE_ID`), sharing `overlay::base`'s title-id/version rules via a new symmetric `overlay::patch`. The build records `manifest.patch`; `open_executables` merges the two folders by path (patch wins). |


## reference-matched / non-obvious choices

- The dylib link's `-undefined,dynamic_lookup`: the image has undefined `lx_host_import` /
  `lx_trace_instruction` (defined by the runner, which M5b writes). This is not a stub — the
  lifted guest code is real and complete; only the host import boundary is still to be written.
- The `-patch` folder is located by title id and `CATEGORY gp` (`param.sfo` bytes), not by name
  order; the name suffix is only the observable these dumps use. A PS5 folder (`param.json`) has no
  CATEGORY, so it is its own single layer (no patch half) — honest, and correct for the two PS4
  subjects.
- The FP portable lane (`c_fp_fast.rs` `#else` over `lx_vec_fp`): the arm64 image computes SSE
  packed/scalar float in scalar `float`/`double` with canonical-NaN and DAZ/FTZ handling (the
  `lx_nan32/64`/`lx_fp32/64` portable lane, §2.2 item 6), not x86's exact NaN seed or the native
  `_mm_*` path. Its values are not yet checked against the SoftFloat `extF80`/FP reference — that
  is M5c. A scalar operand's memory read is the 16-byte granule (a known portable-lane
  difference; the range check fills past the bound with zero).

## Deferred (not this wave)

- **The single-process runner** (M5b): the arm64 `runner.c` (`lx_runner_run`, the C→Rust import
  callback, `mach_vm_allocate` reservation, SIGBUS/SIGSEGV tracking). The runner files
  `lift/runner*` are not rewritten here; only their names flow through `constants/host.rs`.
- **`relink`'s macOS running-game check** (a `flock` lock file): until then it refuses by name.
- **`/app0` folder + patch layering at run time** (`lift_run/app0.rs`): the build reads the patch
  eboot over the base; serving `/app0` patched is the run path (M7).
- **Multi-dylib fallback** (several dylibs if one exceeds `adrp`'s reach): parts stay Windows-only.
- **FP value semantics on arm64** (M5c): the portable lane is what the arm64 build compiles; the
  SoftFloat `extF80`/FP reference and the census of x87/atomic forms validate its values.

## Verified (this Mac, 2026-12-07/08)

```sh
cd /Users/chris/Projects/psxrs-m5a
cargo run -p cli --bin psxrs-build -- doctor                        # exit 0, every line ok
cargo run -p cli --bin psxrs-build -- build \
  /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --outdir games/FirstLight -o FirstLight --jobs 8 --machine        # @result ok ...
file games/FirstLight/FirstLight_data/lift-image.dylib              # Mach-O 64-bit dylib arm64
codesign -dv games/FirstLight/FirstLight_data/lift-image.dylib      # adhoc, linker-signed
cargo test -p cli --bin psxrs-build --no-fail-fast                  # 183 pass (no lib target: `--lib` is NA)
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
```
