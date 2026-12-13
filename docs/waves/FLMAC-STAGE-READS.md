# FLMAC-STAGE-READS — CPU experiment, `4822b15a`

## Plan before implementation

`psxrs-flmac-verify`, `flmac-stage-reads`. Test the warm clock-stop
hypothesis at the draw stage, not at binding. Count guest accesses in a
scripted differential fixture, including changes within a single stage.
Check which reads repeat, in what order and width. Without an immutable
snapshot, retain every indirect access; look for temporary allocation
savings on the already-owned register slice and in descriptor handling.
Preserve the original fallback, first error, shape, integer and sRGB
specialization. No changes to ordering, watch, retirement or bindings.

Expected files under `crates/gpu/src/services/renderer/`: `stages.rs`,
`stage_second.rs` and focused `stage_second` tests/helpers, plus this doc.
Compare the original and candidate in one release test binary with
interleaved timings of complete warm stage evaluations. Include direct,
indirect, forced, short and no-image work; report synthetic mix limits.
Reject any semantic difference; do not claim a win from an isolated
helper or infer gameplay timing. CPU only, no game, dump or GPU.

Docs/14 sequential grants, 600 s each, differential before timing:

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p gpu --lib stage_second
cargo test --release --locked -p gpu --lib stage_second -- --nocapture --test-threads=1
cargo test --locked -p gpu
cargo fmt --all --check
cargo clippy --locked -p gpu --all-targets -- -D warnings
```

## Result — keep the allocation change, reject folding guest reads

`stages.rs` passes the numbering function to `stage` by static dispatch
so tests can evaluate either version through the same production source
checks, keys and module cache. `stage_second.rs` uses checked fixed-size
arrays for register T#/S# words and for fresh one-hop reads. This removes
the direct `to_vec`, or both byte and decoded-word vectors per one-hop
lookup. These are source-level removals, not allocator counter readings.
The original `terminal` validates the range and the same measured guest
read fills zeroed storage. Multiple hops still use `words_at`. No sampler
or image binding decision, shape plan or second-key comparison changed.

### What actually repeats

`tests/stage_second.rs` compares the original vector implementation with
the candidate, including full second-pass tuple, errors and ordered
(address, byte count) trace. For one indirect image and indirect sampler:

| Case | Guest observations in order, bytes |
|---|---|
| Normal | T 32, S 16, T 32 |
| Short | T 32, S 16, T 16 |
| Forced | T 32, S 16, T 32, T 32 |
| Short forced | T 32, S 16, T 32, T 16 |

The first T# determines signedness. Only a forcing S# triggers another
T# for sRGB. The final T# supplies masked shape words; the plan can
also join adjacent ranges, so this is not one guest call per image in
general. Direct descriptors have zero guest reads and no image table.
`GuestAccess` promises no snapshot. The changing guest returns unsigned
first, sRGB later and a different shape on the final read. Combining
these observations would give the wrong key. Nested paths also resolve
three different parents. Injected failures at every position preserve
the first reported error, including the plan's existing exact retry.
Truncated direct inputs stop before later accesses. No pre-existing
correctness failure claimed; the old implementation is the oracle.

### Same-binary measurement

`tests/stage_second_speed.rs`: synthetic gfx7 programs in CPU memory.
Change shape 9 → 10 → 9 with a warm cache and compare module identity
and actual shapes, including short, forced and four-image programs.
Time complete `stage` calls through return and drop, not just descriptor
helpers. Excludes subsequent vertex/pixel linking, guest ordering costs
of a real runtime and compilation (warm-up). One warmed module cache
per case shared across arms. 2,000 warm calls per arm, then 12 pairs
of 20,000 calls per arm per row, alternating AB/BA, single test thread.
Mixed (`None` in output) alternates one image-free vertex with a pixel:
per ten draws 2 direct, 2 single table, 4 four-table-image, 1 short,
1 forced. Synthetic workload with a heavier multi-image case; no claim
that the weights or forcing rate were measured in First Light.

| ns/stage | Original median | Candidate median | Paired saving min / median / max |
|---|---:|---:|---:|
| Vertex control | 147.25 | 143.95 | -7.47 / 2.15 / 44.36 |
| Direct | 307.15 | 273.49 | 31.83 / 34.06 / 43.60 |
| Table | 447.16 | 400.05 | 41.10 / 45.19 / 72.62 |
| Four images | 801.66 | 661.03 | 130.48 / 140.79 / 143.69 |
| Short | 420.10 | 377.58 | 41.03 / 42.86 / 50.12 |
| Forced sRGB | 560.15 | 503.03 | 53.03 / 57.03 / 63.66 |
| Mixed | 365.01 | 327.92 | 34.62 / 36.78 / 61.60 |

Mixed median time fell 10.2%; all image cases improved in all pairs.
No reliable vertex effect. 73.56 ns per synthetic draw at two stages
is only 0.23–0.28 ms of arithmetic scaling at 3,188–3,851 draws, far
below the prior illustrative 1 µs/draw. Neither gameplay nor FPS proof.

### CPU gates (commands above, sequential)

* Focused debug 97902 exit 0, load 1.86/2.26/3.56. Five passed; timing
  body release only. Release 97957 exit 0, five passed, 1.41 s test time,
  binary `gpu-d36face65fa9adb5`. Launch load 1.69/2.19/3.50; WindowServer,
  Activity Monitor, OpenCode, sysmond, Chrome and Terminal active.
* Full gpu 98020 exit 0, load 2.18/2.26/3.47. Library 815 passed,
  three ignored; integration and doc tests completed with zero failures.
* Format 99658 exit 1 (new tests), corrected, 99697 exit 0. Clippy
  99719 exit 101 (constant chunk size in synthetic program installer).
  Switched untimed setup to `as_chunks_mut`; focused debug 99911 five
  passed, fmt 99927 and clippy 99931 all exit 0. No timing or production
  code changed after measurement. `git diff --check` clean. The existing
  docs/14 working change is the lead's grant.

### Next step

CPU-test a borrowed **shape-table hit comparison** in `image_tables`:
compare the current plan cursor's masked words, path, width and order
against the held second key before cloning paths and building per-image
vectors. Keep all reads, consume all errors and finish format/number
checks before accepting a hit. On mismatch materialize the key from
that same cursor/scratch observation, never by replaying guest reads.
Use the same alternating benchmark with adjacent images and shape churn;
reject if changed results, errors, traces or miss cost offset the saving.
Do not prioritize a dedicated game run for this small allocation win.
