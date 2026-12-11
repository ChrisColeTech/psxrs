# 19 — macOS session handoff, 2026-12-10

> Historical wrap, superseded by `20-MACOS-HANDOFF.md`. The CPU-FP image
> rebuild this file says to finish has finished. Current frame numbers, the
> uncommitted lane-defer host, the graphics findings and the remaining fixes
> are in docs/20. The sections below describe the 2026-12-10 wrap, not the
> next edit.

## 1. Stop state and identity

**Lead integration and cleanup update:** R18 work through `57ddc496` is merged into
`macos` at `73bd6973`. Resume in `/Users/chris/Projects/psxrs`, not the old wave
worktree. The lead independently passed all 5694 workspace tests (30 ignored),
formatting, both workspace clippy targets, and target-part/alias fixtures on both
Vulkan drivers, reviewed the source and the final pier capture. This accepts the
implementation into the feature branch; CPU-FP live verification and the gameplay
goal remain open. No new game run or rebuild was started during cleanup.

The completed stencil/baseline/draw worktrees are removed. The old `r1` checkout
is removed without merging its unproven changes: branch `r1` remains at `ee1cc529`,
its game builds and lift cache are under `games/r1-unmerged/`, and its unaccepted
evidence is under `build/r1-unmerged/`. Main is untouched.

The original wrap snapshot below is historical; the integration update above wins.

Owner requested **session wrap**, not more roadmap execution. Cleanup snapshot:
2026-12-10 20:06 -0500 (America/New_York). No further agents, new runs or
experiments were started after that instruction.

- Original branch: `r18-fl-draw-path` (now merged; resume on `macos`).
- Docs18/audit base: `c7ad59a1531ec9a684246cf33c0768a486be556a`
- Current branch implementation base: `83993a8298e9903f57976ff80b78aac3c109f920`
- Implementation HEAD before this wrap report:
  `5ca52ef4cba6913f060fa1d46f0127379fcc50ff`
- Original handoff commit: `57ddc496`; later lead edits record integration.
- Configured identity: `ChrisColeTech <chris@chriscole.tech>`. No invented attribution.
- At agent wrap the branch was unmerged; lead subsequently accepted it at `73bd6973`.
- Docs19 numbering was checked and unused before creation.

**First Light only until complete:** controllable progression at about 60 fps with
correct graphics/textures remains the objective. Second Son is deferred.

## 2. Owner decisions that carry forward

Standing authority covers related source fixes, bounded builds/tests/runs/profiling.
Do not recreate routine scope/run approval bottlenecks next session. No further
agents. Keep heavy agent workloads sequential, one agent-owned GPU/window run at
a time. The owner's game may coexist on the Mac; do not ask them to close it or
wait for a quiet machine. Record concurrent load for measurements.

Use normal game output paths; external dumps are read-only. Never kill by name,
take screen copies, copy GPL implementation code, silently stub behavior, or retry
device loss automatically. In-process/socket captures verify rendering; socket
quit and PID checks close players. A quiet scripted route is not delivery of a
normal interactive demo, physical-pad proof or audible-audio verification.

Game builds, partial lift cache, the release host and CPU-FP comparison artifacts
are preserved in the main checkout. Reviewed run captures/raw logs and disposable
Cargo outputs were cleaned after acceptance; concise results remain in wave docs.
Nothing lands directly on main.

## 3. Checkpoints since docs18

The table records verification/integration status at agent wrap. All listed R18
commits are now merged at `73bd6973`; the stated unproven behavior remains unproven.

