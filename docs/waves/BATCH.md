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

**How the device checks ran.** Each step's test programs were saved and run on GPU 1, one at a
time and only when nothing else was using it. `tests/device_batch_scenes.rs` draws 300 scenes
(40 random draws each, fixed seeds). The base's pixels (`b821eb6`, 117,964,800 bytes) were saved,
and each step's were compared with them, byte for byte. The test also compares one submit for
the whole scene with one submit per step.

**Step 2 (`5603c72`, merged as `ab0a04e`).** It matches the base's pixels in all 300 scenes. Its 44
programs passed 202 tests. 720 modules compiled from keys equal the ones compiled from the
draw's whole words, and 80 are refused for the same reason. With validation on, only the
`device_*` programs ran. They gave one kind of message, `VUID-VkImageViewCreateInfo-image-04441`,
which the base's scene test gives too.

**What a program hit costs.** A hit reads the program or fetch shader again and compares every
byte. A synthetic guest process was read with `ReadProcessMemory`, as `lift-run` reads a title
(`guest_process.rs`), and each check allocated, read and compared. There were two rounds, with
5,000 timed hits and 3,000 timed draws each, for regions of 1 MB, 288 MB and 2 GB. These are
medians over the rounds and regions. **Not clean:** the load was 32 to 33%, with other agents' builds running.

| Program | One hit | A draw's three checks (two such programs, a 256-byte fetch shader) |
|---|---|---|
| 256 bytes | 0.7 to 0.9 us | 2.2 to 2.7 us |
| 1 KB | 1.3 to 1.6 us | 3.6 us |
| 4 KB | 1.7 us | 4.2 to 4.3 us |
| 16 KB | 3.0 to 3.1 us | 7.1 to 7.3 us |
| 64 KB | 7.9 to 8.2 us | 16.9 to 17.6 us |
| 128 KB, the most | 14.2 to 14.8 us | 29.1 to 30.7 us |

- The size of the region made no clear difference. For 300 draws, programs of up to 4 KB cost
  0.7 to 1.3 ms, and 64 KB ones about 5 ms. How large a title's programs are wasn't measured.
- **A real title may cost more.** X6 measured 3 to 24 us for one 16-byte read in a live one, but
  its memory and load can't be reproduced here. Descriptor and buffer reads aren't included.
- At 4 KB, the read itself is 1.2 to 1.3 of the 1.7 us. **Not built:** reading into a buffer that
  is kept would save its allocation and zeroing without weakening the check. Nothing cheaper is
  proposed until the share of a draw is known. Skipping a check between draws isn't an option:
  any thread of the title may write at any time.

**Step 3.** It matches the base's pixels in all 300 scenes before main was merged (`4ebbf5a`), and
its 44 programs passed 209 tests there. Its first validation run matched no programs and
checked nothing. **The whole suite ran again with validation on after main was merged** (tree
`bbe888e`, with A6's `2e7ea6a`): all 47 programs ran, 262 tests passed, and the only kind of
message was `04441`. The layer is named in the output of 24 programs; the others may use no
device. The pixel comparison wasn't repeated after the merge. Gate on that tree: fmt exit 0 with
no output, clippy exit 0, 1,306 workspace tests. The key has the viewport's six values by their
bits. `render/tests/depth_ranges.rs` draws two requests that
differ only in their depth range (0 to 1 and -1 to 1), in both orders and again once both
pipelines are kept. Each has its own picture.

**The key's guards.** The request, its stage, stream, viewport, blend, depth-test, depth-target,
target and stencil-face types are destructured without `..` (`pipeline_key.rs`, `key_parts.rs`).
So are the key, `Raster` and `Stream` where the pipeline is made (`pipeline::create`). In a
scratch copy, a `probe` field added to nine of these types was refused nine times (E0027). A key
field that was named in `create` and not used failed clippy as an unused variable. A field
named `_` on purpose, or state that isn't in the request, would still get past them.
`pipeline_key.rs` says how to add a field, and what is read from `Context`: only its device.

**Checked on exactly the guards' tree, `88bc400`** (step 3, the guards, and main up to
`6df0a1f`): fmt exit 0 with no output, clippy exit 0 and 1,335 workspace tests. In the whole
device suite with validation on, all 47 programs ran and 267 tests passed. The only kind of
message was `04441`. The layer was named in the output of 24 programs. The scene test matched
the base's pixels in all 300 scenes. The suite paused before its 32nd program for a title's
run. Before it carried on, the staged tree was checked, and the saved programs were checked
against SHA-256 hashes taken at the pause. They were the same again after the pixel comparison.
An earlier gate run and suite run on this tree ended early, with exit code 1 and no failed test
shown. The cause isn't known, and neither run is counted.

**New targets start at zero (its own commit, before batching).** A target that is made or
replaced is cleared in full (`render/zeros.rs`) and then always loaded, so a larger target is
zero outside its first draw and a target nothing drew into reads as zero. `take_new_targets()`
counts how many were made and replaced, and their time. The clear is a transfer command, not a
draw, so it can never count as an HTILE full clear (`gfx10/htile.rs::covers` needs a counted
draw). Checked on exactly the committed source, tree `98c5a2e` (main `2d593a2` with the fix):
- **Gate:** fmt exit 0 with no output, clippy exit 0, `cargo test --workspace` exit 0 (1,596
  passed).
- **Old behaviour fails:** a build of the old code with the new tests fails 3 of them (colour,
  depth, untouched target). The new code passes all 5 with validation and synchronization
  validation on, with no message.
- **Whole device suite** with validation and synchronization validation: all 53 programs ran,
  484 tests passed, and the only kind of message was `04441`. The layer was named in 28.
- **Pixels:** the scene test matched the base's pixels in all 300 scenes.
- **Cost:** 60 new 1080p targets took 0.66 ms each. **Not clean:** validation was on.

**Step 4, batching (on `a04a8a1`).** The flush rules are below. Merged with main's
`float_pairs` and `measured`: each PS4 draw is checked by `float_pairs`, then recorded through
`measured::draw`, so measuring's device span now covers recording, and the wait moves to the
flush. `renderer/pictures.rs` replaces main's `target_dump.rs` (the same frame dump, after a
flush). `take_flushes()` counts the batches and their draws for each reason. The estimate from
run 45 (reads 48.7% of submit time, draws 14%) puts the most batching could save at about 168
of 1,342 ms. **That is an estimated limit, not a measurement or a target.**

**What batching must not lose: the barrier between two uses of one target.** On GPU 1, the
pictures come out right without it, so no pixel test can see it. Neither could the validation
layer here (next paragraph). `render/tests/barriers.rs` reads what `barriers::barrier` was asked
to record (a test-only log) while the batch is still open. It checks a full barrier (all stages,
memory read and write on both sides) before a second draw into a colour target, a second draw
into a depth target, a target sampled whole after a draw, one partly copied after a draw, and a
draw into each afterwards. With `Image::attach` turned into a plain layout change, the colour
and depth cases fail. With the sampled target's layout change skipped, the read case fails.

**The validation layer's synchronization checks saw neither fault.** The layer (1.4.363 from
`vksdk-x`) lists Synchronization among its enables, with either `VK_LAYER_ENABLES` or
`VK_LAYER_VALIDATE_SYNC=1`. Yet it reported no hazard for two passes into one target with no
barrier, or for a draw that samples a just-drawn target without its layout change. Core
validation caught the second (`VUID-vkCmdDraw-imageLayout-00344`). **So "no synchronization
hazard" is weak evidence here, in every suite result in these notes.**

**The broken versions** (a scratch copy of the merged code, tree `8dedb0b`, which differs from
the commit only in formatting and the barrier test; `BREAK=<fault>`, validation and
synchronization validation on; the barrier test was added to the copy and run for the last two):

| Fault | Caught by |
|---|---|
| draw memory reused within a batch (`ring`) | 4 ordering tests, 2 render tests |
| no flush before an end-of-pipe, end-of-shader or wait (`fence`) | the label test |
| a PS5 draw not alone in its batch (`counted`) | a render test |
| no flush before a target is replaced (`replaced`) | a render test, and `commandBuffer-recording` messages |
| no layout change before a target is sampled (`sampled`) | `barriers.rs`, and `00344` |
| no barrier between two draws into one target (`barrier`) | `barriers.rs` only |

**Checked on exactly the committed code, tree `480ff39`:**
- **Gate:** fmt exit 0 with no output, clippy exit 0, `cargo test --workspace` exit 0 (1,685
  passed).
- **Whole device suite** with validation and synchronization validation: all 56 programs ran,
  573 tests passed, and the only kind of message was `04441`. The saved programs' SHA-256 hashes
  were the same after the run.
- **Pixels:** the scene test matched the base's pixels in all 300 scenes, and each scene drawn
  in one submit matched the same scene drawn one step a submit.
- **Speed: not measured on this tree yet.** Speed runs need GPU 1 alone and a quiet machine, and
  come in a later turn.

**Run 48, the first battle with batching** (survey off, nothing refused). Device set-ups went from
0.08 to 0.36 ms a draw, and are all of the growth in time no renderer phase lists (2,025 of
9,063 ms in one 10-second window, against 920 of 9,525 in run 47). **Inferred, not measured:**
the battle puts about 67 MB of vertex data in each batch, draw memory kept only 64 MB, and past
that each draw got a buffer of its own. That is about 10 buffers made in set-ups and freed at
each flush. The fences timer rose from 0.2 to 78 ms too.

**The counters (`9d1a08e`).** Each 10-second progress interval adds three lines: why batches
ended (`take_flushes`, reasons with none left out), the targets made and replaced with their
time (`take_new_targets`), and the draw-data buffers made and freed with their bytes and time
(`take_draw_buffers`, counted in `DrawMemory::begin` and `restart`). Gate on tree `6d770d3`: fmt
exit 0 with no output, clippy exit 0, 1,799 workspace tests.

**The fix.** Draw memory grows in chunks of `DRAW_CHUNK_BYTES` (32 MB), not by one
power-of-two buffer for each draw. It keeps its buffers, in order, up to `KEPT_DRAW_BYTES`:
`BATCH_BYTES` plus one chunk, 288 MB. So it keeps the most a batch has needed. A batch's draw data
stays under `BATCH_BYTES` and its last draw, so only a draw larger than a chunk takes it past
that. Then the last buffers are freed when the batch ends, and made again by the next batch that
needs them. The first buffer is no longer kept whatever its size. **What is drawn doesn't
change:** only where the data sits.
- **Old code fails the new test:** a batch of 40 draws of 2.5 MB (128 MB) made new buffers the
  next time, on a scratch copy of `9d1a08e` with only that test added.
- **Checked on exactly the committed code, tree `3aa9310`:** gate fmt exit 0 with no output,
  clippy exit 0, 1,807 workspace tests. Device turn: the three draw-memory tests pass (61 s with
  validation; they write 128 MB three times). The whole suite with validation: all 57 programs
  ran, 641 tests passed, and the only kind of message was `04441`. The 300 scenes match the
  base's pixels. Every device name printed (94 lines) was on PCI bus 04, and the programs' hashes
  were the same after the run.
- **Not yet shown:** that this was the cause, and what it saves. The next battle run's draw
  buffers line will show both. If it shows something else, the fix doesn't merge.

## W-BATCH-TIME (2026-12-01, branch `wave-batch`, base main `c854773`)

Run 50 shows the fix leaves one 32 MB chunk made and freed for each full batch. This part keeps
that chunk, then measures what a flush costs, so the lead can decide on deferring end-of-pipe
flushes from the next clean battle run. Nothing else is built (no deferral, no second command
buffer in flight).

### Plan (written before the code)

**1. The last chunk.** *Diagnosis:* a batch is full when its counted bytes reach `BATCH_BYTES`,
but the counted bytes are the draws' data, not the chunks it takes. A draw that doesn't fit in
the rest of a chunk starts the next one, so each chunk leaves a tail unused, and the chunks a
batch takes can pass `KEPT_DRAW_BYTES` even while its counted bytes are under `BATCH_BYTES`.
Draws just over half a chunk fill one chunk each: 256 MB of them take 512 MB. So keeping one
more chunk would not bound it; it would only move the edge. *Correction (the preferred fix):*
draw memory says how many bytes of buffers the batch has taken (the ones it has passed over,
and the one in use when it holds anything). A recorded batch is also full when that reaches
`FULL_DRAW_BYTES` = `KEPT_DRAW_BYTES` less a chunk. Before its last draw the batch has taken
less than that, and a draw of at most a chunk needs at most one more chunk, so a batch never
needs more than is kept. Only a draw larger than a chunk still passes it, as before. The
counted-bytes rule stays: it also counts the images.
- *Test:* repeated full batches of draws just over half a chunk make no new buffer after the
  first batch. On `c854773` every batch makes buffers past the kept bytes again.

