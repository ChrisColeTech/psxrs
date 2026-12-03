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

**The strict `neptunia-controlled` variant stops inconclusive after the Circle probe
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
py scripts/play.py neptunia-observe --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 360 --label controls-neptunia-observe
py scripts/play.py tetris-controlled --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 240 --label controls-tetris
```

The variants specify preserved accepted-sampler packages and approved image hashes. Use 600/480 s
enclosing bounds. The first Neptunia command is observation-only (follow-up below), without
response templates; Tetris remains strict. Preserve the evidence without inventing success.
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

## Follow-up scope before code — observation-only bootstrap

Lead identified the after-template bootstrap problem. Keep strict scenarios/checks, and add
`neptunia-observe` for ordinary bounded evidence acquisition without response-reference files.
Require the existing route, two tutorial matches, Circle and two dismissal captures. Then require
nonblank spatial scene content and reject known loading-only frames before each acknowledged
left/right/camera/Square pulse; capture both endpoints and always release. Briefly observe after
the probes within the existing run limit. Frame-content heuristics are provisional acquisition
guards, never proof of world/HUD state or successful input effects. Observation-only results must
force empty verified-active intervals and false response/sustained/60fps eligibility, even if an
observer supplies a positive state. CPU fake/synthetic tests only, no title or Rust build.

### Built — observation bootstrap

Added the explicit `neptunia-observe` variant. Strict Neptunia/Tetris and benchmark routes remain.
After the same checked route and stable tutorial/Circle/two-dismissal-capture gates, observation
mode issues exactly one LLeft0.8s, LRight0.8s, RRight0.5s and Square0.3s pulse, with acknowledged
press/release and before/after captures for every action. It never reads a response manifest.
Then it captures for up to 20 seconds with no further inputs, subject to the existing hard limit.

Before/after probes reject missing captures, persistent overlay, blank/flat frames, localized
spinner-only frames and the preserved illustrated Loading label. The latter is read from
accepted P04 `056-watch.png`; no image was invented or overwritten. Spatial-content/label
thresholds are explicitly **provisional acquisition guards, not calibrated world/response proof**.
Unrecognized loading artwork remains a limitation to inspect in real captures.

Every action effect is null/pending-manual-review, even after an accepted command. Activity
accounting and report loading force no verified-active intervals, false input-response/sustained
verification and no eligible FPS rows, even with positive observer states or stale success flags.
Mode/review status survives configuration or route failure. No user approval request is added.

Changed: `play_controls.py`, `play_observe.py`, `play_activity.py`, `play_lift.py`,
`play_lift_run.py`, `scenarios.toml`, new `test_play_observation.py`, and this doc.

### Tests — observation bootstrap

`PYTHONDONTWRITEBYTECODE=1`, inherited PSXRS options cleared:
`py -m unittest discover -s scripts -p 'test_*.py'` — **81 passed**, 24.332 s, including **14 new
cases**. Existing strict-mode inconclusive checks remain passing. New cases cover absent response
files, all acknowledged/released probes and post-capture dwell, missing tutorial/dismissal,
blank/loading before and after an action, rejected controls/releases, outer-limit interruption,
and non-promotable report metrics. `git diff --check` passed; no Rust build.

### Verified — observation bootstrap

CPU-only saved-image check recognized the tutorial (three distances 0.0) and rejected the actual
preserved loading screen: five detailed patches, Loading-label distance **0.0**, world_candidate
**false**. Synthetic detailed nonloading frames are only candidates, never verified effects.
No GPU/window/title run, real input, reference-file write or guest state change occurred.

### Unproven — observation bootstrap

Live tutorial dismissal, world availability, controls and all input effects still need the one
bounded evidence run. The exact commands above now propose observation-only Neptunia360s and
strict Tetris240s using accepted-p04. Real endpoint captures can be inspected afterward; neither
the provisional guard nor the observation run can award a verification/60fps pass.

### Slips — observation bootstrap

No scope/resource slip. No title is authorized yet. All owned CPU
tests exited; release the CPU slot with the committed handoff. The strict after-reference
bootstrap restriction is resolved for acquisition without weakening automatic-verification mode.

### Questions — observation bootstrap

None blocking the acquisition implementation; the proposed real runs still require a GPU grant.

Final 08:10:14 process check: no owned Python/test/player/compiler process. CPU slot released
with this follow-up commit; no GPU grant was used.

## Granted acquisition — scope before execution

Exclusive GPU1/PCI04 grant, exactly two foreground existing commands: neptunia-observe360s
(600-second tool bound), then tetris-controlled240s (480-second bound) only after cleanup and
no unexpected runtime failure/reset/device loss. No build/source change, physical input, retry
or extra workload. Observation flags remain false; manually inspected effects are reported
separately. Initial 08:13:18 check: bus04 0 MiB/0%, no project/compiler/Python processes.
Verified accepted-P04 host `4afd0cb90f00426afa186ed6e4952bae199f793cb9e82be057e7818bf972ee32`,
Neptunia image `09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5`, Tetris image
`986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c` against variant declarations.

### Built — acquisition result

Evidence only; implementation remains `185849e`, host is accepted P04, backend **lift**. No build, source,
save or reference-file change. Host and both approved image hashes above were reverified unchanged.

### Tests — authorized real runs

Inherited PSXRS/VK variables cleared, PYTHONDONTWRITEBYTECODE=1; exact foreground commands:

```powershell
py scripts/play.py neptunia-observe --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 360 --label controls-neptunia-observe
py scripts/play.py tetris-controlled --exe D:\Projects\psxrs\target\accepted-p04\target\release\psxrs-build.exe --seconds 240 --label controls-tetris
```

Both returned inside 600/480-second tool bounds. Raw evidence roots in this worktree:
**N** = `build/play/20261203-081404-controls-neptunia-observe`,
**T** = `build/play/20261203-082131-controls-tetris`; captures are under each `game/captures/`.
Each root retains run/result/report/activity JSON, steps.jsonl, player output and original PNGs.

| Run | Player PID | Route / elapsed / result |
|---|---:|---|
| N | 30024 | route211.2 s; **306.6 s**, exit0, probes completed, test_run_used0; **known G40 below** |
| T | 14972 | route126.7 s; **168.2 s**, exit0, controlled result **inconclusive**, test_run_used0 |

All press/release replies for the probes were acknowledged. No reset/device-loss event or new
VUID was observed. N's only runtime-fault line is the explicitly anticipated G40 class; it was
retained, not treated as fault-free. After its process exit and empty bus04 check, the grant's
conditional second run proceeded. T has **zero** full-log guest/render failure lines: its strict
landing-verification failure is a harness evidence result, not a guest crash.

### Verified — manually inspected images (not automatic flag promotion)

Neptunia: opened tutorial confirmation, both after-Circle captures, every pulse's before/after,
and the final post-probe capture. All are 1920x1080. Times below are activity capture timestamps.

| Capture(s) in N | Time, s | Manual observation |
|---|---|---|
| `065-controls_tutorial`, `066-controls_tutorial_confirm` | 243.375 / 246.484 | Basic Controls1/page1/5 still present before Circle |
| `067-controls_after_close`, `068-controls_after_close` | 250.406 / 253.984 | Tutorial gone; full player/world, health/ability HUD and minimap visible; compact objective/control hints remain |
| `069-controls_before_move_left` -> `070-controls_after_move_left` | 257.453 -> 262.078 | Player turns and changes position relative to ground/fence; courtyard/minimap relationship shifts, not just animated background |
| `071-controls_before_move_right` -> `072-controls_after_move_right` | 265.078 -> 269.734 | Opposite-facing locomotion response and further world/minimap-relative displacement; not claimed an exact return to the starting position |
| `073-controls_before_camera` -> `074-controls_after_camera` | 272.750 -> 276.828 | Door/stair landmarks shift from center-right toward left; view rotates while screen HUD remains fixed |
| `075-controls_before_attack` -> `076-controls_after_attack` | 279.781 -> 283.969 | Sword-strike pose/arc and enemy impact effects; visible damage numbers **61** and **59** on Legion Dogoo enemies |
| `077` through `081-observation_post_probes` | 286.969–303.062 | World/HUD/enemies continue outside tutorial; final frame shows the player standing with sword; no new modal overlay/unsupported-operation stop seen during probes |

![Manually inspected world attack: damage 61 and 59, outside the tutorial preview](../../build/play/20261203-081404-controls-neptunia-observe/game/captures/076-controls_after_attack.png)

This is direct visual evidence of unoverlaid encounter controls and hit feedback, not a claim
that enemies were defeated or their remaining HP quantified. **Acquisition metadata is unchanged:**
all action effects null/pending-manual-review, verified_active=[], input_response_verified=false,
sustained_verified=false, eligible_for_60fps=false. No references were fabricated or promoted.
Useful later crop candidates, in frame pixels: HUD `[35,745,850,1045]`; player/ground
`[760,380,1230,925]` paired with minimap `[1640,30,1875,290]`; attack contact/damage
`[1000,430,1750,1020]`. These are inspection regions, not calibrated pass thresholds or new files.

For diagnostic context only, complete raw progress rows within manually inspected unoverlaid
captures 250.406–303.062 s: lines **45269/45555/45935/46325**, **597 flips / 40.089 s = 14.892 fps**;
medians 66.6–66.8 ms, p95 69.2–71.0 ms, worst181.5 ms. This span mixes movement/camera, one attack
and idle observation; it is **not** an automatically verified active-combat performance gate.
Automatic report correctly selects zero rows/FPS None. Future speed work can now target this
actual encounter and hit-feedback state instead of using the tutorial overlay as combat evidence.

Tetris: inspected sheets6/7 and individual 060, 076, 077. Captures 060–075 show three leftward
board translations, three orientation changes and the first two expected landings (orange/red).
All nine commands were acknowledged/released; eight automatic responses passed. Final pair:
`076-controls_before_landing.png` **163.578 s**, eight settled cells, purple T falling;
`077-controls_after_landing.png` **166.125 s**, sixteen settled cells, purple T and an additional
green piece settled, blue piece active. Score progressed **0 -> 12 -> 16 -> 34**, lines stayed0.
The purple landing is visible, but the strict single-piece (+4 cells) predicate correctly refuses
the +8-cell transition. Input-repeat versus capture-latency/next-piece handling is unresolved;
no check was weakened and no retry occurred. This is not evidence of game-over or renderer failure.

![Final Tetris transition: additional settled piece explains strict single-landing refusal](../../build/play/20261203-082131-controls-tetris/game/captures/077-controls_after_landing.png)

Implemented verified board interval: **130.687–166.125 s**. Only whole rows at lines **770/817**
fit: **993 flips / 20.015 s = 49.613 fps**, row medians 18.6/17.4 ms, p95 32.0/18.5 ms,
worst 39.3 ms. Countdown126.922/128.734 s excluded; no game-over observed.
The overall input-response flag is false because the ninth response failed; sustained/60fps
eligibility remains false. Short manipulation/capture-heavy timings are not a survival benchmark.

### Unproven — runtime lifecycle and remaining control coverage

N `player.out.txt:46345` records `sceVideoOutSubmitFlip ... Vulkan surface capability query failed
with VkResult -1000000000` (`VK_ERROR_SURFACE_LOST_KHR`), after the completed 301.058-s block.
Front log1128–1130 records quit305.92 s and close305.94 s. The fault line has no timestamp:
**after-quit ordering remains unproven**. No other import/shader refusal was found. Existing G40
remains open; no clean completion claim for N. Strict Neptunia automation, repeatable combat
workload, Tetris single-drop/line-clear coverage, physical pad and sustained600s/60fps are unproven.

### Slips

No implementation change, extra run, retry, build/relink, physical input or reference overwrite.
Both owned players/harnesses exited (harness exit0); hashes stayed unchanged. At **08:27:08**
no owned Python/compiler/player process remained and bus04 was **0 MiB/0%**. No termination needed;
grant released. Remaining work was read-only capture/log review and this evidence commit.

### Questions

No new runtime experiment requested. Lead can use the acquired unoverlaid encounter/hit evidence
for subsequent speed acceptance; separately disposition strict Tetris multi-piece ambiguity and
G40. No pose-reference treadmill or automatic success promotion was introduced during this grant.
