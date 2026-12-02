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

## W-BATCH overlap: end-of-pipe writes deferred, batches in flight (2026-12-02, branch `wave-overlap`, base main `dd3cd5d`)

### Re-measuring on main (`20261202-132959-overlapmain`, 13:30, the lead's quiet turn)

Host: main `dd3cd5d`'s release build (in the detached worktree `psxrs-overlap-main`; its crates
are byte-identical to `d7e6cef`, the `cpuindex` host at 5.83 fps), `play.py neptunia-battle`.
**It never reached the battle.** Notice, create data and title were pressed (title at 255 s),
then "part1 did not come in 120 s": the game sat on a story dialogue ("Hm?") at about 1 fps,
with psxrs-build busy on about 14 cores (machine load 50 to 79%; the quiet battle runs had
20%). The renderer was nearly idle meanwhile (batches 31 to 55 ms in 10 s), so the time went
to the guest's threads, not the GPU. The last 40 `PSXRS_LIFT_WHERE` thread lines were all in
HLE trampolines (`rip=7fff...`), 27 of them at `7fff0000000001f5`. The run was ended at 615 s
(`end`; exit code 0, `test_run_used` 0, image unchanged). The cause isn't known; the lead
asked for main to be run first on the next quiet turn, and for a stop if it stalls again.

What it did show, over every interval of the 615 s (notice, title and story):

| Batches | Ended by | Draws | GPU | CPU waited | Submits |
|---|---|---|---|---|---|
| 6,390 | **end of pipe, all of them** | | 1.75 s | 4.40 s | 3,083 (2.07 batches each) |

No batch ended at a buffer's end, a wait or for being full: **each end of pipe sits in the
middle of a draw command buffer**, with draws after it, and each batch's wait was about 2.5
times its GPU time (0.69 ms waited, 0.27 ms of GPU). `cpurel`'s battle numbers (W-BATCH CPU
step 4) agree: about 9 end-of-pipe batches a frame (GPU 0.79 ms, waited 1.66 ms each) and one
full batch (GPU 8.73 ms, waited 11.7 ms), and nothing else.

### The choice, and its exactness (approved by the lead before the build)

**(a) alone** saves nothing where a write must still wait at its packet; **(b) alone** overlaps
only the one full batch a frame. **Both** remove the wait at every end of pipe: the batch is
sent, the next draws record while it runs, and the write waits for its draws instead of the CPU.
The exactness statement sent to the lead:
1. Two command buffers and two rings. A batch ended by an end of pipe or by being full is sent;
   before its buffer or ring is used again its fence is waited for, and only then are its draw
   objects released, its part images freed for reuse and its ring restarted. Every other flush
   waits for every batch in flight, oldest first.
2. Batches run in submission order on one queue, which is recording order; every target use
   records a full `ALL_COMMANDS` barrier or a layout change, which orders it after the earlier
   submissions. Layouts are tracked in recording order, as before. Textures, kept streams,
   new targets' zeros and read-backs keep their own submits, waited for.
3. An end-of-pipe packet is checked at once, so a bad one stops at the same packet. Its write is
   queued, a clock value read when it is made. Queued writes are made in packet order once the
   executor's draws are finished: after a wait or end-of-shader packet's flush, and at the end
   of every draw command buffer, so before the submit returns and before its interrupts are
   raised. With nothing in flight the write is made at its packet.
4. Every guest-memory access of the stream goes through `Ordered`: one that touches a byte a
   queued write will change waits for the batches in flight and makes the queue first. So the
   stream sees memory as if each write were made at its packet, and the guest's CPU sees a label
   later than its packet (by the end of the buffer), never before its draws are done. A finish
   that fails drops the queue unmade, as a failed flush made no write before.
5. The PS5 paths are unchanged: they call `finish`, which still waits for everything.

### Built (`f889e5d`, `8abc31e`)