| Commits | Work and verified status | Integration / remaining |
|---|---|---|
| `c105afa5`, `1a3a6ddf` | R18-STENCIL: actual lane stencil aliases resolve through the depth target. Both ICDs pass; old resolver read guest 17 instead of device stencil 59. | Lead accepted/merged in `b6ab997f`; not proof of complete graphics. |
| `f242d817` | Owner-game coexistence and stencil verification recorded. | In inherited merged history. |
| `3d9e42e6`, `15ba669d` | Capture retry after frame progress within original deadline; First Light baseline 49 steps and captures. | Lead accepted/merged in `83993a82`; `72a13a9f` records allocation. First profiler attempt failed finalization/export. |
| `ac755899`, `7821b807` | Lazy dirty texture patches compare before materializing a full copy. Regression tests and live route passed execution. About 9.9 GB comparisons versus 83 MB materializations in an observed block. | Local; separate-run loads mismatched, no causal FPS gain. Successful replacement trace retained. |
| `87ef4f2b` | Watch-aware compute texel reuse. Focused tests; full-check live run had 17,172 checked reuses, zero disagreements. | Local; separate full-check/skip runs had invalid load comparison. |
| `e41718b3` | Copied-buffer aliases refuse the lane binding before execution, using existing wave fallback. Copied/direct and copied/copied lost-write fixtures pass both ICDs. | Local; no such fallback occurred on the tested live route, so no visual/speed claim. |
| `ba4c8d5c`, `60498478` | Ten-second within-run compute check/skip diagnostic and result. Same stationary scene/process: checking 163.633 ms median, skipping 159.985 ms; 8,071 checked reuses, 7,821 skips, zero disagreements. | Local; modest benefit against full checking, not proof of the same gain against an older build. |
| `980f14d0` | Compute normalized sampling now respects a logical target rectangle. Original fixture read blue at physical x=6 instead of red at logical x=3. | Local; this checkpoint alone stops the title on a sampled/storage alias. Superseded by fixes below. |
| `48897df2` | Matching sampled/storage extents share one cropped image, with ordered writeback preserving padding. | Local; passed fixtures, but live title exposed multi-level/layer refusal. |
| `74ae12db`, `656133a5` | Full mip/layer transfer structure and correct storage-view layer range; five target-part plus three stencil tests per ICD. Final live route completes 49/49. | Local; corrected rendering paths, not proof of the visible defects' cause or a speedup. |
| `34014501` | Opt-in synchronization call-site tracing, nested-lock findings. No synchronization behavior change. | Local; inherited mutex failures remain; see §6. |
| `5ca52ef4` | Arm64 packed float32 arithmetic for normal finite nonzero inputs; special inputs retain scalar path, rounding/flags/FTZ preserved in tests. | Local, CPU-tested and microbenchmarked; **game image rebuild interrupted, never live-tested**. |

Detailed reports: `docs/waves/R18-STENCIL.md`, `R18-FL-DRAW-PATH.md`,
`R18-FL-COMPUTE-TEXELS.md`, `R18-FL-LANE-ALIASES.md`,
`R18-FL-TARGET-EXTENTS.md`, `R18-FL-MUTEX.md`, `R18-FL-CPU-FP.md`.
Docs18 remains the roadmap; this handoff updates execution state, not completion.

## 4. Latest actual First Light state — before CPU-FP candidate

Latest complete route: `build/play/20261210-192941-r18-fl-target-subresources`.
Backend **lift/arm64**, MoltenVK, CUSA00575 plus patch, unchanged old CPU image.
494.8 s, **49/49 scripted steps**, no step error, clean socket quit and player exit 0.
Harness verdict is **failed** because of inherited mutex-unlock refusals.
Five-minute-plus progress and step completion do not prove unrestricted traversal.

Observed in in-process captures: intro, pier dialogue, controllable flashlight
tutorial, subsequent scripted camera/pad/key movements near the boat.
Stationary pier, whole frames in 320–400 s:
**164.992/174.380 ms median/p95, 6.057 fps**, 484 frames, CPU load 14–17% (mean 15.4%).
Capture-excluded: 454 frames, 164.987/174.380 ms. These are that run's numbers,
not current CPU-FP candidate performance, and not a matched A/B speed claim.

Pink-white hair and washed-out/ghosted scenery remain visible. No resolution of
white outlines or green patches is established by non-frame-aligned captures.
Correct textures, lighting, full progression, 60 fps and audible audio are unproven.
Audio underruns remain open. No physical controller was newly verified here.
Only the existing `a8b68717` f64 lane refusal appeared; it used the wave fallback.

Target-part traffic: 22,234 temporary logical images and 249,525,436,416 cumulative
allocated bytes over this run, **not resident memory**. Correctness comes first;
reuse/allocation cost is a potential later optimization, not a measured win.
Historical trace GPU union 40.607 ms/frame is from an earlier host/run, not this run.

## 5. Compiler/image compatibility and interrupted rebuild

Release host was rebuilt from `5ca52ef4`:
`target/release/psxrs-build`, SHA-256
`3cffb1d96c2ddf2f32e84e1108ce1a6df97731ed01cfc515baf78c8ac5467cf8`.

Normal game location: `games/FirstLight/FirstLight_data/`.
Existing `lift-image.dylib` still has SHA-256
`0d0ea6f656c4f568c517b0bcae7d063d9ba892194ff0cce234a35b1a73dce4a2`.
The retained `build/r18-fl-cpu-fp/baseline-lift-image.dylib` has the same hash.
No CPU ABI/layout change was made; the old image remains the old implementation,
not an executable verification of the new translator. Generated sources/header and
some objects have been refreshed during the interrupted build; **finish a proper
build before candidate validation**. Do not assume the manifest proves completion.