**2. What a flush costs.** For each flush reason: the batches, **the GPU's own time** for them
and **the CPU's wait** for them.
- *GPU time* (Vulkan 1.3 spec, `vkCmdWriteTimestamp`, `vkGetQueryPoolResults`, "Timestamp
  Queries"): each `Commands` keeps a pool of two timestamp queries. `begin` resets both
  (`vkCmdResetQueryPool`, outside any render pass, so a query is unavailable when written) and
  writes `TOP_OF_PIPE` into the first; `submit` writes `BOTTOM_OF_PIPE` into the second just
  before `vkEndCommandBuffer`. After the fence wait the two are read as 64-bit values without
  `WAIT` (the fence's signal comes after both writes, so both are available). Each is masked to
  the queue family's `timestampValidBits`, their difference is taken modulo that width, and
  ticks become nanoseconds by `limits.timestampPeriod`. **A queue family with 0 valid bits
  can't write timestamps at all** (VUID-vkCmdWriteTimestamp-timestampValidBits-00829), so then
  no pool is made and the line says "GPU not measured", never 0 ms. A read that fails is also
  "not measured".
- *The CPU's wait:* from just before `vkQueueSubmit` to the fence wait's return.
- `batch_times.rs` counts them per reason, as `draw_buffers.rs` does; `end_batch` adds the
  timing of the submit that `Batch::finish` made. A batch whose submit failed adds nothing.
- The progress line, with reasons that had no batches left out:
  `lift progress batch times: 54 end of pipe, GPU 612 ms, waited 640 ms; 18 full, ...`.
- *Tests:* unit, the totals are taken once, and the line's format (with "not measured" and
  none). Device: a batch of many draws has GPU time above 0 and no more than its wait; an
  empty finish times nothing; more draws take more GPU time.

Expected files: `constants.rs` (and `tests/constants/mod.rs`), `render/draw_memory.rs`,
`render/mod.rs`, `render/batch.rs`, `resources/commands.rs`, a new `resources/timestamps.rs`,
a new `services/batch_times.rs` (listed in `tests/services/mod.rs`), `lib.rs`, the progress
line in `graphics_rate.rs`, and their tests.

### Results

**1. The last chunk (`be63ac8`, tree `97c38e0`).** Gate: fmt exit 0 with no output, clippy exit
0, 1,816 workspace tests. `render/tests/batches.rs::full_batches_make_no_new_draw_buffer`
counts the buffers draw memory has made by the end of each of three full batches. On
`c854773` (a copy with only the test, its counter and the constant added) it fails with
`[16, 23, 30]`: 7 chunks made and freed again in each batch after the first. On the fix it
passes with validation on, each batch ending full after 8 draws. Only the place of the data
changes, never what is drawn: the 300 scenes match main's pixels (below).

**2. Batch times (`c4fbfa4`, tree `fa6b528`).** Gate: fmt exit 0 with no output, clippy exit
0, 1,855 workspace tests. The unit tests are new code, so nothing older can fail them: the
totals by reason, taken once, with an unmeasured GPU time counting the batch and its wait but
no GPU time (`services/tests/batch_times.rs`); ticks masked, wrapped and scaled
(`resources/tests/timestamps.rs`); the line, with reasons left out, "GPU not measured", a
partly measured reason and "none" (`lift_run/tests/batch_times.rs`). On GPU 1 with validation
on (`render/tests/batch_timing.rs`): 100 draws over a 1024-square target took the GPU more
than 0 and no more than the CPU's wait; an empty finish timed nothing; one draw took 5.6 us
and 100 draws 559.5 us.
- **The timestamps change no batching.** They add two commands to each recording and a read
  after the fence that was already waited for: no fence, wait, barrier or flush of their own.
  The device tests that assert exact batch sequences (`batch.ended`, 10 of them, written
  before this part) pass unchanged, and the 300 scenes match main's pixels.

**3. The new-target count raced (`15f34a3`, tree `e0d456c`).** The new device tests make
targets while `zeros.rs::what_a_new_target_costs` counts them through the process-wide
totals, so it saw 61 to 97 of its 60 in every program that compiles the render tests (6 of
them in one suite run). Under `cfg(test)` the totals are now per thread: each test makes its
targets on its own thread, so it counts only its own, and the check is as strict as before.
The program's totals stay process-wide. Gate: fmt exit 0 with no output, clippy exit 0, 1,855
workspace tests. The gpu device tests in one program, run three times side by side with
validation, passed each time (120 tests).

**The device turn.** GPU 1 was idle (only the Claude desktop app) at two checks 30 s apart.
Every device name printed was "at PCI bus 04". Main's 300 scenes (`c854773`, 117,964,800
bytes) were saved, and the new code's matched them byte for byte. The first suite run with
validation stopped inside `gfx7_arithmetic` with exit code 1 and no result line, after its
other failures were all the race above; the only kind of validation message was `04441`
(148 times). W-BATCH saw the same unexplained exit once; its cause isn't known.
- **On exactly the committed tree `e0d456c`**, the whole gpu suite with validation and
  `--no-fail-fast`: all 57 programs ran, 688 tests passed and none failed. The only kind of
  validation message was `04441` (150 times), and all 94 device names printed were on PCI bus
  04. The 300 scenes again matched main's pixels byte for byte.
- **Not shown here:** what a battle's flushes cost. The next clean battle run's
  `lift progress batch times` line gives the GPU time and the wait for each reason, and its
  draw buffers line should show no buffers made after the first full batches.

## W-BATCH: where the batches' GPU time goes (2026-12-02, branch `wave-batchmem`, base main `641682d`)

After W-READS (g)'s cost (READS.md), batches are the largest part of a Neptunia battle frame.

### The numbers (`shareskip`, on `bee34fb`'s tree, which is main `641682d`'s gpu code)

`play.py summary` over 395 to 1,495 s: 4.77 fps; batches 182.6 s, 37.5% of submits, about
35 ms a frame. `lift progress batch times`:

| Reason | Batches | Draws | GPU | Each | Waited |
|---|---|---|---|---|---|
| Full | 5,253 (about 1 a frame) | 672,384 | 120.1 s | 22.9 ms | 128.2 s |
| End of pipe | 47,277 (about 9 a frame) | 866,745 | 31.1 s | 0.66 ms | 53.9 s |

So **the GPU's own work is about 151 s of the 182 s waited**. The overhead (submits and
waits beyond the GPU's time) is about 31 s. W-BATCH-TIME's two options don't reach the
151 s: deferring end-of-pipe writes saves at most part of the 31 s (about 6 ms a frame), and a
second command buffer in flight hides GPU time behind recording without making it smaller.

**A full batch ends at `BATCH_BYTES` = 256 MB of draw data, and 256 MB in 22.9 ms is about
11 GB/s:** the speed of the bus. About 127 MB of stream bytes go into draw memory every frame
(8.5 M stream uses in the window, nearly all of them kept streams that didn't change).

### Where draw memory is (`36c3fb4`, read on GPU 1, 2026-12-02, about 08:48)

`HostBuffer` and `Image` keep the memory type they were allocated from; `memory_place`
(`resources/memory_place.rs`, test-only) names a type with its flags and its heap (host or
device-local). `render/tests/draw_memory.rs::where_draw_memory_and_textures_are` (opt-in,
`PSXRS_VULKAN=1`, `--nocapture`, physical device 1, validation on) prints a real draw buffer's
type, a texture image's (made with `textures.rs`'s usage), and every type. Unit test:
`resources/tests/memory_place.rs` (a made-up device: a host-visible type on the device's heap
is device-local; a type on the host's heap is host, whatever its flags). Gate: fmt, clippy,
1,973 workspace tests, the script tests. The reading (exit code 0, 1 passed):

```
memory place: draw buffers type 2 (HOST_VISIBLE | HOST_COHERENT), heap 1 (host, 65211 MiB)
memory place: textures type 1 (DEVICE_LOCAL), heap 0 (device-local, 32187 MiB)
memory place: type 0 (), heap 1 (host, 65211 MiB)
memory place: type 1 (DEVICE_LOCAL), heap 0 (device-local, 32187 MiB)
memory place: type 2 (HOST_VISIBLE | HOST_COHERENT), heap 1 (host, 65211 MiB)
memory place: type 3 (HOST_VISIBLE | HOST_COHERENT | HOST_CACHED), heap 1 (host, 65211 MiB)
memory place: type 4 (DEVICE_LOCAL | HOST_VISIBLE | HOST_COHERENT), heap 0 (device-local, 32187 MiB)
```

**Draw memory is in the host's memory**: every vertex, index and constant the device reads
crosses the bus, every time a draw reads it. Textures are in the device's memory. The device
also has type 4, its own memory mapped for the CPU (a resizable BAR). This test doesn't print
the device's name and bus, so it doesn't by itself prove which physical device answered;
physical device 1 has been PCI bus 04 in every suite run.

### Option (c): kept streams in the device's memory (the approved direction)

**What.** When a stream's bytes are kept (`KeptStreams::keep`, READS.md (g)), they are also
uploaded once into a device-local buffer (type 1) that belongs to that kept entry. A use the
watch skips binds that buffer (`record.rs`, `cmd_bind_vertex_buffers2`, at offset 0 with the
kept length) instead of a place in draw memory. No `put` for it, and the device reads it from
its own memory. Read uses (changed, first, unknown, checking) stay in draw memory as now.

**Exactness.**
- A kept entry's device buffer holds exactly its `Arc` bytes (the upload copies them), and
  it is never written after the upload. New bytes for a range make a new entry with a new
  buffer.
- A draw that binds it holds a reference until its batch's fence, so a buffer replaced or
  evicted meanwhile lives until every batch that bound it has finished. That is the rule kept
  textures follow today ("Flush rules": a changed or evicted texture).
- The upload is submitted and waited for (or ordered before by a barrier on the same queue)
  before the batch that binds it is submitted, as a texture's upload is (`textures.rs`
  `commands.run`).
- So each draw reads exactly the bytes its look vouched for, as it does today. Only where
  they are changes.

**What it costs and may save.** One upload per kept change (4,000 different-byte changes and
650,000 same-byte re-keeps in the window: a same-byte re-keep keeps its buffer, since `keep`
only moves the stamp). Device memory: the kept-stream cache's limit (`STREAM_CACHE_BYTES`,
1 GiB). It may save most of the full batches' 120 s of GPU time and of the `put`'s 52 s; the
measuring run will say how much.

**The cheaper alternative, to measure first or alongside:** allocate draw memory from type 4
(`DEVICE_LOCAL | HOST_VISIBLE`) when the device has it. The CPU's `put` then writes across the
bus once (write-combined), and the device reads locally. It is exact with no new rule (only
where the bytes are changes), but it moves the bus crossing into the `put` instead of removing
it, and the BAR heap's size limits it. (c) removes the crossing for the kept streams entirely.

### Brief for the next agent: option (c) (approved by the lead if the print showed host memory; it did)

Base: main after `wave-batchmem` is merged (or `36c3fb4`). Read this section, READS.md's
(g) sections (the kept streams, `StreamBytes`), and BATCH.md's "Flush rules". The code is
`renderer/kept_streams.rs` (`KeptStreams`, `StreamBytes::Kept`), `renderer/request.rs`,
`platform/render/objects.rs` (where streams are `put`), `platform/render/record.rs` (the
vertex binding), `platform/render/textures.rs` (how an upload is made and waited for, and how
a kept image outlives its eviction until its fence), and `resources/buffer.rs` (a device-local
buffer needs a staging upload; `HostBuffer` is host-visible only).

1. **A device-local buffer for each kept stream**, made and uploaded when the renderer first
   draws with a kept entry's bytes (the device side has no access to `KeptStreams`: pass the
   `Arc` through `StreamBytes::Kept` and key the device buffers by the `Arc`'s pointer, or give
   kept entries an id). Uploads are waited for before the batch that binds them is submitted.
   Count the device buffers' bytes against a limit, and evict least used, keeping an evicted
   buffer alive until the fences of the batches that bound it.
2. **Bind it** for a `Kept` stream instead of a draw-memory place; `draw_memory::lengths` stops
   counting those bytes.
3. **Tests**: the bound buffer holds the kept bytes (read back through a device copy); a
   kept range replaced mid-batch leaves the earlier draw's buffer alive and unchanged until its
   fence; eviction mid-batch the same; a `Read` stream still goes through draw memory; the
   upload is counted once per kept entry, not per use.
4. **Runs** (GPU turns from the lead): the gpu device suite with validation; the 300 scenes if
   the change touches recording; then Neptunia's measuring run (`play.py neptunia-battle` with
   `--source` and `--image-sha256` for a host-relinked copy), against `shareskip` (4.77 fps,
   batches 182.6 s, full batches 22.9 ms GPU each, buffers 52.4 s). A checking run can't reach
   the skip path, as in step 3 of (g)'s cost.
5. If (c) leaves most of the full batches' GPU time, try type 4 for the rest of draw memory
   (the paragraph above), measured the same way.

## W-BATCH (c): kept streams in the device's memory (2026-12-02, branch `wave-batchc`, base main `100d6c5`)

### Plan (written before the code)

**1. Device memory for kept streams** (`resources/blocks.rs`, new). Device-local memory
(`DEVICE_LOCAL`, type 1 here) in blocks of `STREAM_BLOCK_BYTES` (64 MB), each one buffer
(`VERTEX_BUFFER | TRANSFER_DST | TRANSFER_SRC`) with one allocation. A `Piece` is a range of
a block, taken first-fit from the block's free ranges; dropping it gives the range back,
merged with its free neighbours. A piece holds its block, so a block is destroyed only when no
piece of it is held. A stream larger than a block gets a block of its own size. *Why blocks:*
one allocation per kept range would pass the device's allocation limit (4,096 on many
devices) with a cache of thousands of ranges.

**2. The kept streams' buffers** (`render/stream_buffers.rs`, new, in `Held`). A
`StreamBytes::Kept(Arc<[u8]>)` is keyed by the `Arc`'s address. The entry holds a clone of
the `Arc`, so that address can't be another allocation's while the entry exists; a lookup
also checks `Arc::ptr_eq`. The first draw that binds an `Arc` makes its piece and uploads it:
the bytes into a staging buffer, `vkCmdCopyBuffer`, then a barrier from the copy's writes to
vertex-attribute reads, submitted and **waited for on its own command buffer before `bind`
returns**, so before the batch that binds it is submitted (as `textures.rs` uploads an image).
The piece is **never written again**: nothing else writes it, and new bytes come as a new
`Arc` (`KeptStreams::keep`), so a new piece. Counted against `STREAM_CACHE_BYTES` (1 GiB,
the host cache's limit); past it, entries whose `Arc` nothing else holds go first (the host
cache let them go, so no draw can bring them again), then the least used, down to three
quarters, and blocks with nothing in them are freed.

**3. Binding** (`objects.rs`, `draw_memory.rs`). A `Kept` stream binds its piece (buffer,
offset, length) where it put its bytes in draw memory; the draw holds the `Arc<Piece>` until
its batch has finished, so a piece evicted or replaced meanwhile lives until that fence, as a
kept texture's image does. `draw_memory::lengths` stops counting `Kept` streams, so they
take no draw memory and don't count toward a full batch. A `Read` stream is put as now.

