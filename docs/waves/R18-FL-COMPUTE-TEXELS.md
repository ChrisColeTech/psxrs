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

No live cache check yet. Next run uses the same First Light source/image and
MoltenVK, with only `--env PSXRS_DIAG_COMPUTE_TEXEL_CHECK=1` added, label
`r18-fl-texels-check`, 780 s outer bound. Run supervision is the local verification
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
