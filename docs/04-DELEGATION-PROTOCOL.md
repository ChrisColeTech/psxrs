# 04 - Delegation protocol: how the lead and agents divide work

**Status: BINDING.** Adapted from nxrs's `docs/31-DELEGATION-PROTOCOL.md` (2026-11-26) for psxrs at
creation. Every agent working on this repository reads this document before it starts, and the lead holds
every brief, report, merge and commit to it. `00-ARCHITECTURE-AND-STYLE-GUIDE.md` governs the code itself;
the owner's instructions govern both. The ledger is `05-LEDGER.md` on Windows and
`14-MACOS-LEDGER.md` for the macOS port; the plan and its slices are `01-PLAN.md` (the macOS port's
are `13-MACOS-PORT-PLAN.md`). Where a step differs by host, docs/00 §4, §5 and §7 give the Windows
and the macOS form.

## 1. Roles

| Role | Who | Does | Never does |
|---|---|---|---|
| **Owner** | the person | sets scope and order, decides real choices, authorizes | - |
| **Lead** | the main session | writes briefs, opens and removes worktrees, reviews reports, re-runs tests, merges and commits, keeps the ledger | attributes its own inferences to the owner; lets accepted work sit uncommitted; builds or runs the actual games while agents are doing CPU- or GPU-heavy work (§2) |
| **Wave agent** | a subagent, one per wave | owns a slice or step **end to end** in its own worktree: the implementation, its tests, its verification, the wave doc, commits on its own branch | touches another wave's worktree or branch, commits to `main`, pushes, edits the ledger, kills by image name |
| **Audit agent** | a fresh subagent with no stake | compares built work with the spec and the references, writes a findings document; only when the owner asks for one | writes or changes code or tests |

## 2. Parallel waves: one worktree each

