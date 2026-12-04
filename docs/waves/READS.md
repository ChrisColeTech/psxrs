# W-READS - what a draw reads from guest memory (2026-12-01, branch `wave-reads`, base `aa6e883`)

In Neptunia's first battle, reads are 48.7% of submit time (from run 45's log, with other
builds running). This wave measures them first. It then makes them cheaper, without ever
drawing with data that the console couldn't have drawn with. It runs no title.

## Plan

1. **Measure** (host only, no relink, only with `PSXRS_LIFT_PROGRESS`): `services/measured/`,
   with hooks in `submission.rs`, `executor/`, `renderer/` and `render/textures.rs`.
2. **Compare the options** (a) to (f), with a synthetic guest process. The lead decides.
3. **Build** what is approved, one commit each.

The first step's files were started before this document. That is a slip.

## Step 1: what is measured

Only PS4 submits are measured, and a line has whole submits only. The existing lines keep
their names and meanings. Tracking done inside a phase is taken off that phase's time.

- **Times.** Timers and phases nest. Each has its own time, without what is inside it. A submit's
  time starts once it holds its locks. It is exactly the timers + the phases + the tracking +
  "not timed". Clock reads and a hook's own overhead aren't in "tracking".
- **Reads** are timed with their allocation. A place is a kind and an exact range, and a repeat
  is a later read of it in the same submit. The same range read as two kinds is two places.
- **Repeats** have two figures. Waits, fences (every end-of-pipe or end-of-shader packet), labels,
  interrupts and a submit's start end a run of repeats in both. Any executor write also ends
  it in the first, and only an overlapping one does in the second. Each kind of point is also
  counted alone. An interrupt is counted at its packet, but the host sends it after the submit.
- **Flips** can't come between two reads of one submit, because it holds the renderer. They are
  counted between a submit's first reads and the same places in the submit before it.
- **Texture compares** are the existing exact compare's results.
- **Not counted:** writes by the title's threads and by system calls, also while a submit runs.
- **Limits:** for each submit, 32,768 places (and as many textures) and 16,384 writes, and 1,024
  pixel programs in a line. A line says what was dropped. A dropped write counts as overlapping.
- **Pixel programs** are the ones loaded for draws. A draw may still be refused after that.
- **This only counts. It doesn't show that a read may be skipped.**

**How to read the lines:**
- The `times` sum always matches, because of how it's calculated. **A missing timer adds its
  time to the timer around it ("packet runs", "draw packets" or "device set-ups"), not to "not
  timed".** Check those three as well.
- Submit time excludes the wait for the locks, so it is less than the `graphics` line's.
- "Device set-ups" is descriptor set-up, and finding or making targets. A repeat can be in
  several of the lists of points between, so they don't add up to the repeats.
- Use `PSXRS_LIFT_PROGRESS=1` and nothing else. The draw log, the survey and the frame dump add
  work, so say if one was on.

`executor/mod.rs` and `renderer/mod.rs` had exactly 200 lines, so each has one changed line.
That is why the wrapper around `operation` is in `executor/pair.rs`, which had room.

**The device check** (`tests/device_measured.rs`, opt-in) compares the events, error text, guest
memory and pixels of 20 scenes, with measuring off and then on. For `5fe5b9d`, they matched, with
validation on. A scratch copy that changed an error's text while measuring failed at seed 0.
`measured/tests/known.rs` checks each line against sleeps whose times are known. **Open:** in that
run's first output, 746.6 of 1,374.6 ms was "not timed", and the cause isn't known. A scratch
copy with prints in its submits had 156.7 of 746.2 ms. The prints themselves take time, so that
run doesn't explain the first one.

**What it costs** (`measured/tests/cost.rs`, release, **not clean:** the load was 17 to 30%, with
24 compiler processes open). Off: a timer took 0.43 ns and a read hook 0.42 ns, against 0.32 ns
for an empty call. On: tracking 6,550 reads of 1,500 places and 786 writes took 1.4 to 1.5 ms in
each of 5 synthetic submits. The whole submits took 2.2 to 2.3 ms, which also has the hooks' own
clock reads. A title's addresses and writes differ, so its lines give their own tracking time.

## Step 2: the options

**Scratch sources**, not committed, in `target\reads`: `bench.rs` ((c) and (f)), `watch.rs`
((e)), `g\race.rs` and `g\cases.rs` ((g)). Build one with `rustc -O --edition 2021 <file>`, then
run it. They start their own second process. `race.exe <seconds>` takes the time for each
version. The results are in the `*-out.txt` files beside them. **All are benchmarks of made-up
memory. None of their times or ratios is a title's.**

**The lead's decisions:** (a) is rejected. (f) is accepted in principle, then (c), after the title
numbers. (b) waits for them. (d) isn't started. (g) is a study, and nothing is merged.

- **(a), points in the stream.** If the CPU writes texture A and then pointer B, a draw that reads
  the new B but keeps the old A may show a mix that no console shows. No source was found for
  the console's caches and read order.
- **(c) and (f)**, as today's time over theirs, in two runs (load 18 to 34%): at 1 MB, (c) 2.2 and
  2.2, (f) with 256 KB blocks 2.5 and 2.4. At 4 MB, 1.7 and 1.7, and 2.6 and 2.3. At 16 MB, 1.8
  and 1.9, and 2.2 and 2.6. At 4 and 64 KB, the gain is about the size of the noise.
- **(e), `GetWriteWatch`.** It reported `NtWriteVirtualMemory` and `WriteProcessMemory` from the
  host, the guest's own stores, and `ReadFile`. **It missed at least 7 of 8 pages that were
  decommitted and committed again, which the runner's `UNMAP` and `MAP` can do.** Overlapped
  I/O, large pages, GPU writes and second mappings weren't tested. Only the guest can ask it.

