# M5c — arm64 semantics: census, then x87 only for what the census finds

Wave doc (docs/13 §5.1 M5c, §2.2 item 3, §2.4; decision D-M16). Branch `m5c`, base `4809e817`,
worktree `/Users/chris/Projects/psxrs-m5c`. This wave owns `crates/translator` (the x87 path and
its tests), the census output recorded here, and this file. It does not touch `crates/build`,
`crates/os` or `crates/relinker`.

## Goal and shape

The titles' x87 and atomic forms must behave as §2.4's Mac-only references say, sized by what the
titles' code actually uses. Step 1 (mandatory) is the census. Step 2 (x87) happens **only** for the
forms the census lists: the 80-bit software path, and `mac_reference` cases checked against a
test-only vendored SoftFloat `extF80` (D-M16 permits, does not require). If the census had listed
none, no x87 tests and no SoftFloat would be written. Step 3 (`cmpxchg16b`) needs no new work unless
the census finds a form M1a's table and contention test do not cover.

## 1. Census (commands and results)

Run on both dumps (read-only):

```sh
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-First-Light/CUSA00575
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-Second-Son/CUSA00223
PSXRS_FORM_CENSUS=firstlight=/Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  cargo test -p translator --test form_census -- --nocapture
PSXRS_FORM_CENSUS=secondson=/Users/chris/games/inFAMOUS-Second-Son/CUSA00223 \
  cargo test -p translator --test form_census -- --nocapture
```

`census` totals (values differ slightly between titles; the x87/MMX line is the patch class from
`loader::analysis::patches`, which counts any mnemonic starting with `f` or an MMX memory form):

| | First Light `CUSA00575` | Second Son `CUSA00223` |
|---|---:|---:|
| functions | 63592 | 62631 |
| instructions | 2804947 | 2673014 |
| x87/MMX | 5348 | 5359 |
| AVX/AVX2 | 391963 | 386528 |
| AVX-512 | 2 | 2 |
| scalar/SSE | 141 | 144 |
| eboot.bin sha256 | `e2b2a9a3…3360bb` | `45b7cc97…107ee5` |

### 1.1 x87 forms found (the gate is satisfied: x87 work **is** needed)

The `form_census` test (iced `Code` name, then ` m` for a memory operand, then prefixes) lists
**96** x87 forms on **both** titles' proven code (`code`) and demand roots (`demand`). Both titles
carry the same set. Counts:

<!-- x87-form-table -->
| form | First Light code | First Light demand | Second Son code | Second Son demand |
|---|---:|---:|---:|---:|
| `Fabs` | 37 | 0 | 37 | 0 |
| `Fadd_m32fp m` | 21 | 1 | 21 | 1 |
| `Fadd_m64fp m` | 56 | 0 | 56 | 0 |
| `Fadd_st0_sti` | 35 | 0 | 35 | 0 |
| `Fadd_sti_st0` | 32 | 0 | 32 | 0 |
| `Faddp_sti_st0` | 236 | 0 | 236 | 0 |
| `Fchs` | 97 | 0 | 97 | 0 |
| `Fcmovb_st0_sti` | 2 | 1 | 2 | 1 |
| `Fcmove_st0_sti` | 8 | 0 | 8 | 0 |
| `Fcmovnb_st0_sti` | 9 | 0 | 9 | 0 |
| `Fcmovnbe_st0_sti` | 17 | 2 | 17 | 2 |
| `Fcmovne_st0_sti` | 33 | 2 | 33 | 2 |
| `Fcmovnu_st0_sti` | 0 | 4 | 0 | 4 |
| `Fcmovu_st0_sti` | 2 | 1 | 2 | 1 |
| `Fcomi_st0_sti` | 0 | 3 | 0 | 3 |
| `Fcomp_m32fp m` | 0 | 2 | 0 | 2 |
| `Fcomp_m64fp m` | 0 | 1 | 0 | 1 |
| `Fcomp_st0_sti_DED0` | 0 | 2 | 0 | 2 |
| `Fdiv_m32fp m` | 4 | 2 | 4 | 2 |
| `Fdiv_st0_sti` | 3 | 1 | 3 | 1 |
| `Fdiv_sti_st0` | 0 | 1 | 0 | 1 |
| `Fdivp_sti_st0` | 23 | 1 | 23 | 1 |
| `Fdivr_m32fp m` | 7 | 5 | 7 | 5 |
| `Fdivr_m64fp m` | 6 | 0 | 6 | 0 |
| `Fdivr_sti_st0` | 9 | 1 | 9 | 1 |
| `Fdivrp_sti_st0` | 35 | 0 | 35 | 0 |
| `Femms` | 0 | 1 | 0 | 1 |
| `Ffree_sti` | 0 | 1 | 0 | 1 |
| `Fiadd_m16int m` | 0 | 8 | 0 | 8 |
| `Fiadd_m32int m` | 0 | 1 | 0 | 1 |
| `Ficomp_m16int m` | 0 | 7 | 0 | 7 |
| `Ficomp_m32int m` | 0 | 3 | 0 | 3 |
| `Fidiv_m32int m` | 0 | 1 | 0 | 1 |
| `Fidivr_m16int m` | 0 | 3 | 0 | 3 |
| `Fild_m32int m` | 8 | 7 | 8 | 7 |
| `Fild_m64int m` | 10 | 0 | 10 | 0 |
| `Fimul_m16int m` | 0 | 2 | 0 | 2 |
| `Fimul_m32int m` | 0 | 1 | 0 | 1 |
| `Fist_m32int m` | 0 | 2 | 0 | 2 |
| `Fistp_m16int m` | 0 | 1 | 0 | 1 |
| `Fistp_m32int m` | 0 | 1 | 0 | 1 |
| `Fistp_m64int m` | 2 | 0 | 2 | 0 |
| `Fisttp_m16int m` | 0 | 2 | 0 | 2 |
| `Fisttp_m32int m` | 8 | 2 | 8 | 2 |
| `Fisttp_m64int m` | 9 | 0 | 9 | 0 |
| `Fisub_m32int m` | 0 | 1 | 0 | 2 |
| `Fisubr_m32int m` | 0 | 1 | 0 | 1 |
| `Fld1` | 91 | 0 | 91 | 0 |
| `Fld_m32fp m` | 67 | 1 | 67 | 1 |
| `Fld_m64fp m` | 55 | 2 | 55 | 1 |
| `Fld_m80fp m` | 892 | 3 | 892 | 3 |
| `Fld_sti` | 403 | 0 | 403 | 0 |
| `Fldcw_m2byte m` | 7 | 1 | 7 | 1 |
| `Fldenv_m28byte m` | 6 | 3 | 6 | 3 |
| `Fldz` | 286 | 0 | 286 | 0 |
| `Fmul_m32fp m` | 26 | 0 | 26 | 0 |
| `Fmul_m64fp m` | 21 | 0 | 21 | 0 |
| `Fmul_st0_sti` | 210 | 0 | 210 | 0 |
| `Fmul_sti_st0` | 29 | 0 | 29 | 0 |
| `Fmulp_sti_st0` | 128 | 2 | 128 | 2 |
| `Fnclex` | 2 | 0 | 2 | 0 |
| `Fnstcw_m2byte m` | 9 | 0 | 9 | 0 |
| `Fnstenv_m28byte m` | 8 | 1 | 8 | 6 |
| `Fnstsw_AX` | 6 | 0 | 6 | 0 |
| `Fnstsw_m2byte m` | 3 | 5 | 3 | 5 |
| `Fprem1` | 6 | 0 | 6 | 0 |
| `Frndint` | 1 | 0 | 1 | 0 |
| `Fscale` | 3 | 0 | 3 | 0 |
| `Fsqrt` | 5 | 0 | 5 | 0 |
| `Fst_m32fp m` | 1 | 2 | 1 | 2 |
| `Fst_m64fp m` | 4 | 3 | 4 | 3 |
| `Fst_sti` | 0 | 1 | 0 | 1 |
| `Fstp_m32fp m` | 8 | 0 | 8 | 0 |
| `Fstp_m64fp m` | 11 | 4 | 11 | 5 |
| `Fstp_m80fp m` | 617 | 4 | 617 | 4 |
| `Fstp_sti` | 611 | 75 | 611 | 75 |
| `Fstpnce_sti` | 0 | 1 | 0 | 1 |
| `Fsub_m32fp m` | 0 | 2 | 0 | 2 |
| `Fsub_m64fp m` | 6 | 1 | 6 | 1 |
| `Fsub_st0_sti` | 34 | 0 | 34 | 0 |
| `Fsub_sti_st0` | 12 | 0 | 12 | 0 |
| `Fsubp_sti_st0` | 48 | 0 | 48 | 0 |
| `Fsubr_m32fp m` | 0 | 4 | 0 | 4 |
| `Fsubr_m64fp m` | 0 | 5 | 0 | 5 |
| `Fsubr_st0_sti` | 14 | 0 | 14 | 0 |
| `Fsubr_sti_st0` | 15 | 0 | 15 | 0 |
| `Fsubrp_sti_st0` | 48 | 0 | 48 | 0 |
| `Fucom_st0_sti` | 0 | 1 | 0 | 0 |
| `Fucomi_st0_sti` | 125 | 0 | 125 | 0 |
| `Fucomip_st0_sti` | 169 | 0 | 169 | 0 |
| `Fucomp_st0_sti` | 0 | 1 | 0 | 1 |
| `Fxch_st0_sti` | 481 | 0 | 481 | 0 |
| `Fxch_st0_sti_DDC8` | 0 | 1 | 0 | 1 |
| `Fxrstor_m512byte m` | 1 | 0 | 1 | 0 |
| `Fxsave_m512byte m` | 1 | 0 | 1 | 0 |
| `Fxtract` | 1 | 0 | 1 | 0 |

