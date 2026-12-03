# Release build and bounded cache pruning

## Brief before code

Base `7f9b9ae`, branch `wave-release-build`, main directory `D:\Projects\psxrs` under the
single-wave exception. Lead owns the existing unstaged ledger update; exclude it from commits.
One heavy CPU owner, no GPU/window/title execution, game build/relink or P07/performance work.
Target first validated release within45 minutes; one actual candidate build with `-KeepCache`.

- Implement optimized locked Cargo build in an explicit owned target directory, all cores by
  default with Jobs override. Preflight compiler/toolchain/runtime dependencies and active
  processes; restore environment. Independently implement psxrs-specific packaging/pruning.
- Stage and hash-verify the runtime tools, legal/provenance files and x64 llvm-mingw toolchain;
  audit PE imports, copy required app-local DLLs, run real contract/doctor and relocated C smoke.
  Publish only after validation; failures retain the old distribution. Lean after publication
  by default, KeepCache for incremental work. Never remove target wholesale or archive it.
- Prune only recognized Cargo caches/profiles and marked stale stages; preserve packages,
  game objects, unknown paths and tools. Refuse links/escapes and active users; support WhatIf,
  cache budget and age. Tests use temporary fixtures, never existing games.
- Compiler discovery: explicit override, executable-relative bundled compiler, developer
  fallback. Harness packages use stable target/packages; references resolve from
  PSXRS_REFERENCES_DIR or LOCALAPPDATA/psxrs/references, retaining absolute overrides.
- Update README status/build/use and AGENTS commands, including normal interactive play.

Expected files: scripts/build/{build,prune}.ps1 and concern-specific packaging/path/cache/test
helpers; lift/toolchain discovery and focused Rust tests; scenario configuration/loader/tests;
README, AGENTS and this report. No launcher GUI, downloads, reference-repo edits or ledger edits.
Reference build/prune scripts inspected read-only at nxrs commit
`f8fcf417dd8ea2cb76dcdd97b3969147faeb27ea`, no local modifications to those scripts.
Their numeric contract gate, nxrs libraries and target-wide deletion do not apply to psxrs.

## Built
Implemented build/prune with independent path, process/environment, cache, PE-dependency,
package/hash, verification and transactional-publication helpers. Cargo has an explicit owned
target and x64 MSVC target, release optimization3, locked/offline dependencies, all cores.
Only Cargo cache subdirectories are eligible for pruning; reparse trees and rollback data stay.
Compiler precedence and external reference/default-package relocation are implemented; normal
interactive commands and current title status are documented. No nxrs source was transcribed.

## Tests
Temporary PowerShell fixtures pass: unchanged WhatIf, spaces, protected games/objects/data,
junction and sibling-prefix refusal, cache age/budget, stage ownership, failed build/package/
verification preserving the old release, successful mock layout/hash publication, process
conflict refusal and environment restoration. Mock artifacts are not an actual release proof.
Rust compiler discovery precedence/relocation/invalid-override test and style2 pass; fmt and
workspace/all-target clippy -Dwarnings pass. Python86 tests pass (81 existing +5 path cases),
24.297s. Initial path test needed canonical Windows short-name/long-name comparison.

## Verified
Actual release and synthetic compiler smoke follow this implementation checkpoint; no
clean-VM or visible-game claim. Original compiler PE inspection confirms system UCRT imports;
current psxrs tools import VCRUNTIME140, which will be copied from the installed x64 redist.

## Unproven
Visible normal title launch is a later lead grant; sustained60fps and remaining performance work
are separate. Existing packages and external harness references must remain intact.

## Slips
None.

## Questions
None blocking implementation.