**Exactness.** Each draw reads exactly the bytes its look vouched for (the `Arc`'s), as
today; only where they are changes. The upload completes before any batch binding the piece
is submitted (fence wait, and the barrier orders the copy's writes before the later
submissions' vertex reads); the piece's range is reused only after every draw holding it has
been released, which is after its batch's fence.

**Tests** (device, opt-in, `render/tests/stream_buffers.rs`): the bound piece holds the kept
bytes (read back through a device copy); the same `Arc` binds the same piece and uploads once,
while equal bytes in a new `Arc` get a new piece; a piece evicted mid-batch, or whose entry is
replaced, stays held by the draw, unchanged and not reused, until the batch's fence, and its
range is free after; a `Read` stream still goes through draw memory and a `Kept` one takes
none; a draw with a `Kept` stream records and finishes with validation on. Unit tests for the
free ranges (`resources/tests/blocks.rs` where they need no device).

**4. Type 4, measured too.** If the device has `DEVICE_LOCAL | HOST_VISIBLE | HOST_COHERENT`,
draw memory can come from it, with no other change; measured after (c) on the same window.

Expected files: `constants.rs`, `resources/{mod,blocks}.rs`, `render/{mod,objects,
draw_memory,stream_buffers}.rs`, their tests, and this section.

### Results

**Built (`19618a7`, the progress line `b672256`, the test fix below).** As planned: `blocks.rs`
and `free_ranges.rs` in `resources/`, `stream_buffers.rs` in `render/`, bound in `objects.rs`,
and `draw_memory::lengths` without `Kept` streams. A progress line, `lift progress kept stream
copies: N uploaded, MB, ms` (`services/stream_copies.rs`), counts uploads, waits included; only
this build prints it, which is how the runs below show their host is this one.

**Tests.** Unit: `resources/tests/free_ranges.rs` (first fit, never twice, merging before and
after, an empty range), `services/tests/stream_copies.rs`, the line's format in
`lift_run/tests/graphics_rate.rs`. Device (`render/tests/stream_buffers.rs`, opt-in):
- `a_kept_stream_is_bound_from_its_copy_uploaded_once`: the bound piece is in device-local
  memory and holds the kept bytes **read back through a device copy right after `record`,
  before the batch is submitted** (the upload was waited for); the same `Arc` binds the same
  piece three times with one upload; equal bytes in a new `Arc` get a new, disjoint piece (two
  uploads); a `Read` stream goes through draw memory and a `Kept` one takes no length there;
  the first piece reads back unchanged at the end (never written again); the target is red.
- `a_copy_let_go_mid_batch_lives_until_the_fence`: with a limit of 1 byte each copy is let go
  at once, but the draw holding it keeps it (two references), two later copies in the same
  batch get ranges apart from it, and it still reads back its bytes; after the fence only the
  test holds it, and once dropped its range is the next copy's (same block, same offset).
- `copies_nothing_can_bring_again_go_first`: over the limit, a copy whose `Arc` nothing else
  holds goes before a less recently used one that is still held; a stream larger than a block
  gets its own block, which is freed once no copy holds it, leaving the first block empty.

The first device suite showed one of these wrong **in the test**: it expected the bare test
draw to put 2 lengths in draw memory, and it has none (its stages bind nothing). Fixed to 0 and
1; rerun with validation, 3 of 3 passed, no messages. Gate after: fmt, clippy, 2,025 workspace
tests, the script tests.

**Device checks (GPU 1, 2026-12-02).** The gpu suite with validation (`PSXRS_VULKAN=1`, the
`vksdk-x` layer, `--no-fail-fast --nocapture`, 09:19 to 09:27): 842 passed, 8 failed, all 8 the
test above (compiled into 8 programs); the only message `04441` (178 times); all 108 device
lines on PCI bus 04. The 300 scenes: main's (`100d6c5`, 117,964,800 bytes) written, and this
branch's matched them byte for byte (bus 04). The scenes never reach a `Kept` stream (their
memory has no write watch, READS.md (b)), so they show the `Read` path unchanged.

**Neptunia (`20261202-092856-batchc`, 09:28:56, 1,500 s).** Host `5d5dda10...` (`b672256`),
main's package unchanged (`cc3c75ea...`, no relink: the change is in the host). Quit at the
limit, exit code 0, `test_run_used` 0, image unchanged, 0 refusal, fault or stop lines; the
sheets show the battle tutorial with its moving preview, as before. The copies line is in the
log every interval. `play.py summary` over 395 to 1,495 s, against `shareskip`:

| | `shareskip` | This run |
|---|---|---|
| **fps** | 4.77 (5,253 flips in 1,101.5 s) | **4.97** (5,471 in 1,099.8 s) |
| Submit time a frame | 93 ms (487.2 s) | 81 ms (444.4 s) |
| Batches | 182.6 s (37.5%) | **147.3 s** (33.1%) |
| Full batches | 5,253, GPU 120.1 s, **22.9 ms** each, waited 128.2 s | 5,471, GPU 47.7 s, **8.7 ms** each, waited 64.3 s |
| End-of-pipe batches | 47,277, GPU 31.1 s, 0.66 ms each, waited 53.9 s | 49,239, GPU 39.1 s, 0.79 ms each, waited 82.4 s |
| Buffers phase (the `put`) | 52.4 s | **4.2 s** |
| Reads phase | 120.0 s | 127.8 s |
| Releases | not recorded | 66.4 s (14.9%) |

**What it shows.** The full batches' GPU time fell by 60% (22.9 to 8.7 ms each) and the `put`
by 92%: the kept streams were most of both. The frame rate rose only 4%: the full batches are
now ended by `BATCH_DRAWS` (128 draws each, 700,288 draws in 5,471), not by bytes, and the CPU
side of a frame (reads, releases, set-ups) now dominates. End-of-pipe batches wait longer (82
s against 54) for their GPU time of 39 s. Releases (66 s, dropping a batch's draw objects:
descriptor pools, views, samplers) were not in `shareskip`'s recorded numbers, so whether they
moved can't be said from these.

**Tetris (`20261202-095532-batchctetris`, 600 s, the same host, main's package `cb685fbc...`
unchanged).** The route by itself (done at 147 s), quit at the limit, exit code 0, image
unchanged, 0 refusal, fault or stop lines. Over 200 to 590 s: **19.51 fps** (7,627 flips in
390.9 s), row medians 60 ms to 350 s, then 43 to 46 ms. That is well under `tetrisg37b`'s 29.4,
so **main's own host was run the same way right after** (`100d6c5`'s release, `fb3e448b...`,
`20261202-100751-maintetris`): **20.20 fps** (7,902 in 391.1 s), the same medians (60 ms, then
43 to 44 ms), exit code 0, image unchanged, 0 fault lines. So (c) doesn't hurt the PS5 (a PS5
stream is never `Kept`, READS.md (g) step 5), and today's Tetris rate on this machine is about
20 fps with main as well. **Side finding for the ledger:** main's Tetris at about 20 fps
against 29.4 in `tetrisg37b`; not examined (another agent's run was using GPU 0 at the time,
and main has had several merges since G37).

**Type 4, measured (branch `wave-batchc-bar`, `e690e13`, not for merging).** On top of (c),
draw buffers ask for `DEVICE_LOCAL | HOST_VISIBLE | HOST_COHERENT` when a type allows it
(`HostBuffer::for_draws`; unit test `draw_memory_asks_for_the_devices_memory_it_can_have`);
gate: fmt, clippy, 2,035 workspace tests, the script tests. Neptunia
(`20261202-101849-batchbar`, host `f31153c8...`, the same package, 1,500 s): quit at the limit,
exit code 0, image unchanged, 0 refusal, fault or stop lines. Over 395 to 1,495 s: **4.75 fps**
(5,222 flips in 1,100.5 s); full batches 5,223, GPU 46.3 s, **8.87 ms** each; end of pipe
46,986, GPU 38.6 s, 0.82 ms each; buffers phase **15.0 s** (4.2 s with (c) alone); batches
142.2 s. The machine's load was higher during it (38% mean, against 28% in the (c) run), so the
frame rate is not a clean comparison, but the parts that type 4 could change say enough: the
GPU's time per batch didn't fall (with the kept streams on the device, what is left in draw
memory is read little), and the `put` costs more, writing across the bus. **Type 4 adds
nothing to (c); it stays off `wave-batchc`.**

**What is left of a Neptunia frame** (81 ms of submits, (c)): batches 27 ms (GPU about 16 ms),
reads 23 ms (looks 5 ms, descriptors 5 ms), releases 12 ms, device set-ups 7 ms. Full batches
are now ended by `BATCH_DRAWS` (128), about one a frame.

## W-BATCH: the CPU side of a frame (2026-12-02, branch `wave-cpu`, base main `6e7603f`)

### Plan (written before the code)

Each step is measured with a Neptunia battle run (`play.py neptunia-battle`) on a quiet machine,
against (c)'s 4.97 fps; G38 comes first and is recorded in its own section below.

1. **Releases (12 ms a frame).** The timer spans one batch: `end_batch` drops the batch's
   `DrawObjects` (`render/objects.rs`) inside `Phase::Releases`. A draw owns a descriptor pool
   (made and destroyed per draw), its image views and samplers, copies of target parts (an image
   with memory of its own each, `parts.rs`), and holds textures, kept-stream pieces and query
   pools. First the phase is split, kind by kind (`release-views`, `release-samplers`,
   `release-parts`, `release-textures`, `release-others`, and `releases` for pools, places and
   pipelines), with views still destroyed before the images they show. Then the biggest exact
   cause is fixed, with tests.
2. **Reads of descriptors, buffers and indices (23 ms with the rest of the reads phase).** Each is
   one `ReadProcessMemory` into the guest process. Measured kind by kind (count, bytes, time),
   and whether the write watch can vouch for them exactly as it does for textures. The
   exactness is stated and sent to the lead before anything is built.
