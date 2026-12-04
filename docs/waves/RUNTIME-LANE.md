# Runtime lane — roadmap lane 2 (runtime / OS / input), CPU-only

Brief: lead, 2026-12-03. Plan: docs/11-GAMEPLAY-ROADMAP.md §3, §5.2 lane 2, §6. Base `4710b8f`,
worktree `D:\Projects\psxrs-runtime`, branch `wave-runtime`. Titles: Neptunia (PS4, CUSA29604)
and Tetris Forever (PS5, PPSA25646). No GPU, window or title run without a lead grant.

Each item's results go to the wave doc the roadmap names (§5.3): R1/R2 in X7.md, S5 in
BATCH.md (W-BATCH), A1 and C5 in X8.md. This file is the lane's plan and index.

## Plan, in order

| Item | What | Expected files | Verification |
|---|---|---|---|
| R1 | Per-title shader exposure: Neptunia's 591 PS4 programs, Tetris's 128 PS5 programs, refused ones grouped by first blocker | `crates/shader/tests/coverage_dumps.rs` (a refused-program list beside the existing module list); X7.md section | `PSXRS_SHADER_CENSUS=<root holding only Neptunia>` and `PSXRS_GFX10_TITLE=<Tetris folder>` coverage runs, CPU only |
| S5 | docs/09 P08a: resolved import handles, bound once | `os/src/registry.rs`, `build/src/cli/lift_run/lift_protocol/{serve,slot_workers}.rs`, a `PSXRS_LIFT_BENCH` opt-in bench | 0 semantic differences across both `Args` adapters; round trip before/after |
| A1 | Audio underrun, queue-depth and drift metrics | `os/src/audio_out*`, `os/src/services/platform/audio.rs`, the metrics adapter | fake-clock unit test |
| C5 | Controller input parity with nxrs; G5 by recorded reports | `crates/input/**`, the pad HLE in `os`, `PROVENANCE.tsv` rows | recorded HID/XInput reports → real parsers → scePad read results, every button and stick |
| R2 | Only if R1 shows route programs refused | `crates/shader/src/translate/*` | device op tests (GPU grant) |

Files outside the lane (`gpu/`, `front/`, `scripts/`) are named in the report when a change is
needed, never edited here.

## Status

- R1: done (X7.md §R1). Neptunia 570 of 591 compile, 21 refused (14 graphics, 7 compute);
  Tetris 67 of 128, all 61 refused are compute. No refused program on either route; R2 not
  triggered by the routes.
- S5: done (BATCH.md §S5). Bound calls allocate nothing; the bench's call step falls from
  1.0–1.3 to 0.7–0.8 µs median.
- A1: done (X8.md §A1). Per-device underruns, queue depth and drift in the progress lines;
  fake-clock tests.
- C5: done (X8.md §C5). nxrs changed only its test-run switch since the port; dead zone, PS
  button in every report form and the firmware vibration gate ported; every button and stick
  of six Sony report forms and XInput proven to `scePadRead`.
- C5 gaps (lead, "implemented like nxrs"): (a) controls ini keys, (b) motion and (c) instant
  rescan on `WM_DEVICECHANGE` done (X8.md).
- S7a, S7b, S7c-1, S8a: BATCH.md.
- G43 (runner teardown race, X9-PREPARE.md's diagnosis): once the run is ending (a failed or
  stopped host call, or main past its end, which now sets the end before DONE), a guest thread
  other than main parks (`runner_transport_c/ending.rs`) instead of unwinding through its exit
  hook, destructors, slot retirement and the C runtime's thread exit, which raced
  `stop_threads()`'s `TerminateThread`; `stop_threads()` ends the parked threads. Probe
  `round_trip::teardown` (opt-in `PSXRS_LIFT_PROBE`): main ends while six threads wait in a
  host condition wait and two call the host without pause, 100 rounds with a 10-s watchdog per
  round, alternating image- and host-answered mutexes. The runner before the fix hung at its
  end in round 16 of 300; with it, 300 of 300 ended (about 28 ms each), no host exception line.
  All lift probes (83, incl. the slot lifecycle cases) pass.
