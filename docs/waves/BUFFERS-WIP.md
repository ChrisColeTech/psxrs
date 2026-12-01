# Brief: buffers for PS5 compute programs (RDNA R4, step 3 of its plan)

**WIP, not for merging.** This file and the code with it are only on `wave-shaders-buffers-wip`,
which is based on `8e03cfd` (on main). Read `RDNA.md` R4 (steps 1 to 4) and `X7.md` milestone 9
first. They have the rules, and this only has what they don't. Don't merge this branch. Take the
code into your own branch in small commits, and leave out this file and `gpu/tests/wip_*`.

## Where it is (2026-12-01)

- Measured on this code: **24 of 61 compute programs compile** (91 of 128 PS5 programs), 0
  rejected. 162 shader tests pass in 46 suites. **It hasn't had a workspace gate, and the
  buffer code has no GPU run.** The PS4 coverage of this code hasn't been measured.
- The other 37 stop at `image_store` (27), `image_load` D1 (8), `v_movrels_b32` (1,
  `eboot.bin@13f1868`) and `v_readfirstlane_b32` (1, `cs_set_uint_c`, whose value is loaded).
  `13f1868` also takes the first lane of a value that differs between lanes. Don't widen that
  rule without proof.

| Part | Where |
|---|---|
| A dispatch's accesses: `DispatchBuffer`, `BufferAccess`, `BufferElement`, `reach()` | `model/dispatch_buffer.rs` |
| `FetchPlan::evaluate_dispatch`; `evaluate` refuses what a draw can't supply | `model/fetch_plan.rs` |
| Addresses and range checks: each dword, or a whole element | `translate/gfx10/buffer_address.rs` |
| Formatted and dword stores, and how values are encoded | `translate/gfx10/{buffer_store,encode}.rs` |
| `Operation::StoreBits`: a whole dword is a plain store, a part is an atomic AND, then OR | `backend/spirv/store_bits.rs` |
| `Aliased` on every storage binding when a program has a `StoreBits` | `backend/spirv/resources.rs` |
| The interpreter's side | `shader/tests/gfx10_support/interpreter/buffer.rs`, `compare`, `evaluator`, `world` |
| `v_rcp_iflag_f32` back in the shared cases, with `v_rcp_f32`'s tolerance | `gfx10_support/operations.rs`, `gpu/tests/support/gfx10_outcome.rs` |

## What must be settled first

1. **Lockstep: nothing checks it, and it's why none of the 24 may go to main yet.** The lead's
   rule is that a program doesn't compile if one lane's store could reach another lane's load
   where a console runs them in lockstep. Any two bindings may be the same memory. A group of
   unknown size has more than one thread. `translate/order.rs` only covers one thread's own
   order within a stretch. A race is undefined in Vulkan, so a driver's likely behaviour isn't
   an argument. Branches on loaded values and `StoreBits`' two steps count too. So do the gfx7
   compute programs that compile on main, `147594c0` among them. I found no path that runs a
   title's dispatch.
2. **Table words** must be copied once for the whole dispatch (`DispatchEntry`). A program that
   stores to its own table and then loads from it isn't checked. None of the 24 listings has an
   `s_load`, so none reads a table itself.
3. **`v_readfirstlane_b32`** only takes a value that every lane it could read has, and never a
   loaded one. Four of the 24 use it: 13ee8d0, 13eeb30, 13f14d8 and 13f1608.
4. **Whole-quad mode** isn't involved: none of the 24 has `s_wqm_b64`.

## What each program still needs

Every one needs the interpreter comparison and the GPU run below. The sizes are threads per
group. The registers come from the listings. **The same registers may hold another V# by then,
and different ones may hold the same V#. Nobody has traced either.**

| Programs | Memory | Lockstep |
|---|---|---|
| 13ee8d0, 13eea00, 13f0ee8, 13f1738, 13f1998, 13f1ac8, 13f1bf8, 13f1d28, 13f1e58 (64x1x1) | stores only | No load can race. Show that no two threads store to the same bytes, because then the last lane's store must win. Two threads' parts of one dword need `StoreBits` |
| cs_test_buffer_read_c, cs_test_texture_read_c (1x1x1) | a load (buffer, image), then a store | No other thread in the group. Check dispatches of several groups: a race there is undefined in Vulkan too |
| cs_clearbuffer_c, cs_copybuffer_c, cs_set_uint_fast_c, 13eed90, 13eeed8 (64x1x1), 13f0c88, 13f0db8 (8x8x1) | loads or constants in other registers than the store's | The shader can't show that they're apart. **Proposal, not agreed:** the plan lists what is loaded and stored, and the dispatch is refused when those ranges overlap. Until that check exists, they must not compile |
| 13eeb30, 13eec60 (64x1x1), 13f1148, 13f1278 (32x1x1), 13f14d8, 13f1608 (64x1x1, also image loads) | a load and a store in the same registers | Refuse, unless it's proved that each thread only loads what no other thread stores, or that the V#s are different and don't overlap |
| cs_set_uint_c (the 25th) | its first lane's value is loaded | Refused. A possible later step needs proof that nothing in the dispatch or the submit can write that memory |