**Operations the census demands:** load (`fld`/`fild`, `fld1`/`fldz`), store
(`fst`/`fstp`/`fist`/`fistp`/`fisttp`), the arithmetic `fadd`/`fsub`/`fsubr`/`fmul`/`fdiv`/`fdivr`
with `p` and integer (`fi*`) forms, the compare set (`fucomi*`, `fucom*`, `fcomi`, `fcomp`), the
transcendental-free math `fsqrt`, `fprem1`, `fscale`, `fxtract`, `frndint`, and the sign/top
helpers `fchs`/`fabs`/`fxch`/`fcmov*`/`ffree`/`fstpnce`. State: `fldcw`/`fnstcw`/`fnstsw`/`fnclex`,
`fnstenv`/`fldenv`, `fxsave`/`fxrstor`, `femms`.

**No transcendentals appear** (`fsin`, `fcos`, `fsincos`, `fptan`, `fpatan`, `fyl2x`, `fyl2xp1`,
`f2xm1`, `fprem` non-1 are absent). `fprem1` (6 sites) is the IEEE remainder, which SoftFloat
`extF80` does cover.

### 1.2 `cmpxchg16b` sites

`Cmpxchg16b_m128 m lock`: **6** on each title (0 demand). It is handled by `lx_cas16`
(`c_header.rs`): the arm64 `#else` uses an aligned `unsigned __int128` CAS (`CASP`) and an
unaligned operand stops by name (class 11); M1a's `locked_updates`/`mac_reference` spec rows +
contention count cover it. The census finds no form the M1a table and contention test do not cover,
so **no new `cmpxchg16b` work**.

### 1.3 `libSceAjm` / `libSceVideodec` imports

Both titles import the same NIDs (all unresolved; the registry has AJM only under `ps5_hle/ajm`
and no Videodec, docs/13 §4.1):

- `libSceAjm` (4 missing): `7jdAXK+2fMo`, `WfAiBW8Wcek`, `dmDybN--Fn8`, `fFFkk0xfGWs`.
- `libSceVideodec` (6 missing): `U0kpGF1cl90`, `f8AgDv-1X8A`, `jeigLlKdp5I`, `leCAscipfFY`,
  `q0W5GJMovMs`, `qkgRiwHyheU`.

These size M7's HLE work (docs/13 §4.1: Videodec on `VTDecompressionSession`); they are not x87
work. The strings' presence in `eboot.bin` (docs/13 §0.2) is now a counted import set, not a
string match.

### 1.4 CPUID leaves the titles read (confirms M5b)

Decoded from the six `Cpuid` sites in the lift program (analysis of each function's instruction
stream; `eax`/`ecx` read from the constant moved before the instruction):

| site (First Light) | leaf (eax) | subleaf (ecx) |
|---|---:|---:|
| `0x94bcb3` | 0 | 0 |
| `0x94bcc3` | 1 | 0 |
| `0x94bccf` | `0x80000000` | 0 |
| `0x94bcdd` | `0x80000006` | 0 |

Second Son reads the identical four leaves (sites `0x867ef3`, `0x867f03`, `0x867f0f`, `0x867f1d`).
This is exactly M5b's fixed table (`runner_macos_c/cpu.rs`: leaves 0, 1, `0x80000000`,
`0x80000006`, AMD family 16h, unknown leaf halts class 12). **M5b's family-16h table is confirmed
complete for both titles**; no leaf is read that the table cannot answer.

## 2. x87 work (the census found forms, so it is done)

The Mac has no x86 CPU and psxrs never uses Rosetta (D-M16b), so the arm64 `#else` x87 path must
compute in software 80-bit and is checked against a vendored SoftFloat `extF80` oracle (D-M16).

### 2.1 Design

- One software value type `lx_f80 { uint64_t sig; uint16_t se; }` (the on-disk 10-byte layout), with
  `se = (sign<<15) | exponent15`, and `sig` the significand *with* the explicit integer bit — the
  same representation `X87Register` already carries (`c_header.rs`), so `lx_x87_get`/`lx_x87_set`
  are a 10-byte copy with no host `long double`.
- The arithmetic is `__int128`-based: normalise to a `uint64_t` significand (bit 63 set) plus an
  unbounded `int` exponent, compute, then round the 128-bit intermediate to a 64-bit significand
  under the guest's rounding mode with guard/round/sticky, handling overflow, underflow to
  subnormal, and NaN/infinity. Free functions cover add, sub, mul, div, sqrt, remainder, scale,
  extract, round-to-integer, compare, and 80-bit↔{i16,i32,i64,float,double,m80}.
