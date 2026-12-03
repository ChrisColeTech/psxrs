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
Standalone prune selects Cargo cache subdirectories; reparse trees and rollback data stay.
Default post-publication lean also removes the whole validated script-owned Cargo target.
Compiler precedence and external reference/default-package relocation are implemented; normal
interactive commands and current title status are documented. No nxrs source was transcribed.
Implementation checkpoint `4210934`; subsequent packaging-only fixes classify Windows Media
Foundation imports as OS components and handle empty caches under PowerShell StrictMode.
Published `D:\Projects\psxrs\dist\psxrs`: **5,085 files, 350,538,537 bytes** (~334.3 MiB).
Runtime tools: `psxrs-build.exe`, `native-run.exe`; their audited app-local dependency is
`VCRUNTIME140.dll`. Bundled compiler tools: clang wrapper/clang23, lld, dlltool, nm, objcopy,
readobj, x64 sysroot/import libraries and headers. Audited compiler DLL closure includes
libLLVM23, libclang-cpp, libc++ and libunwind; no nxrs libraries, debugger/Python, downloads,
other target sysroots or external launcher are shipped. `imports.json` records PE imports;
`release.json` records actual commit/dirty state and hashes of all 5,084 payload files.

## Tests
Temporary PowerShell fixtures pass: unchanged WhatIf, spaces, protected games/objects/data,
junction and sibling-prefix refusal, cache age/budget, stage ownership, failed build/package/
verification preserving the old release, successful mock layout/hash publication, process
conflict refusal and environment restoration. Mock artifacts are not an actual release proof.
Rust compiler discovery precedence/relocation/invalid-override test and style2 pass; fmt and
workspace/all-target clippy -Dwarnings pass. Python86 tests pass (81 existing +5 path cases),
24.297s. Initial path test needed canonical Windows short-name/long-name comparison.
Additional fixture cases cover empty checkout/cache directories, Media Foundation vs non-system
DLL classification, active compiler/distribution refusal, sibling-prefix non-conflict, and
restoring an existing stale Cargo redirect after an injected failure. Final PowerShell tests pass.
Real `prune.ps1 -BudgetGB 0 -KeepDays 0 -WhatIf` selected16 Cargo cache subdirectories only;
no real cache/game data was deleted. Its first dry-run exposed empty-cache Sum access under
StrictMode; fixed and retested, then the final real dry-run completed without that warning.

## Verified
**One actual optimized Cargo release build**, via `pwsh -NoProfile -File scripts/build/build.ps1
-KeepCache`, using24 jobs (all logical processors), completed in **34.68 seconds**:

```text
cargo build --release --locked --offline --jobs 24 --target-dir D:\Projects\psxrs\target\cargo-release --target x86_64-pc-windows-msvc -p cli -p runtime_native --bin psxrs-build --bin native-run
Finished release profile [optimized + debuginfo]
```

Build output: `target/cargo-release/release-build.log`; optimized artifacts are in
`target/cargo-release/x86_64-pc-windows-msvc/release`. Cache retained for lead's final build.
Initial packaging refused `mfplat.dll`; actual PE inspection showed `mfplat.dll` and
`mfreadwrite.dll` are Windows Media Foundation imports. Corrected that classification and
reused **the same compiled candidate** through package/verify/publish helpers, with no second
Cargo build. The failed stage was removed; publication happened only after all checks passed.

Actual verification (not mocks): every source/copy hash checked; all final manifest hashes
rechecked; real contract lists info/build/relink/doctor/play, with no numeric-version gate.
Doctor resolved the **bundled compiler** from the relocated `relocated release` directory
with spaces and no PSXRS override; PATH contained only Windows/System32. It reported clang
23.1.5 and105.5GB free. The shipped compiler compiled/linked a synthetic C program using
Windows/stdint/stdio headers, then its output was exactly `psxrs bundled compiler smoke: 42`.
The executable and compiler DLL imports were audited. Published-path contract and doctor
also passed; final doctor names `dist/psxrs/toolchain/llvm-mingw/bin/clang.exe`.
Outputs are in `dist/psxrs/verification/{contract,doctor,smoke}.txt`.

| Artifact | SHA256 (copied bytes equal optimized build) |
|---|---|
| `dist/psxrs/psxrs-build.exe` | `a30ec547c09f042b2b42e434e159b2b355d09222394a74ba9a310ddc14a39f9f` |
| `dist/psxrs/native-run.exe` | `6f8ae2790aa816645cd411f7428ff34cdabed4ef702901dc33a4ec90ffb25b86` |

