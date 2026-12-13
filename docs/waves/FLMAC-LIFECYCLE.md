# FLMAC-LIFECYCLE — Mac single-process lift

## Plan

`flmac-integration` at `4b362f959e32a6440fdc90a5736bca3d52484cc6`. Wire
the registry stop into the label waits, stop cancelled callbacks before
guest continuation, and distinguish explicit host termination of main from
a guest halt. Preserve prior failures through the backend and worker log.
Check image compatibility before changing the callback contract.

Scope: `crates/build/src` Mac `cli/lift_run/{single_process,backend_run}.rs`,
`services/platform/lift_image/serve.rs`, `lift/runner_macos_c/{transport,entry}.rs`
and focused Mac helpers/tests. Exercise blocked joins, cancellation, halt
and fault precedence, worker completion and final log with CPU fakes.

Docs/14:207–221, sequential 600 s per command, Mac validator throughout:
CLI binary tests, front + CLI, fmt check, workspace Clippy, workspace tests,
release host. Record PIDs and results. No device, window or game work.

## Implementation

* `cli/lift_run/single_process.rs` and `single_process/hooks.rs` use the
  run's own registry for the particle label polls. The existing graphics
  close path stops that registry before dropping queued jobs. Check before
  entering a hook, before nested guest calls and again after the hook,
  including when the inner hook returned false. A stopped wait does not
  write its label. The no-patch case retains normal fallthrough while live.
* `services/platform/lift_image/serve.rs` maps the Mac-only hook answers
  to 0 (original code), 1 (resume) and −1 (stop). Generated
  `lift/runner_macos_c/transport.rs` checks lifecycle on both sides of the
  callback. Cancellation enters `lx_ending` in C: non-main threads stop
  there and main returns halted. The existing translator checks `c->halted`
  before either continuation (`translator/src/emit_hook.rs:41–44`). A
  nested guest halt already present is not overwritten as a host end.
* Generated `entry.rs` distinguishes an explicit host end of main (runner
  return −1) from a genuine halt (1), ordinary return (0) and startup
  boundary success. A reported guest thread halt takes precedence over
  host end. An initializer halt prevents entering another initializer or
  main. `DONE` retains the guest CPU state; it is not the backend verdict.
* `single_process.rs` snapshots the registry stop **before** unconditional
  teardown and preserves the signed result and first fault, including an
  invalid import index. `cli/lift_run/backend_run.rs` gives a recorded
  failure precedence even over 0 or −1. Only lifecycle v2 plus an observed
  stop can accept −1. Exit 1 remains an error even while closing. The
  ordinary boundary/report checks still apply. No change to shared Windows
  hooks, CLI worker, Mac front, or process exit policy.

## Compatibility and rebuild

The C table layout and function signatures stay unchanged, but a legacy
`lx_hook` treats **every** nonzero result as resume. The new generated
runner exports `lx_runner_lifecycle_v2`. Before prepare, the Mac loader
helper `services/platform/lift_image/lifecycle.rs` takes a temporary
`RTLD_NOLOAD` reference, checks entry identity and symbol presence, then
balances the extra reference. No entry invocation for detection. A runner
exporting `lx_hook` without the marker is refused by path with a rebuild
instruction. Import-only images without either symbol retain legacy behavior;
they get neither the new hook nor a clean −1 interpretation.

**Rebuild and relink First Light's Mac lift image with this runner and
refresh the manifest hash before use.** A host-only replacement or disabling
frames ahead cannot upgrade an old hook runner. Existing translated hook
sites already test the halt flag. The release gate built the host only.
No game image was produced or run.

## CPU evidence

All calls sequential in the granted worktree, 600 s each, with
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`, other PSXRS/VK opt-ins and
external target directory unset. Cargo PIDs below all verified gone.

| Final gate | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p cli --bin psxrs-build` | 76755 | 2.47/3.56/5.88 | 0, 157 passed |
| `cargo test --locked -p front -p cli` | 76999 | 2.70/3.58/5.86 | 0, 241 passed, 26 summaries |
| `cargo fmt --all --check` | 77576 | 4.40/3.72/5.57 | 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 77579 | 4.31/3.75/5.54 | 0 |
| `cargo test --workspace --locked` | 77596 | 3.95/3.69/5.50 | 0, 9079 passed, 0 failed, 41 ignored, 630 summaries |
| `cargo build --release --locked -p cli --bin psxrs-build` | 80077 | 7.73/6.32/6.38 | 0, 3.99 s |