**Current resource allocation: docs/00 §4.** An idle GPU is never permission to launch: the lead
grants each run, naming the wave, exact command, timeout and owned PIDs in the host's ledger (and
on Windows the PCI bus). Windows (lead revision, 2026-12-04; replaces the 2026-12-02 one-workload
limit, which was ours, not the owner's): both cards run work at once, bus 04 for interleaved
(A, B, A, B) speed comparisons and bus 02, which drives the monitor, for non-speed runs. macOS: one
integrated GPU that drives the display, so one GPU/window run at a time. Release only after
owned processes exit. Windows recovery follows `AGENTS.md`; macOS retains its device-loss
stop. CPU-only checks may continue; one heavy
build/test gate is separately assigned. The owner said not to wait for a quiet machine: record
concurrent load rather than waiting. This allocation overrides earlier unrestricted GPU-sharing
advice in the handoff and wave documents. Every active worktree receives the restriction in its
brief before it resumes.

- **Each wave gets its own git worktree and branch**, opened by the lead from the committed feature
  branch: on Windows `git worktree add D:\Projects\psxrs-<wave> -b <wave> gameplay-60fps`; on macOS
  `git worktree add /Users/chris/Projects/psxrs-<wave> -b <wave> macos` (D-M15). The agent builds
  there (its own `target/`). Nothing is shared but the machine, so there are no lock files and no
  waiting on other agents.
- **Sources belong to one wave at a time.** The brief names them (on Windows the owner's three
  inputs: the Senran Kagura `.pkg`, the GTA VI `.pkg`, the GTA VI folder, plus any folder dumps; on
  macOS the two inFAMOUS folder dumps and their patch folders, docs/00 §7). Only the owning wave runs
  its probe or build against a source.
- Check disk before opening a worktree (Windows `duf`, macOS `df -h`); each `target/` is large.
- **One wave alone** may work in the main tree instead (no worktree); the rules below still hold.
- **One heavy run at a time** on this machine; the brief names it. Builds use every core.
- **The lead does not build or run the actual games while agents are doing CPU- or GPU-heavy work**
  (owner, 2026-12-01): the agents need the CPU and GPU. Agents on every project sharing the machine
  count (on Windows, nxrs and psxrs). Game builds include relinks; game runs include play tests and performance
  measurements. They wait until that work is done. This does not stop a wave agent's own build or run
  from its brief.
- **Real-dump verification is opt-in** through the `PSXRS_DUMP_*` variables (docs/00 §5 names
  which apply on each host): a wave
  names which dumps it needs and the lead makes sure two running waves do not race the same dump's
  outputs (each wave reads its dumps from its own worktree's env).

## 3. The brief (lead to agent)

Every brief has these parts, in this order. A brief missing one is not sent.

1. **Wave id and one-line goal**, the deliverable (a slice's verification lines from docs/01-PLAN.md §2,
   never a diagnosis alone), the base commit, the worktree path and branch, the sources it owns.
2. **Read first:** this document, `AGENTS.md`, docs/00, the plan rows it touches (docs/01), the relevant
   wave docs and source, and the reference sections in docs/02.
3. **Scope and hypothesis:** what is built, exclusions, decisions already made (cite them), and what would
   disprove the approach. A value no measurement covers is recorded `reference-matched` with its
   provenance (docs/00 §2).
4. **Wave doc first:** the agent writes `docs/waves/<id>.md` (plan, expected files) before any code.
5. **Verification required:** the unit tests, the CLI lines and exit codes, the captures, and for
   real-dump runs the exact commands and expected outputs (title ids, hash equality, throughput).
6. **Deadline** and the **report shape** (§5).

## 4. Rules the agent follows while working

- **Edit only with the editor tools** (Edit, Write), one file at a time. No `sed`, no script that writes a
  `.rs`, `.toml` or `.md`, no multi-file replace; `cargo fmt` is the only bulk rewrite. A slip is reported
  and the lead checks the diff of every file it names.
- **Fix the cause, in source.** Never fake a result, weaken a check, or claim verification that did not
  happen. An unimplemented function fails by name; a function implemented with reference-matched values
  does the real work and records its provenance (docs/00 §2).
- **Tests for every behaviour added**, run and passing (`cargo test`). Default test runs stay seconds-fast;
  real-dump checks are opt-in through the environment variables. Fix the product, not the test.
- **Verify the real thing:** the CLI by running it, the window by a capture of that window and a
  clean close (docs/00 §5: `PrintWindow` and close by PID on Windows; the in-process capture over
  the control socket, `quit`, then the PID checked gone on macOS), formats by hash equality against
  the wave's oracle (the owner's extracted GTA VI folder for P2).
- **Stay in scope.** Unrelated defects are reported, not fixed, unless they block the wave. Scratch work
  stays outside the repo.
- **Commits:** on the wave's own branch only, as work lands. Never `main`, never push. The author and
  committer are the repository's configured person (`ChrisColeTech <chris@chriscole.tech>` on this
  machine), never an invented agent identity. A commit message may end with one `Co-Authored-By: …`
  trailer naming the model that actually did the work, as stated in the delegation prompt for that
  session. No document hardcodes a model name; never copy a footer from an older document or another
  session; unknown means omit. Before merge, the lead checks
  `git log --format=%(trailers:key=Co-Authored-By)` against the session prompt.
- **Verification tiers:** iterate fast, gate at milestones. The inner loop is static: census/import
  diffs against the registry and per-function unit tests with mock `Args` (seconds). Real-title runs
  are discovery steps for dynamic boundaries, not re-verification of unit-tested semantics. The full
  gate (`cargo fmt --all -- --check`, workspace clippy with warnings denied, `cargo test --workspace`,
  release build, real runs) runs at commit and wave boundaries, not after every micro-iteration.
- **Python:** with `PYTHONDONTWRITEBYTECODE=1`; `py` on Windows, `/opt/homebrew/bin/python3` or
  `/usr/bin/python3` by path on macOS (docs/00 §7).
- **Processes:** close only your own, by PID, never by image name.

