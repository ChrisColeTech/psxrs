# X9-P05-OVERLAP — completion-owned recording overlap

Base `f69fb94`, branch `wave-gameplay-next`, sole checkout `D:\Projects\psxrs`.

## Plan / files

Implement bounded two-slot PS4 full/EOP submission overlap on accepted P01–P04. Each slot owns
commands, draw memory, descriptor arena, query results and draw leases until fence completion.
Retain synchronous PS5 counted draws and present boundaries. Deferred guest writes must settle
in packet order before overlapping memory access, waits, interrupts or submit return. Failed
submission/wait quarantines all owners; no uncertain completion can publish success.

Expected files: GPU platform resources/commands and render batch/ending/held/retirement plus
new completion-slot modules; executor deferred/EOP/memory and renderer/submission forwarding;
OS deferred-write adapter only if necessary. Focused CPU ownership/order fixtures and one opt-in
device fixture. Preserve full descriptor/object keys, barriers, pixels and existing bounds.

Read-only prior work: `d049ac3` overlap and `325254e` P07a. Neither is merged wholesale.
P07a/G40 remains unproven; draw completion must precede existing presentation boundaries.
No nxrs or external-project source port is planned. Host scheduling policy is not console evidence.

## Verification / limits

CPU grant only: changed-case tests, formatting, scoped clippy and style at milestone. Device
opt-ins remain unset. One host-only release build after source completion and an in-use check.
No title translation/relink, GPU/window execution, benchmark loop or host-key matrix.
Later lead grant: one bounded device overlap fixture; exact command recorded at handoff.
Current gameplay evidence remains approximately PS5 55 fps / PS4 15 fps; no new FPS claim.

## Built

- `renderer/execution.rs` routes PS4 draws to `RenderDevice::record_overlapped`; full batches
  and executor EOPs call `render/flight.rs::send`. The first send returns without a fence wait.
  The second batch records independently, submits, then retires the oldest slot before reuse.
  `render/slots.rs` structurally permits one other slot beside the active slot, allocated lazily.
- Each slot owns Commands/timestamps, draw memory, descriptor arena and draw/query/resource
  leases. Shared sampler/view/texture/pipeline caches retain their full-key behavior. Existing
  image barriers and target-replacement/readback/present drains remain the dependency boundary.
- `resources/{completion,fence_state,command_submit}.rs` split send from wait. Generation-tagged
  proofs cannot accidentally wait on a reused fence. Proofs clone an Arc without per-send heap
  allocation. Fence reset and waiting share a mutex; the graphics-queue mutex covers submit only.
- `executor/deferred.rs` attaches each EOP to its exact proof, bounds the queue at128 entries,
  and applies writes in packet order. Overlapping read/write/watch drains only the necessary
  prefix; an empty queue has an atomic fast path. DMA, constant-engine and nested-stream accesses
  use the same adapter. EOS/wait/buffer-return boundaries settle writes; interrupts are returned
  only after completion, and a failed run clears them. Clocks are sampled when writes apply.
- `submission.rs::Describing` forwards asynchronous send; a CPU test exercises this actual
  adapter. The OS adapter needed no change: it already publishes returned events after submit.
- Rectangle-validation query leases also accompany completion proofs, so a dependent label
  cannot bypass query refusal. PS5 counted-clear queries and normal PS5 batching stay synchronous;
  P06 remains separate. No second ring is allocated by that path.
- Bounds: two slots maximum, each retaining at most288 MiB draw memory; a single draw is capped
  at256 MiB and active draw-buffer allocations at512 MiB/slot (1 GiB aggregate maximum).
  Each descriptor arena retains at most two normal pool blocks after completion, as in P02;
  batch draw/image/sampler limits and bounded shared caches remain active. Oversize memory
  requests refuse by name, never truncate. This is host policy, not a console hardware claim.
- Failed async submission/wait quarantines active and pending owners, including the failure
  after the second submit but before spare acquisition. Synchronous upload/present callers hold
  temporary resources outside renderer retention: `resources/uncertain.rs` now fail-stops an
  uncertain submission before caller destructors can run. No discarded idle-wait result or retry
  serves as completion proof. CPU child-process regression checks this exact boundary.
- Deferred dependency waits remain charged to the batch phase and their fence generation's
  accumulated wait time. Synchronous timing retains the existing submit-through-completion span.

## Tests

CPU-only, device opt-ins unset (only SDK-location `VK_SDK_PATH` inherited):