**(f), agreed with W-BATCH, which reviews the diff.** `TextureSpec` holds `New` bytes, or an
opaque `Kept` value that has the image and its bytes from the moment they match. A read-only
lookup on the render device goes beside `is_target`. The batch keeps only the image, not the
bytes. Whole-range checks come before the first read, and a kept copy of another length is
`New`. **A block that differed is never read again:** the new bytes are exactly what was compared,
then the rest. A failed read names the whole range and leaves nothing. A read of several blocks
isn't a snapshot, and neither was today's shown to be one. `Kept` never replaces a newer entry.
PS5 draws always use `New`, and still read through `Checked`. `build.rs`'s `apart` needs the
whole byte length. `resources.rs` (after A6's clamp has merged) and `gfx10_quad_data.rs` wrap
their bytes. The compare moves from the "textures" phase to "reads", so neither can be compared
with an older run's.

## Run 47's numbers and what was built

Seven intervals of battle (456 to 535 s; the survey was on, so shares only): 48 submits took
66.4 s. Reads took 30.8 s: streams 17.8 s (35.2 GB, 0.58 MB a read) and textures 11.6 s (22.1 GB,
0.67 MB a read). Every texture compare was "same", apart from 13 not kept (1.6 MB). Reads that
aren't textures, nearly all streams, repeated 29.06 GB within a submit, and only 1.4 MB of that
had an overlapping write between. Frees took 5.0 s and the copy into draw memory 5.5 s.

- **(c), read buffers used again** (`renderer/pool.rs`). Each read takes a buffer of exactly its
  length from a pool, and a draw's buffers go back when it is recorded or refused. The pool holds
  at most 256 MB and 256 buffers. Only memory is used again: the read overwrites every byte. A
  request that fails after some reads frees those buffers instead, which changes no result.
  **The frees timer now times giving buffers back** (`measured::draw` takes a `keep`).
- **A draw reads each stream range once** (`bindings::stream_bytes`, the lead's decision). A
  stream whose exact range an earlier stream of the same draw read raw gets a copy of those
  bytes. Only within one draw, and only an equal range; integer streams are never a source.
  Copies are not guest reads, so the read counts leave them out.
- **Not built:** (f), and reading straight into draw memory.

## (f) for textures: the plan, not built

**Whether it is worth building waits for the next battle run on main with (c).** Run 48 is built
from `a97b632`, without (c), so it shows batching alone, not what is left after (c). Read its
successor's lines: the reads phase and "textures" for textures, and the frees.

**What it does.** A texture's use reads its whole range in 256 KB blocks into one reused buffer,
and compares each block with the kept bytes. When every block matches, the draw uses the kept
image with no copy. At the first difference, the new bytes are built from exactly what was
compared: the matching part, that block as read, then the rest. **Every byte is still read and
compared on every use.**

**The interface, agreed with W-BATCH (which reviews the diff):**
- `TextureSpec`'s bytes become an enum: `New(Vec<u8>)`, or an opaque `Kept` value that holds
  the image and the bytes it was made from, with a method for those bytes. Two fields, which
  could both be set or neither, were rejected.
- A read-only lookup on the render device, passed beside `is_target` in `request()`. It changes
  nothing, doesn't count as a use, and never ends a batch.
- `Textures::image` for `Kept`: return its image, and update its last use if its entry still
  holds the same `Arc`. Never put an older one back over a newer entry. For `New`: compare with
  the current entry, as now.

**W-BATCH's five conditions:**
1. The batch keeps only the `Arc<Image>`, not the kept bytes (they aren't in any limit).
2. PS5 draws always use `New`, and still read through `Checked`.
3. Check the whole range first (`READ_LIMIT`, and that the kept bytes have the layout's
   length; another length is `New`). A failed read gives the whole range's error and no part.
4. Never read a block again after it differed. Say so in the code. Neither today's single read
   nor block reads is a snapshot; make no claim about tearing without measuring it.
5. A refused draw may drop the last `Arc` to an evicted image: test it, and add no clean-up that
   assumes the image is still in the cache.

**A6's uses (`gfx10`):** `build.rs`'s `apart` reads the full byte length from `key.address`, so
the new type needs a method for it; tell A6 and the lead before changing that line.
`resources.rs` and `tests/support/gfx10_quad_data.rs` only wrap their bytes as `New`. A6's clamp
has merged, so that line may change.

**Other uses:** `draw_log.rs` (the texture's bytes, for its line), `pool.rs`'s `keep_bound`
(only `New` bytes go back to the pool), and `bound.rs`'s `texture` (where the compare runs).

**Tests, from W-BATCH's list:** changes to the first and last byte of each block, a shorter last
block, and a range shorter than one block. Memory that changes between two reads, with the same
key twice in one draw, A then B and B then A, checking both bindings' pixels. An eviction and a
replacement between the lookup and `image()`, with a tiny cache limit, also while a batch holds
the old image, with validation on. A refused draw that holds the last `Arc`. A read that fails
partway: its error text, and that nothing was uploaded. A guest that counts reads, showing that
every use still reads every byte. The 300 scenes against main's pixels, unchanged PS5 tests, and a
version that skips blocks, which must fail them.

**Its numbers move:** the compare moves from the "textures" phase into "reads", so neither can be
compared with an older run's.

## (b) for streams: a design, not built

**What the hardware does.** A fetch reads record `index` of its V#: the vertex index (plus the
vertex offset) or the instance index, by the fetch shader's index register. A record at or past
the V#'s record count reads as 0. Today psxrs copies all of the V#'s records, and draws with
`cmd_draw_indexed(count, instances, 0, vertex_offset, 0)` or `cmd_draw(count, instances,
vertex_offset, 0)`.

**What Vulkan does past a buffer.** psxrs enables no robustness feature: not
`robustBufferAccess`, nor `VK_EXT_robustness2`'s `robustBufferAccess2`. **So a vertex read past
the bound buffer is undefined, not 0.** shadPS4Plus enables both when the device has them
(`src/video_core/renderer_vulkan/vk_instance.cpp:277-281, 379, 451-453`). Today an index past
the V#'s records is already undefined in psxrs. That is a gap now, before (b).

**The range (b) would copy, per stream:**
- **Indexed:** from the least to the greatest index the draw's `count` indices hold, plus the
  vertex offset, as records, clamped to the V#'s records. Restart is off in psxrs's pipelines
  (`primitive_restart_enable` is never set), so every index counts. psxrs doesn't read the
  console's reset-index enable either: if a title turns it on, today's draws already differ,
  and the reset value would have to be left out of the range.
- **Not indexed:** records `vertex_offset` to `vertex_offset + count - 1`.
- **Per instance:** records 0 to `instances - 1`, since no step rate other than 1 is built. A
  fetch shader with an instance offset is refused today.
- Each range is the first record's byte to the last record's byte plus its attribute's width,
  with the stride kept. The buffer binds with a base so that record numbers stay the same, which
  needs the draw's first vertex or a binding offset adjusted by the first record.

**What has to hold first:**
1. **Robustness, so a shorter buffer can't make a picture worse.** An index past the copied
   range must read 0 as on the console, not whatever is past it. That needs
   `robustBufferAccess2` (which reads 0) on devices that have it, a refusal by name where it is
   missing, and a test that an index past the V#'s records draws with 0.
2. **Indices outside the V#'s records** must still be clamped as today, and the copied range must
   still be inside the V#.
3. **The indices must be read first** (16 KB a draw in run 47), and the range found from them
   before the stream is read.
4. **Tests:** random draws with indices at both ends and past the records, the vertex offset,
   instances, and 16 and 32 bit indices, against a full copy's pixels. Also a version that drops
   the last record, which must fail.

**What it might save** (an estimate, not a measurement): run 47 read 0.58 MB a stream read with
about 17 KB of indices a draw. If a draw used a few thousand vertices, its streams would be tens
of KB, not hundreds. Not built: it needs the lead's decision on robustness, and measuring.

## Step 3: (g), write faults and a shared map

**Each page has one word** that the host and the guest share: the number of changes, and the
number of handlers (or host writers) between their mark and the end of their unprotect (busy).
- **Handler:** add a change and a busy, make the page read-write, subtract the busy, and retry.
- **Arm:** note the word, and stop if it is busy. Make the page read-only, and then read it.
- **Use:** the bytes are current only if every page's word is what was noted. If not, use (f).

**Why busy is needed.** A handler can mark, the host can then note the word and protect the page,
and the handler can then unprotect it. Later stores don't fault, and a counter alone still
matches. With busy, an unprotect that comes after the host's protect belongs to a handler that
marks after the host's note, and changes only go up (they wrap after 2^32). Marking comes before
unprotecting, so a store that another thread makes after the unprotect is also seen.

**Argument.** Take a write that comes before a use. If it came before the read, the kept bytes
have it. If not, a later unprotect let it happen, and its mark came first, so the use sees it.
**This needs two facts about Windows that weren't proven here:** `VirtualProtectEx` returns only
when no processor can still store through the old access without the host's read seeing it. And
a thread that stores after an unprotect makes its earlier mark visible to anyone who sees that
store. It also needs every other writer to follow the rules below. **So the ordering isn't
proven.** The race test below can find a miss, but can't show that there are none.

**Race test** (four writers, random pauses, 45 s for each version; load 40% at the start): the
protocol made 143,101 clean checks and missed 0 writes. Unprotecting first missed 6, no busy
missed 96, and reading before arming missed 935. An 8 s run had the same pattern. It has no host
writers, `MAP`, `UNMAP` or `PROTECT`, and doesn't run the lifted code.

| Writer or case | Result |
|---|---|
| Stores across two pages (8 bytes and AVX), locked add, compare-exchange (also when it fails) and `cmpxchg16b`, `rep stosb` and `movsb`, two threads in one page | pass (prototype). One test also kept a `ymm` register, the flags and x87 across its fault |
| The lifted code's own stores (`lx_store`, `lx_cas`, the `ymm` and string helpers) | unknown: they are the same kinds of instructions, but none was run |
| A fiber with a 64 KB stack | pass (prototype). The runner has none today |
| Faults that are the title's own (a store to a read-only or no-access page, and a read of a no-access page) | pass (prototype): each reaches the report, and nothing is marked. Real reports weren't compared. The handler must run before `report_exception`, which prints every fault it sees |
| A title's `PROTECT` while a handler restores a page | unknown: without a runner lock, the handler can give the title back access that it took away. The title's protection must be what decides |
| Host writes: every `write_memory`, the executor's labels, DMA, `WRITE_DATA` and dumps, PS5 writes, VideoOut labels and flip patches | fail as they are: both host write calls fail on an armed page. They all go through `Access::write`, which would have to mark with busy, unprotect, write, and end busy. Not built |
| The same writes through the pipe (`WRITE`, only for images that don't answer `BASE`) | unknown: these are the runner's own stores, so the handler should see them |
| `MAP` and `UNMAP` | fail as they are: committing an armed page again makes it writable, and the next store isn't marked. Committing again after a decommit makes it zero. Both must mark their pages, with busy, under a lock that arming also takes |
| Thread and TLS set-up | fail if armed: it commits fixed ranges again and then stores. Never arm memory below `LX_MAP` |
| Loading, imports, and arguments | before any arming |
| File reads into guest memory | a direct `ReadFile` fails on an armed page (998). None was found after loading: the host reads the file, then uses `Access::write` |
| Second mappings and GPU writes to guest memory | none found by a search. Nothing imports guest memory into Vulkan |
| Windows unwinding, exception handlers, a thread ended in a handler, and a handler while the thread holds a lock that the handler needs | unknown |
| Little stack left | unknown: with 32 KB above the lowest address, tracked and untracked stores both work, and with 28 KB or less both overflow. In the prototype, a tracked fault wrote 2,744 bytes below the code that faulted, five times out of five (this processor has no AVX-512). The runner's handler wasn't measured. A guest thread's size goes to `_beginthreadex` without the reservation flag, and one Neptunia image reserves 1 MB. From what is known of Windows, a smaller size doesn't reduce that reserve, but no running guest was checked. **So deep lifted code near the end of its native stack is still a risk** |

**Costs** (two runs; load 51% then 44%, and not recorded then 27%; not clean, so compare within
one run): a first store with the handler took 2.5 and 2.6 us. Medians in microseconds, for the
two runs:

| Range | Arm | Check each page's word | Read and compare with (f) |
|---|---|---|---|
| 64 KB | 1.1, 1.2 | 0.1, 0.1 | 8.2, 8.5 |
| 1 MB | 7.1, 6.9 | 0.2, 0.2 | 108, 99 |
| 4 MB | 37, 34 | 0.7, 0.6 | 479, 447 |
| 16 MB | 412, 194 | 6.2, 6.2 | 3,723, 3,384 |

The check read the host's own memory, not a shared section the guest was writing to. Arming
wasn't timed while guest threads ran. **Both may cost more in a title.** A page that is armed and
then written costs a fault for nothing, and it takes other data in the page with it. **Whether
(g) helps depends on how often its ranges are written, which isn't known.**

**If it goes ahead:** arm only texture ranges, only in `LX_MAP` memory that the host mapped
read-write and whose protection the title hasn't changed, and only after a few unchanged uses.
Stop for a range that changes often. This needs a change to `runner.c` and a relink. From
reading the code, the lifted code and its header don't change, so `CODE` should stay the same.
**No new message is needed:** the host can name the shared section in an environment variable
(it already sets one for the image), and the runner can say in the section that it is ready. So
`PROTOCOL` can stay 1. An old image never says that it is ready, and the host uses (f). An old
host sets no variable, and the runner stays as it is. With another `PROTOCOL`, `lift-run`
refuses the package, so there would be no fallback. **None of this is built.**

**A smaller version.** Only marking the host's writes misses the title's own stores, so it can't
skip a check. The smallest useful version is the one above, in a checking mode first: every use
still runs (f), which decides, and a range that the map calls clean but whose bytes differ is
counted and reported. That risks no stale kept copy, but it still changes page protection. One
difference would rule (g) out. No difference still wouldn't prove it.

**Recommendation: (g) isn't safe to use yet.** The race test finds no miss, and its costs look
promising. But the ordering needs two facts that aren't proven, and host writes, `MAP` and
`UNMAP` fail as they are. `PROTECT` and the stack a fault needs are unknown. Build (f) first,
when the title numbers support it. Consider a checking mode only after that, if large textures
still cost too much and the lead accepts a relink.

# W-STREAMS - G26, then (b): a draw reads only the vertex records it uses

(2026-12-02, branch `wave-streams`, base `c4b9732`. Written before the code.) Run 51 puts reads
at 56.6% of submit time, and streams are the larger part (run 48: 71.2 GB in 18.4 s, about
0.5 MB a read) while a draw's indices are about 17 KB. This wave runs no title.

## The console's rule, and the references

- **Past the records, a fetch reads 0.** PS4 (GCN): PS4Recomp's patched recompiler checks every
  buffer access against `stride * num_records` bytes (`num_records` bytes with stride 0) and
  reads 0 past it (`3rdparty/gcn-recompiler/src/shader_recompiler/ir/passes/
  resource_patching_pass.cpp:310-317, 425-428, 459-467`; `backend/spirv/spirv_emit_context.h:
  147-148`: "GCN ... returns 0 for out-of-range loads (shadPS4 gets this from Vulkan
  robustBufferAccess)"). shadPS4Plus reads 0 the same way when it checks
  (`src/shader_recompiler/backend/spirv/emit_spirv_bounds.h:81-84`), binds each vertex buffer
  with the V#'s size (`src/video_core/buffer_cache/buffer_cache.cpp:228-325`, size from
  `src/video_core/amdgpu/resource.h:88-90`), and turns on `robustBufferAccess` and
  `robustBufferAccess2` when the device has them (`src/video_core/renderer_vulkan/
  vk_instance.cpp:274-281, 379, 451-453`). All reference-matched.
- **All four channels are 0, W included.** AnyPS5 measured `buffer_load_format_xyzw` with
  `idxen` past `num_records` on RDNA2 (gfx1036): `(0, 0, 0, 0)`, "unlike Vulkan
  `robustBufferAccess`, which returns `(0, 0, 0, 1)`", for a four-channel format and for
  `32_32_32_FLOAT` alike (`docs/dev/debt/libSceAgcDriver.md:389`). Not measured on the
  PS4's GCN or the PS5's gfx1013. PS5 (rps5e, AnyPS5): with a stride, the record index is
  compared with `num_records`; with stride 0, bytes (rps5e `crates/ps5gpu/src/pipeline/
  sharps.rs:59-83`; AnyPS5 `core/libs/prx/libSceAgcDriver/Graphics/include/VertexInput.hpp:
  108-117, 340-356`, with `OOB_SELECT`). psxrs's PS5 draws already read only each load's reach
  (`renderer/gfx10/fetch.rs`), so (b) is for PS4 draws only.

## G26: what is built

1. **The device.** `Supported` gets `robust_buffers`: the device lists `VK_EXT_robustness2` and
   has both `robustBufferAccess2` and the core `robustBufferAccess` (which the extension
   requires). When true, both are turned on at creation. A device without them is still used.
2. **Each stream is bound with its own size** (`cmd_bind_vertex_buffers2`). Today a stream is
   bound from its place to the end of the whole draw buffer, so a read past it reads the next
   stream's or the indices' bytes, robust or not.
3. **A draw that fetches past a V#'s records** (an index, plus the vertex offset, at or past
   `records`, below 0, or an instance at or past them) is drawn only on a robust device, and
   is refused by name on any other: never undefined in silence.
4. **Fewer than four channels.** Measured (`tests/device_streams.rs` on `377db74`, RTX 5090 at
   bus 04, validation on): past the records, `32_32_32_32` drew `[0, 0, 0]` (x, y, w), and
   `32_32_32` drew `[0, 0, 255]`: the device fills the missing w with 1, where the console reads
   0. So a stream of 1 to 3 float channels **whose draw's indices reach past its records** is
   refused by name (the lead's decision: only then; a draw that stays inside is never refused).
   Integer streams are given to the device as four words, so they read 0 everywhere.
5. **Device test:** inside the records, both formats draw their values; past them, the
   four-channel one draws 0 and the three-channel one is refused by name.

**How often the 300 scenes hit it: never, by construction.** They have one stream, an integer
`8_8_8_8` V# of 3 records (`tests/support/batch_scene/programs.rs`), and indices 0, 1 and 1 or 2
(`draws.rs`), so no fetch reaches past the records. They do exercise (b): a draw whose third
index is 1 copies 2 of the 3 records.

## (b): the range, per stream

- **The draw's vertex records:** indexed, the least and greatest index of its `count` indices,
  plus the vertex offset (in 64 bits, so nothing wraps); not indexed, `offset` to
  `offset + count - 1`. Per instance: 0 to `instances - 1` (psxrs draws every instance stream
  with step 1; the console's step rates in v1 and v2 aren't built, so this is a superset of
  what the console reads). No vertices or no instances: nothing is read.
- **Clamped to the V#:** `lo = max(least, 0)`, `hi = min(greatest, records - 1)`. Empty when
  `lo > hi`.
- **Bytes:** from `lo * stride` for `min(B - lo * stride, (hi + 1 - lo) * stride + offset + 16)`
  where `B = stride * records` is today's whole copy and 16 is the widest attribute. Any length
  from the last used record's end to `B` gives the same reads: records past `hi` are only
  reached by indices at or past `records`, which are out of range either way, and the bound is
  never past `B`, so they stay out of range. Vulkan's rule (an attribute is out of range past
  the size rounded down to a whole stride) then puts exactly the same reads in range as today.
- **Stride 0:** today's whole copy (`records` bytes), unchanged.
- **The vertex offset:** every per-vertex stream starts at record `lo`, so the request's vertex
  offset becomes the guest's minus `lo`. A stream that is empty there keeps a 1-byte place, which
  no attribute fits in, so all its reads are out of range.
- **Primitive restart:** psxrs's pipelines never restart, and the console's reset-index enable
  isn't read, so every index is drawn as a vertex, and every index counts in the range. A title
  that turns restart on already differs from the console today; leaving the reset value out of
  the range would only change which wrong vertex is drawn. Recorded as a side finding.
- **Indices are read before the streams** (they are 17 KB), and scanned once.

**Tests:** unit tests of the range (indexed, not, 16 and 32 bit, offsets below 0 and past the
records, instances, stride 0, empty), each failing on a broken copy; the device test above; the
300 scenes against main's pixels; the whole device suite with validation, on bus 04.

## W-STREAMS: results

- **Commits:** `377db74` (G26 and (b)), `860391d` (main `3b7f90a` merged, with W-TEXREADS),
  `29bb1c2` (the channel rule). Each gated on its exact tree: fmt exit 0 with no output,
  workspace clippy exit 0, `cargo test --workspace` exit 0 (1,867, 1,902 and 1,903 passed).
- **Unit tests** (`renderer/tests/vertex_range.rs`, 12): the range for indexed and generated
  draws, 16 and 32 bit indices, offsets below 0, indices past the records, an attribute wider
  than the rest of its record, instances, stride 0, no vertices, the lowered offset (and its
  refusal past 32 bits), both refusals, and 2,000 random draws against a model of Vulkan's
  bound rule reading a whole copy. A copy that drops the last record fails 9 of 11 of them; one
  that ignores the vertex offset fails 2 (the random one included); one without the channel rule
  fails its test.
- **Device** (RTX 5090 at bus 04, `VK_LAYER_KHRONOS_validation`, on `29bb1c2`):
  `device_streams` passes; on a copy that binds streams without their sizes, it fails (the
  four-channel fetch past the records drew the next stream's bytes, not 0). The 300 scenes
  match main `3b7f90a`'s pixels (and `377db74` matched `c4b9732`'s). `cargo test -p gpu` with
  the device on: exit 0, 59 programs, 734 passed; every device line names PCI bus 04, and the
  only message kind is `VUID-VkImageViewCreateInfo-image-04441`, as before.
- **Not measured:** the battle. What (b) saves there, and that it refuses nothing, is the next
  battle run's to show: the reads phase and the streams' bytes, and 0 refused draws.
- **Side findings, for the ledger:** (1) the console's reset-index enable isn't read, so a
  title that restarts primitives draws its reset index as a vertex (W-READS noted it); (2) the
  step rates in v1 and v2 aren't built: every instance stream is drawn with step 1;
  (3) an attribute that runs past its record's stride reads 0 in whole at the V#'s last record on
  the device, where PS4Recomp's model zeroes only the dwords past `stride * records` (as
  before this wave; no title is known to do it); (4) the V#'s channel selects aren't applied
  to vertex attributes (a format's missing channels are Vulkan's 0, 0, 1).

## W-TEXREADS: (f) for textures (2026-12-01, branch `wave-texreads`, base `c4b9732`)

**Why now.** In Neptunia's battle (runs 47 to 49), reads are about half of submit time, and
textures about a fifth of it (run 48: 47.1 GB in 14.2 s, 0.67 MB a read). No texture compare
found a change. Today each use reads the texture into a buffer and then compares it, which is
two passes over its bytes. This builds "(f) for textures" above, as written. It runs no title.

**Plan, by file:**
- `constants.rs`: `TEXTURE_BLOCK_BYTES` (256 KB).
- `renderer/request.rs`: `TextureSpec::bytes` becomes `TextureBytes`: `New(Vec<u8>)` or
  `Kept(KeptTexture)`, with `bytes()` and `len()` (the whole byte length).
- `platform/render/kept_texture.rs` (new): the opaque `KeptTexture`, an image and the bytes it
  was made from, both shared. Only the render device can make one or take its image.
- `platform/render/textures.rs`: kept bytes are shared (`Arc<[u8]>`); a read-only `kept` lookup;
  `image` for `Kept` returns its image and updates the last use only if the entry still holds
  that same image. It never puts a kept one back. `New` compares as today.
- `platform/render/mod.rs`: `RenderDevice::kept_texture`, the lookup.
- `renderer/texture_reads.rs` (new): the read with the compare, in blocks into one buffer from
  the pool. At the first difference, the new bytes are the matching part, that block as read,
  then the rest, read once. No block is read again after it differed.
- `renderer/bound.rs`, `renderer/mod.rs`: the lookup is passed beside `is_target`. The length is
  checked first (`READ_LIMIT`); kept bytes of another length are not used (`New`).
- `renderer/pool.rs` (only `New` bytes go back), `renderer/draw_log.rs` (`bytes()`),
  `gfx10/resources.rs` and `tests/support/gfx10_quad_data.rs` (wrap as `New`). PS5 draws always
  use `New`, read through `Checked` as today. **`build.rs`'s `apart` line stays as it is:**
  `TextureBytes::len` is the whole length, so it keeps checking the full range.

**A failed block read.** The read is done again for the whole range, as today, and its error
is returned: the same text as today, naming the whole range. Nothing is uploaded and every
buffer goes back to the pool. If that read works, because memory changed between the two, its
bytes are `New`: a whole read, as today's.

**Tests** (unit tests run without a device; device tests are opt-in with `PSXRS_VULKAN=1`):
- The compare (no device): a change to the first and the last byte of each block, a shorter
  last block, a range shorter than a block, a range of exactly one and two blocks. Each gives
  exactly memory's bytes. A counting guest: every use reads every byte once, and a block that
  differed is never read again. A failed read: today's error text, and the pool gets its
  buffers back. A version that skips blocks fails them.
- The cache (device): a kept texture is not made again; a changed one is, byte for byte; a
  lookup, then an eviction and a replacement with a tiny limit, then `image()` keeps the old
  image, and never puts it back; a refused draw holding the last reference, with validation.
- Draws (device, `gpu::Host`): the same key twice in one draw with memory changing between the
  two reads, A then B and B then A, checking both bindings' pixels; a changed texture shows its
  new pixels; a failed read's error and nothing drawn.
- The 300 scenes against main's pixels (`PSXRS_BATCH_PIXELS_OUT` on main, `_IN` here), and the
  whole gpu suite with validation.

**What moves in the next battle run:** the compare leaves the `textures` phase (only the image
lookup stays there), and the `reads` time for textures should fall by about one pass over the
bytes. Neither line can be compared with an older run's.

# W-READS (g): the write watch (W-WRITEWATCH, 2026-12-02, branch `wave-writewatch`, base `391f653`)

**Historical experiment, removed from the working tree on 2026-12-03.** The standalone
`poc/writewatch` project was introduced in `75171fa`; its source remains in that Git commit.
It is not an application workspace member or a product/build dependency. Production write-watch
code lives in the normal crates. Paths and commands in this study describe the original experiment,
not a maintained tool or a remaining implementation task.

W-READS' option (g), taken up again. First a study (below, up to "Verdict"), then, on the lead's
answer, steps 1 to 3 of its plan ("(g), steps 1 to 3: built", at the end).

Written before the code. A study: a standalone proof of concept, `poc/writewatch` (its own
Cargo workspace, not a psxrs crate), and a design. Nothing goes into psxrs until the lead answers.
No GPU and no title.

## Plan

**How psxrs is laid out (read from `391f653`).** The guest runs in its own process (the
runner). Its memory is one `VirtualAlloc(MEM_RESERVE)` of `LX_GUEST_SIZE` (256 GB,
`runner_image_c.rs`); pages are committed by `commit_guest` (load, stacks, `MAP`), decommitted
only by `UNMAP` (`MEM_DECOMMIT`), and protected by `PROTECT` (`protect_guest`). The host reads
it with `ReadProcessMemory` and writes it with `NtWriteVirtualMemory` (`guest_process.rs`,
`guest_access.rs`): every host write (imports' outputs, labels, DMA, `WRITE_DATA`, flips) goes
through `Access::write`. The pipe's `READ`/`WRITE` serve only images without `BASE`.

**Instead of faults: Windows' write watch.** A reservation made with `MEM_WRITE_WATCH`
has Windows keep a written flag per page, which `GetWriteWatch` reports and its reset clears.
No page changes protection, so no handler, no fault on the guest's stack, no failed host
write and no clash with `PROTECT`. It replaces (g)'s two facts with these, tested here:

1. **F1, reset then read.** Once a reset (`GetWriteWatch` with `WRITE_WATCH_FLAG_RESET`, or
   `ResetWriteWatch`) has returned, every store whose flag it cleared is seen by any read the
   host makes after it. Said the other way: no store is both missing from every later report
   and missing from the read. This is (g)'s first fact for write watch: a processor whose
   cached translation still says "written" must not keep storing past the reset unseen.
2. **F2, no lost flags.** A report with reset clears only what it reports: a store that races
   it is in that report or a later one, never in neither, also with several host threads
   resetting the same pages.

Also tested, because the design needs them: **F3**, which writers set the flag (guest stores
of every kind, also non-temporal and across two pages; the host's `NtWriteVirtualMemory`;
pages trimmed from the working set between the store and the report; and `UNMAP` then `MAP`,
which W-READS saw missed); **F4**, whether the host can ask about the guest's process directly
(`NtGetWriteWatch` takes a process handle); **F5**, whether a 256 GB reservation can carry the
flag, and the costs.

**The test.** The host and a guest process, as in psxrs. Guest threads store all the time to
a range, with random pauses. Each round, the host resets and then reads the range (the
snapshot), keeps resetting it (also from other threads) and bumping a count per reported page,
then stops the writers, takes a last report and reads again. **A page whose count did not
move but whose bytes differ from the snapshot is a miss.** Variants: store kinds, writer
counts above the core count, range sizes, host writers, working-set trims, a version that
reads before it resets (which must miss) and one that drops a report (which must miss).

## Results (this machine: Windows 10 Pro 19045, Core Ultra 9 285K, 24 cores)

`poc/writewatch` (`cargo build --release`, then `writewatch probe`, `cost [writers]`,
`race ...` or `matrix <seconds>`). The host is one process and the guest another, started
from the same program, with a 256 GB `MEM_RESERVE | MEM_WRITE_WATCH` reservation like
`reserve_guest`'s; the host uses `ReadProcessMemory`, `NtWriteVirtualMemory` and
`NtGetWriteWatch` on its own handle to the guest, as `lift-run` would.

**F4 and F5, the probe** (`writewatch probe`: PASS, run several times): the host's
`NtGetWriteWatch` on the guest's handle works; on a reservation without the flag (today's
runner) it fails with `0xC00000EF`. The 256 GB reservation with the flag takes under 1 ms.
A reset over all 256 GB takes 360 to 530 ms, so only ranges are ever asked.

**F3, the probe:** reported exactly: a host write of 3 bytes, of 8 bytes across two pages and
of 64 KB over 17 pages; a guest store; a host write and guest stores around emptied working
sets; stores after a protection change (read-only and back, and execute-read-write), and a
store before one; guest stores and host writes after a decommit then commit. A host read
of a page already made is not reported. **Two that need care:** a host read of a page never
touched is reported (the page is made then; harmless, it only costs a read), and **a
decommit then commit is not reported at all (0 of 8 pages), while the pages read 0
afterwards**, as W-READS saw. Four orders of trim, reset, read back and store (20 each) lost
nothing. The decommit was done with `VirtualFreeEx` from the host, not the runner's own
`VirtualFree`; the design doesn't depend on which, because `layout` covers both.

**F1 and F2, the race.** The matrix's lines (each 60 s, the nine single kinds 30 s, at Below
Normal): one page with 8 writers and no pause; one page with 32 writers (above the 24 cores),
2 resetters and 2 host writers; two pages with 16 writers storing 32 bytes across the page
boundary; 16, 256, 1,024 and 4,096 pages with 8 to 48 writers, resetters, host writers and
working-set trims; host writers alone (8 and 12, a quarter of their writes up to 64 KB); each
of the nine store kinds alone on four pages (`mov` of 8 and 1 bytes, `lock xadd`, `lock
cmpxchg`, AVX across two pages, `movnti`, `vmovntdq`, `rep stosb`, `cmpxchg16b`); then the
broken versions. "Window" counts pages that changed between a read just before the reset and
the snapshot just after it: stores right at the reset that F1 is about.

