# MACOS-ROADMAP-AUDIT — source and evidence audit

## Plan and allocation

Audit the merged `macos` tree at `db480e44` (last code merge `909c2744`) against
docs/13–17 and the gameplay gate. This is the sole audit agent, using the main
worktree under docs/04 §2's single-agent exception. No implementation, tests,
existing documentation, ledger, branches or commits are owned.

Expected files (only):

- `docs/18-MACOS-GAMEPLAY-ROADMAP.md`: evidence-backed, prioritized remaining work.
- `docs/waves/MACOS-ROADMAP-AUDIT.md`: this plan and final audit report.

Read the repository rules, plan/reference sections, full port/handoff/diagnosis
documents, actual wave reports and relevant source. Separate current source facts,
inherited measurements, causal hypotheses and missing evidence. Inspect `r1`
read-only; do not accept it or credit unmeasured gains.

Cover synchronization and recorder overhead, GPU and CPU budgets, cache/coherency,
shader semantics and graphics defects, cold/warm pipelines, guest/HLE progression,
both titles, Lane B, M1b and Windows CI. Specify smallest settling experiments and
acceptance/falsification gates rather than predict speedups.

## Verification allocation

Read-only source/evidence inspection and documentation editing only. No game,
window, GPU, heavy build or test runs are authorized. Existing evidence remains
inherited unless independently inspected. Finish with citation/path checks,
`git diff --check` and review of the two owned files. Any live experiment is a
proposal for a separate lead grant, not a run performed by this audit.

## Built

Completed `docs/18-MACOS-GAMEPLAY-ROADMAP.md`: executive status, assumption verdicts,
evidence strength/availability, non-additive CPU/GPU budget, synchronization inventory,
graphics and coherency inventory, eight ordered work packages, proposed bounded grants,
R1 disposition, Lane B/M1b/release/CI scope and both-title exit checklist.

Top corrections:

- Latest inherited First Light standing-pier 172/190 ms is not the full gameplay gate.
  Its 52.3 ms GPU workload independently exceeds the 16.7 ms target.
- Stencil binding was a real W1 fix but did not fix faces; W-3 is a likely face cause,
  not a controlled causal proof.
- The default lane resolver explicitly omits stencil-plane target aliases; W1's
  low-level test does not prove this resolver works.
- Lane translations are process-local, while pipeline objects can use persistent
  storage. W3c's old warm run is not current compile-free-start proof.
- Image dispatches still drain/settle and write back; bounded queue/ring retirement
  remains. The stream is not globally wait-free.
- Lane wave64/store/atomic approximations, whole copied-buffer alias overwrites and
  eight unresolved S1 rows prevent blanket exactness claims.
- Second Son needs post-L1 validation and tutorial-to-world progression evidence.
  R1 is unmerged, pre-L1 and has no demonstrated CPU gain.

Priorities: current two-title baseline and synchronized critical-path trace; lane
stencil/alias fixtures; measured serialization and recorder fixes; mandatory GPU
service-demand reduction; graphics/streaming fault localization; causal guest/HLE
work; warm/cold delivery and owner gameplay acceptance.

## Tests

No tests, builds, game/window/GPU runs or CI executions performed. Documentation-only
checks: `git diff --check` clean; both new files checked separately with
`git diff --no-index --check /dev/null <owned-file>` (no whitespace diagnostics;
exit 1 denotes the added file). Reviewed both owned-file addition diffs and checked
the roadmap's three Markdown links: all resolve. Final review corrected a section
cross-reference and clarified abbreviated citation paths.

## Verified

- Confirmed HEAD `db480e445b5d36a99f3075cc72d956f4e0c3d786`, last code merge
  `909c2744`; main tree initially had only this audit's new wave file after creation.
- Read repository rules, full docs/13–17, relevant docs/01/02/11, actual W1/W1c/W2c/
  W3/W3c/S1/D2/D3/F1/L1-GFX7 reports, relevant M7 progression, and read-only
  `psxrs-r1` R1-DRAW report/diff evidence at `ee1cc529`.
- Checked cited current source: queue limits, recorder drains, image dispatch
  lifecycle, flight retirement, pending-word protection, texture/watch/cache paths,
  lane semantics, stencil resolution, copy-back behavior, Mac direct-memory adapter,
  CPU FP/spin helpers and CI configuration.
- Inventoried existing `build/d2` trace/log/MSL/record artifacts and `build/compute`;
  directly read `dev-both.log` and `l1-both.log`. These are inherited historical
  standalone results. Did not re-export traces or visually inspect captures.
- Main-tree `build/play` unavailable; no PNGs found under `build`. No claim that
  every external scratch directory was searched. Original `fl1.trace` deletion is
  documented by D2, not independently reconstructed.
- Only the two allocated Markdown files changed. No implementation, tests, existing
  docs/ledger, branches or commits edited.

## Unproven

Current live frame/critical path, post-L1 Second Son, stencil gap's visual impact,
copied/direct alias incidence, current complete-input mismatch counts, graphics/
texture completeness, driver differences and exact-commit Windows CI remain
unproven. Proposed experiments, exact initial commands/timeouts/artifacts and
acceptance/falsification decisions are in roadmap §§7–11. No speedup is forecast.

## Slips

None.

## Questions

No owner decision is needed to start the prioritized work. Lead should review and
allocate WP0/WP1; all proposed live commands require a new explicit grant. A combined
trace also needs the lead's available template and exact attachment command; this
audit did not invent a template or launch a trace. M1b's pre-existing cross-repo
dependency decision remains separate from gameplay.
