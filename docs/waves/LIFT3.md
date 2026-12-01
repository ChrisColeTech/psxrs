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

## Verification

`cargo fmt --all --check`, workspace clippy `-D warnings`, `cargo test --workspace` before each commit;
the opt-in comparison on the old and new code.
