# W-FL60-REACH-AUDIT — Windows X9, First Light, lift

Plan (`wave-fl60-reach-audit`, base `015d7376`): this findings report is the sole file.
Compare `560c9116` with `8e449a61`, trace the shader reach oracle through dynamic dispatch,
inspect tests and timing claims, and independently check the transplant against `09a3b0a7`.
Rank correctness, applicability and integration risks separately with falsifiers and gates.
Read-only CPU evidence; no build, test execution or live work.

## Built

**Keep the experiment opt-in. Port the cached value and filter into the lead's existing
lookup, not the isolated lookup itself.** No changed length result found by inspection
for the same selected module and binding list. The source tests establish considerably
less than renderer parity. Two concrete integration hazards are a different specialization
key and a tuple consumer compiled only on macOS. No combined implementation was supplied.

Dec 14 2026. I = `8e449a61` (code `6d6d5273`, report `FL60-LANE-REACH`), B =
`560c9116`, L = `09a3b0a7` (cost-only lead port from `015d7376`). R =
`crates/gpu/src/services/renderer`, P = sibling `platform`, S = `crates/shader/src`.
Rust suffixes omitted. Rankings below are review priorities, not observed failures.

### Correctness — isolated change

1. **A stale length could remove an essential bounds check.** S/model/dispatch_store_formats:
   44–67 scans IR `BufferWord` values whose index is a literal `Constant` and whose buffer
   has a matching resource. Per binding it takes max of saturating index+1 and sorts.
   No user memory is consulted. S/backend/spirv/draw_lengths:50–105 removes the branch
   only for a literal strictly below `buffer_dwords`; otherwise the out-of-range arm
   returns zero. Even index `u32::MAX` cannot pass the strict comparison. I R/compute_lane:
   56–74 boxes just those endpoints after successful compilation. R/compute_lane/reach:
   15–33 still computes `min(end, saturating_u32(bytes / 4))` from the **first current**
   match, skips absent bindings and keeps present zero. Same order as B; no stale cap
   found. **Gate:** compare exact ordered lengths, `Again` sequence and final guarded
   SPIR-V against fresh scan for grow/shrink/regrow, including the last complete dword,
   partial tail, zero, maximum index and a nonconstant access. Any first mismatch rejects.
2. **Dynamic descriptor semantics can be missed by raw-byte fixtures.** S/model/
   dispatch_bindings::buffer_memory reads words 0–2, multiplies records by max(stride,1)
   in u64 and rounds up to four bytes for stride >1; e.g. 246 structured bytes become
   248, not 61 dwords. Fetched ranges are added separately. I R/compute_lane_run:57–109
   preserves formats → image tables → store formats → buffer memory → lengths on every
   reached attempt. No plan substitutes for those reads. Duplicate first-match parity
   in the helper does **not** authorize duplicate bindings: S/model/dispatch_memory::bound
   rejects missing and duplicate memory in the later lane path. **Gate:** change stride,
   record count and table address independently on a warm entry; compare complete read
   order, first failure, bound ranges and `lane_inputs` errors, not just the cap.
3. **Wrong module or retry can supply a plausible plan.** I binds module, key and slice
   together in one successful map value. `Some([])` means known empty; `None` rescans.
   The loop reselects the entry on each `Again`; only `Ran` updates `last`. The separate
   `reach` argument of `run_with_reach` does not enforce module identity by type, though
   its current caller passes the same entry. The equal-number fixture compiles independent
   binaries directly; it does not pass two colliding entries through one lookup.
   **Gate:** alternate two specializations and two code numbers through the actual lookup,
   checking each selected slice against that module's own scan, including empty after
   nonempty and cache growth. Compare second-stage texel/order/degamma retries too.
4. **Refusal may be hidden by a warm success.** Compile errors precede cache construction;
   a successful planning compile can still fail at descriptors. I keeps unassumed retry,
   bounded `0..=COMPILES`, `Lane::Refused` versus propagated `Error`, and the wave then
   checked fallback (R/compute_state::dispatch). Tests cover a gfx10 compile refusal
   and missing data, not that state machine. **Gate:** valid → truncated/invalid twice
   → valid and changing descriptors through retry exhaustion. Require equal attempt
   order, reason, last successful variant, fallback and no recording on refusal.
5. **Cuts are under-tested, not visibly changed.** I computes one plan for the whole
   module, after dumping cuts; R/compute_lane_cut still selects at ≥64 groups with
   group memory, cut enabled and no overlapping stored range (including padding).
   The shared-memory fixture has no constant buffer loads. Matching halves there says
   nothing about a nonempty reach, the alias veto or actual selection. **Gate:** use a
   cuttable constant-load case, shrink a source, compare 63/64 groups and overlapping
   versus disjoint bindings. Require matching whole/half words, XOR keys, bindings and
   order; second-half failure after first success must stay fatal, never replay as wave.

### Timing and applicability