- 18 new substantive CPU regressions: slots3, deferred ranges/order/bounds3, actual executor/
  submission adapter6, fence generation/failure3, synchronous fail-stop/pre-submit refusal2,
  dependency-wait accounting1.
  The fail-stop parent owns one CPU-only child with a5s timeout; an inert child entry is not an
  additional behavior test. The device fixture's default early return is not device evidence.
- Existing changed-boundary suites: `constant_engine`9, `constant_packets`5,
  `executor_finish`3, `executor_transfers`3:20 passed. One existing P04 overlap-named test
  incidentally matched the focused library filter and passed; both existing phase tests passed.
- `cargo clippy -p gpu --all-targets -- -D warnings`, `cargo fmt --all --check`, and
  `cargo test -p cli --test style every_source_file_is_within_its_line_limit -- --exact`: passed.
- Compile iterations caught Option type inference, the64-byte-array Default derive and the
  absent uncounted-phase helper; corrected before passing checks. New APIs have no unchanged-base
  failing run claim.
- Concurrent owner nxrs CPU compilation/test was observed in `RecompLauncherEngine-GREEN`
  (cargo19348/16768); no process was disturbed and no quiet-machine wait was imposed.

## Verified

Code committed as `7db24890374d1cbc0d295b1e2ba9fb16117dac41` with configured owner identity.
One host-only release build passed in10.99s, exit0, from clean source (`source_dirty=false`):

```powershell
& .\scripts\build\host.ps1 -Packages @('target/packages/neptunia-slots', 'target/packages/tetris-slots')
```

Artifact: `D:\Projects\psxrs\target\x86_64-pc-windows-msvc\release\psxrs-build.exe`.
SHA256: `9fec0e2c58198bc46fe253e010c1389eb4c91fc6848cd6a94db86b08c3eba987`.
Protocol/code2; Rust1.99.0; source revision is the implementation commit above. Immediate CIM
preflight found no `psxrs-build.exe` process, so the output was not in use. The build script's
before/after inventories confirm all402 Neptunia and318 Tetris package files unchanged, with
lift-image hashes `09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5` and
`986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c` respectively.

Source/CPU verification only: no Vulkan device, window, title, capture, relink or translated-game
build was executed. The executable's identity verb was the only product invocation.
No external-project code was copied; existing packet semantics remain reference-matched to the
citations in `executor/memory.rs`. P07a source325254e was inspected, not merged.

## Unproven / exact next grant

P05 device pixels, validation and title throughput remain unproven. P07a/G33/G40 and UI close
correctness remain unproven and separate. No sustained60 claim or changed gameplay-rate estimate.
Existing fatal GPU errors are terminal; exceptional async quarantine is not leak-free recovery.

Propose exactly one headless GPU1/PCI `00000000:04:00.0` fixture after lead grant and immediate
availability check. Outer timeout90s; internal watchdog60s exits only its test process with98.
The lead owns/logs the launched test PID, stops on device loss/new VUID, and confirms it exited.
No automatic retry. From the checkout, with other device opt-ins unset:

```powershell
$env:PSXRS_VULKAN = '1'
$env:VK_LAYER_PATH = 'D:\Projects\RecompLauncherEngine\build\tools\vksdk-x\Bin'
$env:VK_INSTANCE_LAYERS = 'VK_LAYER_KHRONOS_validation'
& .\target\debug\deps\gpu-3010d4d6a0712063.exe --exact services::platform::render::overlap_device::overlap_device_pixels_barriers_slots_and_reuse --nocapture --test-threads=1
```

It compares24 scenes ×40 indexed draws in synchronous/two-slot modes, exact pixels and barrier
records, stale-generation proof reuse, steady descriptor-pool/draw-buffer creation after warmup,
then exact counted coverage. This is a compiled candidate fixture, not an executed acceptance.
Actual active PS4/PS5 comparison requires a subsequent gameplay grant; no game rebuild is needed.

## Lead acceptance

Lead source review, fmt, GPU-scoped all-target clippy and focused `overlap` library cases pass
(21 reported, including guarded device entry and existing matching cases). One explicitly
granted real device fixture ran as PID24536 after immediate cross-card conflict check: the
exact command above passed in0.62s, exit0, no validation messages. It compared24 scenes of40
draws against synchronous pixels/barriers and exercised slot reuse and counted coverage.
The process exited and the device grant is released. No host-key matrix or full-suite rerun.
This accepts implementation/device correctness for P05, not a measured gameplay speedup or
sustained60fps. Actual title performance and P07a/G40 remain open.

## Slips

None in scope/resource/edit/branch rules. Focused compile corrections are listed above.

## Questions

None blocking implementation. Lead device grant and review are the next acceptance boundary.
