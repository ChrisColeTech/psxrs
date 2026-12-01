# W-LIFT2 - Suspected mistranslations, and the one-unit compile

Wave agent doc (docs/04 sections 3-5). Branch `wave-lift2`, worktree `D:\Projects\psxrs-x78`, base
`699ef8d`. Both items land before GTA VI's next full recompile.

## Plan

1. **Mistranslations** (`crates/translator`). Four suspicions from reading the code: the high half of
   the one-operand byte `mul`/`imul`; the missing zero-extension of rAX and rDX by the 32-bit
   `mul`/`div`/`idiv`; a `div`/`idiv` quotient that does not fit, truncated at 16, 32 and 64 bits; the
   operand order of the three-operand register `vmovss`/`vmovsd`. One opt-in test runs the same code
   bytes on the host CPU and as lifted C and compares registers (all 64 bits, all 256 vector bits),
   CF and OF, and the fault (its address and the registers at it). It runs on the unchanged translator
   first. A suspicion it does not confirm is not changed. Scope: `integer.rs` `multiply`/`divide` and
   `simd_core.rs` `move_instruction`, nothing else.
2. **The one-unit compile** (`crates/build`). Read build 12's status file, the scheduler's admission
   test and the memory probe; reproduce on a small set of units under a `Win32_Process.Create` launch;
   fix the cause with a test, or give the launch command to use instead. No GTA VI compile;
   `psxrs-bringup5\target` is not touched.

## Expected files

- `crates/translator/src/{integer.rs, simd_core.rs}`
- `crates/translator/tests/{host_compare.rs, data/host_compare.c, byte_division.rs}`
- item 2: `crates/build/src/lift/schedule.rs`, `crates/build/src/services/platform/` and their tests,
  as the cause requires

## Verification

`cargo fmt --all --check`, workspace clippy `-D warnings`, `cargo test --workspace` before each commit;
`PSXRS_LIFT_PROBE=1 cargo test -p translator` for item 1; the same kind of launch before and after for
item 2.

## Results

### Item 1: the mistranslations

Evidence: `docs/waves/evidence/lift2-host-compare-20261201.txt`. On the old code (a scratch copy of
`699ef8d`) 32 of the 52 cases differ from the host; after the change none does.

| Suspicion | Verdict | Fix |
|---|---|---|
| One-operand byte `mul`/`imul`: high half in DL | real | AX takes the whole product (`integer.rs::write_pair`) |
| 32-bit `div`/`idiv`/`mul` (and `imul`) do not zero-extend | real | the same helper writes rAX and rDX whole |
| 16/32/64-bit quotient overflow truncated | real | checked before and after the division, so -2^127 / -1 never reaches C's undefined division; all widths share one path |
| Three-operand `vmovss`/`vmovsd` operand order | real | `simd_core.rs::scalar_merge`; the scalar is read before the destination is written |

Found by the related cases, and fixed:

- Signed one-operand `imul` set CF and OF from "the high half is not zero"; it is "the high half is
  not the low half's sign". A negative product that fits sets neither.
- A divide error returned without publishing the registers (the byte form too), so a stop showed
  the registers of an earlier sync. It now publishes them like every other unsupported stop.
- SSE2 `movsd` (not VEX) ran as the string `movsd`: iced gives both the same mnemonic, and
  `lower_string.rs::is_string` took both, so `move_instruction`'s `movsd` was never reached. Only
  the routing of `movsd` changed, outside the two named files.

**Not fixed:** `is_string` takes the SSE2 `cmpsd` by the same mnemonic clash. Its vector lowering is
outside this item's functions and was not checked. It should be settled before the GTA VI recompile.

Tests: `translator/tests/host_compare.rs` (2; the second is opt-in) with `tests/data/host_compare.c`.
Both fail on the old code. `byte_division.rs`'s text check now leaves out the one register store
that publishes rDX at the error; it still refuses any other use of rDX. Neptunia's site counts are
in the evidence. GTA VI was not counted.

### Item 2: the one-unit compile

Filled in when it lands.
