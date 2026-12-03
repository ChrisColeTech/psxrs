# X9-WIN32-HOST-PLAN — Win32 host parity audit and implementation plan

## Scope and expected files

- Base: `050ce59c8ca16774dc0c07f467bbb071ce626e6d`; branch `wave-win32-host-plan`.
- Sole checkout: `D:\Projects\psxrs`; read-only reference:
  `D:\Projects\RecompLauncherEngine`.
- Owned deliverables: this wave document and `docs/10-WIN32-HOST-PLAN.md`.
  Number 10 was free in the docs directory before writing.
- Audit actual Win32 key/event/action/render paths, scenario machinery, and host package/build
  dependencies for both CPU backends. Produce bounded implementation waves before resuming 60fps work.
- Analysis and documentation only. No product source changes, builds, relinks, window launches,
  GPU work, input injection, or interaction with the owner's player PID 27872.

## Planned verification

Read governing docs and transitive implementation sources, record source paths and line ranges,
separate source facts from runtime unknowns, and check branch/base/reference revisions. Review the
complete intended diff, status, recent history, and `git diff --check`; commit only these two docs.
Future implementation acceptance recipes belong in the main plan, not claims of execution here.

## Built

Completed `docs/10-WIN32-HOST-PLAN.md`: source-backed function-key/modifier, window-feature,
control-pipe and scenario matrices; causal findings; package/load/relink architecture; bounded
H00–H12 implementation slices with ownership, behavior/error tests, visible verification and
normal-launch handoff. The plan precedes the remaining docs/09 optimization queue and retains
its real-game, active-state 1080p60 bar. Native interactive absence is explicit throughout.

Reference revision: nxrs `57cfca4f8bc67d012d6bb69e3670b7cd9fce053f`, clean when inspected.
Read governing psxrs docs plus front/host/player/controls/release waves, nxrs AGENTS and relevant
architecture/interface docs, then followed actual event, action, presentation, input, settings,
recording, diagnostics and harness consumers. No reference source was copied or modified.

Principal findings:

- psxrs dispatches only F1/F3/F11/Alt+Enter/Escape. F11 directly changes Win32 geometry.
  F4/F5/F6/F7/F8 have no handlers. F2/F10/F12 (and F13–F24) are unassigned in nxrs too;
  F9/Shift+F9 belong to its 3DS multi-screen capability.
- F1 changes state and paints with GDI, but running Vulkan frames cover it. The existing
  stop-panel path is terminal and cannot safely become a reversible live help overlay.
- F3 does write a game-frame PNG in source, without visible confirmation. A relative package
  path can double-prefix the capture directory; per-session counters can overwrite old captures.
  The owner's actual F3 result was not observed. Current nxrs F3 uses game readback despite
  older help/docs describing a window screenshot; its recorder now uses a completed-frame sink.
- Normal Tetris `play` never invokes a scenario and awaits ordinary input at its title. The
  mapped confirmation is X/Space→Cross; Enter→Options. No failure of the owner's scenario is
  inferred from a normal title screen.
- Watch-only scenarios can continue after route failure and report menu/game-over FPS. Lift
  checkpoint paths/check metadata, option handling, fault-log coverage and deadlines need work.
  Controlled intervals are more conservative; Tetris's ninth single-drop check and reviewed
  Neptunia strict-response references remain unresolved. Native scenarios are headless-only.
- Input release scheduling begins at enqueue rather than application and can collapse a hold
  behind a busy UI; this is a source defect, not a proven cause of a particular Tetris transition.
- Current play runs HLE/GPU/front in the selected psxrs-build, spawning lift-image directly.
  Front-only edits need a fresh CLI binary, not regenerated game code. Relink updates copied
  player/headless hosts and only relinks the embedded runner when its compatibility/key requires it.

Priorities: H00 fresh-host identity/build loop; H01 lifetime/P07a; H02 visible help/dispatch;
H03 settings/F4; H04 captures; H05 diagnostics/pipe; H06 input/controllers; H07 audio/recording;
H08 cheats/prompts; H09 optional display framegen; H10 scenario correctness; H11 controls and
normal delivery; H12 shared native adapter. CPU scenario work can start once interfaces settle.
Then resume docs/09 P05/P06/P08/P07b with state-valid measurements. Advanced host features and
native correctness are substantial work, not a claim that all F keys can be completed by labels.

## Tests

- Static/source/docs analysis only; no Rust/Python/PowerShell product test or build was run.
- `git diff --check` passed during full intended-diff review. This tests document whitespace,
  not product behavior. No pre-change failing product test is claimed.
- Reviewed the complete added-doc diff, branch/base/status and recent log; number10 had no
  existing document, and the final number10 search returns only this wave's main plan.
- Main-plan CLI commands were checked against Cargo metadata, release-script argv, play/relink
  parsers and load/compatibility source. Their future execution is explicitly unproven.

## Verified

- Sole branch is `wave-win32-host-plan`, base `050ce59c8ca16774dc0c07f467bbb071ce626e6d`.
- The intended change set is exactly this file and `docs/10-WIN32-HOST-PLAN.md`; no source,
  ledger, main-branch or reference-repository change.
- Tetris package manifest metadata was read: lift, protocol2/code2, recorded image hash agrees
  with its scenario declaration. This is not a fresh binary/kept-object integrity measurement.
- Default external references directory has route folders and tutorial/loading images, but no
  `neptunia-controls.json`; this explains the strict observer's missing-reference boundary.
- All acceptance commands, image checks, manual keys and normal-play handoff in the plan are
  future implementation recipes, not runs performed by this audit.

## Unproven

The live owner's F1/F3 outcome; physical input/audio; current binary hashes and full relink
compatibility; new feature behavior/performance; successful current scenario routes; exact
single-drop cause; sustained active60fps; native first flip and interactive functionality.
Each has an implementation owner and bounded acceptance gate in the main plan.

## Slips

None. Edits used apply_patch one file at a time. No scripts wrote files, no subagents, no
build/relink/window/GPU/input work, no process interference, no main/ledger edit or push.
The owner-held GPU slot and PID27872 were left untouched. Commit uses configured identities
and the session-supplied attribution trailer; attribution is not hardcoded into these docs.

## Questions

None blocking this planning deliverable. Runtime unknowns are attached to specific later gates,
not open-ended diagnostics or requests for the owner to repeat the audit.