- `resources/commands.rs` and `commands/submits.rs`: `submit` is now `send` (submit, no wait)
  and `wait_sent` (fence wait and reset, timestamps). A sent buffer refuses to be recorded
  again, and waits for its fence when dropped. The batch times' "waited" is the CPU's blocked
  time: the submit call plus the fence wait.
- `render/flight.rs` (`Flight`, `Sent`, `Fences`), `render/sending.rs` (`send`, `end_batch`,
  `take_back`): the batches in flight, the spare buffer and ring, and the open fences that
  `Ordered` waits on (without resetting them). `record` sends a full batch.
- `executor/deferred.rs` (`Deferred`, `Ordered`, `Write`), `executor/end_of_pipe.rs`,
  `services/draws_done.rs` (`DrawsDone`), and `Renderer::send` and `Renderer::drawing`, whose
  defaults finish and answer none, so other renderers behave as before.
- Host memory for draw data doubles: two rings of up to `KEPT_DRAW_BYTES` each.

### Tests

- `tests/executor_deferred.rs` (a renderer that leaves sent draws running): the write is not
  made at its packet nor while later draws record, and is made at the buffer's end with no wait;
  a wait packet finishes first and is met at once; a DMA read of the label and a data write to it
  wait first and stay in order, a write elsewhere waits for nothing; two writes land in order;
  with nothing running the write is made at once; a failed finish makes no queued write. On main
  the file doesn't compile (no `send`, `drawing` or `DrawsDone`).
- `render/tests/flight.rs` (device): a sent batch stays in flight with its draws, the next
  records into the other buffer, and sending that one waits for the first and reuses its
  buffer; a full batch is sent; each waiting reason (wait, end of shader, buffer end, target
  shown, target replaced, alone) empties the flight; a part image and a ring in flight aren't
  reused, and come back after the fence; a later batch's pixels land over the earlier one's.
- `render/tests/barriers.rs` `a_target_used_after_a_batch_in_flight`: the first use after a sent
  batch of a colour target, a depth target, a sampled target and a target sampled in a sent
  batch each records the full barrier with its layouts, read from the barrier log.
- `render/tests/batches.rs` `full_batches_make_no_new_draw_buffer` now counts both rings: each
  makes its buffers in its first batch and none after.
- `executor_finish.rs` is unchanged: its renderer has no `drawing`, so an end of pipe still
  finishes there and its expectations hold.
- `tests/device_batch_label.rs` (through `gpu::Host`) failed on the first full suite run
  (`8abc31e`) with its old counts, and then, after the batches phase counted a batch once
  (`59ce27d`), with **main's own counts**: `(2, 1)` at the end of pipe's write, so the write was
  still made at its packet. **The host's submits run through `submission.rs`'s `Describing`,
  which kept `send` and `drawing`'s defaults**, so nothing was deferred through `Host`. Fixed
  in `6137ccd` (it passes both on). The test now expects `[(3, 1), (0, 0), (0, 2), (0, 0)]`:
  the third draw is recorded after the end of pipe, the data write to the label waits for the
  sent batch (one wait) and makes the end of pipe's write first, and the end of shader waits
  for both batches. It passes.
- Phases: a send adds its submit's time to `batches` without counting (`timed_uncounted`); a
  batch counts when it is waited for, and so does a wait for the batches in flight before a
  queued write (`services/tests/phases.rs` checks an uncounted use).
- Gate (each commit): fmt, clippy exit 0, 2,113 workspace tests, 38 script tests.
- The run's log line `graphics: ...` ends with "a batch records while the one before it runs;
  end-of-pipe writes wait for their draws", which only this build prints.

### Verified

- **The gpu device suite with validation** (`6137ccd`, GPU 1, `PSXRS_VULKAN=1`, the `vksdk-x`
  layer, `--no-fail-fast --nocapture`): exit code 0, 63 programs, 938 passed, none failed; all
  108 device lines on PCI bus 04; the only message was `04441` (178, as before). An earlier
  run on `8abc31e` (63 programs, 937 passed) failed only `device_batch_label`, which found the
  `Describing` gap above.