| Run | Rounds | Guest stores | Host writes | Reports | Trims | Window pages | Misses |
|---|---|---|---|---|---|---|---|
| `matrix 20` (load 0 to 2%) | 147,691 | 1.10 billion | 3.78 million | 1.11 million | 604 | 1.21 million | 0 |
| `matrix 60` (old harness, below) | 398,484 | 2.75 billion | 30.7 million | 3.31 million | 1,630 | 5.10 million | 15, all in one line |
| `matrix 60`, final harness | 170,397 | 2.12 billion | 13.3 million | 4.09 million | 2,004 | 1.66 million | 0 |

The final run shared the machine with another session's `nxrs-build` (load up to 71%), so
its lines with resetters had few rounds (153 to 1,882); its parked `Unlocked` line had 65,036
rounds, 1.31 million reports, 1,936 trims and no miss. **The broken versions miss, as they
must:** reading before the reset missed 34,442, 131,208 and 124,125 pages; dropping one report
missed 193,564, 573,503 and 565,371. So the test sees a cleared flag whose store isn't in the
read, which is the shape an F1 failure would have.

**A miss found, and what it was.** The first 60 s matrix had 15 misses in one line (16 pages,
2 resetters, 2 host writers, trims), and a 90 s rerun without trims 27 (of 111,391 rounds).
Without resetters, with trims and host writers, there were none (133,761 and 72,942 rounds).
**The cause was the harness, not Windows:** a resetter thread reset the pages and then counted
them with no lock, so it could be stopped between the two while the main thread checked; that
page then looked unflagged. That is the unlocked protocol, which the design rules out. With
the report and its counting under one lock (as the design says), the same line ran 80,383 and
88,728 rounds (with trims) with no miss. To check that the kernel itself loses nothing when
resets run at once, the `Unlocked` line keeps the resets concurrent but stops the resetters
after their counting before each check: no miss in 65,036 rounds (above). A late count can
only make a page look unflagged, never hide a miss, so the old harness's other lines stand.