Release host SHA-256
`477151affe23739e9fdb3ada780e028fb557c7b24d1c9df725892214b67a0980`.
Cargo still reports the existing unused `runtime` dependency in
`crates/translator/Cargo.toml:9` during workspace Clippy and tests.

Earlier iterations under the same bounds:

* 75850 CLI binary exit 101 (154 passed, one fixture compile failure:
  missing `lx_load` and entry placeholder substitution). Corrected harness;
  76058 same command with `runner_macos_c::entry::lifecycle_tests` filter
  exit 0, one passed. 76121 CLI binary exit 0, 157 passed.
* 76339 front + CLI exit 101, 182 passed before `lift_fault` failed.
  An initial null-host capability probe was unsafe for import-only guests:
  `waiting_main` called through the null host and had no normal exit code.
  Removed that probe entirely, added symbol-only detection and trap fixtures.
  The original `lift_fault` now passes unmodified.
* 77356 fmt exit 1 (wrapping and import order), 77373 fmt exit 0 after
  corrections. 77377 Clippy exit 101 (two unwraps in a test helper);
  moved fallible slice handling to `Option`, then final fmt/Clippy above.

Seven added CPU regressions, not present on the original tree:

1. Real `Frames` and graphics close without a device, synthetic guest memory:
   observe repeated polls of a permanent zero below target 5, close, require
   cancellation and join the worker within the test's bounded receive path.
2. Stop during either Boolean answer yields cancellation; subsequent work
   is skipped and the disabled patch still distinguishes a stop.
3. Actual Rust C callback maps false/true/cancel to 0/1/−1.
4. Three tiny Apple clang dylibs with trapping run entries verify legacy
   rejection, v2 acceptance and import-only compatibility without invocation.
5. Apple clang compiles the actual hook, main entry, reporting and ending
   code around fake dispatch. Eight cases cover cancellation, host import
   end, resume, fallback, boundary, independent main halt during shutdown,
   nested halt and prior worker halt. No guest continuation on cancellation.
6. Backend checks ordinary return, explicit stop with/without lifecycle,
   independent halt and startup failure.
7. Prior fault text wins for −1, 0 and 1.

The existing CLI tests also passed: `run_close` requires a live runtime to
keep close pending after detach, then joins it; `finish_log` preserves the
opening and appends the terminal success/error, retaining the guest error
on write failure. `lift_fault` runs the actual CLI with a synthetic Mac
guest and requires process exit 1 and the exact earlier thread-2 import
error, not main's released wait. All five FLMAC-CLOSE tests passed.
These are complementary CPU checks, not a windowed end-to-end quit.

## Limits

The fix covers hook cancellation and runner termination, not an arbitrary
guest loop without hooks/imports, a blocked driver call, or A2's capture
stall. A real rebuilt image's close order, final lift log and process exit
remain unverified. No GPU, dump or game grant used.

## Lifecycle v2 build and smoke — 2026-12-12

Follow-up grant docs/14:207–221 at `faa960b31b3f100539433702e9c6f70db2d2ef51`.
`target/FirstLight` did not exist; `target` resolved inside this worktree.
316 GiB available. No prior package reused or replaced. Sequential commands:

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLight -o FirstLight --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-smoke \
  --seconds 120 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lifecycle-v2
