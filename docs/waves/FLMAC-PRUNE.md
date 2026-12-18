# FLMAC-PRUNE — macOS Cargo cache cleanup

## Built

Plan on `macos` at `836cf1b0`: make the existing standalone PowerShell
pruner work on macOS, cover the launcher and Apple target triples,
avoid large in-memory file lists and leave an empty checkout unchanged.
Keep the release lock, process checks, bounded ownership and link
refusals. This is cache maintenance, not a new packaging lane.

## Tests

Exercise `scripts/build/tests.ps1` on disposable fixtures, including
an executable running from a candidate directory, and run a real
`prune.ps1 -WhatIf` on Studio. No GPU or title execution.

## Verified

Studio, 2026-12-17, PowerShell 7.5.3. Standalone pruning now uses
`Get-Process` on macOS, retaining CIM on Windows. On Mac, one budget
covers native, Apple arm64/x64 and Windows cross-target Cargo caches
under `target/`, `target/launcher/` and marked `target/cargo-release/`.
Only `build`, `deps`, `incremental` and `.fingerprint` directories in
profiles with a `.cargo-lock` file qualify. The age and budget are
checked on invocation; this is not a background quota.

The scanner measures bytes and last modification in one walk without
buffering a file list. The Mac removal path uses .NET after whole-plan
and per-tree validation, with one retry if only Finder metadata remains.
Selected size is logical, not guaranteed disk recovery. A missing
`target` stays absent if there are no eligible release stages.

* `pwsh -NoProfile -File scripts/build/tests.ps1` passed. The first run
  exposed that macOS killed the relocated system test executable before
  the check (exit 137). Ad hoc signing the temporary copy fixed the
  fixture. Both dry and real pruning then refused its live PID before
  deleting any candidates. Link protection, paths with spaces, joint
  budget, age, markers, protected game/driver/tool files and publication
  rollback passed. These fixtures now run in both host CI jobs.
* Separate disposable 512-directory, 8,704-file incremental tree
  including `.DS_Store` in each directory: checked byte total, refusal
  while holding the release lock, preview, then actual removal. Exit 0.
* Real checkout preview and zero-budget prune both exited 0, selected
  nothing and did not recreate `target/`. Workflow YAML parsed and
  `git diff --check` passed.

## Unproven

Windows execution awaits CI. No concurrent Finder mutation was forced.
Process snapshots cannot exclude jobs starting after validation.
`build.ps1` still packages Windows only. Keep raw play runs and compute
recordings outside the pruner: they have no general proof of ownership
or completed analysis. Retire them at wave closeout after documenting
results. Never use a blanket cleanup of `build/`, `games/` or `target/`.

## Slips

None.

## Questions

None.
