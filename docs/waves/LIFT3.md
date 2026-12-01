# W-LIFT3 - The data lowerings against the host CPU, in order of use

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift3`, worktree `D:\Projects\psxrs-x78`, base
`c1fe5b5`. Everything here lands before GTA VI's next full recompile. No game is built or run.

## Plan

1. **`cmpsd`**: the SSE2 compare shares iced's mnemonic with the string compare. Confirm it on the host
   harness, route it by its operands, and check iced's whole opcode table for other mnemonics that
   name both a string instruction and something else. Its own commit.
2. **Census**: an opt-in test loads each title with the production loader (`load_lift_program`, the
   extents a build translates) and counts instruction forms. A form is iced's `Code`, which fixes
   the mnemonic, the operand widths and the legacy or VEX encoding, plus whether its r/m operand is
   a register or memory. No C is compiled. The table goes to `docs/waves/evidence/`.
3. **Compare**: one opt-in test builds the cases from that table. It makes each form's operands
   from iced's operand descriptions (distinct registers, aliased registers, memory; several
   immediates), encodes the bytes, and runs them on the host CPU and as lifted C from the same
   whole state over edge and random inputs. It compares the 16 general registers, 16 YMM
   registers, the defined flags, the memory around the operand, and the fault. Forms are taken in
   order of use.
4. **Fix** each wrong lowering at its cause and rerun its cases.

Not compared: results and flags the manuals leave undefined; the values of `rcp*`/`rsqrt*` lanes
(AMD and Intel approximate differently), though their merge and upper lanes are; instructions this
CPU does not have (SSE4a, `clzero`, `monitorx`/`mwaitx`). Control flow belongs to another wave.

## Expected files

- `crates/translator/src/` data lowerings and their C helpers (`lower_*.rs` except the flow,
  `integer.rs`, `simd*.rs`, `c_*.rs`, `flags.rs`)
- `crates/translator/tests/`: the census, the case generator and its C harness
- `docs/waves/evidence/lift3-*`

## Results

Counts, tables and commands: `docs/waves/evidence/lift3-summary-20261201.txt`. Sites for each wrong
form: `lift3-compare-before-20261201.tsv`, on a scratch copy of the base with the final harness.

1. **`cmpsd`**: real. All four SSE2 forms ran as the string compare and were wrong on every input. They
   now route to the vector compare. Over iced's whole table, `movsd` and `cmpsd` are the only
   mnemonics that name both a string and a vector instruction (`tests/mnemonic_clash.rs`).
   SSE2 `cmpsd` has no site in the three titles.
2. **Census**: 1,858 forms over 2.4, 1.3 and 34.6 million proven instructions.
3. **Comparison**: 1,763 forms, 15,288 cases, which is 99.4%, 99.7% and 99.99% of the sites that are
   not control flow (Neptunia, Burst, GTA VI). **452 forms were wrong; none is now.**
4. **Fixes**: by cause in the summary. The most serious:
   - Signed conditions compared SF and OF as raw masks, so they were wrong whenever both were
     set. `jl`/`jge`/`jle`/`jg` share `lx_cond` with `setcc` and `cmovcc`: 128,037 jumps in GTA VI.
   - 64-bit `sar` shifted in zeros. 8-, 16- and 32-bit shifts masked their count with 63, not 31.
   - `shufpd` swapped its sources, `movhps`/`movhpd` stores wrote the low half,
     `vinsertf128`/`vinserti128` ignored their first source, and `vbroadcastf128`/`vbroadcasti128`
     copied 16 bytes into an 8-byte buffer.
   - `fxch`, `fucomi` and `fcmov` used ST0 as both operands.
5. **Locked instructions, beyond the single-threaded comparison.** Guest threads are host threads that
   run in parallel, but no `lock`ed lowering was atomic. Four threads lost updates in all 13 cases
   (`tests/locked_updates.rs`); none is lost now. GTA VI has 129,618 locked sites and 10,840
   `xchg` with memory. Each locked update of memory is now one sequentially consistent
   compare-and-swap, retried until it succeeds; `cmpxchg16b` is the instruction itself.

**A regression caught on the way.** The first `adc`/`sbb` fix added two kinds to `lx_materialize`,
which grew enough that clang stopped inlining it. The comparison and the default gate both passed;
the opt-in `simd_generated_c` failed. The flags are now worked out in `lx_carry_bits` instead, and
`lx_materialize` has only its old kinds. Run the opt-in translator tests after any change to the
runtime header.

**Changed tests:** `family_oracle.rs` passes the helpers' new merge argument.
`extension_coverage.rs` checked the old inline text of `fprem`/`fprem1`; it now checks the call and
the rounding of both versions of the helper. It asserts no less.

**Not proved:**

- Nothing here ran in a game. A wrong site matters only if its inputs reach the faulty case.
- Conditional jumps, calls and returns are not run by this harness. `setcc` and `cmovcc` cover
  `lx_cond`.
- `add`, `mul` and the other packed and scalar arithmetic still use intrinsics. The compiler may
  swap their operands in a larger function, which changes which of two NaNs is the result.
- MXCSR's exception-status bits differ in 64 forms; they are counted, not compared.
- The performance cost of the locked loops and the exact x87 instructions was not measured. The
  inlining check covers the FMA path only.

**Seen, not changed** (read in the code, not run):

- `fsincos` leaves the old angle, not the sine, in ST1. It is not in the census.
- Ordinary loads are plain C loads, and `pause` emits nothing. The compiler may move a load out of
  a loop that waits for another thread to write, and the loop then never ends. Not tested.

## Verification

`cargo fmt --all --check`, workspace clippy `-D warnings`, `cargo test --workspace` before each commit;
the opt-in comparison on the old and new code.