## 5. The report (agent to lead)

Every report has these headings, in this order. A missing heading is a returned report.

1. **Built:** what changed per item of the brief and why it is correct; diagnosis kept apart from
   correction.
2. **Tests:** each test and what it asserts, whether it failed before the change, and the run result.
3. **Verified:** the runs and captures, CLI lines and exit codes, hash comparisons, throughput numbers
   against the reference, and what the owner's dumps showed (if used).
4. **Unproven:** what no test or run shows, and the next step.
5. **Slips:** any §4 rule broken, with the files involved. "None" if none.
6. **Questions:** only those that pass §6, each with the sources checked and a recommendation.

## 6. Settling a question (before anyone asks the owner)

In this order; stop at the first that answers: the owner's latest instructions; the ledger and recorded
decisions; docs/00 and the plan; current source and reproducible evidence; the references and documented
console behaviour. Then:

- answered -> act on it;
- promised behaviour not yet built -> owed work, done, not asked;
- missing evidence -> run the smallest experiment that settles it;
- excluded by an owner decision -> not raised again;
- none of these -> a real question for the owner, stated with the sources checked and a recommendation.

## 7. The lead's acceptance (before any merge)

The lead merges a wave only when every line holds:

- [ ] The report has all §5 headings.
- [ ] Slips, if any, are checked in the diff.
- [ ] The lead re-ran the tests of every changed crate in the wave's worktree: all pass, plus
      `cargo fmt --all --check` and `cargo clippy --all-targets -- -D warnings`.
- [ ] The lead read the wave's captures and its CLI outputs against the plan's verification lines.
- [ ] Numbers against the wave's reference (hashes, throughput) are recorded in the ledger row.
- [ ] Every wave commit has the configured person's author/committer and the current session's correct
      `Co-Authored-By` trailer (checked with the command in §4).
- [ ] Merge into the feature branch (`git merge --no-ff <wave>`): `gameplay-60fps` on Windows,
      `macos` for the macOS port (D-M15); never `main` directly (`AGENTS.md`). Use the same correct
      trailer; the ledger row updated and committed; the completed worktree and merged branch
      removed right after its merge. Delete reviewed captures, raw logs and disposable build output
      instead of archiving entire target trees. Preserve game builds and concise results.
      Checkpoint unfinished edits before removing a paused checkout; retain its unmerged source
      reference. A next wave branches from the merged feature branch, not from an unmerged wave
      branch.
- [ ] Push the feature branch after each merge, once the CI checks pass locally. `main` moves only
      by fast-forward to a pushed `gameplay-60fps` commit whose CI is green, so it is always green.

Any unticked line sends the work back with the exact output and whether the product or the test is at
fault.

**The issue list.** The lead tracks every defect and side finding as one row in the host's ledger
(`05-LEDGER.md`; `14-MACOS-LEDGER.md` for the macOS port), with its
source: owner, seen in a run, or suspected from code. A wave's side findings are added there as rows; they
do not become waves on their own. Waves go to owner issues first, then seen ones; suspected rows wait.

## 8. Agents: reuse, fresh, size

- **Send-backs** for a wave go to that wave's agent while its context is healthy.
- **Fresh** agent for an audit the owner asks for, and for a new wave once an agent's context is large or
  it repeats slips; the brief then carries the conventions it needs. Fresh agents complete ledger rows,
  not open-ended problems.
- **Split** a large wave when one part can be verified and merged alone.
- **Few agents:** one per real sub-project; never split one doc set or one file's change between agents.

## 9. Enforcement

- `AGENTS.md` points here, and every brief's "Read first" names this document.
- The lead returns a brief, report or merge that breaks §§3–5, and records the return in the ledger row.
- Repeated slips of one rule end that agent's reuse.
- The lead's own breaches are logged in the lead's memory when the owner points them out, never in the
  ledger or a plan (owner, 2026-12-01: keep them clean), and the rule that was missed is added here.