1. **The measured region is broader than the removable scan.** `2c5cbf0a:docs/waves/
   FL60-ROUTE.md`, nvme-13, gives 2,549,692,800 ns / 916,151 lengths visits, not
   918,737 distinct module uses. From `Step::Lengths` to `Inputs` or probe drop lie
   filtering, comparison, possible retry construction and dispatch setup. I moves plan
   construction into the miss inside R/compute's outer `Part::Setup`, outside resolve.
   A local timer can fall with no net reduction. **Gate:** separate plan construction,
   scan and current filtering, count retries/early returns; reconcile setup, resolve,
   residual and direct own at identical completed-submit cuts. Don't double-charge
   nested probes. Check instrumentation-off perturbation.
2. **Fixture shapes may not represent hot entries.** I timing:14–65 cycles eight
   prebuilt lists with an unrelated binding followed by at most two reached bindings
   reversed. 32 and 128 loads have identical 16 B plans. The scan walks all IR values
   and searches resources/maxima; the filter still searches live bindings per endpoint.
   Many distinct bindings, mostly dynamic indices or sparse constants can change the
   balance. **Gate:** histogram IR values, eligible loads, distinct endpoints, live
   bindings and visits per full variant; replay representative mixes including empty,
   many-binding and refused attempts. A program hash or pipeline hit is not a plan hit.
3. **Preparation may never amortize.** Enabled misses eagerly scan even successful
   plans discarded before lengths. Printed medians imply the following arithmetic,
   not measured break-even on the game. `cold` is repeated scan + box + drop on a hot
   compiled module. Visits = ceiling(cold / difference), ignoring all other costs.

   | Loads | Scan − cached ns | Cold ns | Visits |
   |---:|---:|---:|---:|
   | 0 | 7.35 | 10.39 | 2 |
   | 1 | 15.15 | 90.11 | 6 |
   | 4 | 18.81 | 94.31 | 6 |
   | 32 | 98.64 | 170.22 | 2 |
   | 128 | 326.62 | 402.42 | 2 |

   **Gate:** count zero/one-use successes, plans versus bound variants, misses and
   lifetime visits to lengths including retries. Charge preparation once per success.
   If dominated by abandoned plans, evaluate lazy first-use only after measuring it.
4. **Off is semantic scan, not zero overhead.** I reports value and Result each
   920→936 B on Windows (one +16 B, not two); the map stores a Result even for errors.
   Enabled payload 8 B per distinct endpoint per successful variant, empty slice no
   heap elements. No eviction evident in `LaneState.modules`. Map capacity, alignment,
   rehash peaks, allocator slack, temporary scan and result vectors are extra. The
   owned scan can reuse allocation in ways a borrowed slice cannot. `OnceLock` reads
   the switch on first miss, and even off uses the larger value and optional path.
   **Gate:** compare unmodified L vs port-off vs on, actual bucket layout/capacity,
   peak and retained bytes, allocation counts, lookup cost and cold/warm totals.
   Reject an unacceptable off-path regression independently of enabled results.
5. **No gameplay or route inference.** Eight alternating pairs of 16,384 black-box
   calls per arm after warm-up time the helper, including result drop, not descriptors,
   module lookup, compilation or device work. Reported 363.79→37.17 ns is the 128-load
   fixture only. nvme-13 was isolated, mixed startup through rack veto, no matched
   interior hold; 18–21 alone include ~0.946 s lengths, ~0.195 s unattributed by key
   in spill. Named `5b1e2375` has 245.24 ms lengths against 1,713.58 ms lane inputs
   and 918.16 ms buffer memory. **Gate:** repeat release distributions on the port;
   separately granted bus 02 parity and representative matched workload before any
   promotion. Only a separately granted bus 04 interleaved A/B/A/B with matched
   controllable segments, load, cache state and coverage can support a speed claim.

### Lead transplant — apply to L, not by replacing files

1. **Direct T# regression is the main blocker to a wholesale transplant.** B/I use
   `(Key, LaneFor)`; L R/compute_lane:24–65 uses `(Key, LaneFor, Vec<Option<u32>>)`.
   `Key` is code number, workgroup size and resources. L discovers direct spans on
   planning (including `dispatch_reads` fallback on failure), then for `tables: Some`
   including `unassumed`, reads current word 3 masked by `0xf << 28` from each complete
   4/8-word span in fixed order. Missing span data is distinct from zero; unresolved
   paths fail closed. Table types remain in `LaneFor`, addresses rebind. Preserve the
   full `Numbered` hash even when types is empty; never key reach by pipeline ID or
   `last`. **Gate:** same L scan/off/on shape, key, descriptor, words and refusal for
   S0/S4/short/table 9→8→9 and reverse, address-only changes, truncation, type 14,
   failed 2D plan and unresolved discovery. Combine changing T# and changing V# length
   in one fixture; independent single-axis tests are insufficient.
