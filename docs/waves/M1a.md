# M1a — the translator half: arm64-clean emitted C

Wave doc (docs/13 §2.2, §5.1 M1a). Branch `macos`, base `2153924d`. This wave covers only the
`translator` half: the host-ISA-specific emitted C is fixed and an arm64 compile proves it. The
runner-side halves (the arm64 `lx_tsc`/`lx_tsc_aux`/`lx_cpuid` bodies, §2.2 item 1) and the full
software 80-bit x87 path (item 6 / M5c) are not in this wave; both are recorded below as deferred.

## What changed

| Fix | File | Details |
|---|---|---|
| rdtsc / rdtscp / cpuid → helpers | `src/lower_misc.rs:33,36,40`; `src/c_remaining.rs` | the three intrinsics are now `lx_tsc()` / `lx_tsc_aux()` / `lx_cpuid(leaf,subleaf,out[4])`. The header defines them `static inline` from `__rdtsc`/`__builtin_ia32_rdtscp`/`__cpuid_count` under `#if defined(LX_NATIVE_X86)` (Windows keeps the inline instruction); `#else` declares them for the runner. `lx_cpuid` now passes `&out[…]` to `__cpuid_count`, which takes pointers. |
| segment selector guard | `src/c_remaining.rs` | `lx_segment_selector` moved under `#if defined(LX_NATIVE_X86)`; the `#else` returns the flat selectors below. It stays `OUT_OF_LINE`, so a package link no longer assembles `mov %es/%cs/…` on arm64. |
| x87 out-of-bounds copies | `src/c_x87.rs` | the 10-byte `long double` copies stage through a 16-byte `lx_x87_word { long double v; uint8_t bytes[16]; }`, so they are in bounds on hosts where `long double` is 8 bytes (`lx_x87_get`, `lx_x87_set`, `lx_x87_value`, `lx_x87_operand`, the `fstp m80` store). Signatures stay `long double`; no emitted x87 instruction text changed. |
| `lx_cas16` atomicity | `src/c_header.rs:148-168` | the `#else` now uses `__atomic_compare_exchange_n` on an aligned `unsigned __int128` (FEAT_LSE `CASP`); an unaligned operand stops by name (class 11). |
| `lx_cas` boundary | `src/c_header.rs:129-147` | an operand spanning two 16-byte granules stops by name (class 11), where x86 does a split lock. |
| ABI bump | `src/c_runtime.rs:10` | `ABI_VERSION` 1 → 2 (the header text changed). |
| `idiv` dividend, no signed shift | `src/integer.rs` | the Mac sanitizer oracle (the `mac_reference` test below) flags the emitted `idiv` dividend as **left shift of a negative value** — undefined C the sibling tests never see (they run `-O2` only). The dividend is now built unsigned (`(__uint128_t)(r2&mask)<<w | r0&mask`) and reinterpreted, so the lifted C is strictly conforming and the arm64 run is sanitizer-clean. |
| arm64 compile test | `tests/arm64_compile.rs` | Apple clang `-target arm64-apple-macos -std=c11 -Werror -c` of the standalone header + a caller (`lx_tsc`, `lx_cas16`, `lx_segment_selector`, `lx_cpuid`) and of `package_header()` + `package_runtime()`. Gated on `xcrun clang` being Apple's; a no-op elsewhere. |

## reference-matched values (no console crystal; docs/05 HLE provenance)

- Segment selectors (`c_remaining.rs`, the `#else`): **CS = 0x33, DS/ES/SS = 0x2b**. These are the
  Windows x86-64 user selectors, kept for Windows parity; the console's own values are unmeasured
  (Q-M7). Flagged in a code comment as `reference-matched`, not asserted as final.
- The halt class **11** is new: "an atomic operand the host cannot make atomic" (spanning a 16-byte
  granule, or unaligned for the 16-byte CAS), the analogue of x86's `#GP` on an unaligned
  `cmpxchg16b`. Previously used classes: 4 trap, 5 outside-range, 6/7 dispatch/resume, 8/9/10 lost
  returns (docs/waves/MODULES.md).

## The Mac reference test (`tests/mac_reference.rs`, docs/13 §2.4)

The sibling harnesses compare lifted C against the same x86 bytes run on the host and name
llvm-mingw by Windows path; none can run on the Mac. `mac_reference.rs` holds the three Mac-only
references instead (`data/mac_reference.c` is the compiled portable harness):

- **Plan values** (default run checks the emitted text; `PSXRS_LIFT_PROBE` runs it): the fixed
  selectors **CS 0x33, DS/ES/SS 0x2b** (Q-M7 stays open — Windows parity, not console-measured), and
  the Mach clock `os::read_tsc` shares — monotonic, at the rate `os::tsc_frequency` reports
  (**24 MHz**, the 125/3 timebase). `rdtsc`/`rdtscp`/`cpuid` delegate to `lx_tsc`/`lx_tsc_aux`/
  `lx_cpuid` (no x86 intrinsics); their concrete runner values stay deferred.
- **`cmpxchg16b`** (probe): a **6-row specification table** (compare, exchange, `ZF`, `RDX:RAX`
  write-back on a miss) and a **2-thread × 200 000 bump** contention count over one 16-byte cell:
  **0 lost updates** (fails on the old non-atomic `#else`, passes on the `CASP` arm).
- **Integer/flag families** (probe): **32** forms (mul/imul/div/idiv × byte/word/dword/qword ×
  register/memory/immediate) × **4000** edge+random inputs each, run under
  `-fsanitize=undefined,float-cast-overflow` with `-ffp-contract=off`: **0 sanitizer reports**; the
  divide-error inputs halt in place with their registers unchanged.
- **SIMD family** (probe): the `lx_vec_*` set over **10 000** edge+random inputs, **0 sanitizer
  reports**; the canonical-NaN deviation (§2.2 item 6) as a named case — payload stripped, sign kept
  (`lx_nan32` → 0x7fc00000, `lx_nan64` → 0x7ff8000000000000).

The default run is text-only and seconds-fast; the compile/run is opt-in through `PSXRS_LIFT_PROBE`.

## Deferred (not this wave)

- **80-bit x87 arithmetic** (docs/13 §2.2 item 3, item 6): the copies are in bounds, but on a host
  whose `long double` is 8 bytes the arithmetic still runs in its native precision. The software
  `X87Register` path (M5c) replaces it; a comment in `c_x87.rs` records this.
- **Runner definitions of `lx_tsc` / `lx_tsc_aux` / `lx_cpuid`** (docs/13 §2.2 item 1, the `#else`
  side): the header only declares them; the runner (a later milestone) reads `mach_absolute_time()`
  and a fixed console-shaped cpuid table. Marked `reference-matched` there.

## Verified on this Mac (2026-12-08)

- `cargo test -p translator` — pass (all tests; `generated_c` included).
- `cargo test -p translator --test arm64_compile` — pass (both objects build for arm64).
- `cargo test -p translator --test mac_reference` — pass (default text assertions).
- `PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference` — pass (plan values,
  `cmpxchg16b` spec + 0 lost updates, 32 integer/flag forms and the SIMD set under UBSan with
  **0 sanitizer reports**, canonical-NaN named case). The `idiv` fix above is what the sanitizer
  forced (the pre-fix text raised "left shift of negative value").
- `cargo clippy -p translator --all-targets -- -D warnings` — clean (only the pre-existing
  `unused dependency runtime` cargo warning).
- `cargo fmt -p translator`; `cargo fmt --check -p translator` — clean.
