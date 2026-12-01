# W-CE - the constant engine (2026-12-01, branch `wave-ce`, base `6b1539b`)

Neptunia run 34 stopped 569 s in, after its battle loading screen: `WriteConstRam (0x81) in a
constant command buffer`. This wave runs constant command buffers beside their draw buffers.
Host only: no relink. No title was built or run.

## Plan (written before the code)

1. `executor/constant_packets.rs`: the constant RAM and the packets' fields, every one checked.
2. `executor/constant_engine.rs`: the counters and a stream that runs one packet at a time (with
   its own stack of indirect buffers), so the draw stream can switch to it from any depth.
3. `executor/pair.rs`: `Executor::run_pair(draw, constant, ...)`. `Executor::run` stays the path
   for words with no constant buffer. `submission.rs` uses `run_pair`.
4. `executor/remaining.rs`: on a stop, the packets left in both streams, printed once.
5. Tests: `constant_packets.rs`, `constant_engine.rs` and `device_constants.rs` in `gpu/tests`,
   and an `os` test that both submit calls hand over their constant buffers.

What would disprove the approach: a title whose draws need a dump that no counter orders.

## Sources

- **AMD**: the Southern Islands programming guide, revision 1.0 (`si_programming_guide_v2.pdf`,
  x.org), 1.3.3 (the two engines), 2.1.6, 2.3 (the packets), 2.5.8 and 2.5.16. The opcode numbers
  are Linux's `cikd.h` (Sea Islands, the PS4's generation) and `sid.h` (Southern Islands).
- **References**, read for facts: shadPS4Plus `liverpool.cpp:52, 152-231, 754-775, 818-823`,
  `liverpool.h:205-221`, `pm4_cmds.h:800-889`; AnyPS5 `libSceGnmDriver/Export.cpp:210-363`,
  `Pm4.cpp:837-840, 1314-1321`, `QueueState.hpp:291`; rps5e `pm4/interp.rs:39, 618-634, 840-877`.

## Packets in a constant buffer

| Packet | Body | Checks and result |
|---|---|---|
| `WriteConstRam` 0x81 | byte offset, words | offset a multiple of 4, its upper 16 bits zero, inside the RAM |
| `DumpConstRam` 0x83 | byte offset, word count (15 bits), address | as above; the address is a multiple of 4; a count of 0 dumps nothing |
| `LoadConstRam` 0x80 | address, word count (15 bits), byte offset | all in 32-byte units; inside the RAM |
| `IncrementCeCounter` 0x84 | a dummy word | constant counter + 1 |
| `WaitOnDeCounterDiff` 0x88 | difference | goes on when constant - draw < difference |
| `IndirectBufferConst` 0x33 | address (48 bits), word count (20 bits) | runs, then returns; 4 levels; the address space (top byte) does not matter, because there is one; chain and reserved bits stop |
| `Nop` 0x10, type 2 fillers | anything | nothing |

In the draw buffer, `WaitOnCeCounter` (0x86) goes on when constant > draw, and
`IncrementDeCounter` (0x85) adds 1 to the draw counter. Their body word is documented as a dummy
and is not read. On later chips it can ask for a cache flush, and there is no such cache here.

**Everything else in a constant buffer stops by name** with its address and word offset. That
includes predicated and compute headers, type 0 and 1 packets, reserved bits and bodies of the
wrong length. `SetCeDeCounters` (0x89), `WriteConstRamOffset` (0x82), `WaitOnDeCounter` (0x87)
and `WaitOnAvailBuffer` (0x8a) are Southern Islands'. Sea Islands' list does not have them, no
reference runs them, and they stop by name too. `IndirectBufferConst` in a draw buffer stops as
before.

## Order

- **The draw stream leads.** The constant stream runs only when the draw stream reaches a wait
  or an increment with the counters equal, and only up to the increment that satisfies it. The
  rest runs after the draw buffer. Every switch is at a counter packet (or the draw buffer's
  end), so the order is the same each time. Neither stream needs a thread.
- **When both could run, the draw stream does.** A dump lands as late as the counters allow, so
  it cannot change what earlier draws read. If the counters order a title's dumps and draws,
  every allowed order gives the same result. If they don't, the hardware's result depends on
  timing. A draw with no wait sees the dumps made so far.
- **An increment needs the constant counter ahead too.** That is an allowed order (the constant
  engine was faster), and the draw counter never passes the constant one. shadPS4Plus asserts
  this and rps5e stops on it.
