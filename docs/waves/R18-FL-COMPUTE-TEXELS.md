# R18-FL-COMPUTE-TEXELS — coherent reuse of unchanged compute textures

## Brief

Continues First Light under the owner's standing authority, on `r18-fl-draw-path`
in `/Users/chris/Projects/psxrs-r18-baseline`, after checkpoint `ac755899`.
No Second Son. No new agent. The draw-patch candidate is running while this
source-only preparation begins; no heavy build or second GPU run overlaps it.

Goal: remove repeated full guest reads/comparisons when the existing write watch
proves a compute texture unchanged, preserving actual CPU/device changes, remaps,
unknown-watch fallback, read errors and diagnostic checking.

Evidence: the preceding trace's same 33 whole frames attribute 11.394 ms/frame
of sampled command-thread work to `TexelCache::levels`; the full trace includes
230 ms memcmp, 133 ms guest memcpy and 58 ms zero initialization in that path.
These samples motivate the change, not a guaranteed frame gain.

Hypothesis: a stamp taken before reading the kept bytes, checked again before
reuse through the same GuestAccess ordering boundary, safely skips unchanged
reads just as draw texture caching does. Device writes must already be retired
and notified before the watch/read; unknown or changed answers still read.
Falsifier: full checking finds a reused entry differs, a changed input is missed,
or the measured cost does not fall.

## Expected files and verification

- `crates/gpu/src/services/renderer/wave_texels.rs`
- Focused CPU tests under `renderer/tests/`
- Small aggregate diagnostic/check configuration if needed for live validation
- This wave report

Test unchanged hits, CPU/device-style invalidations, mapping epochs, unknown
watch responses, read failure recovery, shape/size identity and forced full
checking. Then CPU/style/clippy gates, sequential release build and First Light
route with bounded owned-PID supervision. Reuse the unchanged CPU image.
Use a cache-specific full-check diagnostic to validate the new skip decision
without turning every draw's watch into a full read. Never accept a mismatch
or claim all graphics correct from cache-hit counts.

## Built

Texel entries now retain the pre-read watch stamp. A known unchanged entry
reuses its Arc without reading; unknown/changed answers read and compare as
before. Stamps are published only after successful reads/detiling. Both the
global watch check and `PSXRS_DIAG_COMPUTE_TEXEL_CHECK` force full comparison;
an allegedly unchanged entry with different bytes refuses by name.
Aggregate diagnostics report uses/skips/read bytes/checked reuses and wall time.

## Tests

Six focused CPU tests pass: unchanged reuse, content and mapping invalidation,
unknown→tracked transition, checking mismatch, read-error recovery and short
surface rejection. Disabling only the reuse branch made the unchanged-read
regression fail (negative-control log); restored source passed.
GPU crate suite and both workspace clippy targets passed. Workspace:
5683 passed, 0 failed, 30 ignored (GPU opt-in unset). Release host built.

## Verified

Full-check run `20261210-175840-r18-fl-texels-check`: 49/49 steps, 496.1 s,
clean socket quit; 17,172 proposed reuses compared with real guest bytes, zero
disagreements. Harness/player 62428/62432 exited; no device-watch hits.
Both contact sheets inspected; known white outlines/hair and washed-out lighting
remain. Source/image unchanged.

Skip run `20261210-180737-r18-fl-texels-fast`: 49/49 steps, 501.4 s, clean quit,
15,093 skips, no device-watch hits; harness/player 65690/65694 exited. Captures
still show the known graphics defects. Both reports fail on existing runtime
mutex faults. No new draw/shader refusal beyond the known f64 fallback.

The 350–380 s window was 183.591/190.191 ms median/p95 in checking mode
(70–79% CPU load), versus 338.353/375.154 ms in skipping mode (26–36% load).
This is not evidence of a gain; lower aggregate CPU load does not mean matched
GPU load or game/worker scheduling. Owner's game builds/states differed.
In the late route, compute-texel wall time was ~520 ms/10 s checking versus
~368 ms/10 s skipping, but even 36 unskipped large surfaces still read ~6.57 GB.
No universal “all reads eliminated” claim.

Standing-authority follow-up: `PSXRS_DIAG_COMPUTE_TEXEL_AB` alternates check and
skip every 10 s within one run, logs each mode boundary with Unix ms, and leaves
the default policy unchanged. Analyze whole frame intervals at least 1 s away
from switches/captures, at the same stationary pier; retain source/load identity.
The separate alias correctness fix is constant across both modes in this run.
Additional files: `renderer/texel_check.rs` and `constants/objects.rs`.

Within-run A/B completed: `20261210-182914-r18-fl-texels-ab`, 499.1 s,
49/49 steps, clean socket quit; 8,071 checked reuses, 7,821 skips, zero
disagreements. Both modes used the same process, host, image, scene and alias
policy. Capture sheet confirms the stationary pier before the analyzed
320–400 s window. Whole frame intervals are at least 1 s inside mode boundaries;
capture-excluded figures are also retained in `within-run-ab.json`.

| Mode | Frames | Median / p95 ms | FPS | CPU load |
|---|---:|---:|---:|---|
| Full checking | 191 | 163.633 / 172.972 | 6.109 | 21–26%, mean 23% |
| Skipping proven-unchanged reads | 198 | 159.985 / 167.938 | 6.257 | 21–27%, mean 24% |

This is a modest ~3.65 ms median difference versus **full checking of this
cache**, not a claim of the same gain versus an old build or of recovering the
entire sampled 11.394 ms. Excluding captures gives 163.633 versus 160.244 ms.
The graphics defects persist and 60 fps remains far away. No copied-alias
fallback occurred on this route (only `a8b68717`), so that correctness fix did
not change which compute path these A/B samples used.

Run supervision is the local verification
helper `build/r18-fl-compute-texels/supervise.py`; it records expanded command,
ICD, PIDs/load, psxrs-only device watch and clean-exit evidence. No source files
are rewritten by this helper.

## Unproven

Cache correctness and gain in current game; existing graphics, audio, mutex and
progression issues remain.

## Slips

None.

## Questions

None; proceed under standing authority.