```

Build PID 80139, 1800 s limit, load 2.35/4.65/5.69, exit 0 in 376.818 s.
117/117 objects compiled (zero cache hits), 46,786 functions, 2,665,208
instructions, five frames-ahead hooks. Manifest confirms lift CUSA00575,
the source above and `/Users/chris/games/inFAMOUS-First-Light/CUSA00575-patch`.
Build output, manifest and independently hashed 315,915,680-byte image agree.
`nm -gU` and `xcrun dyld_info -exports` both showed `_lx_hook`,
`_lx_runner_run` and **`_lx_runner_lifecycle_v2`**. Mach-O segment mapping
of the latter's address `0x125d6a20` to `__TEXT` file offset `0x125d6a20`
gave little-endian integer **2**. SHA-256 before and after smoke:

* Host `477151affe23739e9fdb3ada780e028fb557c7b24d1c9df725892214b67a0980`
* Image `6c67e49c7d3e9f6488754bf64db8b21b552991f5c38b37975ffa64661dccfc51`
* Manifest `32b39fd7ed9d15a77cc7a3142363e084fe762527a0e57aa0efb90342ed2ac08f`

### One launch: player 0, harness 1

Preflight verified image hash, ten steps, Vulkan opt-in, no inherited
PSXRS/VK overrides, GPU lock or competing player. Harness 80501, player
80502 (PPID/path verified), event-driven safety and exit observer 80531.
120 s + 60 s cleanup. Load 7.31/7.83/6.98, harness samples 22–25%;
Spotlight indexing, screen sharing, WindowServer and Windows App active.
Run `build/play/20261212-223356-flmac-lifecycle-v2`. Apple M2 Ultra,
patched MoltenVK `1.4.2 psxrs`, 1234×658 IMMEDIATE swapchain. Empty
pipeline cache, zero boot modules or queued pipelines. `player.out.txt:371–372`
confirms two frames in flight and third slots ready (56.2 MB).

64.7 s, 10/10 steps, 1631 frames, five distinct 1920×1080 in-process PNGs.
`game/run.log:68–69,111–124,166–167,209–210,252–253` records the requests
and publication. Sheet 1 shows 001 Sucker Punch logo, 002 dim title fade,
003–005 First Light title and Cross prompt. No gameplay inference.

Capture 002 at front 24.53 returned `no retained game frame` at 27.53.
Status stayed responsive: frame 454 through spawn +31.64 s, 455 at
+32.14 s. The 12,837.275 ms flip ended at +32.135 s. Eight wave creations
(1298.1 ms summed) and 282 translations (149.4 ms) were logged during
the interval; these do not explain its full length. Harness recovery
requested 002 again only after progress, front 32.06, published at 32.51
(`capture_retry` taken after 5.1 s more). No relaunch or manual retry.

### Quit, worker and detach order

* `game/run.log:255–256`: `ctl: quit` at front 64.34, `quit: control socket`
  at 64.35. `result.json`: `quit (quitting), exit code 0`, no cleanup errors.
* `player.out.txt:1153–1155`: `DONE 1 0 0 0 0 0 7fff000000000163 140a690a0 3`,
  then boundary and `metrics backend=lift status=0 calls=4178259`.
  `game/lift-run.log:1–3` retained identity and silent-audio lines and
  appended **`The run ended without a stop.`** The guest halt bit did not
  become a spurious backend failure. The raw runner return was not logged.
* `player.out.txt:1160–1162`: at Unix 1797132901.399, presentation stop
  then `presentation detached: swapchain retired, surface destroyed`;
  6,849,921 cache bytes saved. `game/run.log:257–258` records front readiness
  then shell closed, both at 64.39. The worker log was observed before
  detach; `RunHost::close_ready` requires detach and runtime join before
  the front readiness line. There is no separate join timestamp.
* Observer Unix times (receipt, not instrumented durations): worker line
  1797132901.381, front readiness .421, shell closed .424, player exit
  .481, harness exit 1797132905.443. All four PIDs verified gone; no lock.
  No observed hang, device loss, reset, freeze or forced termination.

**Issues:** harness failed solely on final-log runtime faults: 13 MoltenVK
primitive-restart `VK_ERROR_FEATURE_NOT_PRESENT` warnings plus the recovered
002 no-frame error. Zero skipped draws. `report.md:73–74` also reports
G40 false: `scripts/play_close.py:13,39–43` requires the Windows
`DestroyWindow returned` marker. Mac ordering above is direct evidence,
not an automated G40 pass. This verifies v2 startup and host-requested
close, not cancellation during a known blocked particle join or A2's stall.

## `flmac-lifecycle-ramp` — 2026-12-12, `daa56692`, M2 Ultra lift

**Partial run; monitor stopped too early.** One launch, no rebuild or
relaunch. I sent socket quit at front 172.50 s on a no-flip/no-creation-log
heuristic. Status was responsive and the harness was waiting for frame
progress. The saved graphics keys below show ongoing worker progress that
the monitor missed. The stop cut short the allowed recovery for 007; it
does **not** establish a hang. No camera or active gameplay claim.

Docs/14:207–220, 720 s + 60 s cleanup:

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLight/FirstLight_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-lifecycle-ramp \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1
```

