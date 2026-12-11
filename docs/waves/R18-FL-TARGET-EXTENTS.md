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

Compute target parts now copy their logical rectangles before sampling,
in one ordered transfer submission per dispatch. Multiple T#s of the same extent
share a copy; different extents can coexist with whole-target views. Views keep
the original target's format/aspect rules, and original targets return to the
renderer on success or refusal. Copies and views live through completion.

Matching sampled/storage extents share one image, copied back after dispatch,
preserving the target's padding and incrementing its write generation. Conflicting
storage-alias extents and guest-upload aliases refuse by name rather than silently
sampling incoherent snapshots. Parts preserve the target's mip/layer structure,
copying each mip rectangle across all layers. Storage views use the same layer
range as sampled views. A logical size too small to hold the target's mip count
refuses by name.
Whole targets retain their previous path.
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

### Live refusal and shared-write follow-up

`20261210-190522-r18-fl-target-extents` reached frame 457, then refused a cropped
storage alias at `0x8fc9e0000`. The player remained responsive to socket quit;
supervisor/harness/player 85512/85516/85520 exited. No visual verdict is available.
This exposed a missing supported case in `980f14d0`; that checkpoint alone cannot
run the route. The supervisor now closes on named GPU-submit refusals.

Bounded diagnostic `20261210-191030-r18-fl-target-alias-shape` identified bindings
15 (sampled) and 23 (stored), both 1920x1080 level 0, on a 1920x1088 target.
It quit on the refusal; harness/player 86200/86204 exited.

The follow-up binds matching read/write aliases to the **same** cropped image
and copies its logical rectangle back after successful dispatch. A new actual
lane fixture samples the old color, stores green through a separately loaded T#,
checks the resulting target and untouched padding, and repeats after a draw update.
Both ICDs passed all three target-part tests. Conflicting extents still refuse
before dispatch and restore ownership. The final shared-image identity assertion
passed on both ICDs; each also passed all three lane stencil tests after the transfer
refactor. Workspace 5692 passed, 0 failed, 30 ignored; both clippy targets and fmt
passed. Style initially found 202 lines in `stored.rs`; condensed redundant module
comments to the 200-line limit, then the workspace style gate passed.

### Mip/layer follow-up

`20261210-191946-r18-fl-target-shared` quit automatically at frame 457 on the
multi-level/layer refusal for `0x908250000`; harness/player 93760/93764 exited.
No device loss. The follow-up preserves the original mip count and array layers
in each logical image and transfers the corresponding rectangle at every level,
including writeback. Aliased descriptors may select different mips of that image.

New actual-lane fixtures cover a level-one sample/store with level zero and
padding preserved, and array layer-one sample/store followed by a second sample
that must see the stored green value, with layer zero untouched. The array fixture
also exposed a pre-existing storage-view bug: the view always exposed one layer.
Before correcting its layer range it read red instead of the stored green.

Five target-part tests and three stencil tests pass on each ICD. The mip fixture
initially used an address with tiled pipe/bank swizzle bits; moved its synthetic
target to an aligned address before device execution. Both clippy targets and
style passed; full workspace gate: 5694 passed, 0 failed, 30 ignored.

### Completed live route

`20261210-192941-r18-fl-target-subresources`: lift/arm64, 494.8 s, 49/49 steps,
unchanged CPU image, clean socket quit/exit 0; harness/player 99621/99625 exited.
The harness verdict remains failed for the inherited mutex-unlock refusals.
No named target-part refusal occurred. Only the existing f64 lane fallback appeared.
22,234 logical images accounted for 249,525,436,416 cumulative allocated bytes;
this is allocation traffic, not simultaneous resident memory.

Stationary pier, whole frames in 320–400 s: 484 frames, 164.992/174.380 ms
median/p95, 6.057 fps; CPU load 14–17%, mean 15.4%. Excluding captures:
454 frames, 164.987/174.380 ms. This is not a matched performance comparison.

In-process captures and both sheets inspected. Pink-white hair and washed-out
scenery persist; no resolution of the outline or green-patch defects is established
by these non-frame-aligned captures. The synthetic extent and shared-write bugs
are fixed, but complete graphics and a causal live visual improvement are unproven.
Full logs/captures and `pier-analysis.json` remain for review.

## Unproven

Actual title incidence and visual impact; complete graphics, progression and 60 fps.

## Slips

The first two live candidates hit deliberate storage-alias and subresource refusals.
Follow-ups `48897df2` and `74ae12db` resolved those stops; the final route completed.
No gameplay or graphics improvement is claimed from the failed runs.

## Questions

None; standing authority.

Session wrap: reports/code are committed locally, unmerged; artifacts retained for
lead acceptance. No owned run remains. See `docs/19-MACOS-HANDOFF.md`.