**Costs** (`cost 0` then `cost 8`: microseconds, medians of 200; load 2 to 11%):

| Range | Report with reset, clean | The same, 8 guest threads storing | Report, every page written | Today's whole read |
|---|---|---|---|---|
| 64 KB | 0.6 | 2.4 | 2.4 | 4.2 |
| 1 MB | 1.5 | 5.4 | 12.5 | 50.4 |
| 4 MB | 4.9 | 13.8 | 40.4 | 354.8 |
| 16 MB | 17.3 | 47.0 | 157.0 | 1,603.5 |

The guest's first store to a page after a reset costs 310 to 575 ns more (a store again costs
0 to 14 ns). The guest's page-fault count doesn't move for it (it does count one fault per
page the first time a page is made), so it isn't a counted fault; the mechanism wasn't
identified, and nothing in the design depends on it.

## The design for psxrs (not built)

**What is tracked.** The whole guest window, by Windows: `reserve_guest` adds
`MEM_WRITE_WATCH` to its one `VirtualAlloc`. That is the only runner change, and it needs a
relink. The host asks only about the ranges it reads, page by page (4 KB), never the whole
window (a reset of all 256 GB took 360 to 375 ms).

**The host's tracker**, one per guest, beside `Access` (`lift_protocol/guest_access.rs`):
- `epoch`, a counter, and `last`, a sorted map from page to the epoch of the last report that
  listed it. **Every report goes through one lock**: take the next epoch, call
  `NtGetWriteWatch` with reset on the guest's handle for the range's pages, and write that
  epoch into `last` for each page it lists. A report that isn't recorded loses its flags for
  good (the `drop-report` version shows the misses), so nothing else may reset.
- `layout`, a sequence word for `MAP`, `UNMAP` and `PROTECT`, which only the host asks for
  (`context.rs`, `protect.rs`): made odd before the request is sent, even after its answer
  or its error. A decommit then commit zeroes pages without a flag (F3), and a protection
  change can make a read fail that would have worked.
- A **stamp** is `(epoch, layout)`, taken by a report. `check(range, since)` reports the range
  and answers "unchanged" only when `since` is given, its layout is even and equals the
  current one, and no page of the range has a `last` above `since`'s epoch. It returns the
  new stamp as well.
- `last` is pruned by raising a floor: past a size, clear it and set `floor` to the next
  epoch; a stamp below the floor is never unchanged.

**A texture's use** (`renderer/texture_reads.rs`): `KeptTexture` gets the stamp of the report
made **before** the read or compare that gave its bytes. Each use first calls `check` on the
texture's range with the kept stamp. "Unchanged" gives the kept image with no read and no
compare. Otherwise the use reads and compares as (f) does today, and the bytes it keeps get
the new stamp, which was taken before that read. A stream or index range can use the same
check later; Neptunia's streams are the larger part of its reads.