`build/play/20261212-223838-flmac-lifecycle-ramp`. Preflight: no GPU lock,
competing player or inherited PSXRS/VK settings. Same CUSA00575 + patch,
136 steps, exported v2 marker and same full host/image/manifest SHA-256 as
the smoke, rehashed unchanged afterward. Patched MoltenVK `1.4.2 psxrs`;
loaded smoke's 6,849,921 cache bytes in 15 ms, 562 modules read, 151 draw
and 29 wave pipelines queued in 110 ms. `player.out.txt:372–373`: two
frames in flight, third slots ready (56.2 MB), copy mode 0. Harness 81013,
player 81014 (PPID and path verified), safety monitor 81025. Load at launch
3.13/4.75/5.80, samples 12–22%, screen sharing, WindowServer, OpenCode and
Windows App active.

### Progress, recovery and close

* 16/136 steps, six 1920×1080 in-process PNGs. Sheet 1: 001 title, 002
  mountain loading scene, 003–005 seated character and cinematic close-up;
  006 is black (all RGB scanline data zero). Guest pad logs show Cross,
  Options and Circle; every logged stick sample is neutral. The view changed
  in the cinematic. No directed camera, booth, burst or street cut reached.
* 006 first returned no retained frame after 3 s. Guest flip 3496→3497
  confirmed at spawn +133.84 s before harness recovery; 006 published at
  front 134.26 (`game/run.log:559–569`), 3.7 s extra. No substitute capture.
* 007 requested front 164.49, no retained frame at 167.49. No later flip.
  Last successful status spawn +172.14: still 3758 flips, 7526 GNM submits.
  Monitor triggered after >15 s without a metrics frame change and >12 s
  without an `in the frame:` line. The last module timestamp was +160.316.
  This was before the harness's 60 s advance deadline. No retry of 007.
  In future allow the harness its bounded progress check while status
  answers; use live worker completions as additional liveness evidence,
  never as permission to retry a capture without an actual frame advance.
* Monitor received `quitting` (`game/run.log:701–702`, front 172.50).
  `player.out.txt:3058–3060`: `DONE 1 0 0 0 0 0 14018de50 140480f97 4`,
  then boundary and `metrics backend=lift status=0 calls=8569840`.
  `game/lift-run.log:3`: `The run ended without a stop.` This validates
  clean worker classification, not the exact hook at which main stopped.
  Lines 3110–3112: presentation stop then swapchain retired/surface
  destroyed at Unix 1797133299.029, 30,267,636 cache bytes saved. Front
  readiness 180.74, shell closed 180.75, ~8.24 s after quit dispatch.
  Saved cache wrapper length and SHA-256 check passed.
* **Player 0, harness 1**, 181.1 s. Harness status timeout followed the
  monitor quit. Three cleanup releases and the harness's separate cleanup
  quit went unanswered during closing; five broken pipes at 180.77.
  `result.json` also counts 14 primitive-restart warnings and both
  no-frame errors. Nine separate MoltenVK `VK_INCOMPLETE` pipeline-cache
  write messages. No logged device loss, reset, guest failure or observed
  display freeze. Player gone before harness exit; all three PIDs gone,
  lock absent afterward.

### Pipeline hitches, not gameplay scores

Time since spawn = CSV end seconds + 1.326725. Join `in the frame:` wave
**completion** timestamps by `(previous end, end]`, with millisecond stamp
precision. `pipelines` counts graphics and wave creates, including worker
builds (`frame_parts.rs`, `phases.rs`, both banks). `pipelines_ms` is draw
pipeline lookup including waits for workers (`render/objects.rs:79–86`,
`single_flight.rs:161–188`), **not** dispatch creation time. Counters are
sampled at flips, not causal draw ownership. Do not add overlapping timers.

