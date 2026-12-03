# W-X9 — active-control acceptance support

## Brief before code

Base `d81acbe`, branch `wave-x9-controls`, worktree `D:\Projects\psxrs-x9-controls`.
Implement docs/09 §7.3 with named controlled variants; preserve benchmark scenarios. CPU-only
script tests, no GPU/window/title execution, physical input, Rust build or guest/save changes.

- Reuse the screen route and existing control pipe; checkpoint before input, validate replies,
  release on failure, and distinguish issued commands from observed movement/rotation/attack.
- Neptunia: match the preserved Basic Controls 1 page1/5 capture, Circle/Close, verify dismissal,
  then gate movement/camera/Square probes on positive gameplay evidence. Missing approved HUD/
  player/attack evidence must produce inconclusive results, not arbitrary pixel-change success.
- Tetris: a small independent board model and image adapter for the known board geometry;
  bounded lateral/rotation/drop probes with board observations. Unknown/countdown/game-over
  cannot accrue verified-active time; no survival or sustained-player claim.
- Persist state observations, before/after captures, input replies and verified interval bounds.
  Controlled reports/summaries select only whole progress rows inside those bounds, keeping
  backend, hashes and original input metadata. Unknown state never counts toward 60 fps.
- Test rejected/missing input responses, failed checkpoints/dismissal, cleanup releases,
  unobserved effects, board transitions and interval selection, then run the full Python suite.

Expected files: narrow new `play_*` control/state/board modules and focused tests; integration
in play.py, play_lift.py/play_lift_run.py, play_report.py/play_progress.py and scenarios.toml.
Reference captures stay ignored; existing preserved reference files are read-only. No fake
post-tutorial reference will be created. First coherent slice target ~30 minutes; report precise
fresh-capture needs where automatic observed-response verification cannot yet be calibrated.

## Built

- Added `neptunia-controlled` (360 s) and `tetris-controlled` (240 s), inheriting deep copies of
  the existing matched menu/story routes. Original benchmark scenario definitions stay watch-only.
  Controlled routes require successful routing and acknowledged presses/releases; failures stop
  probes instead of falling through to active input.
- `play_controls.py` sends only existing pipe grammar (`Circle`, `LLeft`, `LRight`, `RRight`,
  `Square`; Tetris `Left`/`Right`, `Cross`, `Up`). Timed presses have explicit finally releases,
  including missing replies and hold exceptions. Input acceptance and observed response are
  separate fields. No physical pad, guest memory, saves or game configuration is manipulated.
- Neptunia matches three static regions (header, footer and tight page label) of the preserved
  Basic Controls1/page1/5 image twice,
  sends Circle, and requires two post-close observations rejecting those regions before any
  movement/attack. A positive reviewed HUD and localized before checkpoint gate each later probe.
  Missing/rejected post-action evidence is inconclusive; no changed-background shortcut is used.
  Attack animation response and optional enemy/HUD progression are reported separately.
- `play_board.py` observes the known 1920x1080 Time Warp geometry, board border, next queue and
  a unique floating tetromino. Its independent grid model checks lateral translation, changed
  orientation and expected landed cells joining the stack. Ghost/empty cells are excluded by
  interior sampling. Ambiguous pieces yield unknown; square rotation is not claimed observable;
  line-clearing landings without sufficient evidence are inconclusive. Three bounded manipulation
  cycles are probes, not a survival bot. Gray-board end transitions are classified game-over;
  unrecognized end screens are unknown and also terminate verified activity.
- `play_activity.py` records captures, states, replies, effects and conservative intervals in
  `activity.json`. Only consecutive positive play observations with progressing frame counters
  and a bounded observation gap accrue time. Unknown/countdown/frozen frames do not; no tail
  after the final capture is assumed active. First game-over permanently closes active accounting.
- Controlled report JSON/Markdown retain backend/hashes/input metadata and expose evidence and
  intervals. Controlled `play.py summary` selects complete graphics rows wholly inside those
  intervals and requested bounds, with **no fallback** to menus or stale default windows.
  Accepted-present counts and PS5 submit counts are explicitly uninstrumented. Sustained/60fps
  verification remains false in this first slice; a handful of accepted presses cannot pass it.

Changed files:

| Concern | Files under `scripts/` |
|---|---|
| Named variants/integration | `play.py`, `scenarios.toml`, `play_lift.py`, `play_lift_run.py` |
| Observation/control | new `play_controls.py`, `play_observe.py`, `play_board.py` |
| Intervals/reporting | new `play_activity.py`; `play_report.py`, `play_progress.py` |
| Tests | new `test_play_controls.py`, `test_play_board.py` |

Plus this wave doc. Rust sources and existing reference image files were not changed. All new
image/reference artifacts remain outside version control; no game image was added to the commit.

## Tests