Rebuild command used the normal First Light location with `--jobs 8`, 7200 s bound.
On owner wrap it was still compiling: last log progress **92/116**, no successful
final link/result. SIGTERM to owned group 15155 ended it with -15. Partial generated
sources and cached objects remain reusable. No candidate gameplay run happened.
Second Son's earlier partial build was stopped (owned group 23636); preserved under
`games/SecondSon`, never run during this work, and still deferred.

**CPU FP ~3× microbenchmark is NOT game-speed proof.** Ten million packed calls:
baseline 141.5–142.8 ms, candidate 41.5–44.5 ms, same results/flags. Real hot chunk
text grew 1,364 bytes (~0.05%). Forced inlining was separately tried, showed no
benefit/slight regression, and was reverted before the packed candidate.

## 6. Mutex finding and remaining uncertainty

Watched object `0x848005380`, handle `0x141f60d50`, initialized with null attributes
as default error-checking kind 1. Thread 18:
`0x1402fe17e` lock succeeds; `0x1402fe189` condition wait returns with mutex held;
`0x1402fc049` relock gives EDEADLK; `0x1402fc078` unlock succeeds;
`0x1402fe21b` second unlock gives EPERM.

Generated `chunk_00025.c` shows the outer wait calling `f_1402fc010`, whose own
lock/unlock pair names the same handle; return codes are not checked. The inspected
reference likewise defaults to error-checking and refuses non-owner unlock.
This is not evidence of a lost host owner. Original instruction/console equivalence
and progression impact remain unproven. No errors were suppressed and no invented
recursive/success semantics were added. `PSXRS_DIAG_SYNC_THREAD=18` and
`PSXRS_DIAG_MUTEX=0x848005380` enable retained diagnostics when needed.

## 7. Verification coverage and driver differences

- Lazy patch: 11 focused tests; workspace 5677/0. Compute reuse: six focused tests,
  workspace 5683/0. Copied-alias checkpoint: workspace 5688/0 plus both ICDs.
- Final target subresources: workspace **5694/0, 30 ignored**, both workspace
  clippy targets (`arm64` host and `x86_64-pc-windows-msvc`), style/fmt.
  Each ICD passed five color/depth/shared-write/mip/array target tests and three
  lane stencil tests. No differing fixture results or device losses.
- CPU-FP: translator tests, arm64 flags and scalar-vs-packed 128/256-bit fixtures;
  **62,208 baseline-header output/MXCSR comparisons identical**. This comparison
  preserves the prior emulator semantics; it is not a console measurement.
- CPU-FP workspace run: 5693 passed, one style failure, 30 ignored; the sole failure
  was 202 wrapped lines in `c_simd.rs`. Comment condensed, style rerun passed.
  Thus 5694 tests passed across the gate plus focused rerun; no unresolved failure.
  Both workspace clippy targets and fmt passed. No blanket test rerun after
  report-only edits. No new launcher/native-backend acceptance run.
- GPU opt-in remained unset for CPU workspace gates; 30 ignored tests were not
  represented as exercised. Windows clippy is compilation/lint, not Windows runtime.
- Live title runs here used MoltenVK only. KosmicKrisp passed focused fixtures;
  its previously recorded large wave-compute compiler limitation remains an inherited
  issue, not retested/resolved by this work. CPU-FP has no live driver coverage yet.

## 8. Preserved evidence

**After lead cleanup:** paths below are under `/Users/chris/Projects/psxrs`.
Retained: `build/r18-fl-cpu-fp/` (unfinished live comparison), the route supervisor
and `within-run-ab.json` under `build/r18-fl-compute-texels/`,
`build/r18-fl-draw-path/same-frame-analysis.json`,
`build/r18-fl-target-extents/pier-analysis.json`, and `build/device_run.py`.
The former `build/play/` captures/raw logs, full traces and disposable completed-wave
outputs listed below were reviewed and removed; this list is their historical index.
Game builds moved to main `games/`, reusable lift objects to `target/psxrs-lift-cache/`,
and the verified release host to `target/release/psxrs-build`. Host/image SHA-256
values in §5 were rechecked after the move and are unchanged.

- `build/play/`: complete reports, result JSON, frame CSVs, logs and in-process captures.
  Important runs: `20261210-171456-r18-fl-draw-base`,
  `20261210-174045-r18-fl-draw-fixed`, `20261210-175840-r18-fl-texels-check`,
  `20261210-180737-r18-fl-texels-fast`, `20261210-182914-r18-fl-texels-ab`,
  latest complete subresource route in §4.
- `build/r18-fl-draw-path/`: successful Metal+Time Profiler trace, XML exports,
  `same-frame-analysis.json`, load histories and byte comparisons.
- `build/r18-fl-compute-texels/`: `within-run-ab.json`, reusable `supervise.py`.
- `build/r18-fl-target-extents/`: both-driver positive/negative fixtures, gates,
  live refusal diagnostics and `pier-analysis.json`.
