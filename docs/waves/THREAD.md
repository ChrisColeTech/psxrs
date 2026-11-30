# W-THREAD - Dual-backend guest threads and callbacks

Wave agent doc (docs/04 sections 3-5). Branch `wave-thread`, worktree
`D:\Projects\psxrs-thread`, base `3b61619`. Source owned read-only: the inFAMOUS Second Son PS4 folder
(`CUSA00223`). Runtime evidence is written only below ignored `target/`.

## Goal

Give shared HLE one real guest-call and thread-lifecycle boundary that behaves identically for the
generated-C lift and native backends. Run the observed inFAMOUS `scePthreadCreate` call on both backends,
execute guest entry `0x14002d750`, and continue to the same next named HLE boundary without fake
scheduling success.

## Plan

1. Extend shared `os::Args` with an explicit guest-call operation and lifecycle context. HLE bodies
   validate guest pointers and pthread state through that boundary without selecting a backend.
2. Replace the lift runner's synchronous import pipe with framed, request-ID and thread-ID-qualified
   bidirectional messages. A dedicated reader and dispatcher route concurrent imports, callback requests,
   replies, faults, timeouts, and peer exit without making a waiting request own transport progress.
3. Give each lift guest thread independent `Cpu`, stack, TLS/DTV/TCB, resume, unwind, and return state.
   Generate a Windows runner that safely starts and joins host threads, invokes arbitrary guest entry and
   argument pairs, and routes imports to the shared registry. Serialize shared memory and trace effects
   only where guest semantics require ordering.
4. Generalize the active native VEH/runtime thread substrate to the same guest-call and lifecycle model,
   retaining stack limits, TCB/TLS setup, fault handling, return values, and deterministic cleanup.
5. Implement sourced `scePthreadCreate`, join, detach, exit, once, and lifecycle operations reached by
   the real trace. Validate the real attribute representation, names, priorities, entry/output pointers,
   ownership, state transitions, and errors; unsupported behavior remains a named refusal.
6. Add a backend-neutral stress scenario with concurrent imports, host-to-guest and nested callbacks, TLS
   isolation, ordered joins, detach cleanup, injected guest fault, timeout, and peer exit. Require parity
   traces and zero leaked threads, mappings, handlers, synchronization objects, or TLS slots.
7. Build and run release lift and native inFAMOUS artifacts through pthread creation. Record the observed
   arguments, guest return/lifecycle trace, next named HLE boundary, hashes, timings, and cleanup counts.

## Expected Files

- `crates/os/src/` and `crates/os/tests/`: guest-call boundary, lifecycle context, pthread state and tests.
- `crates/runtime/src/`: lift per-thread CPU/lifecycle state and transport-facing execution support.
- `crates/runtime_native/src/`: native guest-call implementation and host-thread lifecycle integration.
- `crates/build/src/` and generated runner inputs: framed lift protocol, dispatch, and Windows threads.
- Backend integration tests: concurrency, callbacks, TLS, ordering, fault/timeout/exit, parity, and leaks.
- `docs/waves/THREAD.md`: exact results and evidence.

## Verification

1. Synthetic tests prove concurrent imports and callbacks make progress while another request waits, each
   guest thread has isolated CPU/TLS/resume state, nested callbacks return correctly, joins are ordered,
   and detach cleanup is deterministic.
2. Injected guest fault, timeout, malformed frame, and peer exit propagate stable errors and release every
   runtime resource without deadlock. Lift and native semantic traces match.
3. Real release lift and native runs pass `scePthreadCreate` with entry `0x14002d750`, execute that entry,
   and stop at the same next named HLE boundary. Each backend repeats deterministically with zero leaks.
4. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test`, style and Python
   tests, and `cargo build --release` pass.

## Limits

No first-flip, GPU, VideoOut, window, audio, pad, save, movie, or gameplay claim. No scheduler success is
reported unless guest code ran with real lifecycle state. If either real backend cannot cross pthread
creation, independently verified substrate is committed and the exact sourced blocker is recorded instead
of producing the standard completion report.
