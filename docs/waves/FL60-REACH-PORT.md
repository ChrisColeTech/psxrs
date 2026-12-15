# W-FL60-REACH-PORT — Windows X9 lift

## Plan

`wave-fl60-reach-port` from `09a3b0a7`, allocation `c05ed37d`,
audit `77885249`. Keep the typed `Numbered` lookup and all current
proof and timing seams. Port only the successful-entry immutable
reach and dynamic filter from `8e449a61`. Default and standalone
scan; only `PSXRS_LANE_REACH=1` enables reuse.

Split renderer `compute_lane` and `compute_lane_run` by concern,
move the `compute_lane_for` filter, adapt existing CPU and macOS
consumers. Exercise real lookup and descriptors from planning to
warm hits, changed V# and T# together, negative entries, recovery,
read order, retries and guarded SPIR-V. Walk instructions, validate
with the installed SDK. Compare ordered results, isolate switch
tests by process and measure release costs with identical inputs.

Serial Windows CPU gates (1200 s each): GPU lib `compute_lane`
debug/release, switch subprocesses, `dispatch_cost`, lane proof,
full GPU tests, GPU fmt and all-target Clippy with warnings denied,
CLI style. No device, game or script. Separate code and report
commits, no push. Supply exact SHA for Studio CPU compilation.

## Built

Windows X9 lift, Dec 14 2026. Studio CPU compile target:
`387a7f299a98bef044e1a9936699ad5cc3a81a8d` on `09a3b0a7`.
**Keep opt-in.** `PSXRS_LANE_REACH=1` alone selects reuse on
the first successful renderer compile (once per process). The
experiment removes repeated IR traversal, not descriptor reads.

* `compute_lane.rs` retains `Numbered = (Key, LaneFor, Vec<Option<u32>>)`,
  `or_insert_with_key`, direct image discovery even on failed
  planning, masked types in fixed span order, missing vs zero,
  full-key hash and lookup/selected proof calls. No transplant of
  the isolated host's lookup. `compute_lane/compiled.rs` owns the
  successful value: original shader, pipeline ID and optional
  boxed sorted reach after compile and cut dumps. An error has
  no plan. `Some([])` is a hit. No extra map or persistence.
* `LaneRun` borrows one `LaneModule` for shader and lengths.
  Renderer passes the selection itself; standalone callers still
  pass `DispatchModule`, whose reach source is always a fresh scan.
  The shared filter moved out of `compute_lane_for.rs`. Every
  attempt reaching lengths takes the first current matching range,
  skips missing bindings, preserves present zero, divides bytes
  by four, saturates to u32 and caps at that entry's endpoint.
* `compute_lane_run/variants.rs` extracts both specialization checks.
  Formats → image tables → stores → buffers → lengths still precede
  `lane_inputs`; numbers, store orders and degamma follow. Probe
  transitions, fallible reads, refusal vs propagated errors, retry
  bound, `last` only on `Ran`, outer proof scope, land, before,
  cuts, pipeline tracing and recording retain their order. Plan
  construction on a miss is in setup, outside the lengths timer.
* Updated the existing CPU selector and macOS-only device test
  consumer to use the named value. New tests nest under the
  existing `compute_lane::tests::reach`; no second `mod tests`.

## Tests

No failing baseline claimed. Eleven new CPU tests, existing typed
and proof checks retained. `Walk` models the bounded attempt loop
from default planning through CPU readiness. It calls the actual
`LaneState::module`, `descriptors`, `lane_inputs` and `image_variant`.
Each selected attempt is replayed against the **same shader's**
standalone scan with a separate read log. Compare ordered bindings,
next variant or first error, image words, input words and guest
read addresses/sizes. This is not a simulated successful recording.

* Warm 12→13→11→0→16 bytes: caps 3/3/2/0/3, attempt counts
  2/1/2/2/2, one planning plus three specialized entries. A second
  code with a dynamic load has empty reach and still branches.
  The SPIR-V walk starts after the five-word header and advances
  by instruction width. It checks conditional targets, access chain,
  load, merge and Phi incoming IDs including the zero constant on
  the bypass edge. Guard returns on shrink, disappears on regrowth.
* Four loads, sorted maxima 5/6, reversed and duplicate ranges,
  missing, partial, exact, 2^34 and u64::MAX bytes. First-match
  filtering does not authorize missing or duplicate dispatch memory:
  `lane_inputs` refuses both.
* Combined direct S0/S4, short and table T# variants with a table
  V# load at byte 244. Switch 9→8→9, move the table, change stride
  and record count independently. 246 raw bytes give 61 words;
  123×2 structured bytes round to 248 and prove 62. Compare fresh
  and warm keys, variants, bindings, images and SPIR-V. Four code
  numbers from `Codes`, full `Numbered` hashes checked after growth.
* Repeat type 14, truncated user span and unreadable second V# word;
  valid recovery retains the prior success. Alternating table
  lengths exhaust four attempts with caps 62/61/62/61 then recover
  on one attempt. Existing checks also cover failed 2D discovery,
  unresolved paths, negative entries, reverse order and rebinding.
* Integer T# plus simultaneous shrink retries first for the length
  then for texel number. Separate stored-channel swap and forcing
  sampler cases retry and return to the original empty-reach key.
* Nonempty constant load after the final shared-memory barrier:
  shrink 12→11, alias and regrow. Compare fresh whole and both
  halves, 63 vs 64 groups, alias veto, ordered XOR keys, group
  binding and shared range slice. Null placeholder only; no device.
* Two process-switch tests and two release timing tests below.
  `spirv-val --target-env vulkan1.3 -` validated the exercised
  guard, image, whole and cut word streams via stdin.

## Verified