**On any doubt, read in full**, as today: no write watch (an old image: `NtGetWriteWatch`
answers `0xC00000EF`, so the host uses (f) for the whole run, with no new message and
`PROTOCOL` unchanged), a report that fails, no stamp, a layout that is odd or moved, a page
reported since, a stamp below the floor, a length that differs. A range that is reported
changed on several uses in a row can stop being reset for a while: it then stays flagged,
so it is read every time and costs the guest nothing.

**Why it is exact, given F1 to F3.** Take a store to the range that comes before the use's
report. If the stamp's report, or one before it (they are ordered by the lock), cleared its
flag, F1 says the read after that report saw it, so the kept bytes have it. If not, its flag
was set after the stamp's reset, and F2 says a later report
lists it, no later than the use's; that report is recorded, so the page's `last` is above the
stamp and the use reads in full. Host writes set the flag like guest stores (F3). The only
change without a flag that was found, a decommit then commit, moves `layout`. So an
"unchanged" answer gives exactly the bytes a read at the moment of the check would give,
except for stores that race the check itself, which today's read races in the same way (it
isn't a snapshot either).

**What makes it fail.** A writer that changes guest memory without the flag and without
`layout`: none other was found in psxrs (no file reads into guest memory after loading, no
GPU import of guest memory, no second mapping, no large pages). A new one would have to be
added to the tracker, as `MAP` is. And F1 and F2 are tested, not proven: see the results.

**What it costs per draw.** One `NtGetWriteWatch` per texture use, under the tracker's lock,
plus a look in `last` over the range's pages: about 1.5 to 5.4 us for 1 MB and 4.9 to 13.8 us
for 4 MB, against 50 and 355 us for today's read alone (the (f) compare adds to that). In the
guest, each page of a checked range that it writes costs about 0.3 to 0.6 us once per check.

**What it might save (an estimate, not a measurement).** Tetris (run 42): 3.33 s of every 10
s are texture reads of 18.3 GB, and 65% of them repeat. If those repeats are unchanged, about
2.2 s of 10 s would go, for about 0.05 to 0.1 s of checks; more if first uses in a frame are
unchanged since the last frame, which no run has counted. Tetris is a PS5 title, whose
draws today always read (`New`), so its texture path would need the kept image and the
stamp too. Neptunia (run 52): textures 22.1 s, the same reasoning; its streams, the larger
part, would need the check on stream ranges.

**The order to build it in, if the lead agrees:** (1) the runner's flag, relinked; (2) the
tracker and `layout` in the host, with `NtGetWriteWatch` behind `services/platform`; (3)
PS4 textures in a checking mode: the check decides, (f) still compares, and an "unchanged"
whose bytes differ is counted and named (one would end the plan); a title run with it;
(4) then the skip; (5) PS5 textures and streams.

## Verdict

**Write watch can be made exact on this machine, as far as testing can show, and it is a
much better base than (g)'s faults.** It needs no fault handler, no protection change and
nothing on the guest's stack, and host writes work as they are. The two facts held: no
store was both missing from the reports and missing from the read, in every kind of store
and timing tried, while the two broken versions missed tens of thousands of times. The one
change it doesn't see, a decommit then commit, is done only at the host's request, so the
host can mark it itself. **Still unproven:** a test can't show that no race exists; only this
machine and Windows build were tested; the cause of the 0.5 us first store wasn't found;
Windows' memory combining of identical pages wasn't tested; and the write-watch bitmap's
memory for 256 GB wasn't measured. The checking mode in step (3) is the guard for all of it.

**Process notes.** The proof of concept's raw outputs are not committed (numbers above). One
slip: two paths (`std::sync::atomic::Ordering::SeqCst` to `Ordering::SeqCst`) in
`poc/writewatch/src/cost.rs` were changed with `sed`, not the editor.

## (g), steps 1 to 3: built (checking mode only)

The lead's answer: build steps 1 to 3; the skip (step 4) waits for a Neptunia battle run that
shows **0 disagreements over the whole battle**.

1. **The runner** (`lift/runner_image_c.rs`): `reserve_guest` reserves with
   `MEM_RESERVE|MEM_WRITE_WATCH`. Nothing in the runner reads it. It needs a relink.
2. **The host's tracker** (`lift_protocol/write_watch.rs`, owned by `guest_access.rs`'s
   `Access`): one lock around "next epoch, `NtGetWriteWatch` with reset on the range's pages
   (`ProcessMemory::written`, `services/platform`), record each listed page's epoch". The
   layout is two counts, of `MAP`, `UNMAP` and `PROTECT` requests started and finished
   (`protect.rs` now holds all three, each run inside `Tracker::changing`); a look while one is
   under way gets a layout no later look equals. A plain odd/even word would have broken with
   two requests at once. The first failed report turns the tracker off (an old image answers
   `0xC00000EF` every time), and every answer after is "unknown". Past 2^20 remembered pages it
   starts over, and older looks are never unchanged. `os::GuestAccess::watch` is the boundary;
   any other memory answers "unknown".
3. **PS4 textures, checking mode** (`renderer/bound.rs`): each use asks `watch` for its range,
   with the kept texture's stamp, **before** the read, then reads and compares as (f) does,
   which decides. The kept image's entry takes the stamp of the look made before the read that
   matched it (`platform/render/textures.rs`, `kept_texture.rs`); PS5 draws keep none.
   `services/watch_check.rs` counts each use, and the progress line says
   `lift progress watch check: <n> texture uses; <n> unknown, <n> with nothing to compare,
   changed <n> (same bytes <n>, different <n>), unchanged <n> (same bytes <n>, different <n> =
   disagreements)`, counted from the start of the run. The first 16 disagreements are named on
   stderr: `lift watch check: DISAGREEMENT: the texture at <address>+<length> ...`.

**What it costs in a run:** one `NtGetWriteWatch` per PS4 texture use, inside the reads phase,
and the guest's first store to a page of a texture range after each look. The reads phase
should grow a little; nothing is skipped yet.

**Tests:** `lift_protocol/tests/write_watch.rs` (6): the pages a range touches; a page listed
after a look is a change and one before isn't; a page listed again moves forward; a look from
before a start-over is never unchanged; a change under way or since, also two at once, is never
the same layout; memory that can't say is unknown and turns the tracker off; and **on a real
reservation with a write watch** (this process's, through `ProcessMemory`), host writes are
seen by every later look whichever look reported them first, across pages, and a `MAP`-type
change since a look, or under way at it, makes it changed. `renderer/tests/bound_watch.rs` (2):
the watch is asked first, for exactly the range that is read, and its stamp goes with the
bytes; with the look moved after the read, both fail. `services/tests/watch_check.rs` (2): the
counting and the line.

**Gate on `32ab68b`:** fmt exit 0 with no output, workspace clippy exit 0, `cargo test
--workspace` exit 0 (1,921 passed).

**The relink.** Main's package (`D:\Projects\psxrs\target\packages\neptunia`, image
`6e4b1a8c...`) is left as it is. A copy in this worktree, `target\packages\neptunia`, was
relinked with this branch's release `psxrs-build` (`848f51ba...`): `relink --outdir <copy>
--priority below --machine`, "linked with this runner from kept objects: 192", 2 s, exit 0.
Its `runner.c` reserves with `MEM_RESERVE|MEM_WRITE_WATCH`; its image is
`cc3c75ea6b20080cbdb724304c629e67940fdc8ad3227ef89b549853384a1968`. **Harness:** the scenario
pins the old image, so `play.py` takes `--image-sha256` for a relinked copy (`play_lift.py`'s
check uses it in place of the scenario's); the harness's 21 tests pass, and its preflight
refuses the copy without the option and accepts it with it.

**The checking run** (on the lead's GPU 1 turn), from this worktree:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'; (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
py scripts/play.py neptunia-battle --source D:\Projects\psxrs-writewatch\target\packages\neptunia `
  --image-sha256 cc3c75ea6b20080cbdb724304c629e67940fdc8ad3227ef89b549853384a1968 `
  --exe D:\Projects\psxrs-writewatch\target\release\psxrs-build.exe --label watchcheck
```

What it must show: `lift progress watch check` lines with no unknowns once the battle runs (an
unknown would mean the watch is off), unchanged uses in the thousands, **and 0 disagreements
over the whole battle**, with no `DISAGREEMENT` line in the player's output.

### The checking run (2026-12-02, 04:03:02 to about 04:20, on the lead's GPU 1 turn)

Run folder `build\play\20261202-040302-watchcheck` (as above, `--label watchcheck`). The
player was on PCI bus 04. The route was done at 262 s. The battle ran from about 470 s at 2 to
3 fps; the last capture (`228-watch.png`) is the first battle with its "Basic Controls"
tutorial open, as an unattended run leaves it. The image was unchanged (`cc3c75ea...`).
**The run ended at 1,020.9 s, not 1,500:** the harness's GPU check found another program on GPU
1 (`eglantine.exe`, PID 7745872, not ours), sent quit, and the player exited with code 0. So
about 550 s of battle were checked, not the scenario's whole length.

**The totals, from its last line:**
`lift progress watch check: 1373431 texture uses; 0 unknown, 357 with nothing to compare,
changed 11586 (same bytes 11586, different 0), unchanged 1361488 (same bytes 1361488, different
0 = disagreements)`.

- **0 disagreements** in 1,361,488 unchanged answers (99.1% of all uses), each of which the
  compare found byte for byte the same. No `DISAGREEMENT` line was printed.
- 0 unknown in all 97 lines: the watch was on from the first texture to the last.
- The 11,586 "changed" answers all had the same bytes too: pages written with the same
  values, or other data in a texture's pages. That is the watch being conservative, and it
  costs only a read; none was a change that the watch missed, since none had different bytes.
- **Not shown:** a texture that the title really changes. No use in this run had different
  bytes, so the run can't show the watch catching one; the unit tests and the proof of
  concept do. Times: not compared with run 52 (the reads phase also holds the looks now).

The lead's answer: a pass. Build step 4, keep checking mode behind an option.

## (g), step 4: the skip for PS4 textures

`renderer/bound.rs`: after the look, **"unchanged" with kept bytes of the range's length uses
the kept image, with no read and no compare**, and the use takes the new look's stamp (this look
listed no page of the range, or it couldn't be unchanged, so memory at the look holds the kept
bytes). Every doubt reads and compares in full, as (f) does: unknown (no write watch, a failed
report), no kept bytes of that length, a page reported since, a layout change since or under
way, a look older than the tracker's start-over. **Checking mode** stays, behind
`PSXRS_WATCH_CHECK` (read once; `play.py --env PSXRS_WATCH_CHECK=1`): nothing is skipped, and
disagreements are counted and named as in the checking run, so another title can be audited the
same way. The decision is `watch_check::skips(watched, kept, checking)`. The progress line now
says `unchanged <n> (skipped <n>; checked: same bytes <n>, different <n> = disagreements)`.
A skipped use isn't a read, so it is in neither the `reads` time nor the texture read counts.

