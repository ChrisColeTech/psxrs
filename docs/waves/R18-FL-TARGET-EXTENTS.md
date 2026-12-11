# R18-FL-TARGET-EXTENTS — compute sampling of a target's logical subrectangle

## Brief

First Light only, standing authority, same worktree/branch. Source-only
preparation while the cache A/B run executes; GPU fixtures/builds wait for it.

Hypothesis: compute sampled target views ignore the logical T# extent when the
native render target is padded/larger. Draw sampling explicitly uses
`part_shown.rs`; compute `stored_surfaces::shown_target` currently returns a
view of the whole image. A normalized sample through a smaller T# can therefore
read the padding/other side instead of the logical texel. This is a candidate
cause of edge/lighting artifacts, not a proven explanation of any screenshot.

First experiment: draw an 8-wide target blue, then its left 4 columns red;
sample normalized x=0.75 through a 4-wide T#, using actual lane resolution.
Correct answer is red (logical x=3); sampling the whole image yields blue
(physical x=6). Falsifier: current code already returns red.

Only after reproduction, implement target-part handling that preserves sampled
format/aspects and ownership. Do not silently change storage/read-write alias
semantics or claim arbitrary cropped views are coherent with simultaneous writes.

## Expected files and verification

Device fixture under `platform/render/tests`, library test registration; then
focused compute surface/view/copy handling and tests as evidence requires.
Both ICDs, sequential bounded device runs; no GPU work beside another agent run.
Real First Light capture comparison after synthetic correctness; existing halo,
hair and green faults each get explicit verdicts. No skipped-pass diagnostic
picture is accepted as correct gameplay.

## Built

Read-only compute target parts now copy their logical rectangles before sampling,
in one ordered transfer submission per dispatch. Multiple T#s of the same extent
share a copy; different extents can coexist with whole-target views. Views keep
the original target's format/aspect rules, and original targets return to the
renderer on success or refusal. Copies and views live through completion.

Storage-write/guest-upload aliases and unsupported partial multi-level/layer
cases refuse by name rather than silently sampling incoherent snapshots.
Whole targets and storage-only bindings retain their previous path.
Aggregate progress reports part-preparation wall time and allocated image bytes.

## Tests

Initial fixture construction exceeded available user SGPR words and failed
compilation; corrected it to a 16-word input with buffer output before claiming
a rendering result. The corrected original-path test failed on MoltenVK:
actual `[0,0,1,1]` blue, expected `[1,0,0,1]` red.

Fixed device tests on both ICDs:
- Color and depth normalized sampling: 2 passed; repeated updates and ownership,
  plus refusal/owner restoration for a cropped storage alias.
- Lane stencil tests: 3 passed, including a new smaller depth+stencil view that
  copies both planes and shares the original depth target owner.

GPU CPU suite, style and both workspace clippy targets passed. Workspace:
5691 passed, 0 failed, 30 ignored; GPU opt-in unset for that gate.
Device fixture logs under `build/r18-fl-target-extents/`, 120 s bounds, no device
loss/timeout and all owned PIDs exited.

## Verified

The sampled-coordinate bug is reproduced and corrected in actual lane-resolution
device fixtures. Real-title incidence and visual impact are next, with unchanged
CPU image and a newly built host. Existing frame/graphics gates remain open.

## Unproven

Extent hypothesis, fix and actual title incidence.

## Slips

None.

## Questions

None; standing authority.
