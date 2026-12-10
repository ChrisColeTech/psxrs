# W3c — no shader or pipeline compile hitches in play

Wave W3c of `docs/16-MACOS-M7-DIAGNOSIS.md` §7 (lane C), §6.4's design. Branch `w3c` from
`macos` `ebd65d5d`, worktree `/Users/chris/Projects/psxrs-w3c`. Owns `crates/gpu` program and
pipeline creation and caching; not the command stream (W3), not the translation itself (W1c),
not image binding (W1).

## 1. What is measured today (docs/16 §2.1, P5)

- Cold `fl1`: 850 graphics pipelines in 70.8 s (83 ms each, MoltenVK compiling MSL on the
  recorder thread, in the frame); 1,826 modules translated in 9.3 s; the longest frame 32.3 s.
- Warm `fl2`/`fl3`: pipelines 7-9 ms each (5.8-7.8 s), **modules still 12.7-13.3 s**: psxrs's
  own GCN→SPIR-V translation is not kept across runs. 10 frames over 1 s.
- Second Son `ss1`: a 2.2 s first run of `ce1675e0` and a 34% sample in one in-frame
  `vkCreateComputePipelines` of a 114 k-word wave module.
- Found reading the code: wave-model pipelines (`platform/compute_objects.rs`) are made with a
  **null** `VkPipelineCache`, so the kept cache never helps them.

## 2. Plan

1. **A persistent store of translations** (`services/module_store.rs`, record format in
   `formats/cache_record.rs`). One file per entry under the title's host data folder:
   `<package root>/cache/modules-<version>/<key>.bin`, beside the existing
   `cache/pipelines.bin`. Never in a dump: a folder source's root is its `.host` sibling.
   - **Key** = SHA-256 over a kind tag and the whole compile input. A gfx7 draw module is
     compiled from its `module_key::Key` alone (`Key::binary`); the store key hashes that
     `ShaderBinary`'s `Debug` text, which names every field, so a field added later is in the
     key without anyone remembering to add it (the shared `user_reads` note is reset first: it
     is a note about a compile, not an input). A wave module's key is the dispatch's in-memory
     key (code, group size, `COMPUTE_PGM_RSRC2`) and its second compile's numbers and shapes,
     as the whole binary minus the user data, which the in-memory cache already treats as a
     run-time value.
   - **Translator version** = SHA-256 of the source of `crates/shader` (every file under
     `src`, its `Cargo.toml`), the workspace `Cargo.lock`, and the `crates/gpu` files that
     turn a compile into a record (`build.rs`, worked out at build time). Any change to the
     translator changes the folder name and the version in every record; nothing is bumped by
     hand, so stale code can't be served. Folders of other versions are removed when the store
     opens.
   - **Record**: magic `PSXRSMC1`, format, version (32 bytes), key (32), payload length,
     payload SHA-256 (32), payload. A record whose magic, format, version, key, length or hash
     doesn't match is **rejected and rebuilt** (the new record replaces it). Files are written
     to a temporary name and renamed, so a reader never sees half a record.
   - **Single flight**: `services/single_flight.rs` keeps one build per key; a second asker
     waits for the first's result instead of building again (store and pipelines share it).
2. **Codecs** for what is kept: a gfx7 draw `Module` (its `ResourcePlan`, GDS binding, colour
   export, SPIR-V, input locations: `formats/module_codec.rs`) and a `WaveModule`
   (`formats/wave_codec.rs`). Every struct is destructured whole (no `..`), so a field W1c adds
   doesn't compile until the codec names it.
3. **The `VkPipelineCache`** (`platform/pipeline_cache.rs`, already saved and loaded per title)
   is now also given to wave-model compute pipelines.
4. **Pipelines off the command thread** (`platform/render/pipeline_bank.rs`, a worker pool in
   `services/worker_pool.rs`):
   - The command thread **asks for a draw's pipeline when it queues the draw**
     (`Recorder::queue`), up to 640 draws before the recorder reaches it; the pool builds it.
   - The recorder takes the built pipeline. **D3 (docs/16 §6.4, third point): a draw whose
     pipeline isn't ready waits for it — a short wait for one already being built; one not yet
     started is built on the recorder at once.** A draw is never skipped or drawn with another
     pipeline: correct pictures first.
   - Each new pipeline's key is kept in the store (its SPIR-V by content hash), with the order
     it was first seen.