**Tests:** `services/tests/watch_check.rs`: skipping takes the kept image only when unchanged
with kept bytes (not when changed, unknown or nothing kept); checking never skips; the counts
and the line. `renderer/tests/bound_watch.rs`: an "unchanged" with nothing kept still reads.
A `KeptTexture` holds a device image, so no test without a device reaches the skip itself; the
measuring run does, through its `skipped` count.

**Gate on `d78201b`:** fmt exit 0 with no output, workspace clippy exit 0, `cargo test
--workspace` 1,924 passed. The copy was relinked host-only (the image unchanged,
`cc3c75ea...`, "already holds this runner"; `psxrs-lift-run.exe` is this build, `e067b6b5...`).

### The measuring run (2026-12-02, 04:29:07, `--label watchskip`, on the lead's GPU 1 turn)

`build\play\20261202-042907-watchskip`: the whole 1,500 s, bus 04, quit at the time limit, exit
code 0, `test_run_used` 0, image unchanged; 0 refusal, fault or stop lines. Route done, battle
from about 390 s; the last capture is the same first-battle tutorial screen as the checking
run's (by eye). Load 25% mean (20 to 32%; run 52: 21%). `play.py summary` over 395 to 1,495 s,
against run 52's battle (380 to 465 s):

| | Run 52 | This run |
|---|---|---|
| fps | 2.80 (257 flips in 91.8 s) | **3.92** (4,331 in 1,104.3 s); 395 to 485 s alone: 3.58 |
| Row medians | 300 to 360 ms | 229 to 284 ms |
| Submit time a frame | 242 ms (62.3 s) | 136 ms (588.3 s) |
| Reads, share of submits | 57.4% | 38.6% |
| Batches, share of submits | 22.8% | 30.9% |
| Texture reads | 185,336, 124,755 MB, 22.1 s | **16, 6.6 MB, 0.0 s** |
| Streams a frame | 147 MB | 147 MB (637,382 MB in 141.7 s) |

The last watch-check line: `3336472 texture uses; 0 unknown, 357 with nothing to compare,
changed 11303 (same bytes 11303, different 0), unchanged 3324812 (skipped 3324812; checked:
same bytes 0, different 0 = disagreements)`. 99.65% of uses were skipped; every "changed" use
was read and compared, and all had the same bytes.

**Not timed on its own: the looks.** The reads phase is 227.1 s, and the read kinds add up to
176.4 s (streams 141.7, descriptors 20.9, buffers 9.0, indices 4.8). Most of the other 50.7 s
is likely the 3.3 million looks, about 15 us each, but nothing times them apart. **The limits
now:** streams (24% of submits) and batches (31%, full batches 28 ms of GPU each). Step 5 (PS5
textures and streams) waits for the lead.

## (g), step 5: PS5 textures (merged main `c53b84a` and `b49783a` in first)

The lead's answer: PS5 textures, then streams on both consoles, each with one checking run
showing 0 disagreements before its skip; Tetris through a harness scenario, not by hand.

- **One path for both consoles** (`renderer/texture_watch.rs`, declared from
  `texture_reads.rs`): `watched_texture` does the look, the skip and the counting; PS4's
  `bound.rs` and PS5's `gfx10/resources.rs` both call it. **The PS5's checked memory**
  (`gfx10/checked.rs`, which refuses a target's memory and its HTILE) answers "unknown" for a
  range it refuses, without asking memory, so a texture over a target is read and refused as
  before; a skip can never pass the check (`gfx10/tests/checked.rs`, 2 tests).
- `watch_check` counts textures and streams apart, one progress line each (`lift progress watch
  check: <n> texture uses; ...` and `... stream uses; ...`).
- **The harness:** a scenario's `hold` (seconds) sets how long its presses are held (Tetris 0.3
  s, as in run 37; the others keep 1.2 s), and `tetris-gameplay` is in `scenarios.toml`.
- **Gate on `938d687`:** fmt exit 0, clippy exit 0, 1,926 workspace tests passed; the
  harness's tests passed (one `test_quiet_play` test, `..._is_said_to_have_ended`, failed once
  while the Tetris run loaded the machine and passed alone; that file isn't changed here. For
the lead's G32).

**The Tetris package:** a copy of main's (`fe72b5f9...`) in this worktree, relinked with the
flag (155 kept objects; image `cb685fbc67ae2dad3708c3afa1ebc4c5b195e1ab24f452bfac0ae01a3c1971ef`),
then host-relinked for each new host.

### The Tetris checking run (2026-12-02, 05:07:50, `--label tetrischeck`)

`play.py tetris-gameplay --source <copy> --image-sha256 cb685fbc... --env PSXRS_WATCH_CHECK=1`,
on the lead's GPU 1 turn. Bus 04; the full 600 s; quit at the limit, exit code 0,
`test_run_used` 0, image unchanged. **Run 37's captures are gone**, so this one run was driven
through the harness's operator lines (`commands.txt`, each press logged with captures around
it; the lead's decision): Cross on the title, Square on the menu, Cross on the library, Cross on
PLAY GAME, Cross on Time Warp's title, Cross on SINGLE PLAYER, Cross on TIME WARP SCORE
ATTACK, Cross on START, each held 0.3 s and each seen the first time. Gameplay from about
220 s (`084-watch.png`: the board, an L piece, TIME 00:00:04).

**The totals:** `132243 texture uses; 0 unknown, 45 with nothing to compare, changed 11653
(same bytes 10517, different 1136), unchanged 120545 (skipped 0; checked: same bytes 120545,
different 0 = disagreements)`. **0 disagreements**, no `DISAGREEMENT` line, 0 unknown. **This
run also shows the watch catching real changes:** 1,136 uses whose bytes differed, every one
called changed.

**The references and the route.** The eight "before" captures are the references, in
`D:\Projects\psxrs\target\references\tetris\run-tetrischeck` (game art, outside git): title,
menu, library, page, twtitle, select, type, setup. Every capture of the run was scored against
them with `play_screens`' matcher: each screen scores 12 to 31 against its own reference and
at least about 4 more against the others, except select and type, which look alike (on type,
select 13.6 and type 14.4; on select, type 18.1 to 19.6). So select also needs `type >= 17`,
and type's limit is 14.5. Tests (`test_play.py`, `TetrisRoute`): the run's recorded rows give
the eight presses in order; no screen is taken for another; every route screen has a
reference. **Not yet run:** the matched route itself, on the measuring run.

## (g), step 5: PS4 streams (`6a898ff`)

A stream's bytes have no device image to keep, so the host keeps them: `KeptStreams`
(`renderer/kept_streams.rs`, inside the renderer's persistent `Pool`, since a draw's reads get
that and nothing else) holds each exact range's bytes with the stamp of the look made before
they were read. `watched_stream` (called from `bindings::stream_bytes` where it read before;
the once-per-draw share of an equal range stays first) looks first; unchanged and kept, and not
checking, **copies the kept bytes into the pool buffer instead of reading the guest's memory**;
anything else reads, compares with the kept bytes, counts (`stream uses`), and keeps what it
read (only the stamp when the bytes are the same). "Unknown" keeps nothing, so an old image pays
no copy. The cache holds at most 1 GiB (`STREAM_CACHE_BYTES`); a full one drops its least used
in one pass down to three quarters, and a range of more than a quarter isn't kept. What a skip
saves is the read across processes, not the copy into draw memory. Tests
(`renderer/tests/kept_streams.rs`, 6): unchanged is copied, not read, when skipping; checking
reads every use and still keeps; a changed stream is read and its new bytes kept; unknown is
always read and keeps nothing; another length at the same address isn't the kept one; the
cache's eviction and its quarter limit.

**PS5 streams are not done, by the numbers:** in the Tetris checking run, formatted loads (the
PS5's streams) took about 68 ms in each 10 s (440 MB), against about 2.5 s for its textures, so
they aren't worth plumbing a kept store through `gfx10/build.rs` for now (the lead agreed).

### The Tetris measuring run (2026-12-02, 05:22:06, `--label tetrisskip`): faster, then a lost device

The release host from `938d687`'s tree (PS5 texture skip; no streams), the relinked copy, no
`PSXRS_WATCH_CHECK`. **The matched route ran by itself:** all eight screens seen and pressed
(title 13.32 to setup 17.57), done at 196 s. Gameplay, 10 s intervals from about 200 to 290 s,
against run 42:

| | Run 42 | This run |
|---|---|---|
| Flips | 173 to 178 | 258 to 273 (about 26 fps) |
| Frame median | 56.2 to 57.7 ms | 36.4 to 37.4 ms |
| Building | 4.43 to 4.50 s | 1.73 to 1.98 s |
| Texture reads | 3.33 s (18.3 GB) | 1 ms (0.5 MB) |
| The device | 1.64 to 1.70 s | 2.28 to 2.34 s |

**Then, at 298 s, the device was lost:** `sceAgcDriverSubmitDcb ... gpu present rendered: Vulkan
queue submit failed with VkResult -4`, and the system log has one `nvlddmkm` event 153, "Error
occurred on GPUID: 400" (bus 04), at 05:27:35, the only NVIDIA event in six hours; the player
started about 30 s after the harness, so the two match. The player quit cleanly (exit code 0,
`test_run_used` 0, image unchanged); nothing else of ours or the owner's was on bus 04. **The
cause isn't known.** A skipped use hands the device the same `Kept` image that (f)'s
all-bytes-match path did (the checking run used that path 120,545 times in 600 s with no fault);
what changed is the frame rate, about 50% higher. Not done: a repeat, or a run with the
validation layer. Watch check at the end: 87,139 texture uses, 0 unknown, 78,858 skipped,
8,236 changed (1,139 with different bytes, all read).

The lead: no PS5 merge until the loss is understood; `nvlddmkm` event 153 also fired twice the
day before (21:51) with no Tetris work running. `wave-writewatch-ps4` (`ffe4a31`) is this branch
with the PS5 path reading in full again (no stamp), for a PS4-only merge; its gate: fmt, clippy,
1,932 passed.

### The Tetris validation run (2026-12-02, 05:34:02, `--label tetrisvalid`)

One release host for this and the Neptunia streams run, from `7d9e2ab` (the PS5 skip and PS4
streams; `b7e72900...`), with both copies host-relinked (images unchanged). `--env
VK_LAYER_PATH=D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin --env
VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`; the player's loaded modules showed the
layer's DLL (and **RivaTuner's `RTSSVkLayer64.dll`, which is injected into the player too**).
The whole 600 s, the route by itself, quit at the limit, exit code 0, image unchanged; **no
device loss and no new `nvlddmkm` event**; about 29 fps (289 to 290 flips in 10 s, frame median
about 34 ms). Watch check: 159,907 texture uses, 0 unknown, 145,439 skipped.