cs_set_uint_fast_c, 13eed90, 13f1148 and 13f1278 have a branch. Check whether a loaded value
decides it. cs_clearbuffer_c, cs_set_uint_fast_c and 13eed90 load constants while they run
(`s_buffer_load`), and so can race like any other load.

## Still to write

- Default tests, each shown failing with its rule broken in a scratch copy: every format
  stored, dword accesses, range checks and `reach()` at their limits, the offset and `off`
  forms, neighbouring bytes of one dword, 2-bit SNORM refused, and the order check on a
  `FetchedBuffer` load (it has no test of its own).
- Every compiling compute program against the interpreter, and on GPU 1 with every byte
  compared. `crates/gpu/tests/compute` (`Compute`, `Binding`, `Kind`) runs a module with its
  bindings. `gfx10_lanes.rs` is the shortest example. `gpu/src` belongs to others.
- **The PS5 graphics modules must not change**, above all the 22 vertex programs that fetch.
  The range check's old constant order was kept for that, but **no fingerprints have been
  compared.** Add one to `gfx10_coverage_dumps` and compare it with main's.
- PS4: `coverage_dumps` with `PSXRS_MODULE_LIST`. Main has 1,384 of 1,615, fingerprint
  `f4617dd6103dc266`. Every module must be byte-identical.
- `RDNA.md`: what a dispatch must supply for buffers.
- After that: images (35 programs) and the rest of X7's gfx7 refusals. Neither is started.
  Later still: emit loads and stores in program order, which would let the five refused gfx7
  compute modules compile again. Before building that, the lead wants to know what it needs,
  how it's tested and its rough size.

## GPU 1

Wait for the lead's go-ahead, and batch these into one turn. Check GPU 1 and other title or
device tests straight before each run. Each needs `PSXRS_VULKAN=1`, the validation layer, and
every message reported:

`VK_LAYER_PATH=D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin`,
`VK_INSTANCE_LAYERS=VK_LAYER_KHRONOS_validation`, `VK_LOADER_DEBUG=error,warn,layer`, and
`PSXRS_SPIRV_VAL=<that folder>\spirv-val.exe`. Use a separate target folder for release builds.

1. `cargo test -p gpu -j 4 --test wip_helper_lanes -- --test-threads=1 --nocapture`: the
   helper lanes' texture levels, 0 to 2 by hand. One test has partly covered quads along a
   triangle's edge (512 with a single pixel that is surely covered). In the other, EXEC turns
   off every other column. Each should say 0 wrong for each level. **It has been neither
   translated nor run.** If it stops, check the test before blaming the rule. Both tests
   discard nothing and use 2D images.
2. `cargo test -p gpu -j 4 --test wip_store_then_load -- --test-threads=1 --nocapture`: here
   it says "refused by name". To show the old fault, copy that one file to a scratch export of
   `bc6c5c6` and run it there. The code suggests it fails with old values loaded. A racy
   driver result isn't possible, because each thread only uses its own two dwords. The driver
   may still give the new value. Only an old value is proof.
3. `cargo test -p gpu -j 4 --test gfx10_arithmetic -- --test-threads=1 --nocapture`: all 106
   cases. Only 105 have run on the GPU, without `v_rcp_iflag_f32`.
4. The compute programs' comparisons, when they exist.

## Traps

- **gpu builds `FetchedBuffer` field by field** (`gfx10/resources.rs`, A6's). Don't add fields
  to it. That's why dispatches have their own `DispatchBuffer`.
- **A formatted store ignores the V#'s selects.** Component c goes to format component c, and a
  component the instruction doesn't have is stored as 0. The whole element is stored, or none
  of it. Image stores do use the selects: only rps5e's `copy_kernels.rs` says so, so find a
  second source.
- UINT and SINT clamp. Normalised and scaled values are the exact product, rounded once to
  even, and NaN gives 0. rps5e and AnyPS5 disagree on 2-bit SNORM, so SNORM and SSCALED
  components under 8 bits are refused by name.
- For a dword access, the low two bits of its offset from the base are dropped, and each dword
  has its own range check. A V# address that isn't a whole dword is refused.
- The older gfx10 `buffer_store_dword` path (X3) has no range check. No title program uses it.
- `USE_THREAD_DIMENSIONS` is bit 5 of the dispatch initiator. That the program's modifier
  becomes the initiator is only inferred. A dispatch in threads with a nonzero start should
  probably be refused, but that hasn't been checked.
- **Without `PSXRS_SPIRV_VAL`, some shader tests skip validation and say nothing.** In long
  scratch paths `cargo fmt --all` fails, so check each package with `-p`.
- Gate exactly what is staged: `git checkout-index -a --prefix=<new folder>/`, then compare
  that folder with the index. Check main in one call, and commit in another after reading the
  result. Stopping cargo at a limit may leave its test process: check by parent PID and path.
- `D:\Projects\psxrs-x7b\target\release\psxrs-build.exe` is the owner's. Never build release
  into that folder.
- rps5e is GPL: use it for facts only. No title code or data in commits.

## Not proven

- None of the buffer code has run on a GPU, and none of the 24 programs has been compared with
  the interpreter.
- That `StoreBits` gives a console's result when threads share a dword, and that `Aliased`
  does what is wanted on this driver.
- Each encoding's source hasn't been checked again. Do that before each commit.
- The lockstep table above comes from a script that read the listings, not from tracing.