| CSV flip | End s | Interval ms | Pipelines | Draw pipeline ms | Wave creates / dispatch ms |
|---|---:|---:|---:|---:|---:|
| 948 | 32.094 | 2092.5 | 24 | 1882.6 | 0 / 0 |
| 1953 | 64.23 | 904.6 | 8 | 0.01 | 8 / 812.5 |
| 3497 | 133.823 | 18162.2 | 203 | 16696.8 | 2 / 114.4 |
| 3571 | 141.31 | 531.5 | 6 | 2.18 | 6 / 437.3 |
| 3758 | 156.400 | 6449.7 | 67 | 5845.5 | 1 / 60.5 |

* 3757 completed intervals, 155.035 s, median/p95/p99 32.01/44.88/63.76 ms.
  3722 missed 16.67 ms. 25 rows with creates consumed 31.950 s, 15 over
  100 ms and 13 over 250 ms. Of 3732 without creates, 14 exceeded 100 ms,
  three exceeded 250 ms. All three >1 s rows had creates: 26.704 s wall,
  24.425 s draw pipeline time (~91.5% of wall), only 174.9 ms logged wave
  creation. All 39 wave dispatch builds summed to 2982.2 ms in 14 rows.
  The progress bucket containing 3497 shows 556.5 ms busy, 21,055.5 idle,
  15,315.1 idle before full. The last bucket shows 3420.5/9113.5/7395.3 ms.
  Gaps label the next submission, not the cause.
* Completed whole intervals from 134.45–149.95 s: 255 at 16.90 FPS,
  median/p95/p99 45.91/124.94/433.18 ms. The following 6449.7 ms flip and
  the final unfinished interval are separate. These are loading/cinematic
  observations. No FPS comparison against earlier dock gameplay is valid.
* `player.out.txt:3107–3109`: 851 total = 783 graphics builds on workers,
  zero at draw, 29 boot wave builds and 39 dispatch builds. CSV first row
  (no interval) 164, subsequent rows 363, leaving **324 outside the final
  flip**. Read-only inspection of `cache/modules-dbacdfa94084e0d6/4-*.bin`
  confirms all 783 graphics records by payload checksum and order-zero
  key digest. `pipeline_bank.rs:136–142` stamps new keys after worker build,
  before store write. 151 predate launch; 632 new. 223 timestamps fall
  between the last flip and quit (+156.536 to +172.479, largest separation
  314 ms), another 101 after quit through +180.573. These are not a further
  324 wave builds. No final flip measures the waits for them.

### Next implementation proposal: dynamic graphics stencil reference

Target first-use graphics hitches. From those 783 verified kind-4 keys,
ignore the 64-bit order, parse `pipeline_codec_key.rs` and `put_face`, and
normalize **only** both reference words (`key_parts.rs:122–133`). 709
distinct keys remain (641 singletons, 62 pairs, six triples). New keys
alone fall 632→558 (74 fewer, 11.7%); 14 redundant arrivals in flip 3497,
10 in 3758 and 38 between last flip and quit, counting against all earlier
keys. Normalizing viewport alone saves only four among the 632. Counts are
an opportunity bound for these variants, not measured milliseconds saved.

Proposed separate default-off Mac MoltenVK experiment under
`crates/gpu/src/services/platform/render/`:

1. `pipeline_key.rs`, `key_parts.rs`, `pipeline_bank.rs`: use one immutable
   bank policy for ask, actual take and preload. Canonicalize reference only
   when the pipeline will use `vk::DynamicState::STENCIL_REFERENCE`. Keep
   masks, operations, comparison, formats, feedback and all shader inputs.
   Preserve original draw values. In `pipeline_codec_key.rs`/bank persistence
   retain exact keys for static-mode boots; never let a canonical placeholder
   stand for an observed static reference. Deduplicate normalized preload.
2. `pipeline.rs`, `record_draw.rs`, `pass_bound.rs`: emit dynamic state and
   `cmd_set_stencil_reference` from each original request before drawing,
   both faces together when equal, separately otherwise. Rebind on first
   draw, pass or pipeline change and any reference change. Keep static paths
   for other policies. Add CPU key, codec, bind-transition and worker
   dedup tests under `render/tests/`, then separately granted stencil
   readback parity and matched cache-class comparisons.
3. Measure actual worker builds, `take` wait vs lookup, worst completed
   flips, gaps and steady-state draw overhead. Reject on image/stencil
   mismatch, missed state, worse tails or no repeated improvement. This
   targets a demonstrated source of hitches, not a claim of sustained
   60 FPS. No further run or implementation under this grant.