- **The 300 scenes match main's pixels byte for byte:** main `dd3cd5d`'s were saved
  (`PSXRS_BATCH_PIXELS_OUT`, 117,964,800 bytes) and the suite run above compared them
  (`PSXRS_BATCH_PIXELS_IN`).

### The measuring runs (the lead's quiet turn, 14:12 to 15:00)

Main first, as the lead asked: `20261202-141246-overlapmain2`, main `dd3cd5d`'s host
(`929c2766...`). **This time the route was done** (notice 62 s, title 121 s, part 3 at 244 s);
quit at the limit, exit code 0, `test_run_used` 0, image `cc3c75ea...` unchanged, 0 refusal,
fault or stop lines, load 20% (19 to 25%). The first run's stall didn't come back.

Then this wave: `20261202-143829-overlapmine`, `1011fb9`'s host (`b27bd6bb...`; its graphics
line shows this build). Route done (part 3 at 253 s), image unchanged, 0 refusal, fault or stop
lines, load 21% (20 to 28%). **`play.py` died at about 1,358 s** (exit code 1, no
`result.json`), at the same moment as two unrelated waiting shells of this agent, so the shells
were probably ended from outside; the player was left running and was quit through its control
pipe (`quit`, by PID), and exited. **That is a harness fault** (the lead, 2026-12-02): a run
must survive its parent shell dying, or at least write `result.json`; here `play.py` died with
its shell and left neither a result nor a closed player. So both runs are compared over
**395 to 1,350 s**:

| | Main (`dd3cd5d`) | This wave (`1011fb9`) |
|---|---|---|
| **fps** | 6.09 (5,824 flips in 956.0 s) | **6.17** (5,961 in 966.6 s), +1.3% |
| Submits a frame | 55.6 ms (324.0 s) | **45.5 ms** (271.0 s) |
| Batches a frame | 22.9 ms (133.3 s) | **10.2 ms** (60.7 s) |
| Reads a frame | 18.1 ms | 18.9 ms |
| End of pipe: batches, GPU, CPU waited | 52,416, 41.8 s (0.80 ms each), 65.9 s | 53,649, 47.0 s (0.88 ms each), **47.2 s** |
| Full: batches, GPU, CPU waited | 5,824, 49.1 s (8.44 ms each), 66.9 s | 5,961, 50.9 s (8.54 ms each), **13.4 s** |
| Waits for a queued write (`Ordered`) | | none (the batches phase counts equal the batches) |

Over the whole of main's window (395 to 1,495 s) it was 6.09 fps too.

**What it shows.** The batch waits fell by more than half (22.9 to 10.2 ms a frame) and the
submits by 10 ms a frame, but **the frame rate moved by 1.3%**: Neptunia's battle flip (about
162 ms) isn't paced by the thread that submits (45 to 56 ms of it). A full batch's GPU time is
now almost all hidden behind recording (13.4 s waited for 50.9 s of GPU). An end-of-pipe batch
is still waited for about as long as its GPU time: about 18 draws (about 2 ms of recording)
separate two of them, and the next send must take back the one before, while the GPU's time
for each grew from 0.80 to 0.88 ms with the overlap. The rest of the frame (about 115 ms) is
outside the submits, in the guest's own threads; that is where Neptunia's rate is set now.

### What paces Neptunia's flip (existing lines only, nothing built)

From the per-thread HLE lines (`lift progress <ms>: ... threads: ...`, 96 rows of 10 s each in
400 to 1,350 s), per 10 s, main / this wave:

| Thread | In HLE | Of it | Outside HLE |
|---|---|---|---|
| **1, the flip thread** (61 / 62 `sceVideoOutSubmitFlip`) | 4.83 / 4.35 s | `sceGnmSubmitCommandBuffers` 3.39 / 2.81 s (56 / 45 ms a frame), `sceKernelWaitEqueue` 0.53 / 0.51 s, `scePthreadCondWait` 0.30 / 0.40 s, the flip 0.21 / 0.20 s, about 31,000 mutex locks and unlocks and 14,000 shader updates | **5.17 / 5.65 s, about 85 / 91 ms a frame** |
| 104 | 1.47 / 1.54 s | about 250,000 / 224,000 calls, nearly all `scePthreadYield` | about 8.5 s: a worker spinning with yields |
| 3, 4, 5, 71, 77, 78 | 8.3 to 9.5 s | `scePthreadCondWait`, `nanosleep` | idle |

**Thread 1 paces the flip**, and more than half of its frame is outside HLE, in lifted code: the
10 ms that the wave took out of its submits came back as time outside HLE (85 to 91 ms a
frame). Whether that time is computing or a guest-side wait (on thread 104, say) isn't visible:
`PSXRS_LIFT_WHERE`'s samples of thread 1 are all at import trampolines (`rip=7fff...`; 37 of 149
in one import called under `14074980f`, 17 under `140753d61`), so it sees a thread only inside an
import.

### Tetris (the same quiet turn, `play.py tetris-gameplay`, window 200 to 590 s)

| | fps | Rows | Renderer, all phases | Alone: batches, waited each | Target shown: waited each |
|---|---|---|---|---|---|
| This wave (`20261202-150227-overlaptetris`) | 18.82 (7,358 flips) | 61 to 64 ms to 380 s, then 44 to 45 | 32.0 s, **4.35 ms a frame** | 88,296, 0.162 ms | 1.25 ms |
| Main (`20261202-151602-overlaptetrismain`) | 20.85 (8,147 flips) | 57 ms to 340 s, then 41 to 42 | 35.1 s, **4.31 ms a frame** | 97,764, 0.162 ms | 1.22 ms |

Both: exit code 0, `test_run_used` 0, image `cb685fbc...` unchanged, 0 refusal, fault or stop
lines, load 11%. **The wave's run was about 10% slower, but not in the renderer:** its time a
frame and each batch's wait are the same on both. Tetris is a PS5 title; its batches end only at
waiting flushes (alone, target shown), so the wave's only change on its path is the submit
split into `send` and `wait_sent` and the buffer and ring swap, inside those 4.3 ms. The other
5 ms a frame are outside the renderer, and the step to the fast segment came at 340 s on main and
390 s here (G38 saw the same step move between runs).

**The repeat** (`20261202-152942-overlaptetris2`, this wave's host, the same quiet turn): exit
code 0, `test_run_used` 0, image unchanged, 0 refusal, fault or stop lines, load 12%. **19.81
fps** (7,743 flips in 390.9 s), 5.0% below main's 20.85; rows 59 to 61 ms to 340 s, then 44 to
45 ms (main: 57, then 41 to 42). The renderer again took no more a frame: 33.0 s, **4.26 ms**
(main 4.31). Batch waits alone 0.160 ms each, target shown 1.20 ms.

**So Tetris is slower with this wave, twice (10% and 5%), with the renderer's own time a frame
unchanged: the gap is outside it,** in time this wave's code doesn't time. Not yet explained.
By the lead's rule (more than 3% slower) **the wave is not offered for merge** until the cause
is found. Candidates not yet checked: the second command buffer's pool and ring (more host
memory touched per batch, 2 x `KEPT_DRAW_BYTES`), the submit lock held in a different pattern,
or the guest threads reacting to a different flip or label timing; a main / wave pair of runs
with the per-thread HLE lines compared (as for Neptunia above) is the next step.

### Brief for the next agent: a sampler of the flip thread (asked by the lead)