5. **At boot** (`Host::create`): the store is read in on a thread; every pipeline key an earlier
   run kept is built on the pool in first-seen order, and every wave pipeline (module and
   binding kinds) likewise; a dispatch takes its preloaded pipeline (`platform/wave_bank.rs`).
   Work asked for by a draw goes before boot work.

## 3. Files

As landed (the plan's names moved where the test crates could reach them):

| File | What |
|---|---|
| `crates/gpu/build.rs`, `src/constants/cache.rs` | the translator version; the store's words |
| `src/model/cache_record.rs`, `model/words.rs` | records and the word codec (pure) |
| `src/formats/module_codec.rs`, `resource_codec.rs`, `resource_parts.rs`, `resource_built.rs` | draw and wave module codecs |
| `src/services/platform/render/pipeline_codec.rs` (+ `_key`, `_raster`) | pipeline keys |
| `src/services/module_store.rs` (+ `_records`), `single_flight.rs`, `worker_pool.rs` | the store, single flight, the pool |
| `src/services/renderer/modules_compile.rs`, `compute_wave_store.rs` | translations through the store |
| `src/services/platform/render/pipeline_bank.rs`, `platform/wave_bank.rs` | pipelines built ahead and at boot |
| `src/services/renderer/device.rs` | the store and banks made, boot preload, the cache saved while made |
| `src/services/platform/pipeline_cache_load.rs`, `context_memory.rs` | the cache file loaded on a thread |
| `src/services/phases.rs` | translation timed; work done in the frame counted and logged |

The store opens beside the title's `cache/pipelines.bin` (`HostOptions::pipeline_cache`), so
`crates/build` did not change.

## 4. Gate (docs/16 §7, W3c)

- Unit tests: hit and miss; a key change (and a version change) misses; a corrupt or truncated
  record is rejected and rebuilt; concurrent askers build once.
- `secondson-load` (or `firstlight-walk`), one cold and one warm run, one at a time under the
  shared grant. **Warm: program translation < 0.5 s in total and no frame over 100 ms after the
  first scene's load (`frames.csv`)**; the cold run's numbers given too; captures the same as
  `macos`.
- **Restated by the lead (2026-12-10)**: Second Son's tutorial runs at ~5 fps (frames of
  ~180 ms, steady cost W3 and W4 own), so "no frame over 100 ms" can't be W3c's. For a warm
  `secondson-load`: (1) translation < 0.5 s in total; (2) **zero** modules or pipelines made in
  the frame after the first scene's load, shown by a counter or log line; (3) no frame after
  that load over 2x the run's steady median. Cold against warm for each.
- **Pictures** (lead, 2026-12-10): no `macos` capture of the tutorial is on the machine. A cold
  run translates every module afresh, as `macos` does, so the cold capture against the warm one
  (every module from the store, every pipeline from the cache and the boot preload) is what
  shows the store serves identical code.

## 5. Results

Runs: `secondson-load` (460 s), release `psxrs-build`, MoltenVK, one at a time. Run folders
under `build/play/` of the worktree. NFS13 was not checked by the launcher.

| | cold `w3c-cold3` (07:08) | warm `w3c-warm2` (07:24) |
|---|---|---|
| build | `c8726f1b` | `ff9905d8` |
| boot | store empty; no `pipelines.bin` | 875 modules read, 321 pipelines and 89 wave pipelines queued in 216 ms; 33.4 MB cache loaded in 56 ms |
| first scene's load (end of the cinematic) | 793 ms frame ending 258.5 s | 376 ms frame ending 256.8 s |
| **1. translation**, whole run | 875 modules in **505 ms** | **0** modules (0 ms) |
| frames.csv `programs` column, whole run | 11.57 s | 11.20 s |
| **2. made in the frame** after the load | 269 (223 modules, wave pipelines) | **0** (0 in the whole run) |
| **3. after the load**: steady median, frames over 2x, longest | 182.9 ms, **2** (400, 391 ms), 400 ms | 182.7 ms, **0**, 291 ms |
| frames over 100 ms after the load | 1,037 of 1,039 | 1,052 of 1,054 |

