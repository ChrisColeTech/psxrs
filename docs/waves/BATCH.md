# W-BATCH - cached programs and pipelines, batched PS4 draws (2026-12-01, branch `wave-batch`, base `b821eb6`)

Neptunia's frames are slow, and every PS4 draw compiles its programs, makes its pipeline, and is
submitted and waited for alone. This wave caches and batches that work. It changes the host only
(no relink), and runs no title.

## Plan (written before the code)

1. **Small fixes.** The draw stream's `IndirectBuffer` uses the constant stream's checks. The
   references that run chains (rps5e, AnyPS5) are for the PS5, so a chain stops by name here.
   `DRAW_LOG_ENV` is read once for both consoles, which still log every draw.
2. **Programs** (`renderer/programs.rs`). Each use reads the program and fetch shader from guest
   memory and compares **every byte** with the kept copy. A hash only finds an entry; it never
   decides that two are equal. Modules are kept by compile input.
3. **Pipelines** (`platform/render/`), kept with their layouts. The scissor and blend constants
   become dynamic state. **The viewport stays in the pipeline.** Its key has the exact bits of
   all six values, so `pipeline.rs` passes every depth range on unchanged, including a PS5 one
   below 0 (A6's `VK_EXT_depth_range_unrestricted`). Depth clamping, clipping and the clip range
   come from the key or are the same for every pipeline. If one starts to vary, it joins the
   key. No new device features, no Vulkan pipeline cache and no file.
4. **Batching** (`platform/render/batch.rs`), on top of A6's `842f1ca`, `d31d01e` and `b309290`.
   They are in this branch from main's `079224e`, a fast-forward made before its first commit.
5. **Measurements** of each step: the same synthetic scene on a scratch copy of the base and on
   the new code, interleaved, with the load. No title frame rate is predicted from them.

**Complete keys, by construction:** a module is compiled, and a pipeline made, **from its key
alone**. An input missing from the key can't reach the result, so it can't be left out silently.

What would disprove the approach: a cached or batched picture that differs from the old path's,
or a title that raises so many fences that each batch holds about one draw.

## Results

**Step 1.**
- **Indirect buffers:** `tests/executor_indirect.rs` fails on a scratch copy of `b821eb6`. The
  chained buffer ran as a normal one there. An empty buffer at an unmapped address stopped
  there and now reads nothing, as in the constant stream. The shared check also stops a packet
  whose body isn't exactly three words, and an address that isn't a multiple of 4.
- **`DRAW_LOG_ENV`:** asking takes 199 to 211 ns and reading once takes 0.63 ns (200,000 calls,
  5 rounds, 95 and 125 variables; load 6 to 7%, but 8 of another agent's compiler processes were
  open). That is about 0.06 ms for 300 draws, so it's **not a real speedup**.
- **Gate:** fmt exit 0 with no output, clippy exit 0, `cargo test --workspace` exit 0 (1,173
  passed). A comment was reworded after the tests ran, and fmt and clippy passed again. No
  device test ran for this step.

## What a PS4 module depends on (read from `crates/shader`)

| Input | Used for |
|---|---|
| code bytes, stage | everything (the generation is always gfx7) |
| number of user-data words | where the hardware's own SGPRs start, and descriptor checks |
| top 4 bits of each user-data word | the image type in a T# held in user data. They are kept for every word, so T#s that no live instruction uses are covered too |
| T# tables: location, number of words, top 4 bits of each | the same, for T#s behind pointers |
| `SPI_PS_INPUT_ENA` | a pixel program's first VGPRs |
| the fetch shader's attributes, every field | the vertex inputs |
| whether the device keeps special floats | an execution mode |
| `assume_2d_images` | the first of the two compiles |

gfx7 translation doesn't use the other fields of `ShaderRegisters`. They keep their defaults, as
now. The plan's copies of descriptor words would be stale in a kept module, so it doesn't keep
them; each draw reads its descriptors itself. Relinking also depends on the descriptor set and on
the route of each input that the module declares.

## Flush rules

**A batch is one open command buffer.** A flush submits it, waits for its fence, and only then
releases or reuses what its draws used. Nothing is in flight while the CPU records, and **no batch
outlives the submit call that opened it.** That call holds the renderer and presenter locks until
its last flush.

| Case | Handling |
|---|---|
| End-of-pipe and end-of-shader writes, and interrupts | flush before the write or the event |
| `WAIT_REG_MEM` | flush before the first look |
| `WRITE_DATA`, DMA | no flush. They don't say that earlier draws are done, and no draw reads guest memory after it is recorded. They run on the CPU in packet order, so later draws see them and earlier ones don't |
| Constant engine dumps and counters | no flush, for the same reason: each recorded draw has its own copies, so a counter may move on. Anything kept is compared with memory at each draw |
| Cache events, `ACQUIRE_MEM`, `PFP_SYNC_ME` | no flush: barriers order the draws, and guest memory never holds what they drew |
| Flips, captures, frame dumps | the submit's final flush comes before its frame dump and before its locks are released. Showing or reading a target also flushes first |
| The same target drawn again | a barrier, even when the layout stays the same. Without one, two rendering passes are unordered |
| A target (colour or depth) sampled, or partly copied, after it was drawn | a layout change with a full barrier, from the layout tracked in recording order |
| A draw that samples its own target | refused by name, before anything is recorded for it |
| Clears, `fresh` targets | recorded inside their draw, as now |
| A target replaced by one of another shape | flush, then replace it |
| Guest data that changes between draws | copied when the draw is recorded, as now |
| The draw buffer | a place is used once per batch. Growing adds a buffer, and places start again only after the fence |
| A changed or evicted texture | a new image, uploaded and waited for before the batch is submitted. Draws already recorded share the old one, which lives until their fence |
| Pools, sets, views, samplers, parts, pipelines | each recorded draw owns or shares them until the fence, including ones evicted meanwhile |
| A full batch (draws, data, images, samplers) | flush |
| A refused draw | nothing is recorded for it. On a stop, everything before it is flushed and then the stop is returned. With the draw survey, the batch goes on |
| Any other stop in either stream | flush, then return the stop. If the flush fails too, both are reported |
| Device loss | the flush returns the error, and the device refuses all later work. No fence is waited for again |
| Shutdown with draws recorded but not submitted | they are dropped unsubmitted. A submission whose wait failed is waited for (device idle) before anything is destroyed |
| **PS5 draws** | `draw` and `draw_counting` flush what is open, record one draw, and flush it before they return. So a counted draw is always alone in its batch, and HTILE reads stay in order around draws. Only counted draws and rectangle lists make queries; normal draws don't |