Not started: the wave's 3 hours ran out. The lead's request: an opt-in host-side sampler (an
environment switch, off by default; Win32 calls only in `services/platform`) that suspends a
chosen guest thread about 1,000 times a second, reads its RIP and resumes it; maps each RIP to
its lifted guest function; and reports the top functions with their guest addresses and shares.
It also tracks thread 104: what address it spins on between its yields, and whether thread 1
ever waits on it. **The top-20 table goes to the lead before any fix is chosen.** Facts found:
- Guest threads run in `lift-image.exe`, a process of their own (`READS.md`, `guest_process.rs`):
  the sampler opens their threads from the host (`OpenThread`, `SuspendThread`,
  `GetThreadContext`, `ResumeThread`).
- Lifted functions are C functions named `f_<guest address>` in the package's
  `generated/chunk_*.c` (`void f_140000020(Cpu *c)`). The package has no `.pdb` or `.map`, so
  mapping a host RIP needs the image linked with a map file, or a table of function starts
  the image carries; samples inside import trampolines (`7fff...`) count under the import.
- `PSXRS_LIFT_WHERE` already names threads by guest id and prints their registers; reuse its
  thread lookup rather than adding another.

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

**A batch is one open command buffer.** Since W-BATCH overlap, there are two command buffers and
two draw-memory rings (`render/flight.rs`, `render/sending.rs`). A batch that ends at an
end-of-pipe packet or because it is full is **sent**: submitted and left in flight while the next
batch records into the other buffer and ring. Sending that one first waits for the first. Every
other flush waits for every batch in flight, oldest first. A batch's buffer, ring, part images and
draw objects are used again or released only after its fence. **No batch outlives the draw
command buffer that opened it:** the end of each one flushes and waits (`BufferEnd`), so a submit
with several buffers has at least one batch for each. The submit call holds the renderer and
presenter locks until its last flush. `take_flushes()` counts the batches and their draws for
each reason, when they end; `take_batch_times()` adds their times when they are waited for.

| Case | Handling |
|---|---|
| End-of-pipe writes | the packet is checked at once, its batch is sent, and its write is queued (`executor/deferred.rs`). Queued writes are made in packet order after the executor's next waiting flush (a wait, an end-of-shader packet, the end of each draw command buffer), so before the submit returns. Every stream access to guest memory (draw reads, DMA, data writes, the constant engine, indirect buffers, write-watch looks) that touches a queued byte first waits for the batches in flight and makes the queue. With nothing in flight the write is made at the packet. A finish that fails drops the queue unmade. Its interrupt is raised after the run, as before |
| End-of-shader writes | flush (wait) before the write |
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
| The draw buffer | two rings, one per command buffer. A place is used once per batch. Growing adds a buffer, and a ring's places start again only after its batch's fence |
| A changed or evicted texture | a new image, uploaded and waited for before the batch is submitted. Draws already recorded share the old one, which lives until their fence |
| Pools, sets, views, samplers, parts, pipelines | each recorded draw owns or shares them until the fence, including ones evicted meanwhile |
| A full batch (draws, data, images, samplers) | sent, not waited for |
| A batch recorded while one is in flight | the queue runs them in submission order, and every target use records its full barrier (`attach`) or layout change, which orders it after the batch in flight |
| A refused draw | nothing is recorded for it. On a stop, everything before it is flushed and then the stop is returned. With the draw survey, the batch goes on |
| Any other stop in either stream | flush, then return the stop. If the flush fails too, both are reported |
| Device loss | the flush returns the error, and the device refuses all later work. No fence is waited for again |
| Shutdown with draws recorded but not submitted | they are dropped unsubmitted. A submission whose wait failed is waited for (device idle) before anything is destroyed. A batch still in flight is waited for first (the flight is the device's first field, and a sent command buffer waits for its fence when dropped) |
| **PS5 draws** | `draw` and `draw_counting` flush what is open, record one draw, and flush it before they return. So a counted draw is always alone in its batch, and HTILE reads stay in order around draws. Only counted draws and rectangle lists make queries; normal draws don't. Since W-HTILE, only a clear on a surface with HTILE is drawn this way; a depth test on one is checked when it is recorded and joins the open batch (`docs/waves/TETRIS.md`, W-HTILE) |