- `LX_NATIVE_X86` keeps the existing native `long double` path unchanged (`lx_f80` aliases
  `long double`, every `lx_f80_*` is the inline native operator): Windows parity is preserved and
  no Windows-looking text changes.

### 2.2 Files

| File | Change |
|---|---|
| `crates/translator/src/c_f80.rs` | **new** emitted header: the `lx_f80` type, classify/normalise/round-pack, add/sub |
| `crates/translator/src/c_f80_mul.rs` | **new** emitted header: mul, div |
| `crates/translator/src/c_f80_convert.rs` | **new** emitted header: conversions to/from float/double/i16/i32/i64 |
| `crates/translator/src/c_f80_math.rs` | **new** emitted header: sqrt, remainder (`fprem1`), scale, extract, round-to-integer, compare |
| `crates/translator/src/c_x87_soft.rs`, `c_x87_soft_math.rs` | **new** emitted headers: the software x87 helper surface (the arm64 `#else`) |
| `crates/translator/src/c_x87.rs`, `c_x87_math.rs` | wrapped in `#if defined(LX_NATIVE_X86)`: the x86 `long double` path is unchanged |
| `crates/translator/src/x87.rs` | emitted per-instruction text uses `lx_x87_real`/helpers (`fxch`, `fchs`, `fabs`, `frndint`, constants) |
| `crates/translator/tests/mac_reference.rs` + `tests/support/softfloat.rs` + `tests/data/mac_reference.c` | the x87 `extF80` differential section |
| `crates/translator/tests/data/softfloat/` (`LICENSES/SoftFloat-3e.txt`) | vendored Berkeley SoftFloat 3e `extF80` subset (39 `.c`), **test-only** |
| `crates/translator/src/emit.rs`, `lib.rs`, `c_runtime.rs` | concatenate the new headers; `ABI_VERSION` 2 → 3 |
| tests pinning the old text (`core`, `extension_coverage`) | updated |

`lx_f80` is the on-disk 10-byte value (`X87Register`'s fields), so the runner ABI does not change;
only `ABI_VERSION` moves because the emitted header text changed.

### 2.3 Oracle

`mac_reference` compiles the vendored SoftFloat `extF80` sources with Apple clang alongside the
lifted C and the harness, and for the listed forms feeds the same operand bits to both, comparing
the 80-bit result, the stack/tag state and the status flags; mismatches must be 0. Every listed
transcendental is absent, so none needs the reference-matched-or-stop treatment.

## 3. Verification

```sh
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-First-Light/CUSA00575
cargo run -p cli --bin psxrs-build -- census /Users/chris/games/inFAMOUS-Second-Son/CUSA00223
cargo test -p translator
cargo clippy -p translator --all-targets -- -D warnings
cargo fmt --all --check
PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference   # x87 cases vs SoftFloat
```

## 4. Results (this tree, 2026-12-08)

- Both `census` runs: the §1 numbers reproduced (`x87/MMX` 5348 / 5359; `libSceAjm` 11,
  `libSceVideodec` 6 unresolved each).
- `cargo test -p translator`: all pass (the two updated text tests and `arm64_compile` included).
- `cargo test -p cli --test style`, `cargo fmt --all --check`, `cargo clippy -p translator
  --all-targets -- -D warnings`: clean (only the pre-existing unused-`runtime` manifest warning).
- `PSXRS_LIFT_PROBE=1 cargo test -p translator --test mac_reference`: pass. The x87 section is
  `x87=extF80-cases-5000000-wrong-0` over 100 000 random operand pairs × all four rounding modes for
  add/sub/mul/div/sqrt/rem, plus 100 000 more for float/double/int conversions and `roundToInt`,
  differential against the vendored SoftFloat `extF80` (result bits, 80-bit value, and the x87
  exception bits; NaN compared by class). The core was first checked at 9.6M + 5.6M cases with 0
  mismatches before it was ported.
- `cargo test -p translator --test arm64_compile`: the header plus `package_header()` +
  `package_runtime()` compile for `-target arm64-apple-macos ... -Werror -c`.

## 5. Unproven / out of scope

- `fsin`/`fsincos` (and the other transcendentals) are **not** in the census; the arm64 path
  computes them in host `double` (real work, reduced precision), documented in
  `c_x87_soft_math.rs`. No transcendental is on the titles' code.
- The x86 `long double` path is textually wrapped but cannot be run on this Mac (no x86, D-M16b);
  Windows CI keeps it. `x87/MMX` on the titles includes the software path but no game run was made
  (M5c is CPU-only; the censor forms are static).
- `c_f80_*` covers the listed forms' operations; a form whose semantics live purely in a Rust
  emitter (e.g. `ffree`, `fxch` operand choice) is covered by the Rust text tests, not the C
  differential.