- `build/r18-fl-mutex/` and play runs `20261210-193918-r18-fl-mutex-trace`,
  `20261210-194257-r18-fl-sync-sites`: bounded trace evidence.
- `build/r18-fl-cpu-fp/`: baseline image/header, exact case outputs, benchmark
  source/results, hot-chunk assembly/object, gate logs, interrupted rebuild logs,
  `wrap-owned-before.json` and `wrap-cleanup.json`.
- `build/device_run.py`: bounded fixture runner. These build scripts/artifacts are
  intentionally untracked local evidence; preserve them with this worktree.

## 9. Minimal next-session resume

Read this handoff, AGENTS.md, docs/00 and the CPU-FP wave before work. Check ownership
and load, then complete the interrupted build; **do not launch the old image and
attribute its numbers to the candidate**.

```sh
cd /Users/chris/Projects/psxrs
git status --short --branch
PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3 - <<'PY'
import os, signal, subprocess
command = ["target/release/psxrs-build", "build",
           "/Users/chris/games/inFAMOUS-First-Light/CUSA00575",
           "--outdir", "games/FirstLight", "-o", "FirstLight",
           "--jobs", "8", "--machine"]
with open("build/r18-fl-cpu-fp/resume-build.log", "w") as log:
    p = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT)
    print("owned build PID", p.pid, flush=True)
    try:
        code = p.wait(timeout=7200)
    except subprocess.TimeoutExpired:
        group = os.getpgid(p.pid) == p.pid
        if group: os.killpg(p.pid, signal.SIGTERM)
        else: p.terminate()
        try: p.wait(timeout=10)
        except subprocess.TimeoutExpired:
            if group: os.killpg(p.pid, signal.SIGKILL)
            else: p.kill()
            p.wait()
        raise SystemExit("build timed out; verify owned descendants exited")
    raise SystemExit(code)
PY
```

The wrapper bounds the build to 7200 s and lets the CLI establish its own process
group (do not use `setsid`). Verify owned descendants after a timeout. Host rebuild
is unnecessary unless source/compiler identity has changed. Require successful
`@result`, inspect manifest/patch identity, and record the new image hash.

Only after success, the existing bounded route command is:

```sh
PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 \
  build/r18-fl-compute-texels/supervise.py r18-fl-cpu-packed \
  --root build/r18-fl-cpu-fp
```

It selects MoltenVK, logs concurrent load/owned PIDs, watches psxrs device faults,
stops on named GPU-submit refusals, has a 780 s outer limit and closes by socket.
It is scripted quiet verification, not an interactive demo. Inspect captures and
metrics, record unrelated faults honestly, then arrange a meaningful baseline/
candidate comparison if loads/scenes permit. Never infer a game gain from the probe.

Priorities: (1) finish/revalidate CPU image; (2) live correctness and matched
performance evidence; (3) profile remaining CPU/GPU costs, keeping the synthetic
texture correctness fixes; (4) isolate white outlines/hair/green/washed-out faults
with actual pass evidence; (5) progression, audio and mutex/original-instruction
verification. Do not divert to Second Son or weaken harness gates.

## 10. Safety/tool slips and final cleanup

The first profiler finalization failed; only its successful replacement supports
timing claims. Separate-run load mismatches were rejected as speed evidence.
Initial extent fixtures exceeded available user SGPR words; corrected before
claiming reproduction. Mip fixture address carried tiled swizzle bits; aligned it.
Two live extent candidates deliberately refused unsupported aliases/subresources;
fixed and then completed the final route. These were named refusals, not device loss.
An initial ad-hoc Python runner had a syntax error and launched nothing. `rg` was
not on this shell's PATH despite repository guidance; dedicated grep was used.
Compiler helper parsing required the existing attribute macro; style failures were
fixed and rechecked. No script rewrote repository source files.

First CPU-FP build wrapper used a new session: the CLI's `setpgid` failed EPERM,
PID 15138 exited before compilation. Corrected wrapper let the CLI own its group.
On wrap: SIGTERM group **15155**; wrapper **15153**, build **15155**, and compiler
descendants **16070,16071,16102,16103,16120,16121,16136,16137,16177,16178,
16187,16188,16195,16196,16205,16206** all exited. No SIGKILL needed.

All prior supervised runs already recorded no remaining owned processes. Latest
full route harness/player 99621/99625 and diagnostic harness/player 3400/3404
were gone; their watchers were terminated and waited by supervisors. The final
process scan found **zero owned build/group members and zero matching owned
players, profilers, watchers or supervisors**. No owner process was signaled.
Partial games and acceptance evidence remain. No active allocation carries over.