3. **`BATCH_DRAWS` (128).** Measured with a higher limit; what it risks (the device's
   allocation and sampler limits, the time a draw's results wait) stated.

### Releases, by kind (`e40731f`; run `20261202-114445-cpurel`)

The releases phase split into `release-views`, `release-samplers`, `release-parts`,
`release-textures`, `release-others` and `releases` (pools, places, pipelines), in
`render/objects.rs::release`, views still destroyed before the images they show. Test:
`phases.rs` `release_kinds_have_names_of_their_own` (each kind counted under its own name, all
names distinct and readable by the summary's pattern).

**The run** (11:44:45, the lead's quiet turn): host `68d2619b...` (`e40731f`; the `release-*`
lines show it is this build), `target\packages\neptunia` (image `cc3c75ea...`, unchanged
after), `play.py neptunia-battle`, 1,500 s. Route done at 259 s, quit at the limit, exit code
0, `test_run_used` 0, 0 refusal, fault or stop lines; load 20% mean (20 to 23%). Over 395 to
1,495 s: **5.15 fps** (5,665 flips in 1,100.6 s; (c)'s run was 4.97), submits 442.9 s, row
medians 191 to 196 ms.

| Releases (56,650 batches) | Time | A frame |
|---|---|---|
| **Parts of targets** | **62.4 s** | **11.0 ms** |
| Pools, places, pipelines (`releases`) | 1.8 s | 0.3 ms |
| Views | 0.6 s | 0.1 ms |
| Samplers | 0.4 s | 0.1 ms |
| Stream pieces and query pools | 0.1 s | 0 |
| Textures | 0.0 s | 0 |

**What it shows:** 96% of the releases are the images of parts of targets. Every draw that
samples a target through a smaller texture (Neptunia's 1920 x 1088 targets as 1920 x 1080
textures, `parts.rs`) made an image with its own memory, about 8 MB, and the release freed it
(`vkDestroyImage`, `vkFreeMemory`). Making them is in the device set-ups (37.5 s).

### Step 2: part images kept after their batch (`6c8393a`)

**Built.** `PartImages` (`render/parts.rs`, in `Held`, which moved to `render/held.rs`): a
finished batch's parts go to a free list, up to `KEPT_PART_BYTES` (256 MB, 32 of Neptunia's)
and freed past it; `shown_part` takes a free image of the same format and size before making
one. **Exactness:** an image comes back only in `release`, after its batch's fence, so two
draws that may run together never share one; a part's copy writes all of it, from
`UNDEFINED`, before its draw samples it (`parts::record`), so nothing it held before is seen.

**Tests** (device, opt-in, `render/tests/parts.rs`): `part_images_are_used_again_after_their_
batch`: two parts in one batch get two images, both kept after the fence and read back red
through a device copy; the next batch, after the target is drawn green, takes one of them
(same handle), a smaller part gets its own, the one taken is not free while its draw holds it,
and after the fence it reads back **green** (filled again); `part_images_past_the_limit_are_
freed`: with room for one, one is kept. Gate: fmt, clippy, 2,049 workspace tests, the script
tests.

**The device suite** (on `6c8393a` exactly, a detached worktree, GPU 1, 12:15 to 12:25,
`PSXRS_VULKAN=1`, the `vksdk-x` layer, `--no-fail-fast --nocapture`): exit code 0, 62
programs, 874 passed, none failed; 108 device lines. Messages: `04441` (178, as before), and
**two new ones, both from the new test's read-back**: `vkCmdCopyImageToBuffer-srcImage-00186`
(32) and `VkImageMemoryBarrier-oldLayout-01212` (64): a part image had no `TRANSFER_SRC`
usage, so the test's copy out of it was invalid. Fixed in the product's usage (a part image
is now also a transfer source, so it can be read back); the test is otherwise unchanged.

### Step 3: what the reads phase's reads cost (the same run), and the decision

| Kind | Reads | Bytes | Time | Each | A frame |
|---|---|---|---|---|---|
| Descriptors | 25,192,255 | 457.5 MB | 26.5 s | 1.05 us | 4.7 ms |
| Buffers | 7,817,700 | 11,395 MB | 11.3 s | 1.45 us | 2.0 ms |
| Indices | 1,359,600 | 19,632 MB | 6.0 s | 4.4 us | 1.1 ms |
| Streams (read, not skipped) | 464,530 | 795 MB | 0.9 s | | 0.2 ms |
| Watch looks | 12,621,620 | | 28.7 s | 2.3 us | 5.1 ms |

The reads phase was 125.4 s (22 ms a frame); about 50 s of it (8.9 ms a frame) was timed by
nothing. **Can the write watch cover descriptors, buffers and indices exactly?** Yes, by the
rule accepted for textures and streams: each use looks at its own range, and bytes kept since
a stamp with no page of the range reported written since are memory as of the look. **But it
doesn't pay:** a look (2.3 us) costs more than a descriptor read (1.05 us, almost all of it
the `ReadProcessMemory` call) or a buffer read (1.45 us); only indices could gain, at most
about 2 us a read (2.7 s, 0.5 ms a frame), and only for ranges that didn't change. **The lead
agreed: they are not watched.** Approved instead: (a) count a draw's reads of exactly a range
it already read (they can be answered from its first read under the accepted once-per-draw
rule, identical ranges only, so a reused read is never newer than what is reached through
it); (b) timers for the untimed 50 s.

**(a) and (b), built (`b67f812`).** `measured/same_draw.rs`: from the start of a draw's
program loads (`stages::load`), a read of a place (kind, address, length) the draw read before
is counted with its bytes and time, per kind, in a line `again in the same draw`. Timers:
`index ranges` (`Reach::new`'s least and greatest index), `stream words` (integer streams made
into words), `texture set-ups` (a T#'s key, view and byte count), `pool takes`; `play.py
summary` lists them. Tests: `measured/tests/same_draw.rs` (exact repeats only, per kind, a new
draw starts from nothing, counted with bytes through `read`), `renderer/tests/pool.rs`
`takes_and_index_ranges_are_timed`. Gate: 2,066 workspace tests, the script tests.

**Seen while timing:** `Reach::new` found the least and greatest index with two passes over a
draw's indices, each folding every byte; Neptunia reads 19.6 GB of indices in the window.
`index_range.rs` does it in one pass over whole indices; `tests/index_range.rs` checks it
against the two passes for both widths, every length up to 4,099 bytes of random indices,
trailing partial indices, the extremes, and none.

### The measuring run for step 2, (a) and (b) (`20261202-122533-cpuparts`, 12:25:33)

On the lead's quiet turn: `b67f812`'s release host (`ea233062...`; its `again in the same
draw` lines show it is this build), image `cc3c75ea...` unchanged, `play.py
neptunia-battle`, 1,500 s. Route done at 260 s, quit at the limit, exit code 0,
`test_run_used` 0, 0 refusal, fault or stop lines; load 20% mean (19 to 23%). Over 395 to
1,495 s, against `cpurel`:

| | `cpurel` (`e40731f`) | This run (`b67f812`) |
|---|---|---|
| **fps** | 5.15 (5,665 flips) | **5.65** (6,210 flips in 1,099.9 s) |
| Submit time a frame | 78 ms (442.9 s) | **62 ms** (386.1 s) |
| Row medians | 191 to 196 ms | 175 to 179 ms |
| `release-parts` | 62.4 s | **0.0 s** |
| Device set-ups | 37.5 s | **19.3 s** |
| Reads phase | 125.4 s | 149.3 s (more frames; 24.0 ms a frame against 22.1, with the new timers' cost) |
| Batches | 151.3 s | 142.0 s |

**(a), the repeats in one draw**, over the window: descriptors 3,409,290 of 27,615,870 reads
(12%, 109 MB, 3.9 s); buffers 1,875,420 of 8,569,800 (22%, 251 MB, 2.4 s); none of the other
kinds. Answering them from the draw's first read would save at most about 6.3 s, **1 ms a
frame (1.6% of submits)**: not built.

**(b), the untimed rest of the reads phase**, now timed: **index ranges 33.9 s (5.5 ms a
frame)**, stream words 6.5 s, pool takes 4.8 s (10.6 M takes, 0.45 us each), texture set-ups
2.5 s. The index ranges are the two-pass scan, replaced by one pass in `d7e6cef`.

### The measuring run for the index range (`20261202-125506-cpuindex`, 12:55:06)

The lead's quiet turn: `d7e6cef`'s release host (`76a3b57e...`; its `index ranges` timer
shows the new pass), image `cc3c75ea...` unchanged. Route done at 257 s, quit at the limit,
exit code 0, `test_run_used` 0, 0 refusal, fault or stop lines; load 20% mean (19 to 22%).
Over 395 to 1,495 s: **5.83 fps** (6,352 flips in 1,089.1 s), submits 356.8 s (**56 ms a
frame**, from 62), row medians 168 to 174 ms. **Index ranges 3.3 s** (from 33.9 s: 2.2 us a
draw against 22.8), the reads phase 118.3 s (18.6 ms a frame, from 24.0). Batches 144.6 s
(22.8 ms a frame), device set-ups 19.3 s, watch looks 31.8 s, stream words 6.6 s, pool takes
4.6 s.

**This wave, on a quiet machine:** 4.97 fps (`8cfa5fc`) to **5.83** (+17%): part images kept
(5.15 to 5.65; the release split's own run was 5.15) and the one-pass index range (5.65 to
5.83). What is left of a frame's 56 ms of submits: batches 23 ms (end-of-pipe waits about
11, full batches 20 ms each), reads 19 ms (looks 5, descriptors about 5, buffers 2), programs
3, device set-ups 3.

### Step 4: `BATCH_DRAWS`, from the numbers (not run)

In `cpurel`, full batches were 5,665 of 725,120 draws (128 each, one a frame: GPU 8.73 ms and
waited 11.7 ms each), and end-of-pipe batches 50,985 of 934,725 draws (about 9 a frame, 18
draws each: GPU 0.79 ms, waited 1.66 ms each). A batch is submitted and waited for before the
next is recorded, so a higher limit saves only a full batch's fixed cost, about 0.9 ms
(waited less GPU, from the end-of-pipe batches), on one batch in two at 256: **under 0.5 ms
of a 194-ms frame.** It risks the other limits: every part of a target counts as an image
(`BATCH_IMAGES` 256) and every sampler too (`BATCH_SAMPLERS` 1,024), so twice the draws
would end batches on those more often, and twice the draw memory (`FULL_DRAW_BYTES`). Not
worth a run on its own: the end-of-pipe flushes (about 15 ms of waits a frame) and recording
while the previous batch runs are where batch time can come from.

## G38: Tetris on main, measured on a quiet machine (2026-12-02)

**The quiet run** (`20261202-105302-g38quiet`, 10:53 to 11:03, the lead's quiet turn: the nxrs
Yoshi agent paused, nothing else on either GPU): main `6e7603f`'s release host (`60052987...`, built in
`psxrs-cpu`), `target\packages\tetris` (image `cb685fbc...`, `tetrisg37b`'s, unchanged after),
`play.py tetris-gameplay`. The route by itself (done at 150 s), quit at the limit, exit code 0,
`test_run_used` 0, 0 refusal, fault or stop lines. Machine load 12% mean (12 to 14%) over the
window. Over 200 to 590 s: **20.94 fps** (7,979 flips in 381.1 s); row medians 58 to 60 ms to
330 s, then 41 to 42 ms. Flips per 10-s row in gameplay: 166 to 171 to 300 s, then 230 to 240.
`tetrisg37b` (the G37 host, **with** the validation layer, which only slows a run) had 293 to
294 a row, frame median 33.5 ms. So the drop isn't the load: the best rows here are about 24
fps against 29.4.

**The bisect's first point, the G37 merge itself** (`20261202-111648-g38at54c`, 11:16 to 11:27,
the same quiet turn): `54c74f7`'s release host (`2ed4d130...`, built in a detached worktree), the
same image `cb685fbc...`, the same scenario. Route done at 147 s, quit at the limit, exit code 0,
`test_run_used` 0, 0 refusal, fault or stop lines; load 13% mean (12 to 16%). Over 200 to 590 s:
**21.71 fps** (8,488 flips in 390.9 s); row medians 56 to 59 ms to 330 s, then 40 to 43 ms;
flips a row 171 to 183 to 330 s, then 233 to 246.

**Verdict: no regression since G37.** The code that `tetrisg37b` measured gives the same rate
as main on a quiet machine (21.7 against 20.9 fps, within 4%, the same row shape and the same
41 to 42 ms medians), so none of the merges since (`641682d`, `100d6c5`, `8cfa5fc`) slowed
Tetris; the second bisect point (`641682d`) was not run, since it sits between two equal ends.
`tetrisg37b`'s 29.4 isn't reproduced by its own code. It differed in two ways: the validation
layer was on, and one 600-s watch doesn't reach the same game state each time (the rate here
changes at 330 to 340 s with what is on screen). Tetris on main is about 21 fps over this
window, about 24 in its later rows.

## W-BATCH sampler: what thread 1's lifted code does (2026-12-02, branch `wave-sampler`, base main `0edcebd`)

The brief is the lead's (its first version is in `wave-overlap`'s BATCH.md, "Brief for the next
agent"): Neptunia's battle runs at about 6.1 fps, thread 1 makes the flips and spends 85 to 91 ms
a frame in lifted code outside HLE, and thread 104 yield-spins about 25,000 times a second.
`PSXRS_LIFT_WHERE` sees a thread only inside an import. An opt-in sampler, then one quiet run;
the top-20 table goes to the lead before any fix.

### Plan (written before the code)

1. **Host address to lifted function.** `lift-image.exe` already carries a COFF symbol table
   (`llvm-nm` on Neptunia's image: 45,542 symbols, 44,322 of them `f_<guest address>`), and it is
   linked at a fixed base (`--image-base 0x180000000`, `--disable-dynamicbase`). So the map is
   read from the image itself: no linker `.map`, no relink, **and the image hash doesn't
   change**. A pure reader of the PE headers and the symbol table gives a sorted table of
   function starts; a RIP maps to the last start at or below it, inside the code section.
2. **The sampler** lives in the host (`lift-run`), not in the runner, so the image stays exact.
   `PSXRS_LIFT_SAMPLE=1,104` (off by default) starts one host thread. About every millisecond (a
   high-resolution waitable timer, so the machine's timer resolution isn't changed) it suspends
   each chosen guest thread, reads RIP, resumes it, and only then records the sample (nothing is
   allocated or locked while a thread is suspended). Win32 calls are only in
   `services/platform`.
   - **Which OS thread is guest thread N.** The runner keeps `ThreadContext {id, cpu}` in one TLS
     slot for every guest thread (`runner_c.rs`; the same lookup `PSXRS_LIFT_WHERE` and the fault
     report use). The sampler reads each guest-process thread's TEB TLS slots, finds the slot
     where the process's first thread holds id 1, and reads every thread's id from it. A test
     guards the runner text this depends on.
   - **HLE share.** The host marks a guest thread as inside an import (which one, and its guest
     call site) from the moment its request is read until it is answered. A sample taken then
     counts as HLE, under that import and call site.
   - **Output:** every 10 s a `lift sample <ms> ms: thread=<id> ...` line per thread with its
     samples, HLE share and top 20 (guest address or runner symbol, count and share), and the
     same for the whole run at exit.
3. **Tests:** the reader on a PE built in the test (a known function's offset gives its `f_`
   name); the sampler on a host test thread spinning in a known function (most samples land in
   it); the HLE mark; the guarded runner text.
4. **One quiet Neptunia run** with this host in a copy of the package (relinked with the host
   only: the image is not linked again, so its hash stays `cc3c75ea...`), after the lead gives
   the quiet turn. The top-20 for thread 1 and thread 104's findings go to the lead first.

What would disprove the approach: the image's symbols not covering the hot code (samples landing
between functions, or in `lx_*` helpers), or the sampler costing more than a few percent of the
frame rate (compared with main's 6.09 fps).

### Built (`67f78dc`)

- `sampler/symbols.rs`: the PE headers and the COFF symbol table (external and static symbols in
  code sections), giving a sorted table; a RIP gives `Lifted(guest address)`, a runner symbol, or
  `Outside`. On Neptunia's image it holds 45,355 functions, and it agrees with `llvm-nm`.
- `services/platform/thread_sample.rs` (threads of a process with their TEBs; suspend, RIP,
  resume) and `ticker.rs` (a high-resolution waitable timer).
- `sampler/identify.rs`: the runner's TLS slot found by its contents (thread 1 holds id 1, every
  set value a distinct guest id with a `Cpu`). `sampler/marks.rs`: the import each guest thread
  is in, set when the host reads its request and cleared after the call, **before** the answer
  is written. `sampler/tally.rs` and `sampler/run.rs`: the counts and the lines.
- The import-index helpers moved from `lift_protocol.rs` to `lift_protocol/imports.rs`, which
  keeps that file within its 200 lines.
- **The image isn't changed or relinked:** `play` runs the host in-process (`--exe`), so the run
  used main's package read-only (`cc3c75ea...`, `image_unchanged: true`).

### Tests

13 new: the reader on a PE built in the test (`f_` names at their offsets and inside, runner
names, data and other modules outside, refusals); an opt-in check against a real image
(`PSXRS_SAMPLE_IMAGE`, `PSXRS_SAMPLE_EXPECT`, run on Neptunia's for two `llvm-nm` pairs); a host
thread spinning in a known function (at least 285 of 300 samples in it, then 50 of 50 HLE while
it's marked); a thread's `TlsSetValue` read back from its TEB at `TEB_TLS_SLOTS`; slot
identification (one slot, none, two); the switch's parsing; the marks; and the runner text that
identification depends on. Gate: fmt, clippy `-D warnings`, 2,080 passed, 38 script tests OK.

### The run (`20261202-160344-sampler`, 16:03:44, the lead's quiet turn)

`play.py neptunia-battle --exe <this host> --env PSXRS_LIFT_SAMPLE=1,104`. Its own line
`lift sample: threads [1, 104] every 1000 us, 45355 image functions` confirms the build. The
route was done (part 3 at 252 s). **At 1,462 s the harness quit the run because the owner started a
shadPS4 game on GPU 1** (exit code 0, `image_unchanged` true), so the window is **395 to 1,450 s**.
**5.98 fps** (6,274 flips in 1,048.4 s; main 6.09), so the sampler costs about 2%. 644 samples a
second per thread, not 1,000 (the tick plus two suspensions); they are spread evenly in time, so
the shares hold. The `total` lines weren't written: a quit run ends without `DONE`. These
numbers sum the 105 rows' top-20s (each row's tail beyond 20 places is left out; the kind shares
are exact).

**Thread 1** (676,488 samples; a frame is 167.1 ms):

| Where | Share | ms a frame |
|---|---|---|
| **outside**: system code, not inside an import the host is answering | **37.1%** | **62.0** |
| HLE `sceGnmSubmitCommandBuffers` (`zwY0YV91TTI`) from `14088d7a1` | 33.7% | 56.3 |
| HLE `sceKernelWaitEqueue` (`fzyMKs9kim0`) from `1407498d1` | 5.0% | 8.4 |
| HLE `scePthreadCondWait` from `14204be99` | 4.6% | 7.7 |
| HLE `sceGnmUpdateVsShader` from `1408603be` / `UpdatePsShader350` from `140860275` / `DrawIndex` from `14085f248` | 1.3 / 1.2 / 1.0% | 2.2 / 2.0 / 1.7 |
| runner `lx_dispatch` | 0.8% | 1.3 |
| HLE mutex unlock / lock (`1420525d1`, `142051721`, `14204e061`, `14204ec2e`) | 0.7% each | 1.2 each |
| `f_14071c940` | 0.5% | 0.9 |
| HLE `5uFKckiJYRM` from `1408601b5`, `sceGnmSetVsShader` from `1408602de`, `sceVideoOutSubmitFlip` from `1407498b8` | 0.4 / 0.4 / 0.3% | |
| `f_14072c9d0`, `f_14088b3b0`, `f_1405f8d20`, `f_14072d5d0` | 0.3 / 0.3 / 0.2 / 0.2% | |
| runner `lx_materialize`, `f_14088bff0`, `GGsn7jMTxw4`, runner `transact`, `f_142042442` | under 0.2% | |
| **all lifted code** / all runner / all HLE | **8.8%** / 2.3% / 51.8% | **14.7** / 3.8 / 86.6 |

**So thread 1 isn't paced by lifted code** (about 15 ms a frame, spread thinly; the top function
is 0.5%). Its time "outside HLE" (85 to 91 ms by the HLE lines) is mostly **outside**: 62 ms a
frame of system code outside any import the host is answering. Thread 1 makes about 11,900
imports a second (119,000 in a 10-s progress row: 30,700 mutex locks, 30,700 unlocks, 14,600
VS and 14,000 PS shader updates), so that is **about 31 µs per import**. Thread 104's is the same
(73.0% outside at 24,600 imports a second, about 30 µs each). The likeliest reading, **not yet
proven**, is that "outside" is the import round trip outside the host's call: the request line's
transit and its wait for the host's one reader thread (583,000 imports per 10 s from all threads
go through it, 212,000 of them thread 104's yields), the hand-off to a worker, the answer's write
(the mark is cleared before it), and the guest thread's wake-up in the runner. Samples outside
the image aren't attributed to a module or a caller yet, and that is what would prove it.

**Thread 104** (676,488 samples): outside 73.0%, HLE 23.3% (`scePthreadCondWait` from
`14204be99` 11.8%, **`scePthreadYield` (`T72hz6ffq08`) from `14204c349` 9.6%**, mutexes about
2%), runner 1.6%, **lifted 2.1%** (`f_140677580` 0.3%, `f_14204c340` 0.2%, `f_142042442`,
`f_1405f80e0`, `f_1408a3110` 0.1% each). **What it spins on:** `f_140677580` (read from
`generated/chunk_00132.c`) is a worker loop. At `140677672` it reads a vector's begin and end at
`[obj+0x4e0]` and `[obj+0x4e8]` (72-byte entries: the difference is divided by 72) and a byte at
`[obj+0x4f8]`. While the vector is empty it calls `f_1408a3110`, then `f_142000438`, then the yield at
`14204c349`, and reads them again; a byte at `[obj+0x578]` ends the loop. So it polls an empty job
queue between yields. **Thread 1 doesn't wait on it by spinning:** `f_140677580` and the yield never
appear in thread 1's samples. Its waits are `sceKernelWaitEqueue` (8.4 ms a frame) and
`scePthreadCondWait` (7.7 ms) at the same libc site that thread 104 uses, so which condition variable
it waits on isn't shown. What 104 costs thread 1 is indirect: its 21,000 yields a second are 36%
of all the requests on the host's one reader.

Raw output: the run folder's `player.out.txt` was deleted after these numbers were written.

### The round trip, measured (no title run: the owner is playing)

The lead asked for proof of the round-trip cost. `lift/tests/round_trip` (opt-in,
`PSXRS_LIFT_BENCH=1 cargo test --release -p cli --bin psxrs-build round_trip -- --nocapture`)
builds a title from `main.c` and runs it through the real build, runner and host, in-process.
Main locks and unlocks one mutex 3,000 times each. In case 2, a second thread yield-spins
meanwhile, as thread 104 does. The guest stamps each call with `rdtsc` (lowered to the host's),
passed in rsi and rdx, which those functions don't read. The host stamps the same requests at
each of its steps (`lift_protocol/transit.rs`, enabled only by the test). Two runs at
below-normal priority, the owner's game running on GPU 1; medians in µs:

| Step | Case 1 (runs 1, 2) | Case 2: yield-spinner at 20,600 to 20,900 imports/s |
|---|---|---|
| Request to the host's reader (runner `transact`, `printf`/`fflush`, pipe, reader wake) | 9.1, 9.2 | 9.7, 12.6 |
| The reader's queue to the main loop (`mpsc`, wake) | 3.8, 4.0 | 3.6, 3.9 |
| Hand-off to a worker (parse, `workers.run`, wake) | 5.3, 5.3 | 6.2, 5.1 |
| **The call** (`scePthreadMutexLock`/`Unlock`) | **1.9, 2.4** | 1.9, 2.3 |
| Answer written (format, lock, `writeln`, flush) | 4.2, 5.7 | 4.5, 7.3 |
| Answer to the guest (pipe, runner reader wake, condition-variable wake) | 12.3, 5.4 | 7.5, 8.8 |
| **Whole round trip** | **38.5, 33.8** (means 44.9, 39.2) | **35.7, 42.1** (means 43.0, 45.3) |

**So it's proven.** An uncontended mutex call costs about 2 µs, and its round trip costs 34 to 42
µs. Five thread wake-ups in series (the host's reader, main loop and worker, the runner's
reader, the guest thread) and two pipe writes take the rest, about 4 to 9 µs each. That matches
the run's 31 µs per import outside the host's call (and the host-side hops inside it). **A
yield-spinner costs thread 1 little here** (0 to 8 µs a call, within the runs' spread). In
Neptunia, all threads together make 58,000 imports a second, not 21,000, so contention may matter
more there, but **it isn't the main cost: the bare path is.** Thread 1 makes about 1,990 imports a
frame, which at about 33 µs of overhead each is about 66 ms a frame.

### Design (sent to the lead; nothing built)

What each would save of thread 1's 62 ms a frame, from about 1,990 imports a frame (about
1,025 mutex locks and unlocks, about 480 shader updates, and draws):

| | Change | Saves (thread 1, a frame) | Cost | Exactness |
|---|---|---|---|---|
| E | The guest spins on its answer for some µs before its condition-variable sleep (runner only) | 10 to 18 ms (the answer's last wake) | smallest: a few lines in `transact`, a relink | exact: same calls, timing only |
| D′ | The reader hands a request to a worker itself, with no main-loop hop | about 8 ms | small, host only | exact; the order per guest thread is kept, since calls are synchronous |
| D | A channel per guest thread, its reader calling the registry | about 18 ms, plus any contention | medium | exact, as D′ |
| B | Gnm command writers (shader updates, draws) answered in the image | 17 to 21 ms | medium: a C port of `os`'s writers | exact only with a differential test, byte for byte against `os`, on generated inputs |
| A | Uncontended mutex lock and unlock answered in the image | about 36 ms | **largest risk**: mutex state, and the condition variables that release it, move into the image | hard: recursive and error-checking kinds, owners and timed waits must match `os` |
| **C** | **A shared-memory slot per guest thread with binary arguments, spin-then-wait on both sides, and one host worker per guest thread calling the registry** (no reader, no main loop, no text) | **about 55 to 60 ms** (a round trip of a few µs instead of about 35) | largest build: runner transport, `services/platform` shared memory, protocol version, relink of both packages | **exact by construction:** the registry gets the same `Call`s with the same arguments, and each thread's order is kept |

**Recommendation: C**, measured with this benchmark first (the target is under 5 µs a round trip),
then Neptunia. E is a cheap first step that shows whether spinning pays before C is built.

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
outlives the draw command buffer that opened it:** the end of each one flushes (`BufferEnd`), so a
submit with several buffers has at least one batch for each. The submit call holds the renderer
and presenter locks until its last flush. `take_flushes()` counts the batches and their draws for
each reason.

| Case | Handling |
|---|---|
| End-of-pipe and end-of-shader writes, and interrupts | flush before the write or the event |
| `WAIT_REG_MEM` | flush before the first look |
| The end of each draw command buffer, or a stop in it | flush |
| `WRITE_DATA`, DMA | no flush. They don't say that earlier draws are done, and no draw reads guest memory after it is recorded. They run on the CPU in packet order, so later draws see them and earlier ones don't |
| Constant engine dumps and counters | no flush, for the same reason: each recorded draw has its own copies, so a counter may move on. Anything kept is compared with memory at each draw |
| Cache events, `ACQUIRE_MEM`, `PFP_SYNC_ME` | no flush: barriers order the draws, and guest memory never holds what they drew |
| Flips, captures, frame dumps | the submit's final flush comes before its frame dump and before its locks are released. Showing or reading a target also flushes first |
| The same target drawn again | a barrier, even when the layout stays the same. Without one, two rendering passes are unordered |
| A target (colour or depth) sampled, or partly copied, after it was drawn | a layout change with a full barrier, from the layout tracked in recording order |
| A draw that samples its own target | refused by name, before anything is recorded for it |
| Clears | recorded inside their draw, as now |
| A new target | zeroed in full on its own commands, which are waited for before `ensure` returns, so before the batch that uses it is submitted. Attachments always load |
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
| **PS5 draws** | `draw` and `draw_counting` flush what is open, record one draw, and flush it before they return. So a counted draw is always alone in its batch, and HTILE reads stay in order around draws. Only counted draws and rectangle lists make queries; normal draws don't. Since W-HTILE, only a clear on a surface with HTILE is drawn this way; a depth test on one is checked when it is recorded and joins the open batch (`docs/waves/TETRIS.md`, W-HTILE) |

## W-BATCH/X9 option C takeover (2026-12-02, `wave-sampler`, WIP `19bb4b6`)

### Bounded plan (before corrective code)

The existing WIP is retained and investigated. This slice owns only the build crate's import
transport and sampler, with synthetic workloads. The hypothesis is removal of the measured
34–42 us round trip; the target is a median below 5 us, reported as missed if it is missed.
R3 is running in another tree: measurements here are provisional until repeated on a quiet CPU.

1. Audit the shared slot publication/wait protocol, binary layout and resource ownership.
   Correct shutdown to wake both peers, handle worker startup failure, and release workers,
   mappings and event handles. Keep bounded spins followed by waits and existing registry calls.
2. Bump the package protocol and guard the C/Rust layout. Keep the control pipe for host-to-guest
   callbacks and memory operations: nested callbacks must still be serviced while imports wait.
3. Exercise actual synthetic runners for round trips, nested callbacks, thread exit/destructors,
   fault during an outstanding call and quit with outstanding calls. Add targeted transport
   tests for idle waits, wake/stop races and cleanup, with bounded failure deadlines.
4. Run fmt, clippy with warnings denied, workspace tests, Python script tests with
   `PYTHONDONTWRITEBYTECODE=1`, runner opt-ins and `PSXRS_LIFT_BENCH=1`. Record exact results and
   actual medians here. Leave tested modifications in this worktree for review.

Expected files: `crates/build/src/constants/{slots,relink}.rs`,
`services/platform/slots.rs` (split mapping ownership from slot operations if needed),
`cli/lift_run/lift_protocol{.rs,/{slot_workers,channel,image,serve}.rs}`,
`lift/runner_transport_c{.rs,/slots.rs}`, protocol/runner tests under `lift/tests/`, the
`lift/tests/round_trip/` benchmark if measurement needs correction, and this document.
No title speed or gameplay acceptance is implied by this bounded slice.

### Built

The retained WIP now passes the default gate. Package protocol is **2** (slot layout stays 1).
The C compiler checks slot size, payload offsets and the header offset; real C/Rust round trips
check the payload. Both peers still spin for at most 25 us before advertising and rechecking a
wait. Stop now signals guest answer events as well as host request events, and the guest checks
stop before publishing, while spinning and before waiting. Guest mapping handles are closed
after mapping; partial event opens are cleaned up; retiring threads close their two event handles.

Host mapping ownership moved to `services/platform/slots/mapping.rs`. Slot indices are bounded
before pointer access. Worker-spawn and bad-import-index errors reach the protocol loop instead
of silently abandoning the request. Routing errors use lifecycle cleanup; a child guard reaps
the image even if setup fails. Slot workers are joined after lifecycle stop, rather than silently
detached at a fault timeout. **The long-sleep limitation below prevents unconditional shutdown
acceptance.** Registry call semantics were not changed.

Changed files, relative to `crates/build/` (plus this document):
- `src/cli/lift_run/lift_protocol.rs` and
  `src/cli/lift_run/lift_protocol/{context,faults,image,slot_workers}.rs`;
- `src/constants/relink.rs`;
- `src/lift/runner_transport_c.rs`, `src/lift/runner_transport_c/{slots,destructors}.rs`;
- `src/lift/tests/{relink_protocol,runner,runner_threads,runner_slots}.rs`,
  `src/lift/tests/round_trip/{mod.rs,lifecycle.rs,lifecycle.c}`,
  `src/lift/tests/unwinding/mod.rs`;
- `src/services/platform/{mod,cpu_time,slots}.rs`,
  `src/services/platform/slots/mapping.rs`, `src/services/platform/tests/slots.rs`;
- `tests/lift_package/mod.rs`, `tests/lift_protocol_version.rs`.

### Tests

- **Platform slots:** 2,000 ordered publications, every integer/XMM/stack/TLS field and response;
  delayed publications force the host into its wait. Retirement wakes that waiter. Stop signals
  both directions. Dropping the final mapping owner makes its name impossible to reopen.
- **Real C runner:** main's import remains outstanding through two nested callbacks, whose
  own imports return integer and floating-point results. Both callback threads retire, including
  their destructor requests. A guest asleep beyond its spin wakes on stop. A real access violation
  ends the process with two imports outstanding; main's normal exit also ends a waiting callback.
- **Full build/host/runner lifecycle:** a lifted synthetic ELF makes nested `pthread_once`
  callbacks, then places a worker in a real condition wait. Main's acquisition of that worker's
  mutex proves the condition wait has released it inside the host. Three endings (normal exit,
  missing import, access violation) repeat three times. Each run must finish within 5 s; a
  subprocess watchdog bounds the complete fixture at 30 s. Live process handles and threads
  must match after each round. A protocol-1 package is rejected before execution.
- **Existing tests:** adjusted two source-match boundaries to exclude the new slot preamble or
  retain `retire_slot`; their behavioral assertions remain. Synthetic CLI manifests now record
  protocol 2. The real CLI rejects protocol 1 and 3 and executes protocol 2.

New lifecycle tests were not run on a separate old-code checkout; no before/after failure claim.
The first WIP clippy failed on unused CPU instrumentation, IDLE, and an indexed loop. The first
style gate found WIP files over their limits. Both are corrected. Default tests then exposed the
old report-region match and protocol-1 fixture assumptions; those failures are corrected too.

### Verified

Commands ran in `D:\Projects\psxrs-sampler` (PowerShell; opt-ins set only in their command):

| Command | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0; no output |
| `cargo clippy --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --quiet` | exit 0; every test program passed |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p "test_*.py"` | exit 0; 38 tests, 25.251 s |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build slots -- --nocapture --test-threads=1` | exit 0; 7 passed (initial targeted run) |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build slot_host_lifecycle -- --nocapture --test-threads=1` | exit 0; parent and watchdog child passed; nine runs |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build lift::runner -- --test-threads=1` | exit 0; 35 passed, 27.12 s; includes final integer/float slot test |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build exceptions_and_longjmp_match_the_host -- --nocapture --test-threads=1` | exit 0; 1 passed, 9.63 s; whole/piece functions, single/split images |
| `$env:PSXRS_LIFT_BENCH='1'; cargo test --release -p cli --bin psxrs-build an_imports_round_trip_step_by_step -- --nocapture --test-threads=1` | exit 0 twice on the final source; 1 passed each, 0.66/0.65 s |
| `git diff --check` | exit 0 |

The initial broad opt-in command (`PSXRS_LIFT_PROBE=1`, all bin tests, one test thread) exceeded
the 120 s tool limit after reporting the unwinding test failed. The cause found in source was its
old destructor-removal match, invalidated by WIP's retirement insertion. The corrected test's
individual run above passes. The broad command itself is **not counted as passed**. After its
timeout a process query found no matching cargo, test-bin, clang or lift-image process.

**Cleanup measurements:** the platform-only run observed 170 handles before mapping, 684 with
the mapping/events, and 170 after release. The isolated full-host fixture measured **186 handles
and 5 threads after each of its three rounds**, with equality asserted. Its last run took
19.6–103.9 ms per case. These are actual OS queries; the pre-existing printed `leaked-*=0`
metrics are fixed text and are **not** used as evidence. The idle platform test saw its host wait
flag set and 15.625 ms family CPU over 100 ms wall; that coarse reading is not an idle CPU bound.

**Round-trip measurement (lift, synthetic, instrumented):** each case has 5,999 complete stamped
round trips from 3,000 mutex locks and unlocks. Final two repeats:

| Case | Median us | Mean us | p90 us |
|---|---|---|---|
| Alone, repeat 1 / 2 | **1.7 / 1.7** | 1.8 / 1.8 | 1.8 / 1.9 |
| Yield-spinner, repeat 1 / 2 | **2.3 / 2.3** | 2.7 / 2.6 | 3.0 / 2.8 |

The initial run before the added tests measured 1.6 us alone and 2.0 us with the spinner. The
historical pipe baseline above is 33.8–42.1 us; it was not rebuilt in this slice. Instrumentation
is still enabled, including its record locks. The whole round-trip interval is guest stamp to
guest stamp; individual step medians do not sum, and the post-publication host stamp can race
the guest's return (the existing step report saturates negative subintervals at zero).
**Under 5 us in these runs, but speed acceptance remains provisional:** R3 shares the CPU and
no quiet-machine reservation/load proof was obtained. No title FPS saving is claimed.

### Unproven / next steps

1. **Shutdown blocker outside this slice's ownership:** `os/src/startup_sleep.rs` and
   `startup_process_time.rs` use `std::thread::sleep`; `Registry::stop_lifecycle()` cannot wake
   those sleeps. Joining all slot workers therefore waits for any such sleep to expire. The
   former fault-timeout path could instead detach a worker and retain its registry/mapping.
   Neither behavior meets unrestricted prompt-shutdown plus no-leak acceptance. A small
   lifecycle-cancellable sleep follow-up in `os`, with long-sleep shutdown tests, is needed
   before this transport has full lifecycle acceptance. No OS files were changed here.
2. Repeat the benchmark in a coordinated quiet CPU window before speed acceptance; then obtain
   approval for relinked package copies and the title runs. No games or GPU suites ran here.
3. Worker creation failure and partial Win32 allocation failure have cleanup paths but were not
   fault-injected. Actual front-window quit with this transport was not driven; tested endings
   are slot stop, main exit, import fault, guest fault and the existing CLI child/host lifetime.

### Slips

No repository edit/ownership rule was broken: patches were one file per call; cargo fmt was the
only bulk rewrite. One PowerShell command failed to parse before execution (assignment after
`&&`); corrected and rerun. No commit, merge, push or ledger edit was made.

### Questions

May the next bounded slice include lifecycle-cancellable HLE sleeps in `os`? The current
build-only scope excludes that fix. Recommendation: authorize that narrow follow-up; preserve
ordinary sleep behavior and cancel only when the entire guest lifecycle ends.

## Option C continuation: cancellable waits and bounded title verification (2026-12-02)

### Plan before code (owner's extended scope)

1. Add a per-registry lifecycle sleep primitive, notified when the lifecycle ends. Route kernel
   and POSIX sleeps through it, retaining validation, normal return values and successful
   nanosleep remainder writes. Cancellation is a named lifecycle stop, never a successful sleep.
   Inspect other blocking paths reached by slot workers and correct lifecycle wake races in
   scope. Expected OS files: `registry.rs`, new lifecycle support, `startup_sleep.rs`,
   `startup_process_time.rs`, relevant synchronization support and tests.
2. Extend the synthetic full-host fixture to prove long-sleep quit/fault cleanup under 2 s,
   with actual handle/thread counts. Run the full gate, script tests, relevant runner opt-ins
   and repeated round-trip benchmark; commit this independently on `wave-sampler` after review.
3. Build the release host. Copy main's Neptunia and Tetris packages into this worktree's
   `target`, then relink those copies only. Inspect route checkpoints and use bounded existing
   `play.py` gameplay scenarios with isolated test storage, silent audio and no focus. Check
   `nvidia-smi` before starting; use GPU 1 if available, otherwise an idle GPU 0. Never wait for
   a quiet machine; record CPU load, GPU/bus, captures, actual gameplay FPS and fault/refusal/
   skipped-draw counters. Compare with recorded baselines, qualifying shared-load comparisons.
4. Record the results in this wave document, including blockers and remaining acceptance work;
   commit the report on this branch. No runtime_native, harness or graphics-core edits.

The owner's new direction authorizes branch commits and supersedes the prior no-commit and
quiet-machine restrictions. Main, pushes and ledger edits remain outside this worktree's work.

### CPU-only acceptance resume (17:35 grant)

The lead paused this wave after the restart, then assigned it the exclusive heavy CPU slot.
Main's updated AGENTS and delegation rules (`393d91b`) have been read. This acceptance pass
supersedes the title-run portion above: no GPU/window/device opt-ins, title builds, relinks or
title runs. Clear inherited `PSXRS_*` variables, run the default gate and Python tests, then
the explicit synthetic lifecycle/runner opt-ins and repeated benchmark. Record concurrent CPU
load without waiting for a quiet machine. Inspect and commit only this wave's build/OS/doc
changes on `wave-sampler`, and verify its owned processes have exited before releasing the grant.

### Built: CPU acceptance result

The earlier long-sleep blocker is addressed by the scope extension. Each registry now owns a
lifecycle cancellation object, shared by its clones. `stop_lifecycle` wakes sleeps before
notifying the existing synchronization state. Ordinary sleeps retain their full duration and
return values; a successful nanosleep still writes zero remaining time. Teardown returns the
existing named `lifecycle-stop` refusal, without pretending the sleep completed or writing a
success remainder. Sleep timeouts are chunked to avoid overflowing the OS wait on huge valid
timespecs; spurious wakeups recompute the remaining duration.

The blocking-call audit also found uncancellable rwlock and RUDP waits, and a possible lost
shutdown notification in the once wait. Foreign condition waits now check cancellation at most
50 ms apart while keeping their existing object locks and predicates. The WinMM audio queue
wait checks a lifecycle guard at its existing polling interval. Silent audio retains its normal
buffer pacing (at most 2,048 frames per call at 48 kHz); the guard prevents subsequent writes
from blocking after stop. Vblank already checks lifecycle stop between its bounded ticks.

Additional changed OS files: `src/registry.rs`, new `src/registry/lifecycle.rs`,
`src/startup_{sleep,process_time,rwlock,threads,audio_out}.rs`, `src/startup_rudp/poll.rs`,
`src/audio_out.rs`, `src/services/platform/audio.rs`, and new `tests/lifecycle_waits.rs`.
The build fixture `lift/tests/round_trip/lifecycle.{c,rs}` now covers six cases per round,
three rounds, with a **2 s** per-run bound. The original transport changes are retained.

### Tests: resumed grant

Every command below ran in `D:\Projects\psxrs-sampler`. Before each command group, inherited
PSXRS opt-ins were removed with this PowerShell prefix (environment only, no file edits):

```powershell
foreach ($name in @([Environment]::GetEnvironmentVariables('Process').Keys)) {
    if ($name -like 'PSXRS_*') {
        [Environment]::SetEnvironmentVariable($name, $null, 'Process')
    }
}
```

| Exact command after that prefix | Result |
|---|---|
| `cargo fmt --all -- --check` | exit 0, no output |
| `cargo clippy --all-targets -- -D warnings` | exit 0 |
| `cargo test --workspace --quiet` | exit 0, every program passed, including new lifecycle/normal-sleep tests |
| `$env:PYTHONDONTWRITEBYTECODE='1'; py -m unittest discover -s scripts -p "test_*.py"` | exit 0, 38 passed, 24.252 s |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build slot_host_lifecycle -- --nocapture --test-threads=1` | exit 0, parent and watchdog child passed, 18 cases, 2.86 s total |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build lift::runner -- --test-threads=1` | exit 0, 35 passed, 24.44 s |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build lift::late_run -- --test-threads=1` | exit 0, 1 passed, 1.38 s |
| `$env:PSXRS_LIFT_PROBE='1'; cargo test -p cli --bin psxrs-build exceptions_and_longjmp_match_the_host -- --test-threads=1` | exit 0, 1 passed, 9.47 s |
| `$env:PSXRS_LIFT_BENCH='1'; cargo test --release -p cli --bin psxrs-build an_imports_round_trip_step_by_step -- --nocapture --test-threads=1` | exit 0 three times, 1 passed each, 0.63/0.61/0.61 s; first release compilation 21.64 s |
| `git diff --check` | exit 0 |

The three new OS tests exercise all nine registered sleep forms, stop-before-sleep as well as
stop-during-sleep, both rwlock waiter kinds, unbounded RUDP poll cancellation, normal sleep
returns and unchanged/zero nanosleep remainders on cancellation/success respectively. Existing
time-of-day and RUDP tests retain input-validation and normal timeout checks. No test was
weakened to pass. The new OS tests were not separately run on the original source, so there is
no measured old-code failure claim. No new source correction was needed during this resume.

### Verified: timings and resource counts

The full-host fixture makes nested once callbacks before its worker waits. Cases 1–3 exercise
condition-wait exit/import-fault/access-violation; cases 4–6 exercise those endings during a
**60-second sleep**. On this resume the long-sleep cases took **121.2491–142.2989 ms**, including
the guest's deliberate 100 ms delay before ending. All 18 cases met the 2 s assertion.
Actual OS snapshots after each six-case round were **(185 handles, 5 threads)**, identical in
all three rounds. The pre-restart run had (189, 5); absolute counts vary between test processes,
and equality is asserted within each isolated run, not across restarts. Printed fixed-text
`leaked-*=0` fields are still not evidence.

**Benchmark: lift, instrumented, synthetic.** Three consecutive runs, each with 5,999 complete
round trips per case (guest stamp to guest stamp):

| Case | Median us, runs 1 / 2 / 3 | Mean us | p90 us |
|---|---|---|---|
| Alone | **1.7 / 1.7 / 1.7** | 1.8 / 1.8 / 1.9 | 1.9 / 1.8 / 2.0 |
| Yield-spinner | **2.1 / 2.1 / 2.1** | 2.4 / 2.4 / 2.4 | 2.7 / 2.5 / 2.6 |

**The replicated CPU benchmark meets the <5 us target.** Historical pipe measurements remain
33.8–42.1 us; that older build was not rerun. No title FPS projection follows from this result.

**Concurrent load, not a quiet-machine prerequisite:** Windows
`Get-Counter '\Processor(_Total)\% Processor Time'` sampled during the gate (15 samples, 2 s
intervals, 17:35:39–17:36:08) saw **14.26–100%** CPU, including our tests. A separate 40-sample,
1 s recording at 17:38:39–17:39:19 covered release compilation, all benchmark runs and their
tail: **14.24% mean, 0.40–92.87% range**. The overlapping samples at 17:39:00/01/02/03 were
26.63/9.61/7.21/3.99%; the first includes compilation ending. These coarse samples are not
per-call CPU measurements. Benchmark command starts were 17:38:38.718 (with compilation),
17:39:01.060 and 17:39:01.814, local time (UTC-05:00).
`Get-CimInstance Win32_Process` snapshots filtered for cargo/rustc/clang/psxrs/nxrs/shad/python/
py/opencode showed only OpenCode and our cargo/fmt commands; no other matching worker was seen
at those snapshots. This does not assert the absence of every possible background workload.
At **17:41:01** the final process query found no cargo/rustc/clang/LLVM linker, psxrs/lift-image,
synthetic one-image/native, or Python process. All commands and the load sampler had returned.

### Unproven

No GPU/window/device opt-in, game build, package relink or title run was launched in this grant.
Title regression checks and visual gameplay remain for a separately granted follow-up. Physical
audio-device cancellation, partial Win32 allocation failures and thread-creation failure were
not fault-injected. Arbitrary external host implementations and driver calls are not covered by
the synthetic shutdown bound. The documented old long-sleep blocker and quiet-machine waiting
requirement above are superseded by this implementation and the current resource rules.

### Slips

None in the resumed grant. The interrupted pre-restart Python run was not counted; the resumed
run passed with PSXRS variables cleared. Edits remain one-file patches (cargo fmt is the sole
bulk formatter). No main, push, ledger, runtime_native, harness or graphics-core change.

### Questions

None for CPU acceptance. Title work remains subject to the lead's next explicit resource grant.

## Option C title grant (2026-12-02, after `51b6a30` review)

### Plan and exact commands before launch

Exclusive heavy CPU and GPU grant: **GPU 1, PCI 00000000:04:00.0 only**. Tetris first (300 s),
then Neptunia (600 s), sequentially, with up to 30 s for each player's shutdown. No device suite.
Stop immediately on device loss/driver reset, with no retry and no second title after a reset.
The first `nvidia-smi` check at 17:43:50 showed bus 04 at 0% and 0 MiB with no processes.
Availability is checked again immediately before each run, including the harness's own checks.

Sources discovered: `D:\Projects\psxrs\target\packages\tetris` and `neptunia`.
Private destinations: `D:\Projects\psxrs-sampler\target\packages\tetris-slots` and
`D:\Projects\psxrs-sampler\target\packages\neptunia-slots`. No package-copy helper was found
in `scripts/`; use ordinary copies (no junctions/hard links), excluding junction traversal.
Record source image/manifest hashes before copying and compare again after the runs.

Commands from this worktree, with inherited PSXRS variables cleared as above:

```powershell
cargo build --release -p cli --bin psxrs-build
robocopy "D:\Projects\psxrs\target\packages\tetris" "D:\Projects\psxrs-sampler\target\packages\tetris-slots" /E /XJ /NFL /NDL /NP
robocopy "D:\Projects\psxrs\target\packages\neptunia" "D:\Projects\psxrs-sampler\target\packages\neptunia-slots" /E /XJ /NFL /NDL /NP
target\release\psxrs-build.exe relink --outdir target\packages\tetris-slots --priority below
target\release\psxrs-build.exe relink --outdir target\packages\neptunia-slots --priority below
```

Each build/copy/relink command has a 120 s bound; a blocking relink is reported instead of
starting a full game build. The image hashes are obtained after relink and substituted below:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 300 --label slots-tetris --image-sha256 <tetris-copy-sha256>
py scripts/play.py neptunia-battle --source D:\Projects\psxrs-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 600 --label slots-neptunia --image-sha256 <neptunia-copy-sha256>
```

The existing lift harness starts `play <copy> --test-run <run>/game`, silent, below-normal and
without focus; it verifies test storage, foreground preservation, bus 04 and owner-game exclusion.
Keep all route matching/settling/presses unchanged: Tetris's eight checkpoints through setup,
Neptunia's six through part3 and its checked skip dialogs. Its preflight takes two GPU looks
30 s apart; this is availability checking, not waiting for low CPU load. After launch, bound
each player by its authorized duration plus 30 s shutdown. Inspect gameplay captures rather
than treating route completion as proof, select only the established gameplay interval for
FPS, check changing frames/counters, fault/refusal/skipped draws, `test_run_used`, image hashes
and owned-process exit. Preserve captures in the normal ignored run folders; write evidence
and commands here, then commit this report on `wave-sampler`.

Build and copies completed: release build 5.41 s; robocopy copied 318 Tetris files (952.06 MiB)
and 402 Neptunia files (1009.44 MiB), no failures. Both relinks exited 0, using 155/192 kept
objects respectively. Final commands (each launched only after the preceding run is checked):

```powershell
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 300 --label slots-tetris --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
py scripts/play.py neptunia-battle --source D:\Projects\psxrs-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 600 --label slots-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
```

Release host SHA-256: `bb3fdb434134149667c9162ccff68c3092163c9062321bf0699b40d4dff59624`.
Harness stdout/stderr go to this worktree's ignored `build/slots-<title>-harness.{out,err}.txt`
so the agent can monitor the run and stop its own processes if needed. The player time limits
are 300/600 s plus at most 30 s shutdown, separate from the existing 30 s GPU preflight.

**Tetris preflight blocked:** harness PID 1012 (`py.exe`, 17:46:06); run folder
`build/play/20261202-174606-slots-tetris`. After both bus-04 availability checks passed, the
player exited 1 in 1.3 s, before a window, graphics line, route action or capture:
`test run refused: E:\Games\PS5\PS5JBPINAS-PPSA25646_TetrisForever-A0107-V0107:
The system cannot find the path specified. (os error 3)`.
`Get-PSDrive`/`Get-Volume` show no E volume. Checked available game directories on N, B, P and D;
P's PS5/games is empty and no alternate Tetris dump was found. No manifest/source substitution.
The launch tool timed out after 20 s while the harness was in its 30 s GPU preflight; the harness
continued and recorded this normal refusal. At 17:46:49 no py/python/player/image process remained,
and the System log query found no Display event 4101 since 17:43. This was not a device-loss run.
The authorized Neptunia source is present on P; proceed to that sequential run after cleanup.

### Built / tests (title grant result)

No product code changed in this grant. Release host and both private package relinks succeeded
as recorded above. This report does **not** satisfy the requested two-title gameplay/no-regression
acceptance: Tetris lacks its source volume; Neptunia's harness was interrupted before the route
completed. Neither title was retried. The CPU acceptance of `51b6a30` remains separate evidence.

### Verified: Neptunia's interrupted run

`build/play/20261202-190934-slots-neptunia`, command exactly as above. Before launch at
**19:09:34**, `nvidia-smi` showed bus 04 at 0 MiB/0%, no owner game. Harness launcher PID **23100**,
Python PID **27864**, player PID **27560**, guest image PID **22100**. Actual player argv:

```text
D:\Projects\psxrs-sampler\target\release\psxrs-build.exe play D:\Projects\psxrs-sampler\target\packages\neptunia-slots --test-run D:\Projects\psxrs-sampler\build\play\20261202-190934-slots-neptunia\game
```

Player started at 19:10:05; guest at 19:10:06. The log and nvidia-smi both identify **RTX 5090,
PCI bus 04/device 00**. No psxrs workload was listed on bus 02. Initial harness checks confirmed
silent test storage, unused window and unchanged foreground. Route checks passed notice twice
(41.1/41.3 s), create twice (44.3/44.4), title twice (54.4/100.6), part1 twice (112.9/159.2),
part2 twice (176.3/180.4), and both checked skip-dialog choices for parts 1 and 2.
The last harness action was Cross on part2's checked Yes dialog at 186.6 s. `run.log` records a
part3 capture at 189.36 s and the last automatic status request at 190.26 s. There is no
"route is done" line, no final `result.json`, and no normal harness completion report.

The detached launch command returned a tool timeout (20 s). Later, at 19:13:39 and 19:14:06,
process inspection showed the Python/launcher gone but player/guest still alive. Harness stderr
was empty. **Why the harness disappeared is not established.** It is not reported as a guest
fault or a transport hang. The still-running player was explicitly captured and closed through
its existing control pipe, not driven past unchecked route steps:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/quiet_play.py --send 27560 status
py scripts/quiet_play.py --send 27560 "capture captures\interrupted.png"
py scripts/quiet_play.py --close 27560
```

Status at 255.9 s: backend lift, lifecycle running, **frame 14847**, 60.2 instantaneous fps,
**focused 0, test_run_used 0, test_run_audio silent**, 18 input events and 46 captures before
the final capture. Quit was accepted at **256.59 s** and `run.log` records the shell closed at
256.60 s. The bounded waiter did not need to kill the player. By **19:14:22** all four recorded
PIDs were absent; another process check at 19:14:52 also found no Python/player/guest/compiler.
At 19:14:36 nvidia-smi listed no process on bus 04.

**Pictures inspected:** `game/captures/045-part2_yes.png` shows the checked story-skip dialog;
`046-part3.png` is a white transition; `interrupted.png` shows the moonlit story scene and the
dialogue "Both / Haaah!!", **not battle gameplay**. The captures and frame progression show
changing output and successful scripted input, but no controllable gameplay interval.

Read-only counter summary:

```powershell
py scripts/play.py summary build\play\20261202-190934-slots-neptunia 0 260
```

It reports **58.16 presented flips/s** (14,551 flips over 250.2 s of progress rows), row medians
about 16.7 ms, CPU load **11% mean (6–17%)** over recorded harness samples. This is explicitly
**startup/menu/story throughput, not gameplay FPS**, and cannot be compared to the historical
6.09 fps battle. Recorded GPU utilization samples were about 11–21%, memory up to 619 MiB;
the last load sample is at 182.2 s, so no whole-run CPU-load claim is made after harness loss.

**Fault scan:** before manual close, no import-failure/device-loss/draw-survey line was found.
After close the full output contains **one** import failure:
`sceVideoOutSubmitFlip ... gpu present: Vulkan surface capability query failed with
VkResult -1000000000` (`VK_ERROR_SURFACE_LOST_KHR`). It first appeared in the scan after quit;
the precise cause is not established. Do not call the run zero-fault. No `VK_ERROR_DEVICE_LOST`
line or System Display event 4101 was found by the queries covering this grant. No retry followed.
No draw-survey/skipped-draw report was found; write-watch lines do contain skipped **reads**,
which are cache hits and must not be mislabeled as skipped draws. An all-gameplay zero-refusal/
zero-skipped-draw result is unproven because gameplay was not reached.

### Package integrity

After cleanup, both copied image hashes still equal their post-relink hashes above. Main's
source image **and manifest** hashes equal the pre-copy readings:

| Main package file | SHA-256, unchanged |
|---|---|
| `tetris/lift-image.exe` | `cb685fbc67ae2dad3708c3afa1ebc4c5b195e1ab24f452bfac0ae01a3c1971ef` |
| `tetris/manifest.json` | `ad0545800b964794123af10e0a5b6006ad6d292626ffd02a4ddf77e0416bd15b` |
| `neptunia/lift-image.exe` | `cc3c75ea6b20080cbdb724304c629e67940fdc8ad3227ef89b549853384a1968` |
| `neptunia/manifest.json` | `4a65f0a5fa46552921edf08835be08c8f3276e5e3364cdd1c97eaae2c1da956d` |

### Unproven / next steps

Both gameplay speed/no-regression checks remain unmet. Restore or identify Tetris's source
volume before its next granted run. Neptunia needs a new explicitly granted run with the
harness kept alive through the whole route and duration (use a foreground command with a
sufficient enclosing timeout rather than this detached launch). Investigate the shutdown
surface-loss message separately; no graphics-core change was attempted. Keep the interrupted
run's raw output and captures for that diagnosis; no successful result file was fabricated.

### Slips

The intended roughly 30-minute wall-clock grant was exceeded: first check 17:43:50, Neptunia
launch 19:09:34, cleanup 19:14:22. The available evidence does not explain the long gap; no
continuous run or measurement is claimed during it. Both detached launch tool calls timed out;
the later harness loss left its player running until detected and explicitly closed. This launch
method did not provide the promised end-to-end supervision. The active allocation still named
W-BATCH exclusively when checked, but that does not excuse the deadline/supervision failure.
No GPU failure was retried, no main package was modified, and no GPU0 workload was launched.

### Questions

Where is the Tetris source previously on E, or can that volume be restored? Checked mounted
volumes and the available Games directories; recommendation: restore the original source
before scheduling another Tetris attempt. No additional title run is requested within this grant.

## Lead acceptance runs (2026-12-02, foreground supervision)

The source volume E: was available again at the lead's check. All agents were paused during
these sequential runs; only GPU 1, PCI bus 04, was granted. Both used the host and private image
hashes above. The lead reran fmt, workspace clippy, `cargo test -p cli -p os --quiet` and all
38 script tests successfully before title verification.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
py scripts/play.py neptunia-battle --source D:\Projects\psxrs-sampler\target\packages\neptunia-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 600 --label slots-lead-neptunia --image-sha256 09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5
py scripts/play.py tetris-gameplay --source D:\Projects\psxrs-sampler\target\packages\tetris-slots --exe D:\Projects\psxrs-sampler\target\release\psxrs-build.exe --seconds 600 --label slots-lead-tetris --image-sha256 986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c
```

Each terminal invocation had a 720 s timeout; no detached launches or automatic retries.

| Run | Observed state and performance | Lifecycle |
|---|---|---|
| `20261202-191805-slots-lead-neptunia` | Route complete 210.8 s; battle tutorial page 1/5 (`130-watch.png` inspected). 430–513 s progress window: 1,340 flips / 90.2 s of whole rows = **14.85 fps**, median frame 67 ms; CPU 15–17%. | 600.6 s, exit 0, image unchanged, test_run_used 0, 0 refusal/fault/stop lines. |
| `20261202-192932-slots-lead-tetris` | Route complete 159.4 s; `080-watch.png` shows falling-piece play. 180–290 s: 2,696 flips / 110.2 s = **24.46 fps**, CPU 6–9%. `100-watch.png` is GAME OVER: later 35–37 fps is not gameplay. | 600.7 s, exit 0, image unchanged, test_run_used 0, 0 refusal/fault/stop lines. |

Tetris's post-run report generation exceeded the 720 s terminal limit after the player exited;
its completed `result.json` was already written. Counters were recovered without rerunning:
`py scripts/play.py summary build/play/20261202-192932-slots-lead-tetris 180 290`.
After each run, process checks found no project player/guest/Python process and nvidia-smi
showed GPU 1 empty. The Neptunia interval improves on the historical 6.09 fps tutorial
checkpoint, but it is not free-control combat. Tetris's earlier broad 200–590 s baseline mixes
playing and game-over states; it must not be used as an exact active-gameplay comparison.
No same-session old-host A/B was run. Neither result closes X9 or proves physical pad input.

### S5 / P08a: resolved import handles (2026-12-03, runtime lane, branch `wave-runtime`)

Roadmap docs/11 §3.1 S5; docs/09 P08a. **Built:** `os::Registry::bind` resolves `module:nid`
once into a `BoundImport` (names plus the registry's entry, or none for an unknown import);
`Registry::call_bound` answers it through the same `answer` as `Registry::call` (same function,
same "unknown import" refusal, same history entry and count), without building the owned
`(module, nid)` key. The lift host binds every host import, plus the runtime's thread-finish
call, by index after the registry is complete (`lift_protocol/imports.rs::Bound`); the slot
workers and the pipe path call through it. A new registry gets a new table; late-module
availability is unchanged (the "not loaded" traps are entries like any other, and late loads
patch guest slots, not the registry). The native backend still calls `Registry::call`.

**Tests:** `os` `registry::bound::tests` — bound and looked-up calls give equal answers and
equal histories (`ImportTrace` equality and `semantic_eq`) for an implemented entry reading
registers, vectors, stack and memory, a failing one, a refusal trap, a wrapped one and an
unknown import, through a lift-shaped and a native-shaped `Args` with `Backend::Lift` and
`Backend::Native`: 0 differences. `os/tests/bound_imports.rs` (counting allocator): 1,000
bound calls on a registry that keeps no history allocate **0** times; a looked-up call
allocates 2 (the key's strings). `cli` `lift_protocol::tests` checks index → import binding.

**Bench** (`$env:PSXRS_LIFT_BENCH='1'; cargo test --release -p cli --bin psxrs-build
an_imports_round_trip_step_by_step -- --nocapture --test-threads=1`, CPU only, no GPU; the
five `lift_run` files swapped between `271f363` and `9f31d0e`, alternated, three pairs;
other agents' builds ran meanwhile). Medians in µs, case 1 (one thread) / case 2 (a
yield-spinning second thread):

| Run | the call, before | the call, after | whole round trip, before | after |
|---|---|---|---|---|
| 1 | 1.0 / 1.3 | 0.7 / 0.9 | 1.6 / 2.3 | 1.3 / 2.1 |
| 2 | 1.0 / 1.2 | 0.7 / 0.9 | 1.6 / 2.2 | 1.3 / 2.3 |
| 3 | 1.3 / 1.2 | 0.8 / 0.8 | 1.9 / 2.3 | 1.3 / 2.1 |

The call step falls by about 0.3–0.4 µs (~30%); the one-thread round trip by about 0.3 µs
(~19%). The registry alone (`PSXRS_LIFT_BENCH=1 cargo test --release -p os --test
bound_imports -- --nocapture`, 600 entries, no history): looked up 199–334 ns a call, bound
17–26 ns. **Title effect unmeasured:** at thread 104's 21,000 yields a second (above),
0.3 µs a call is about 6 ms of host worker time a second, spread over threads; no frame-time
claim is made. It folds into S1's re-run or S7's A/B (docs/11 §5.1).

### S7a: uncontended mutexes answered inside the lift image (2026-12-03, runtime lane)

From lane 3's S1 (HARNESS-LANE.md, `1264795`): thread 1 makes 3,130 imports a frame, about
1,006 `scePthreadMutexLock` and 1,006 `scePthreadMutexUnlock`, at ≈3.2 µs each: an upper bound
of 6.4 ms a frame. Neptunia's package imports the libkernel `sce` names and the POSIX names
(`pthread_mutex_lock`/`unlock`, `pthread_cond_wait`) from libkernel and libScePosix.

**Design** (docs: `os/src/startup_mutex/image.rs`). The mutex's guest object (0x80 bytes, past
FreeBSD libthr's fields) gets a lock word at +0x60, a seal `0x5053_5852_4d54_5821 ^ address` at
+0x68 and the type at +0x70, written when the host makes the mutex. Bit 63 of the word says who
holds the truth:
- **image-managed** (clear): owner thread id in bits 0–31, depth in 32–62, changed only by the
  image with compare-and-swap. The runner answers lock, trylock, timed lock and unlock of a
  sealed mutex here: take a free one; a recursive owner's relock; trylock busy; an error-checking
  owner's relock is EDEADLK; unlock by a non-owner is EPERM; the POSIX names get the errno.
- **host-managed** (set): the host's `MutexObject` is the truth. Anything that must wait, a
  condition wait, a destroy, a self-deadlock of a normal mutex: the runner marks the word
  host-managed (keeping owner and depth) and calls the host's protocol calls
  (`psxrs-runtime:mutex_*`/`cond_*`, runner indexes `0xfffffff0 + n`). The host adopts owner and
  depth from the word, writes bare bit 63, and does the same work as the console's names; when
  the mutex is free with no waiter in a host wait and no thread in a condition wait on it, it
  writes 0: image-managed again. A protocol call that finds the word image-managed answers
  RETRY and the runner starts again. The host never compare-and-swaps (it cannot, across
  processes): it writes only while bit 63 is set, when the image only reads; a torn write reads
  either value.
- Off in compared/traced runs and with `PSXRS_LIFT_MUTEX_HOST` (as `scePthreadSelf`); the native
  backend and the console names never touch the word. Under `PSXRS_LIFT_PROGRESS` the image prints
  how many calls it answered.

**Tests:**

| Test | Asserts |
|---|---|
| `os` `startup_sync::tests::image` (4) | sealing; RETRY while image-managed; adoption of the image's owner/depth (trylock BUSY, non-owner EPERM, relock EDEADLK); hand-back on the last unlock; condition wait keeps it host-managed until re-held; destroy BUSY while held, then unsealed and destroyed; a host waiter keeps it until its own unlock; console names leave the word alone |
| `round_trip::mutexes` (opt-in `PSXRS_LIFT_PROBE`, real build/runner/host) | `mutexes.c` checks every rule from the guest (error-checking, recursive, normal, static initializer, POSIX errno, destroy BUSY/INVALID, a second thread's EPERM/BUSY/ETIMEDOUT while main holds it, a condition wait that releases it, 2 × 2,000 contended increments exact). **Passes host-only and image-answering**, 3 rounds × 2 modes in each of 6 runs (36 runs, 0 failures). Host calls: host-only 28,049; image 3,205–6,138 (the 20,000 lone calls gone; contended ones still reach the host) |
| `runner_self::the_runner_and_os_agree_on_the_mutex_protocol` | the runner's constants, call order and gating equal os's |
| round-trip bench (opt-in `PSXRS_LIFT_BENCH`) | case 1 host-only as before (call 0.8 µs, round trip 1.4 µs median); **with the image answering, the 6,000 mutex calls make 3 host calls in all** |

**Relinked copies** (`target\packages\{neptunia,tetris}-slots` in this worktree only, copied from
main's; `psxrs-build relink --outdir … --priority below`, 1.6 s and 1.5 s): lift-image
`65ccafae…` (Neptunia), `9fd224eb…` (Tetris). **Title effect unmeasured**: needs a granted run.
A mutex that stays contended stays host-managed until it is free and idle, so the saving on
Neptunia is the uncontended share of its 2,012 calls, up to the 6.4 ms bound.

**A/B (GPU grant, bus 04, `neptunia-observe`, same host `be249b95…` and package `65ccafae…`,
2026-12-03):** A = `PSXRS_LIFT_MUTEX_HOST=1`, B = image answering. Free combat confirmed by the
move/camera/attack captures (A 072–079, B 065–072); 10-s progress rows over that phase: A 11.3–
14.1 fps, median 66.4–67.3 ms, p95 110–203, submit 33–42 ms/flip, thread 1 ≈1,600–2,000 host
mutex calls a frame; B 17.1–18.6 fps, median 50.2–52.1, p95 64.8–68.3, submit 30–32, 0 host
mutex calls on thread 1, 1.0–1.13 M image-answered mutex calls per 10 s (all threads). Both
routes passed, no fault but the close-order log line. **Machine load differed (A 48–73%, B
16–29%)**: no gain is quoted until a load-matched repeat. Frame times step by vblanks (50 = 3,
66.7 = 4): see S7b.

### S7b: what thread 1's `sceKernelWaitEqueue` waits for, and the fix (2026-12-03)

**Diagnosis (source, no run).** `f_140749880` (Neptunia `generated/chunk_00141.c`): calls through
the stubs at `1408a34f0` (`sceVideoOutSubmitFlip`, slot `140c398b8`), then `1408a3470`
(`sceKernelWaitEqueue`, return `1407498d1`, queue `[obj+0x20]`, one event, no timeout), then
`1408a34b0` (`sceVideoOutGetFlipStatus`), looping while the status's `currentBuffer` (+0x38) is
not the buffer it wants (`[obj+0x3c]`). So it is the flip event: thread 1 waits for its submitted
flip to be shown. os completed flips only at its simulated 59.94 Hz vblank tick
(`video_out_vblank.rs`), so every frame waited for the next tick: about half a vblank plus the
wake-up at 15 fps (S1: 10.8 ms), and frame times stepped by 16.7 ms. The title calls
`sceVideoOutSetFlipRate(handle, 0)` at open (`140750572`) and later with `[obj+0x7c]`
(`140750787`), whose value the source does not settle; any rate is handled.

**Fix** (`os/src/video_out_flip/pacing.rs`): a presented flip completes at once when one
flip-rate interval (`rate + 1` vblanks; shadPS4Plus `driver.cpp:265-333`) has passed since the
last completion, else at the first vblank tick where it has (the tick's scheduled time is the
pacing clock, so tick-paced flips stay exactly one interval apart). Completion is the same code
as before (status, labels, then the flip event), the vblank count, time and event are untouched.

| Test (`video_out_flip::pacing::tests`, fake clock) | Asserts |
|---|---|
| `at_60_fps_the_cadence_is_the_vblanks` | 10 ms of work: every gap exactly one vblank, the same ticks as the old rule after the first flip; rate 1 every two vblanks |
| `at_15_fps_there_is_no_vblank_wait` | 60–65 ms of work: each frame takes its work and nothing more; the old rule waited between ¼ and 1 vblank a frame on average |
| `completions_are_never_closer_than_the_flip_rate` | 2,000 pseudo-random frames at rates 0–2: no two completions closer than the interval; no wait over interval + one vblank |
| `video_out_queries::flip_presents_completes_and_raises_the_event` (updated) | event, its argument, status, current buffer, queue-full refusal; the event count may be 2 when a queued flip also completed at a tick before the wait |

Upper bound ≈10.8 ms a frame at 15 fps; unmeasured on a title until its granted A/B.

**A/B (GPU grant, bus 04, 2026-12-04, `neptunia-observe`, package `65ccafae…`):** A host
`dbcde877…` (`450f5ac`), B `fcd12b15…` (`6bed5b9`). The first A stopped at the title (a Cross
press at 109.9 s did not advance it; no fault), so A was run again (A2). Matched phase, captures
`controls_before_move_left` → `after_attack` (A2 251–278 s, B 251–278 s), 10-s rows 260/270/280:
A2 19.5/19.2/16.3 fps, median 50.0/50.2/63.8, p95 52.7/65.2/69.1, submit 29.9/29.5/34.7 ms,
load 16–17%; B 20.7/18.3/18.1 fps, median 47.1/52.6/52.6, p95 49.4/63.0/59.6, submit
30.0/35.2/36.2, load 18–20%. Next row (290, after the probes): A2 65.3 ms median, B 52.1. A2's
frame times sit on vblank multiples (50, 63.8–66.4); B's do not (47.1, 52.6). Over 250–290 s:
A2 704 flips, B 755 (+7%). All four players exited 0; route passed (A2, B, gaps run); the only
fault-like line in each is the close-order log; no guest fault at quit.

### S7c-1: one write-watch report for a draw's nearby looks (2026-12-04)

`GuestAccess::watch_many` (default: `watch` per look, so every other memory is unchanged) and
the lift tracker's `watch_many` (`write_watch_many.rs`): looks within `WATCH_MERGE_GAP_PAGES`
share one `NtGetWriteWatch` over their union, made and recorded under the tracker lock; the gap
pages are recorded too, and each look is answered for its own pages. Within one draw only
(docs/09 §6.2): the caller passes one draw's looks.

**Cost** (opt-in `watch_cost`, in-process, release): 0.44 µs fixed; +3.1 ns a clean page,
+7 ns with every 8th page written (64 pages 0.61/1.44 µs, 256 pages 1.16/2.95 µs). Lane 1
measured 1.89 µs a call across processes. **Gaps** (opt-in `PSXRS_WATCH_GAPS`, data run on
`65d12eb`, Neptunia to combat, 4.8 M looks): gap to the previous look ≤0 pages (overlap or
adjacent) 66.7%, 1: 0.4%, 2–4: 3.5%, 5–16: 1.4%, 17–32: 0.6%, 33–64: 1.3%, 65–256: 3.1%,
257–1024: 10.6%, more 12.5%; spans 1 page 37.9%, 2–4 17.8%, 5–16 11.2%, over 1024 1.0%.
**Merge distance 64 pages**: 73.9% of looks qualify, and the extra scan (≤0.45 µs) stays well
under a second call; 256 would add 3.1% more at about a call's cost.

Tests (`lift_protocol::tests::write_watch::many`): grouping at the distance (exactly GAP shares,
GAP+1 does not); a write in the gap is recorded for a later look that covers it; writes at a
range's first and last byte are seen by that range only; each shared report resets per range
(a quiet look after is unchanged); a mapping change since makes every look changed; an
impossible look is unknown on its own. Lane 1 integrates (one call per draw; `deferred.rs` and
`gfx10/checked.rs` must forward `watch_many`).

### S8a: AGC packet builders answered inside the lift image (2026-12-04)

**Census** (lane 1's Tetris run `pf-b2`, progress row 20–30 s, 553 submits, thread 4 237,238
imports ≈ 429 a frame; the row lists its top eight): `sceAgcSetCxRegIndirectPatchAddRegisters`
141 a frame, `…UcRegIndirectPatchAddRegisters` 46, `sceAgcDcbSetCxRegistersIndirect` 40,
`sceAgcDcbContextStateOp_0100` 28, `sceAgcDcbSetNumInstances` 28,
`sceAgcDcbSetShRegistersIndirect` 24 (lane 1 also names `sceAgcCbSetShRegisterRangeDirect` 43).
What each writes (os `ps5_agc/{registers,draws,packets}.rs`, reference-matched to rps5e): the
patches read a packet's header byte (opcode) and change its count (+16) or pairs address (+4);
the builders reserve words at the command buffer object's write position (+0x10; end +0x18,
callback +0x20, kept +0x30), write the PM4 words and move the position; none touches host
state. The draw builders (`SetIndexBuffer`, `SetIndexSize_0600`, `DrawIndexAuto`,
`DrawIndexOffset`) are the same kind and were moved too: 16 NIDs in all.

**In the image** (`runner_transport_c/agc.rs`): the same words, and the host's call for
everything else: a refusal (os's limits and alignments), a buffer that needs the title's
callback for room, a context-state operation that does not fit whole (os then writes part of
it), an address outside guest memory. Off in compared/traced runs and with
`PSXRS_LIFT_AGC_HOST`; under `PSXRS_LIFT_PROGRESS` the image prints its count.

**Tests:** `round_trip::agc` (opt-in `PSXRS_LIFT_PROBE`, real build/runner/host): `agc.c` checks
every word of every moved builder against os's layout (tables of all three kinds and their
limits, patches incl. wrong packet and null, ranges with and without values, the four
context-state operations, draws and initiator bits, no room, kept words, partial context state,
a refill through the title's callback), passing **host-only and image-answering, 3 × 2 runs**;
seven refusal cases end the run with os's refusal by name in both modes. Host calls for the
title: 2,038 host-only, 6 with the image answering. Tetris package copy relinked
(`target\packages\tetris-slots`, lift-image `783e2abf…`).