Inherited PSXRS options cleared, `PYTHONDONTWRITEBYTECODE=1`:

```powershell
py -m unittest discover -s scripts -p 'test_*.py'
```

Final **67 passed**, 24.173 s: original 44 plus **23 new CPU cases**. No GPU/window/title or real
pad input occurred. No Rust workspace build. `git diff --check` passes.

New cases cover: missing tutorial; undismissed overlay; changed page label; missing HUD references; issued
input without localized response; rejected/missing presses; rejected release; release on hold
exception; missing status; failed original route; successful fake stick/camera/attack sequence;
identical before/after templates refused; variant independence; unknown/countdown/game-over,
frozen-frame and large-gap exclusion; whole-row selection; report hashes/no FPS fallback;
synthetic pixel/grid lateral, rotation, landing, ambiguous pieces and gray end-transition logic.
Initial 62-case run passed with a ResourceWarning; the summary reader now closes its stream,
and the final expanded suite passed without that warning. No pre-change failing run is claimed
for new APIs; these are fake-process/status/capture tests, not real gameplay results.

## Verified

Read-only CPU inspection of two existing preserved captures through the new observers:
- Neptunia's configured tutorial reference -> `tutorial`, header/footer/page distances **0.0/0.0/0.0**.
- P04 Tetris skip `067-watch.png` -> `play`, red floating cells
  **(3,8), (4,8), (4,9), (5,9)**, separately identified settled stack.

Those validate extraction on saved data only, not a live control response. No screenshot was
created/copied/overwritten in the reference folders. At 07:36:58 no owned test/compiler/player
process remained. All tests ran foreground; no quiet-machine wait or detached work.

## Unproven / exact next evidence

**Neptunia's default controlled variant currently stops inconclusive after the Circle probe
if reviewed post-close references are absent.** This is intentional: no prior accepted capture
establishes the unoverlaid HUD/player/action endpoints. Fresh evidence needed under a grant:
two unoverlaid frames with visible HUD/player/world; annotated player-position crops before/after
left and right movement; camera-landmark crops before/after; attack-pose crops before/after;
and enemy-health/hit progression crops if claiming a hit rather than just animation.

The optional ignored manifest is
`D:\Projects\psxrs\target\references\neptunia-controls.json`. Schema (not an existing reference):

```json
{"reviewed":true,"checks":{
  "hud":{"file":"controls/hud.png","region":[0.0,0.7,0.3,0.3],"limit":3},
  "move_left_before":{"file":"controls/left-before.png","region":[0.2,0.2,0.6,0.6],"limit":3},
  "move_left_after":{"file":"controls/left-after.png","region":[0.2,0.2,0.6,0.6],"limit":3}
}}
```

Regions/limits above illustrate syntax, **not calibrated values to install**. Actual localized
ROIs must be chosen from reviewed evidence. Required action pairs are `move_left`, `move_right`,
`camera`, `attack`, each `_before`/`_after`; optional `enemy` pair proves progression separately.
Each pair must use the same ROI and have distinct reference signatures beyond twice tolerance.
No manifest or fake post-close image was created. Missing checkpoint => no corresponding input.

Tetris's border/grid extractor worked on the preserved active frame and synthetic fixtures;
live control mappings (`Cross` rotation, `Up` drop), response timing, line-clear/score progression
and end-screen coverage still need validation. Unknown/ambiguous output fails closed instead of
claiming successful manipulation. Landing is an observed board result after input, not an isolated
causal timing measurement. No 600-second survival, combat success or physical-pad proof.

Proposed **one** later exclusive bus04 controlled run per title, cleared options and unchanged
harness preflight/ownership checks; no execution authorized by this report:

```powershell
py scripts/play.py neptunia-controlled --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 360 --label controls-neptunia
py scripts/play.py tetris-controlled --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 240 --label controls-tetris
```

The variants specify preserved accepted-sampler packages and approved image hashes. Use 600/480 s
enclosing bounds. Neptunia may yield only the needed post-Circle checkpoint, not movement/hit
acceptance; preserve that evidence rather than fabricate a reference or automatically retry.
Existing G40 surface-loss/quit-order uncertainty is separate; no incidental host fix was made.

## Slips

No scope/resource slip. No real input, GPU/window/title run, Rust build, reference overwrite,
main/push/ledger change or renderer modification. The first script-gated slice reached its full
suite within the ~30-minute aim; review/reporting followed it.

## Questions

No code question blocks the bounded slice. Reviewed post-close observations are the explicit
remaining Neptunia verification boundary; lead can grant the proposed evidence run. P05/P06
still require separate accepted-base work. CPU slot released after owned tests and Git exit.

Final 07:45:36 process check found no owned Python/test/player/compiler process. Initial full
script gate passed at about 20 minutes; final page-label tightening and review/reporting brought
the handoff to about 39 minutes. No background work or unreported wait remains.
