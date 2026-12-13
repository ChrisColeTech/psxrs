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
Short pulses span few frames. `py -` 70524/10792 (120 s, 0) checked
019–021 crops and bright core: resize game view to 500×281 grayscale,
centroid of pixels ≥249 in [80,305)×[0,145). At 020 fixed reticle
≈(250,106); glare A1 (159,54) vs B1 (187,68). A1 was farther off
both horizontally and vertically; even 023 (204,55) still high,
then rightward sweep reversed horizontal progress. No proof of exact
guest sampling or frames-ahead causality.

Propose a **separate** qualification: keep booth through 020, replace
021–028 sweep with `press RLeft~0.10 ; 0.6`, `shot across ; 3`,
`press RUp~0.12 ; 0.6`, `shot higher ; 3`, `press RLeft~0.10 ; 0.6`,
`shot center ; 5`, `shot check ; 3`. If still in glare stop before
walking; use reticle offset to recalibrate. On readable move prompt keep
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

## Flat spans — CPU checkpoint

`write_watch_many.rs` builds valid members with original index and page
ends, stable sorts on first page and records contiguous member spans.
Two pre-sized vectors replace pages, order, growing groups and one vector
per union. Sorting, allocation and grouping precede the pages lock;
drop follows unlock. Pre-sort layout sample and post-report samples
unchanged. Recheck disabled after locking. Same checked bounds, merge
gap, query order, destructive query/record lock and epoch per union.
No grouping across calls. Windows-only via `lift_protocol::guest_access`.

Same release command after change 65112→47024 then 73916→69860
(final layout placement and disabled recheck), exit 0. Median ns/draw
baseline `bb703aac` → final; synthetic, not game samples.

| Looks | Prep | Complete clean push | Complete OS watch |
|---:|---:|---:|---:|
|1|48→20|120→90|477→499|
|4|80→38|239→204|1019→948|
|12|227→75|636→504|3176→2759|
|20|413→142|1048→837|5318→4568|
|32|693→306|1772→1364|8509→7301|

Keep: 12/20 prep down 67/66%, clean push down 21/20%. Complete OS
varies (including slower singleton); not attributing OS deltas to
sorting alone. The remaining clean-push time includes locks, queries,
epochs, answer preparation and drop; it is not a measure of contention.
No dirty-stripe, frame-rate or live queue improvement established.

CPU gates, sequential, 600 s limits unless noted, all exit 0:

* `cargo test --locked -p cli --bin psxrs-build write_watch --quiet`
  67000→74332 44 then 73172→33020 45 passed. Differential 0–80
  members incl holes, ties, nesting; real duplicate epochs, overflow,
  failed query disables tracking, existing gaps, mapping and edge tests.
  Equivalence tests, no intended red behavior change.
* `cargo clippy --locked -p cli --all-targets -- -D warnings` 69104→72008.
* `cargo test --locked -p cli --test style --quiet` 61888→73192, 2 pass.
* `cargo fmt -p cli --check` 67308 (120 s), `git diff --check` clean.

## 22:00 — real Windows lift comparison plan

Lead ledger W-FL60-WATCH, AGENTS, docs/04 and FLWIN-BASE E0. Clean
`git switch --detach bb703aac`, `cargo build --release -p cli --locked`
73448→74628, copy release CLI to `target/fl60-watch-A.exe`, restore
`git switch wave-fl60-watch` (`daf50f3d`), same build 71184→53912,
copy to `target/fl60-watch-B.exe`. Both exit 0, 1800 s. SHA256 A/B
and existing warm package image:

    CC6C5DC0BC8219D3DFF8BFE467E78CFE819E84ABEC9DE7C682DA98FEEBB633D4
    17E11517CFEED743D592E6906171FF1B839A88C3C5C0B9FFF80FB73F217B55EC
    F3BB72D892BA70E38F847D5122D24C1A48B864B998FA646F427659750889C560

Freeze proposed `fl60-watch` through 020 then left/up/left and dwell;
test prefix, walk and neon holds and selector. Relink matching host
before each grant, check hashes. Strict supervisor, bytecode off, no
discovery, overrides or heavy overlap. `py scripts/play.py fl60-watch
@base --bus <bus> --seconds 720 --label watch-<arm>` with `@base` =
`--source target/packages/fl60/FirstLight_data --exe
target/packages/fl60/FirstLight.exe`. 810 s outer each. 02 check-a,
check-b then 04 a1,b1,a2,b2 only after both visually qualify. Review
prompt, translation, releases, closure and driver state after each.
No advances on missed 02. Match walk and neon separately; seconds 2–11,
no mid-hold captures; retain all stalls and check workload and caches.

`py -m unittest discover -s scripts -p test_play_fl60.py` 51072 red
missing route and selector; `-p test_play_*.py` 71932→34740 130 passed,
60 s. Prefix, exact aim and dwell, final eight steps and capture exclusion
checked. Review 025/026 prompt, 027/028 walk and Circle, 029/030 neon.