Release metadata truthfully records build-code HEAD `421093495f27a95510b076ed01326b7ddba91d52`
and dirty=true: lead's ledger edit plus packaging dependency/test corrections present when
the candidate was packaged. This is a candidate, not an assertion of a clean main release.
Neptunia image remains `09ce587218b568ba60edcbe7e3d31c4410b89b0c1453dabb2a2a93987a9028c5`;
Tetris remains `986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c`.
External small-reference directories retain their input filenames; active configuration no
longer points at removed accepted/build-play/reference archives. At12:49:48 no owned compiler,
smoke, player, native runner or Python process remained. First working release was ready12:45,
within the45-minute aim from12:24. No window/device/title run occurred; CPU slot released.

## Unproven
Visible normal title launch is a later lead grant; sustained60fps and remaining performance work
are separate. A clean Windows VM, relocated game builds and full game compatibility were not
tested. Windows UCRT/Media Foundation and the installed Vulkan driver remain system requirements.
Lead next: review/merge, final main release build with default lean cleanup, then grant/perform
normal visible launch (without --test-run):

```powershell
.\dist\psxrs\psxrs-build.exe play .\target\packages\neptunia-slots
.\dist\psxrs\psxrs-build.exe play .\target\packages\tetris-slots
```

## Slips
None.

## Questions
None blocking implementation.

## Lead review before final main publication

Reviewed path containment/link handling, whole-plan process checks, owned-cache removal,
transaction rollback, DLL closure, bundled compiler discovery and reference-path migration.
Lead reran fmt, all-target clippy, CLI crate tests, PowerShell fixtures and all86 Python tests;
all passed. Validation command output now stays in temporary staging scratch and is removed
after publication, rather than shipping raw validation logs. The candidate evidence above
describes the earlier candidate; the final clean-main build is verified separately.

## Final main build and normal launch

Lead ran `pwsh -NoProfile -File scripts/build/build.ps1` from clean main `c0e6c41`.
The optimized compile completed in 5.59 s, relocated contract/doctor and bundled C smoke passed,
and the verified distribution was published. The default lean step removed its owned Cargo
target and old Cargo cache directories. No `dist/psxrs/verification` logs remain in the payload.
`release.json` records the full main commit and dirty=false. Final host SHA256 is
`2bb72bc5e5466f5bb772a9f43f345b96346574f7f99a807792efb5676d153ef3`;
native-run retains `6f8ae2790aa816645cd411f7428ff34cdabed4ef702901dc33a4ec90ffb25b86`.
Both current game-image hashes remain unchanged after cleanup.

Tetris was started normally from dist, with no `--test-run`, and left for the owner. The first
PID5540 exposed a top-level window and reported running/rendered frames, focused1 after the
player's focus request, captures0 and no test-run metadata. After the owner accidentally
closed it, PID27872 was started and focused. No desktop-control tool was available; these
are process/window/control-status observations, not a direct desktop screenshot or a 60-fps
gameplay claim. No automated test workload runs alongside this interactive session.

## Cleanup send-back — plan before code

CPU-only on `wave-release-build`, base `3be6e6e`; candidate distribution and lead ledger untouched.
After validated publication, default lean removes exactly the marker-owned `target/cargo-release`
as a unit; KeepCache/failed publication retain it. Validate the entire deletion plan against live
executable paths before any removal, retaining existing boundary/link checks. Add focused
PowerShell fixtures and a real WhatIf only; no Cargo build, Rust change or device/title run.

Implemented `cleanup.ps1`: exact `target/cargo-release` path plus schema1/root ownership check,
shared by build preflight and lean cleanup. KeepCache returns without deletion; cleanup runs
only after publication returns successfully. The complete combined lean/prune plan is checked
for links/boundaries and live executable paths before its first deletion; no conflicting PID
is killed. Standalone prune retains ordinary release binaries and protected package paths.
Focused tests cover invalid/missing owner, whole owned-target/duplicate removal, KeepCache,
failed validation/publication rename retaining cache, and an actual finite CPU test executable
running from a selected cache. Both real deletion and WhatIf refuse that live PID with every
candidate unchanged; it remains alive and exits on its own. Protected-package and sibling-prefix
process cases use mocks and permit cache cleanup. Existing PowerShell regression fixtures pass.
Real prune WhatIf selected16 cache directories, no deletions. Candidate dist and compiled
artifacts remain intact for lead publication; no Cargo/Rust/GPU/title work was performed.
At13:06:39 the final PowerShell gate had passed and no owned test/compiler/player/Python
process remained. CPU slot released; the lead-owned ledger edit remains unstaged and untouched.