2. **Merge at the value boundary.** L `Module` is the success tuple, `Compiled` already
   means `Result<Module,String>`, `Lookup` borrows it. Extend the success value only.
   Retain `or_insert_with_key`, plan extraction for `direct_images` even on Err,
   `trace::selected` on hits and misses and the real `lane.module` call. I's direct
   `.entry` fixture bypasses discovery; starting `unassumed` with no paths in L would
   fail. **Gate:** drive the production selector from default planning and inspect
   `direct`, successful and failed entries, `last`, and per-entry scan equality. Same
   cache cardinality and results as L, including recovery after negative entries.
3. **Keep L's descriptor and diagnostic seams.** Thread the selected slice into
   R/compute_lane_run::descriptors:56–83 at line 72 only for length computation.
   Preserve its read callback, probe boundaries, `Again` and errors, second comparison,
   `land_reached`, `before` and `trace::pipelines`. Keep the outer bank proof, lookup
   reset, refusal and recorded hooks. L `compute_lane_trace` tracks terminal variant,
   not every plan; bounded rows can drop or truncate. **Gate:** run dispatch_cost and
   lane-proof tests, compare exact observed keys/outcomes, no dropped/truncated evidence,
   and validate timing identities and coverage. Count reach usage separately; a local
   pipeline hit doesn't prove cached lengths.
4. **Build/test collisions include a Windows blind spot.** L R/compute_lane:200
   already declares `tests` via `tests/compute_lane.rs`; I adds a second `mod tests`
   under `compute_lane/tests`. Keep both under distinct names/paths, adjust fixtures,
   tuple patterns and helper signatures. L CPU `tests/compute_lane:110` destructures
   the lookup; **macOS-only `tests/compute_lane_device:103` destructures the map value
   directly**. Windows all-targets doesn't compile that branch. L lane/for/run files
   are 200/200/199 lines; split by concern before adding wrappers. **Gate:** focused
   reach debug/release, existing typed selector/checks with spirv-val, full GPU crate
   CPU suite, fmt, all-target Clippy with warnings denied and CLI style; macOS test
   target compilation separately. Keep device execution under its own grant.
5. **A false on/off comparison can pass.** I tests inject booleans; none proves
   `PSXRS_LANE_REACH=1` reaches the renderer. L P/lane_entry compiles per pass and
   calls standalone `run_lane`; preserve its scan-only behavior and re-exports. Forced
   wave bypasses lane. `scripts/play_lift.py:25–40` rejects ambient PSXRS variables.
   **Gate:** separate processes for unset, 0, invalid and exact 1, verify effective
   launch environment via permitted scenario/extra settings and positive renderer
   plan-use counts only in the last. Check no plan for failed builds, standalone
   or bypass, no changed disk keys. Don't toggle a process-wide OnceLock in one test.

## Tests

No tests run by this audit. Reviewed all six source tests. Sorted maxima and boundary
cases independently specify expected outputs; scan-vs-cache alone shares the filter.
The shrink test manually updates `wanted.lengths` with a separate mutable user vector,
not the production retry loop. It starts `default().unassumed()` (`tables=Some([])`):
the report's “four entries including planning” is imprecise. They are initial **unassumed**
plus caps 3, 2, 0; no `tables=None` plan. Counting words resembling opcode 250 is not
an instruction walk or proof of returned zero. Parse SPIR-V instruction boundaries and
validate the relevant load/control flow. Table read order, refusal and empty-cut coverage
are useful but partial as above. The timing test asserts equality, not a performance bound.

I reports six focused debug and release passes, 7,876 full passes / 45 ignored and clean
final format, Clippy and style. L `FL60-COST-PORT` reports 14 focused passes, full CPU
suite including library 889 passed / 3 ignored, fmt, style and Clippy. Neither tested
the combined tree. No pre-change failure claimed.

## Verified

`git status -sb`, `git show -s --oneline HEAD`: clean `wave-fl60-reach-audit` at
`015d7376` before plan. Read AGENTS, delegation protocol, `f32089b8:docs/05-LEDGER.md`
allocation, `git show --stat --oneline 560c9116..8e449a61` (six Rust files plus report),
`git show 6d6d5273`, pinned files and reports above. In-memory `py -B -` with
`PYTHONDONTWRITEBYTECODE=1` over `git show` blobs, exit 0: recomputed timing arithmetic,
compared SHA-256 across B/I/base/L. Identical prefixes: `dispatch_store_formats` da49369a,
`dispatch_bindings` 66168f16, `dispatch_module` 1228e7a0, `draw_lengths` 49120fcd,
`compute_lane_cut` 8a72ce3b, shader lane/cut fixtures a6b6d9b7/bacb4370. L's lane lookup
and run differ from I; the cost port did not add reach. Historical results are documentary.

## Unproven

Combined build, production selection parity, retained footprint and representative net
cost. First gate: typed selector × changing V# through L's real descriptors, then both
host compile checks. No live, device, dump, package or raw benchmark access.

## Slips

None.

## Questions

None.
