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

| File | What |
|---|---|
| `crates/gpu/build.rs` | the translator version |
| `src/formats/cache_record.rs`, `word_codec.rs`, `module_codec.rs`, `wave_codec.rs`, `pipeline_codec.rs` | records and codecs (pure) |
| `src/services/module_store.rs`, `single_flight.rs`, `worker_pool.rs` | the store, single flight, the pool |
| `src/services/renderer/modules.rs`, `compute_wave.rs` | translations through the store |
| `src/services/platform/render/pipeline_bank.rs`, `platform/wave_bank.rs` | pipelines built ahead and at boot |
| `src/services/host.rs`, `crates/build/src/cli/play/run.rs` | the cache folder is named per title |

## 4. Gate (docs/16 §7, W3c)

- Unit tests: hit and miss; a key change (and a version change) misses; a corrupt or truncated
  record is rejected and rebuilt; concurrent askers build once.
- `secondson-load` (or `firstlight-walk`), one cold and one warm run, one at a time under the
  shared grant. **Warm: program translation < 0.5 s in total and no frame over 100 ms after the
  first scene's load (`frames.csv`)**; the cold run's numbers given too; captures the same as
  `macos`.

## 5. Results

(filled in as the work lands)