- **No progress stops by name**, with the counters: the constant stream waits while the draw
  stream waits or has ended, or the draw stream needs a constant buffer that has ended. When the
  constant stream waits, the stop gives its address and word. A draw stream that waits gives its
  word. shadPS4Plus and rps5e let a draw through once the constant buffer has ended. AMD's
  condition and AnyPS5 do not.
- **A wait on memory (`WaitRegMem`) does not run the constant stream.** If only a later dump
  could meet it, it stops by name after 5 s, as before.
- **A pair with no constant buffer is as before**: its waits are satisfied and its increments
  are not counted. A buffer holding only fillers is a constant buffer, so a wait beside it now
  stops.

## How long the state lasts

- **Constant RAM** is 48 KB, zero at first. It lasts as long as the host: submits,
  `sceGnmSubmitDone`, flips, the driver's defaults and `ClearState` don't change it
  (shadPS4Plus keeps it in a static that nothing resets; AMD describes loading it only at the
  start of an app or at a switch). rps5e clears it only when it resets its queue. Southern
  Islands' graphics ring had 32 KB; all three references use 48 KB for these consoles.
- **The counters** last as long too. shadPS4Plus resets them for every draw buffer (nested ones
  too), rps5e for every submission, and AnyPS5 never. AMD says the counters' difference is zero
  at the start of a buffer "by design" (2.3.5), and then a reset changes nothing. **If they are
  unequal when a constant buffer starts, the run stops by name.** Choosing either rule would be
  a guess.
- A stop ends the constant stream where it is, and nothing resumes it.

**Where the references disagree:** shadPS4Plus computes the difference as draw - constant; AMD,
AnyPS5 and rps5e use constant - draw. Only AnyPS5 accepts `LoadConstRam`, whose layout here is
AMD's. AMD's two increments mention a command to clear the counter but define no field for it.

## Submits

- `sceGnmSubmitCommandBuffers` and `sceGnmSubmitAndFlipCommandBuffers` are the only submit calls
  registered. Both already passed each draw buffer's constant buffer on, in order; a test now
  covers it. The "ForWorkload" forms are not registered. `sceGnmSubmitDone` submits nothing, and
  the driver's defaults have no constant buffer.
- The sizes already followed shadPS4Plus, so `os` is unchanged: a count of 0 submits nothing, a
  size over 0x3ffffc answers `0x80d11000`, and a null constant table or address means there is
  no constant buffer, **even when its size is not zero**. AnyPS5 answers `0x80d11000` for that
  and for sizes that are not a multiple of 4. Here such a size stops by name in `gpu`, and so
  does a constant buffer's unaligned address.

## Draws and caches

Each draw copies its buffers, indices, descriptors and texture bytes into its request, loads its
programs from memory, and is waited for. A dump after it cannot change it. Only textures are
kept between draws; each use compares the kept bytes with what memory holds now, so a dump is
noticed like any other write. Render targets are host images, never read back from memory, so
**a dump into a target's memory does not change the target**, as for every other write by the
command processor. `X6.md` (next slice, item 9) says what recording several draws must keep.

## When a run stops

Run 34 saved no command buffers, so what else the title uses is unknown. A stop in a submit now
also prints, to standard error, a `not run:` line for each packet left in both streams. It
starts at the packet that stopped and includes the indirect buffers that are still to come. It
reads memory, runs nothing and shows no data. The normal path only clears two empty lists. Later
buffers of the same submit are not listed.

## Tests

- `constant_packets.rs`: each data packet at its limits, the RAM across submits, 34 stops by
  name, and a failed load that changes nothing.
- `constant_engine.rs`: one slot and two draws (right in order, wrong with either whole buffer
  first), late dumps, the ring's wrap, pairs in a row, pairs with no constant buffer, nested
  buffers on both sides, every stop without progress, unequal counters, and the listing.
- `os/tests/gnm_submit_queries.rs`: both submit calls.
- `device_constants.rs` (opt-in, GPU 1): two draws and one texture address, every pixel checked,
  in two submits, so a kept texture that missed a dump would fail it. **It passes on GPU 1 (RTX
  5090).** On `6b1539b` it fails at the submit with run 34's refusal. The whole opt-in `gpu`
  suite passed after it (123 tests); the tests that also need a title's files had none, so they
  checked nothing.