- Gate (restated): **met** by the warm run on all three.
- (2) is shown by `phases::in_frame`: every module translated (always on the command thread),
  pipeline created at its draw and wave pipeline created at its dispatch prints `in the
  frame: <what> at unix ms <t>, <ms>`, stamped like `frames.csv`; the warm run printed none.
  The `modules` and `pipelines` columns after the load are 0 as well.
- **The "programs" column is not translation.** It times `stages::load` for every draw:
  reading the program, hashing, the module lookup. Translation itself, now timed alone
  (`phases::translated`), is 0.5 s cold. docs/16's "12.7-13.3 s of translation a warm run"
  was this column, and it stays about 11 s warm. That is per-draw load cost (about 4 ms a
  frame in the tutorial), W3's, not a compile.
- The tutorial's frames are ~183 ms (about 57 ms batch waits and 30 ms reads a frame). That
  steady cost belongs to W3 and W4, and is why "no frame over 100 ms" was restated.
- Cold, 5 s of the first 60 s go to pipelines built on workers. All 321 graphics pipelines
  but one were built ahead (`320 built on workers, 1 built at the draw`). The wave pipelines
  (89) are built at the dispatch, cold.

Found on the way (fixed):

- **The `VkPipelineCache` was never saved on the Mac.** A test run's `quit` ends the process
  while the window closes, before `close_window` saves, and no `pipelines.bin` existed on the
  machine. It is now saved every 5 s while new pipelines are made (`renderer/device.rs`).
- **Loading the saved file held host creation past 20 s** (the first warm try stopped with "no
  graphics line"). It is now loaded on a thread and swapped in under a write lock
  (`pipeline_cache_load.rs`), with the pipelines made meanwhile merged into it. With the new
  merge direction the load takes 56 ms, so the old path's merge of the loaded cache into the
  empty one was the slow step.
- **Preloaded keys compared their SPIR-V word by word** on every lookup: a key read back from
  the store holds its own copy, where a draw's shares its module's words. The warm run's
  pipelines column was 2.7 ms a frame against 0.96 ms cold. The first asker's key is now held
  (`Flight::adopt`, `65b659b3`).

Confirm run `w3c-warm3` (07:37, build `65b659b3`, after W1's FirstLight runs):

- Steady cost from 300 s on: pipelines 1.37 ms a frame (warm2 2.73, cold3 0.96), programs
  4.01 ms. Gate (3) met: median 184.5 ms after the load at 257.8 s, 0 frames over 2x, the
  longest 295 ms.
- Gate (2): **4 modules translated in the frame after the load**, 0.0-0.2 ms each (8 in the run,
  257-259 s). They were programs no earlier run had met: the store grew from 785 to 793 draw
  modules. A store can't hold what was never seen, and they are now kept. warm2 had none.
- **The 33.4 MB cache file took 48.4 s to load** this time (warm2: 56 ms, the same file
  and the same code path). The load runs on its own thread, so the window and the frames
  didn't wait. The boot preload did wait: the wave pipelines are queued after the load, so 24
  were made at their dispatch between 10 and 50 s, during the crawl, before the first scene.
  The likeliest cause is that MoltenVK compiles every kept library as the cache is made, and
  macOS's own shader cache was warm for warm2 (straight after cold3) but evicted for warm3 by
  W1's First Light runs in between. **Unproven.**

Pictures: no `macos` capture of the tutorial exists, so cold is compared with warm (see §4).
`001-tutorial.png`, cold3 against warm2: 5.45% of pixels differ, 0.31% by more than 8, and the
two look the same (cold3 against warm3: 43%, 3.5% by more than 8). As a control, two cold runs (`w3c-cold` against `w3c-cold3`) differ in
43% of pixels (3.5% by more than 8): the tutorial animates, so the difference is the moment of
the capture, not the code the store serves.

Both runs end `failed` on 32 `mutex unlock refused 80020001` lines, the guest's G44
(`RUNTIME-LANE.md`), present in every run of this route here.