**The layer found a race on the host** (`player.out.txt` line 722, about 150 s in):
`UNASSIGNED-Threading-MultipleThreads-Write: vkQueueSubmit(): THREADING ERROR : object of type
VkQueue is simultaneously used in current thread "main" (vkQueueSubmit) and thread
"lift-import" (vkQueueSubmit)`. A queue must be synchronized by its user, and two submits at
once are undefined; a lost device is one of the known results. From the source: `Context`
holds a bare `vk::Queue`, with no lock, submitted to by `graphics/draw.rs`, `dispatch.rs`,
`resources/commands.rs` and `present/swapchain.rs` (present); the window's thread submits while
`lift-import` submits draws. **This is older than the write watch**; a higher frame rate makes
an overlap likelier, which fits the loss coming in the first run at 26 fps, but it isn't
proven: here the race was seen once without a loss. The only other message was the known
`04441`. **Side finding for the ledger:** the unlocked queue; the fix (one lock taken by every
submit and present) is its own wave, not this one's. *(The lead made it G37 and gave it to
this wave, below.)*

### The Neptunia streams checking run (2026-12-02, 05:45:08, `--label streamscheck`)

The same host (`b7e72900...`), the Neptunia copy (image `cc3c75ea...`), `PSXRS_WATCH_CHECK=1`.
The whole 1,500 s, quit at the limit, exit code 0, image unchanged. **Streams:** `4934186
stream uses; 0 unknown, 7759 with nothing to compare, changed 435338 (same bytes 431674,
different 3664), unchanged 4491089 (skipped 0; checked: same bytes 4491089, different 0 =
disagreements)`: **0 disagreements**, no `DISAGREEMENT` line, and 3,664 real changes all called
changed. **Textures** (checked too): 2,303,899 uses, 2,291,948 unchanged with the same bytes, 0
disagreements. So the PS4 streams' skip is cleared on the lead's rule; its measuring run is
next. `wave-writewatch-ps4` is for the lead to merge.

## G37: one lock for the Vulkan queue (`79fecc1`)

`platform/queue.rs`: `Queue { queue, lock }`, whose `with` runs a use of the queue holding the
lock; `Context::queue` is one. Every `vkQueueSubmit` (`graphics/draw.rs`, `dispatch.rs`,
`resources/commands.rs`), the `vkQueuePresentKHR` (`present/swapchain.rs`) and the four
`vkDeviceWaitIdle` (`graphics/mod.rs`, `state.rs`, `swapchain.rs`, `commands.rs`) go through it,
each holding it only for that call; fence waits are outside it. The two integration-test
platform modules include `queue.rs` too. Tests (`platform/tests/queue.rs`): sixteen threads
using the queue fifty times each, with a pause inside, never have two uses inside at once
(**with the lock removed it fails, 16 inside**); a use that panicked doesn't lock it for good.
Gate: fmt, clippy, 1,952 workspace tests.

**The device suite** (on `3c60a8c`, whose `crates/` are `79fecc1`'s; 06:16:53 to 06:25:24;
`PSXRS_VULKAN=1`, the `vksdk-x` layer through `VK_LAYER_PATH` and `VK_INSTANCE_LAYERS`,
`--no-fail-fast --nocapture`): exit code 0, 777 passed, none failed or ignored; all 108 device
lines name PCI bus 04; the only message is `04441` (178 times).

**Tetris with the layer and the G37 host** (`1c0d2ad1...`, the copy host-relinked):
- `20261202-062540-tetrisg37`: no threading error and no loss in 600 s, **but its route stopped
  at the type screen**: its animated background moved the whole-screen score to 16.6, past the
  14.5 limit, so it never reached gameplay. Fixed in `03f4cd3`: the type screen's header
  (`typehead`) scores 46.6 on every type capture of three runs, 79.3 on every select one and
  91.5 on setup; select needs `typehead >= 60`, type `typehead <= 50` (limits 15 and 19); the
  drifted capture is a test row.
- **`20261202-063811-tetrisg37b`:** the route by itself to gameplay (type 14.6); the whole 600
  s, exit code 0, image unchanged; about 29.4 fps (293 to 294 flips in 10 s, frame median 33.5
  ms); **no threading error** (the only message, `04441`), no device loss, no `nvlddmkm` event.
  Watch check: 184,807 texture uses, 0 unknown, 168,212 skipped, 884 real changes called
  changed. One clean run doesn't prove the race gone, only that this run didn't show it, where
  `tetrisvalid` (before G37) did.

The lead merged this branch as `54c74f7` (PS5 textures, G37). **A slip:** a `git add scripts`
committed `scripts/__pycache__/play_screens.cpython-312.pyc` from one of this wave's Python
runs; the lead removed it on main (`b17938d`, `__pycache__/` now ignored), merged here.

### The Neptunia measuring run with streams (2026-12-02, 06:55:20, `--label streamskip`)

The G37 host (`1c0d2ad1...`), the Neptunia copy (`cc3c75ea...`), textures and streams both
skipping. The whole 1,500 s, quit at the limit, exit code 0, `test_run_used` 0, image unchanged,
0 refusal, fault or stop lines; battle from about 370 s; load 20% (19 to 22%). `play.py summary`
over 395 to 1,495 s, against `watchskip` (textures only, same window):

| | `watchskip` | This run |
|---|---|---|
| fps | 3.92 (4,331 flips in 1,104.3 s) | **4.31** (4,706 in 1,092.6 s) |
| Submit time a frame | 136 ms | 124 ms |
| Stream reads | 6,466,040, 637,382 MB, 141.7 s | **385,892, 660 MB, 0.7 s** |
| Reads, share of submits | 227.1 s (38.6%) | 218.2 s (37.4%) |
| Batches | 181.6 s (30.9%) | 182.0 s (31.2%) |

Watch checks: streams `7855423 uses; 0 unknown, 8020 with nothing to compare, changed 622199
(same bytes 617994, different 4205), unchanged 7225204 (skipped 7225204)`; textures 3,702,313
uses, 3,690,704 skipped.

**Why only 10%:** the stream reads are gone, but the reads phase barely moved. Its read kinds
now add up to 37.8 s (descriptors 22.4, buffers 9.7, indices 5.0, streams 0.7), so about 180 s
of it is the work around them: 11.5 million looks (`NtGetWriteWatch` under the tracker's
lock, about 10 to 15 us each by this estimate) and the copies of kept stream bytes into draw
buffers (about 637 GB). **Neither is timed on its own.** Next for speed: fewer looks (one per
submit, or per batch of ranges, instead of one per use), handing kept stream bytes over without
a copy, and timing both; then batches (31%).

## Brief for the next agent: (g)'s cost (approved by the lead, 2026-12-02)

Base: `wave-writewatch` at `a5f2fe9` (main `ec0948f` plus these notes). Read this section's
whole (g) story first; the code is `lift_protocol/write_watch.rs` (the tracker, one lock around
report and record), `renderer/texture_reads/texture_watch.rs`, `renderer/kept_streams.rs`,
`services/watch_check.rs`. Each step: a checking run (`PSXRS_WATCH_CHECK=1`, 0 disagreements)
before its measuring run; Neptunia through `play.py neptunia-battle` with `--source` and
`--image-sha256` for a host-relinked copy, Tetris through `tetris-gameplay`; GPU turns from the
lead.

1. **Time the looks and the kept-bytes copies** (a timer each, in `measured` or the progress
   lines), so the 180 s left in the reads phase is measured, not estimated.
2. **One look per submit, or per batch of ranges, instead of one per use.** The rule to keep:
   a look must come before every read it vouches for, and a write between the look and a use
   must still be caught. Write down why the batched look is exact before building it, and test
   the cases (a write after the batched look and before a use; a range not in the batch; a
   `MAP`/`UNMAP`/`PROTECT` in between; several threads). One candidate to examine: a submit's
   ranges looked at together under the tracker's lock, with each use then trusting only a look
   made after the last thing that could have written (host writes inside the submit, such as
   DMA and `WRITE_DATA`, go through `Access::write` and so set flags, but a use after them
   needs a later look).
3. **Hand kept stream bytes over without copying,** if the draw buffer can reference them
   safely (today `VertexStream.bytes` is a `Vec<u8>` from the pool, copied into draw memory).

## (g)'s cost (branch `wave-wcost`, base main `427c36b`)

### Step 1: the two timers (`d557723`)