Windows x86_64 MSVC rustc 1.99.0, UTC−05, serial 1200 s limits.
`PSXRS_SPIRV_VAL=C:\VulkanSDK\1.3.268.0\Bin\spirv-val.exe`
(SPIRV-Tools v2023.5). Wrapper→Cargo PIDs, start/end host CPU
samples. All final gates exited 0.

```text
cargo test --locked -p gpu --lib compute_lane -- --nocapture
83536→88560 00:24:28–43 CPU 2→4% 30 passed
cargo test --locked -p gpu --lib compute_lane --release -- --nocapture
86784→81672 00:24:52–25:56 CPU 1→3% 30 passed
cargo test --locked -p gpu --lib dispatch_cost
77328→71488 00:26:06 CPU 2→0% 14 passed
PSXRS_LANE_REACH=1 cargo test --locked -p gpu --lib -- compute_lane_run::trace proof_observes_real_typed_lookups
90596→81300 00:26:13–14 CPU 0→2% 5 passed
cargo test --locked -p gpu
86844→76044 00:26:26–28:31 CPU 1→15% 8551 passed, 45 ignored (lib 900/3)
cargo fmt -p gpu --check
80744→88344 00:28:39–52 CPU 16→19% clean
cargo clippy --locked -p gpu --all-targets -- -D warnings
87728→71732 00:28:59–29:04 CPU 21→24% clean
cargo test --locked -p cli --test style
76856→6500 00:29:12–28 CPU 26→22% 2 passed
```

Development: 58096 failed to compile the test read log (`GuestAccess`
requires Sync); switched RefCell to Mutex. 88684/75636 passed 27/29
before final fixture additions. Format checks 69064/87356 requested
wraps, corrected; initial Clippy 76832 clean. No production errors.

### Switch evidence

Each child runs the renderer selector tests single-threaded with
`--nocapture`, excluding the parent and device tests. Test-only
thread-local counters at the filter, reset before the four selected
visits and again before standalone. Columns are scan / plan uses:

```text
value     debug PID  release PID  renderer  standalone
absent       89344        88088     4 / 0      1 / 0
0            85072        90884     4 / 0      1 / 0
invalid      73748        69304     4 / 0      1 / 0
1            88400        86372     0 / 4      1 / 0
```

Every witness retained one negative entry and the same pipeline
sequence: 14451391828660210630, 14760605801826871741 twice,
3955150835641646528. The combined fixture's cross-process
`DefaultHasher` fingerprint `1f3f9a845a4f8a95` covers attempted
variants, read logs, terminal keys, SPIR-V, images, words and
ordered ranges. 32 selections, 57 reached descriptor passes,
33 entries, reported map capacity 56. This is a same-toolchain
comparison, not a persistent key or a game usage distribution.

### Release CPU evidence

PID 86372. Eight alternating scan-first/cache-first pairs of
16384 calls per arm after warm-up. Black-box inputs and outputs;
test visit counters included. Median [min–max] of printed batch
means in ns. Lengths use actual module bindings reversed and varied
over eight byte sizes. Cold is separate repeated scan + box + drop
on an already compiled hot module, not compile time.

| Loads | IR / live | Held B | Cold | Scan | Cached |
|---:|---:|---:|---:|---:|---:|
| 0 | 6 / 1 | 0 | 10.05 | 19.28 [19.23–19.50] | 10.28 [10.27–10.28] |
| 1 | 12 / 2 | 8 | 80.82 | 62.79 [60.94–64.43] | 49.19 [49.15–49.23] |
| 4 | 28 / 3 | 16 | 93.73 | 67.33 [65.28–68.79] | 50.34 [50.23–50.80] |
| 32 | 168 / 3 | 16 | 172.49 | 141.87 [139.37–143.38] | 50.44 [50.01–56.40] |
| 128 | 648 / 3 | 16 | 404.42 | 366.45 [362.95–403.97] | 49.97 [49.85–50.08] |
| 8 table | 79 / 9 | 64 | 145.58 | 164.58 [163.03–168.33] | 99.87 [99.15–101.07] |

Including warm typed lookup and descriptors through the first
comparison, same map, stable direct V#s, raw shader vs selected
entry: one load 482.06 [477.37–487.47] vs 471.40 [464.58–475.80];
128 loads 1214.72 [1211.49–1225.15] vs 779.46 [773.57–796.26].
The small fixture saves only ~11 ns here. Cold cost and abandoned
plans can outweigh reuse. Result size 936 vs 920 B: +16 inline
even off or refused, plus 8 B per endpoint on enabled successes.
No heap elements for empty plans. Capacity is not allocated bytes.

Local stdout SHA-256 under `target/`:

```text
reach-debug.log 1b9a0985721010c06d048310460a0a463472a0aff41116d8f008e98770065f53
reach-release.log 754e25935d5acb65db6ef14514bc052daa3b92c887d9ce75e749da06003d788f
reach-port-gpu.log 1b7acc04e43ceab68ca0f097400e209025e1146c114553067e1faf7ce62d7be6
```

## Unproven

Studio must compile the macOS test target separately. No device,
game, script, package, P: or E: work. The CPU driver stops before
land/record: actual wave fallback, forced-wave bypass, second-half
driver failure, disk hits, live proof coverage and clock identities
on the combined host are unverified. No literal u32::MAX IR index
fixture (byte-count overflow tested), exhaustive fetched/alias
corpus or live target-dependent image orders. No unmodified-host
vs port-off performance baseline, allocator/rehash peaks, game
variant lifetimes, zero-use rates or instrumentation-off result.
No speed inference. After Studio, require separately granted
matched parity and complete setup/resolve/own accounting before
considering promotion.

## Slips

None.

## Questions

None.
