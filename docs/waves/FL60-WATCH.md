# W-FL60-WATCH — Windows lift, CPU only

21:52 Windows, `wave-fl60-watch` from `28c98ed4`. Read AGENTS, protocol,
architecture, plan/study, 09 §6.2, 11 S7c and FLWIN-BASE. No launch,
package, dump, shared GPU or ledger changes.

1. Revisit existing 04 A1/B1 inputs and views, including prompt timing
   vs translation; propose a recalibrated future prefix. No FPS inference.
2. Trace draw looks into Windows tracker, distinguish grouping and
   allocations, mutex scope, page queries and other waits. Benchmark old
   vs flat sorted member spans on bounded CPU workloads in release mode;
   keep only if useful. Do not infer a frame gain from isolated timings.
3. Preserve original indices and ties, duplicates, layout sample points,
   per-report epochs and destructive query/record atomicity, failure
   handling and bounds. Differential grouping and real Windows watch
   tests, targeted CLI tests, fmt and Clippy. One heavy command at a time.

## Existing Windows lift evidence (no replay)

`build/play/20261212-{213207-fl60-booth-a1,214001-fl60-booth-b1}`:
`py -` 72444/18060, bytecode off, 120 s bounds, exits 0. Compared
010,012–034 game views, `game/run.log` and `player.out.txt`.
Both start on the flashlight instruction. B1 starts leaving glare at
021 (319.85 front), officer visible 022, left-stick prompt 023–030,
walk 361.63–373.60, Circle prompt 031–032, neon 384.86–396.86 to
green canoe rack 033–034. A1 stayed in glare through 034 despite
LUp 362.96–374.94 and Circle+LUp 386.22–398.20. The dropped window
events at 393.6+ are too late to explain the divergence. Exclude A1.

Same script is not the same sampled camera path: through first across
the logged left holds total 0.55 s A1 vs 0.58 B1, up 0.28 vs 0.29.
Short pulses span few frames; the reticle is left of glare in A1 by
020. No proof of exact guest sampling or frames-ahead causality.
Propose a **separate** qualification: keep booth through 020, replace
021–028 sweep with `press RLeft~0.10 ; 0.6`, `shot across ; 5`,
`shot check ; 3`. If still in glare, stop that attempt before walking;
use its reticle offset to recalibrate. On readable move prompt keep
`shot instruction ; 6`, `shot settled`, then existing final six steps.
Gate both modes on same officer/booth and readable prompt before walking;
require translated view and Circle before neon. Freeze that exact prefix
for a later series, no adaptive sweeps during timing. If secondary
diverges keep a separately matched primary only.

## Cost boundary and baseline

`renderer/binds.rs::first_pass` times `draw_looks::look_once` including
descriptor work, not just `look_batch.rs::batch` → `watch_many`.
B1 renderer group with 187 presents: 585552 looks / 5382 ms (9.19 µs
per first pass); 1573 ms bind waits and 1181 ms batch waits are separate
overlapping totals. Detailed watch timers disabled. Windows default
`Tracker::query` uses `Push::report` (hot/count locks, clean stripe
summary, stripe locks/protection on misses), not an OS query per union.
B1 late cumulative log: 131.8M reports, 322.69M clean stripe passes,
1.80M protection calls. `NtGetWriteWatch` is fallback. No independent
pages mutex contention time in these logs.

`PSXRS_LIFT_BENCH=1 cargo test --locked --release -p cli --bin
psxrs-build batch_cost_when_enabled -- --nocapture` 48416→72224,
600 s, exit 0. Median of seven, 64 synthetic shuffled draws, repeated
small bindings, separate textures, same-page and nearby streams; prep
includes page conversion and grouping, complete batches include queries,
recording and stamps. Clean push models already clean stripes only;
OS backend uses real watched pages. No lock contention, no guest.
At 12/20 looks prep 227/413 ns vs 636/1048 ns complete clean push:
worth testing removal of per-union allocation under the pages mutex.