`measured` has two more timers: **`watch looks`** (`Span::Looks`, around every
`GuestAccess::watch` call in `texture_watch.rs` and `kept_streams.rs`) and **`kept copies`**
(`Span::KeptCopies`, around a skipped stream's `pool.take` and its copy of the kept bytes).
They show in the `measured timers` progress line and in `play.py summary`. A timer's own time
is left out of the phase it sits in (the totals' `phases`), but the renderer's `reads` line
still holds it, so the two can be set against the 218 s directly. Tests:
`renderer/tests/kept_streams.rs` `looks_and_kept_copies_are_timed` (three uses of one stream
make three looks and two kept copies; the first use reads) and `renderer/tests/bound_watch.rs`
`a_texture_look_is_timed` (one look, no copy). Both fail to build without the timers. The
measuring lock moved from the `measured` tests into `measured` (`measuring_alone`,
`taken_spans`, test-only) so that renderer tests can measure too. Gate: fmt, clippy, 1,954
workspace tests, 38 script tests.

### The timing run (2026-12-02, 07:34:20, `--label wcosttime`, on the lead's GPU 1 turn)

`d557723`'s release host (`47997d20...`) in the Neptunia copy host-relinked in this worktree
(image `cc3c75ea...`, unchanged after), no `PSXRS_WATCH_CHECK`. The whole 1,500 s, quit at the
limit, exit code 0, `test_run_used` 0, 0 refusal, fault or stop lines. `play.py summary` over
395 to 1,495 s (the window of `streamskip`): **4.20 fps** (4,622 flips in 1,101.5 s; the
timers' own cost and run-to-run spread against `streamskip`'s 4.31), submits 575.0 s, reads
211.5 s (36.8%), batches 184.2 s (32.0%).

| Inside the reads phase | Count | Time | Each |
|---|---|---|---|
| **Kept copies** | 6,521,642 | **106.8 s** (18.6% of submits) | about 16 us |
| **Watch looks** | 10,297,816 | **25.7 s** (4.5%) | about 2.5 us |
| Read kinds (descriptors 22.8, buffers 9.5, indices 4.8, streams 0.7) | | 37.8 s | |
| Not timed on its own (the rest of the phase) | | about 41 s | |

**The estimate was wrong about the looks:** they are 2.5 us each, not 10 to 15, so all of
them together are 26 s. **The copies are the cost:** 107 s, about four times the looks. Watch
checks: textures 3,572,413 uses, 3,560,741 skipped; streams 7,592,277 uses, 6,980,766
skipped, 4,019 real changes called changed. By the lead's rule (3), step 3 (no copy) comes
before any batched look; a batched look could save at most the 26 s.

### Step 2, before building: why a batched look is exact

**What a look promises today.** A use's look `L` (one `NtGetWriteWatch` over its range, with
reset, under the tracker's lock) records every page of the range written before `L`. If none
was written since the kept bytes' stamp, memory at `L` holds the kept bytes, and the use takes
them: the picture it draws is memory as of `L`, a moment during its own draw's processing.

**What the console requires.** A GPU read in a submit must see a guest write only when the
write is *ordered* before it. Only two things order a guest write before a GPU read:
1. **The submit**: what the guest wrote before the submit started (or before our processing of
   it started, which is later).
2. **A wait in the command buffer** (`WAIT_REG_MEM`, PS4 `executor/memory.rs::wait`; PS5
   `Command::Wait` and `Command::WaitSafe` in `gfx10/effects.rs`): the GPU stops until the
   guest writes a value, so whatever the guest wrote before releasing it is ordered before
   every later read.

A label or fence the GPU writes tells the guest that the GPU *passed* a point, never that it
hasn't reached a later one, so a guest write after a label, with no wait after it, is still
unordered with the later draws: on the console the GPU may already have read that memory. A
guest write that nothing orders may be seen or missed. Our host writes (DMA, `WRITE_DATA`,
fence labels, constant-engine dumps, the PS5 `Write`/`Release`, all through
`GuestAccess::write`) are the GPU's own and must always be seen by later reads.

**The batched look.** The tracker keeps a **generation**: the page ranges already looked at
since it began (merged intervals). A use whose whole range is in the generation makes no new
look. It is answered from the recorded pages as today (`unchanged` = same layout and no page
of the range recorded after `since`). A use with any page outside the generation looks at its
whole range as today, and the range joins the generation. The generation **ends** (its ranges
are cleared, so the next use looks again):
- when a submit's processing starts, on either console (after it holds its lock);
- when a wait ends, on either console (memory or register: always, to be safe);
- when the layout changes (`MAP`, `UNMAP`, `PROTECT`: the started count differs from the
  generation's, or one is under way);
- when the tracker starts over (`WATCH_REMEMBERED`).

**Host writes** don't end it: `Access::write` records the written pages at a new epoch,
under the same lock, right after the write. A later use of a range holding them, with kept
bytes stamped before, is "changed" and reads; the write watch's flag is also set, so the next
real look records them again (only a later epoch: at worst one extra read).

**The stamp** a use gets is the epoch recorded last and the layout, both taken under the lock
when it is answered (as today, the layout before the look, or `MOVING`). Bytes read after
that answer hold every write recorded up to that epoch. A write not yet recorded, such as a
guest write after the generation's look, is recorded by a later look at a later epoch, so the
next generation calls the range changed.

**Why that is exact:**
- *The look comes before every read it vouches for.* A skip is answered only from a look made
  earlier in the same generation, at the latest one whose answer included the range.
- *A write between the look and a use is caught when the console orders it.* A host write
  is recorded before the next use. A guest write ordered by the submit or by a wait comes
  before the generation's start, so the generation's looks (all made after its start) record
  it. A layout change ends the generation. A guest write that nothing orders, made after the
  look in the same generation, may be missed. That is a picture the console allows: the GPU
  could have read the range at the look.
- *Several threads:* the generation is one for the tracker, under its lock, and every event
  ends it for every thread. A use's covering look was made after the last event of its own
  submit (events on its thread come before its uses, and an end clears the ranges under the
  lock), so another thread's events can only cause more looks.
- *Monotonic within a generation, for the same exact range:* a read keeps bytes with a stamp
  newer than its look, so a later skip of that range hands the same bytes.

**What it gives up, stated plainly.** For a guest write that nothing orders (a race on the
console too), a later draw may see memory older than an earlier draw's fresh read of an
overlapping range. Today's per-use look would see the write. **The checking run tests the
assumption:** in a generation, a read and compare that finds different bytes where the
watch said unchanged is counted as a disagreement, so a game that writes memory a submit
reads without a wait shows up as disagreements, not as silently wrong pictures.

**The lead did not approve it (2026-12-02), and the reason is right.** Descriptors, index
lists and plain buffers are still read fresh on every use, with no look. A title thread that
writes new texture bytes and then a new descriptor pointing at them, with no wait, is racing on
the console too, but there the CPU's stores are ordered and the GPU reads memory as it is at
the draw: a draw that sees the new descriptor sees the new texture. Under the generation, a
later draw reads the new descriptor fresh and takes the old texture from a look made earlier in
the generation: **new pointer, old texture, a picture no console shows** (option (a)'s case,
rejected earlier). The argument above fails because it treats the watched ranges alone: the
unwatched fresh reads of the same draw are later than the generation's look. A checking run
can only say whether it happened in that run, and the bar is exact, not "not observed". The
approved directions: (1) a generation of **one draw** (all of a draw's watched ranges answered
from looks made for that draw, exact by the argument accepted for the once-per-draw stream
share); (2) **cheaper looks that vouch for the same thing** (less under the lock, adjacent
ranges in one call, no reset where the epochs don't need it), each with its exactness stated;
(3) choose after `wcosttime`'s numbers: if the copies cost more than the looks, step 3 comes
first. The text below is kept as what was proposed, not what is built.

**Tests that were planned (each case):** a host write after the generation's look and before a use
(changed); a range not in the generation (looks); a partly covered range (looks, all of it);
`MAP`/`UNMAP`/`PROTECT` between the look and a use (ends the generation; changed); a submit
start and a wait each end it (looks again); a start-over ends it; two threads, one ending the
generation while the other uses (the second looks again); the stamp after a host write is newer
than the write's epoch.

### Step 3: kept stream bytes handed over without a copy (approved by the lead)

**Built.** A kept stream's bytes are an `Arc<[u8]>` (`kept_streams.rs`, `Held.bytes`), and
`VertexStream.bytes` is a `StreamBytes` (`request.rs`): `Read(Vec<u8>)`, a pool buffer as
read, or `Kept(Arc<[u8]>)`, the kept bytes shared. A skipped use gets `KeptStreams::share`,
which clones the `Arc` (and moves the stamp and the use count, as `copy` did), where it took a
pool buffer and copied into it. The once-per-draw share of an equal range clones a `Kept` and
copies a `Read` as before; a converted stream (`attributes::integers`) gives its old buffer
back to the pool only when it was a `Read` (`Pool::keep_stream_bytes`); kept bytes are never
pool buffers. The draw buffer's `put` copies a stream into draw memory as before, whichever it
is. The timer is now `kept streams` (`Span::KeptStreams`; `play.py summary` shows both names).

**Why it is exact.** Kept bytes are never changed in place: `keep` makes a new `Arc` for new
bytes (or only moves the stamp when they are the same), and eviction drops only the cache's
reference. A draw that holds the `Arc` holds exactly the bytes its look vouched for until its
batch is recorded and it is released, whatever is kept for that range meanwhile; the bytes
drawn are the ones the copy gave before, byte for byte.

**Tests** (`renderer/tests/kept_streams.rs`): two skipped uses get the same `Arc` (shared, not
copied) holding the first read's bytes; **a range whose kept bytes are replaced after a draw
was handed them** (a checking use reads changed memory and keeps it) **leaves that draw's
bytes as they were**, and the next skip gets the new ones (a guard for the sharing: it passed
with the copy too, since a copy is never changed either); the timers' test counts `kept
streams`. The others were adjusted to the new type.

**Gate on `2374e76`:** fmt, clippy, 1,955 workspace tests, 38 script tests. **No checking
run** (the lead): checking never skips, so it can't reach the shared path. **The device suite**
(on `2374e76`, 2026-12-02, 08:06:47 to 08:15:32, the lead's GPU 1 turn; `PSXRS_VULKAN=1`, the
`vksdk-x` layer through `VK_LAYER_PATH` and `VK_INSTANCE_LAYERS`, `cargo test -p gpu
--no-fail-fast -- --nocapture`): exit code 0, 62 programs, 780 passed, none failed or ignored;
the only validation message is `04441` (89 times); all 108 device lines name PCI bus 04.

### The measuring run (2026-12-02, 08:15:41, `--label shareskip`, the same GPU 1 turn)

`2374e76`'s release host (`11c25956...`), the worktree's Neptunia copy (image `cc3c75ea...`,
unchanged after), no `PSXRS_WATCH_CHECK`. The whole 1,500 s, the route done at 262 s, quit at
the limit, exit code 0, `test_run_used` 0, 0 refusal, fault or stop lines; the contact sheets
show the battle's tutorial with its moving preview, as before. `play.py summary` over 395 to
1,495 s:

| | `wcosttime` (copies) | This run (shared) |
|---|---|---|
| **fps** | 4.20 (4,622 flips) | **4.77** (5,253 flips in 1,101.5 s) |
| Submit time a frame | 124 ms | **93 ms** (487.2 s) |
| Row medians (frame) | about 252 ms | about 193 ms |
| Reads phase | 211.5 s (36.8%) | **120.0 s** (24.6%) |
| Kept copies / kept streams | 106.8 s (6,521,642) | **1.6 s** (7,411,983) |
| Watch looks | 25.7 s (10,297,816) | 27.6 s (11,703,684) |
| Frees | 19.1 s | 1.3 s |
| Buffers phase (the draw-memory `put`) | 42.9 s | 52.4 s |
| Batches | 184.2 s (32.0%) | 182.6 s (37.5%) |

Per frame (more frames now): reads 45.8 to 22.8 ms, buffers 9.3 to 10.0 ms. Frees fell
because the pool no longer takes back a buffer per skipped stream. The `put` costs a little
more a frame (it now reads the kept bytes from memory the copy no longer warmed), so the net
saving is about 22 ms a frame of 124. Watch checks: streams 8,520,811 uses, 7,858,674 skipped
(shared), 3,947 real changes called changed; textures 4,029,856 uses, 4,018,360 skipped.
**What is next for speed:** batches (37.5%, about 35 ms a frame: GPU 151 s and waits 182 s in
the window), then the looks (5.7%) under the lead's directions (1) and (2), and the reads
phase's 61 s left after its timed parts.

