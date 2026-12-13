# FLMAC-CLOCK-STOP

## Plan

`flmac-clock-stop` from `7acd22ef`, docs/14 CPU-only grant. The history
verification sampled guest clock reads after successful worker detach.
Prove the missing cooperative stop with a bounded generated-code fixture.
Use the existing lifecycle ending semantics, avoid a host call on each
read, keep timing and fault classification intact, and establish the
host/image compatibility and rebuild contract. Report the outstanding
Mac close stage at the existing deadline.

Expected scope: translator `c_header.rs` Mac linked guard, Mac lift
toolchain and runner, single-process/image bridge as needed, front Mac
close path and focused tests. Verify main and worker behavior, independent
guest halt, clock/pause polling and timeout attribution. Run the six
sequential CPU gates with the Mac validator, 600 s each. Record PIDs,
results and separate proposed verification here. No game or device.

## Diagnosis

In `FLMAC-HISTORY.md` the presentation worker logged detach and save
before the front timed out. The delayed-close sample still showed
`lift-run` inside `lx_tsc`. This is evidence of runtime activity after
detach, not proof of what condition the guest awaited. The existing
translator (`lower_misc.rs:54–60`) emits `if(lx_cancel_poll(c))return;`
before RDTSC, RDTSCP and PAUSE. The old Mac header compiled those checks
to zero. V2's import and title-hook stop paths cannot release a thread
which loops without crossing either.

The CPU fixture first ran against that old header and close callback.
PID 91969: finite and independent halt controls passed, then the RDTSC
main did not return after close; the parent rescued its own isolated
child at five seconds (signal 9). This is the pre-fix failure, distinct
from the two earlier synthetic fixture setup errors below.

## Correction

* `crates/build/src/lift/toolchain.rs` adds `-DLX_MAC_CLOCK_STOP` to
  the Mac arm64 lift flags. The `__APPLE__` + linked + feature branch
  of `crates/translator/src/c_header.rs` uses one inline acquire load
  of the image's hidden `lifecycle_fault` at each existing safe point.
  False does not call out. The Windows declaration remains first and
  unchanged. Nonlinked headers still need no runner symbol.
* `runner_macos_c.rs` and `runner_macos_c/transport.rs` share that
  image-local word with the chunks. Optional export `lx_request_stop_v2`
  release-stores one; it neither accesses another thread's `Cpu` nor
  marks main as ended. Only a guest thread seeing stop calls `lx_clock_end`
  and the existing `lx_ending`. Main unwinds halted with explicit
  host-end status; another guest pthread exits by the existing `lx_park`
  path. An already halted CPU is not reclassified. No changes to the
  counter, AUX value, spin detector, nap policy or `lx_pause`.
* `services/platform/lift_image.rs` resolves the optional function once
  on the retained image handle. `cli/lift_run/single_process.rs` and
  `single_process/hooks.rs` install the close callback. The weak registry
  is upgraded and `stop_lifecycle()` runs **before** signaling the image.
  The existing close latch runs a late registration immediately. The
  stop is not cleared on runner entry. No per-read Rust call, registry
  lock or hook invocation. V2's `runner_result`, host stop check before
  registry cleanup and `backend_run::completion` still give recorded
  faults priority and reject an unrequested −1.
* `crates/front/src/services/platform/macos/{close,message_loop}.rs`:
  distinguish deadline from an actual host/pump error. At the existing
  deadline log `fatal: presentation close exceeded its 20-second deadline;
  waiting on <stage>` using `FrontHost::close_waiting_on()` after the
  last readiness poll. The player's existing stages are `panel before
  presentation detach`, `presentation close worker`, `runtime worker
  after presentation detach`. Only a successfully joined presentation
  worker leads to the last stage. No second deadline, extra pump or
  success marker on timeout. Concrete errors keep their reason and
  abort behavior; `play_close.py` still recognizes the fatal line.

## Evidence and limits

`crates/build/src/lift/tests/runner_mac_clock_stop.rs` decodes synthetic
x86 instructions, emits the chunk and dispatch/unwind table, and builds
the package header, runtime and Mac runner together as an optimized
CPU-only test dylib using Apple clang and production lift flags. No
source modules, title hooks, imports, window or Vulkan device. The test
selects its entry before dispatch and substitutes an acquire-load query
for observing aligned guest marker stores. Each case runs in its own
test child for the fixed reservation and signal handlers. Two seconds
per entry handshake, five seconds outer per child, owned child killed
and reaped on expiry; no positive timing threshold for clock speed.

* Three main/worker pairs: RDTSC/RDTSCP, RDTSCP/PAUSE, PAUSE/RDTSC.
  Both loops must publish from inside generated code before the real
  `Graphics::close_window`. Require stopped registry, main −1, joined
  worker `Some(0)` and no independent halt report. A close before
  callback installation must cancel before the first PAUSE's next store.
* Finite PAUSE/RDTSC/RDTSCP/return succeeds with registry live; unsupported
  CPUID leaf 7 produces a guest halt and result 1. Existing tests also
  cover guest halt during stop, worker fault precedence, cancelled hooks,
  explicit versus spontaneous −1, counter direction/rate and nap policy.
* `lift_image/tests/lifecycle.rs` checks missing optional export on the
  previous v2, legacy hook and import-only fixtures. Old unversioned
  hooks remain rejected. The generated fixture checks positive discovery.
* `front/.../macos/close_tests.rs` changes the pending stage one millisecond
  before the deadline and requires runtime attribution at that same
  deadline with no extra pump. Existing tests check delayed completion,
  readiness exactly at deadline, host/pump errors, and the real player's
  panel/worker/runtime transitions and runtime join.

Cooperative means the next executed safe point after publication, not
a time bound on arbitrary guest code or a blocked driver call. This
does not prove live shutdown, G40, in-game performance or any cause of
the original frame-9117 stall. The sampled clock function is not special
cased. No production image, game or device was run.

### CPU gates

Docs/14 FLMAC-CLOCK-STOP, sequential, 600 s each. Exported
`PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val`, no other PSXRS or VK
opt-ins. `/usr/bin/python3` wrappers with `PYTHONDONTWRITEBYTECODE=1`.
Loads 1/5/15 min. All gate PIDs verified gone.

| Command | PID | Load | Exit and outcome |
|---|---:|---|---|
| `cargo test --locked -p cli --bin psxrs-build` | 91450 | 2.76/3.16/3.82 | 101, 157/1; synthetic halt stack report crossed the top of its stack |
| Same | 91726 | 3.19/3.23/3.81 | 101, 157/1; class 12 reported, then demand bytes at unmapped synthetic entry |
| Same, corrected fixture before fix | 91969 | 4.30/3.51/3.90 | 101, 157/1; bounded rescue on RDTSC |
| Same after correction | 92241 | 2.99/3.30/3.75 | 0, 158 passed |
| Same, early-close and compatibility checks | 92557 | 3.11/3.53/3.79 | 0, 158 passed |
| `cargo test --locked -p translator -p cli -p front` | 92820 | 3.08/3.50/3.78 | 101, source line cap in toolchain.rs; shortened comment |
| Same | 93442 | 8.01/4.95/4.30 | 0, 388 passed, 0 ignored |
| `cargo fmt --all --check` | 93952 → 93955 | 6.85/4.94/4.32 → 4.47/4.57/4.22 | 1 test formatting, then 0 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 93959 → 94214 | 4.07/4.47/4.19 → 4.91/4.68/4.28 | 101 test-only unwrap/panic lint, scoped allowance, then 0 |
| `cargo test --workspace --locked` | 94218 | 4.54/4.61/4.26 | 0, 9484 passed, 0 failed, 43 ignored, 630 summaries |
| `cargo build --release --locked -p cli --bin psxrs-build` | 96786 | 8.11/8.80/6.27 | 0, 4.71 s |

The independent halt fixture now has a stack frame for the existing
24-qword reporter and a committed code page for demand diagnostics.
The earlier faults exposed assumptions in the existing diagnostic
reads, not clock cancellation. No production fault suppression. Cargo
also emitted a manifest warning for `translator`'s unused `runtime`
dependency during the passing Clippy gate.

Release host SHA-256
`7b41e3373af9bb7b7921e8a36b32c3c3f4a022ce1c38de66112fe3c639cd0696`;
verified switch, stop symbol name, lifecycle marker and stage text in
the binary. This is a host build, not a rebuilt title.

## Compatibility and proposed verification — not run

No `Cpu` or `LxHost` layout change, no protocol/ABI bump. A v2 host
without this signaling change can load the new image using its existing
contract but will not initiate clock cancellation on close. A new host
with an older v2 image uses the old registry-only callback: it cannot
restore polls compiled to zero. The old import-only case remains valid.
The new flag participates in `lift/cache.rs::key` for all Mac chunks.
Mac CLI `relink` refuses on this host (`cli/relink.rs`); **a full lift
build with the new host is required to verify the feature**. Preserve
the prior package and store in place; use a distinct normal build path.

Request after review: one bounded CPU title build (1800 s, eight jobs,
read-only CUSA00575 + patch), then only with a separate M2 Ultra grant,
one `flmac-ramp` (720 s + 60 s cleanup) under the FLMAC-CAPTURE observer.

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLightClock -o FirstLightClock --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-clock-stop \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

Verify clean output path, manifest/image hashes, v2 marker and actual
`_lx_request_stop_v2` export, linked poll branch at clock reads, and
store class before launch. Record load, PIDs, route, input and capture
progress; preserve fault evidence. Require socket quit, worker detach,
host-requested guest end or normal return, backend status 0, runtime
join, front acknowledgement, shell close, player exit 0 and Mac G40.
Report harness warnings independently. No timeout extension or retry.

## Granted live verification — `8e16722f`, 2026-12-13

**Clean lift shutdown and Mac G40 true.** One fresh build and one cold
`flmac-ramp` using the two commands above exactly (docs/14:207–226).
136/136 steps, 88/88 in-process PNGs, player exit 0. Harness exit 1
solely for 14 primitive-restart warnings. The linked poll is present,
but the terminal guest PC names a mutex import. This is not proof that
main took the new poll, nor a matched replay of the previous timeout.

### Build and pre-launch gate

* `target/FirstLightClock` absent, `target` inside the worktree, 294 GiB
  available. CPU build 96887, 1800 s bound, load 3.29/5.48/5.43,
  `@result ok target/FirstLightClock/FirstLightClock.app`, exit 0 in
  370.964 s. 46,786 functions, 2,665,208 instructions, 116 chunks,
  **117/117 objects compiled, zero hits**, five frames-ahead hooks.
* `target/FirstLightClock/FirstLightClock_data/manifest.json`: lift,
  arm64, protocol/code 3/3, CUSA00575, source
  `/Users/chris/games/inFAMOUS-First-Light/CUSA00575`, patch
  `/Users/chris/games/inFAMOUS-First-Light/CUSA00575-patch`. Source,
  patch, title, modules, runtime modules and runtime match the existing
  manifest. Build output, both manifest image hashes and independent
  SHA-256 agree; image 315,899,312 bytes. Independent pre/post hashes:

| Artifact | SHA-256 |
|---|---|
| Release host and packaged `psxrs-lift-run` | `7b41e3373af9bb7b7921e8a36b32c3c3f4a022ce1c38de66112fe3c639cd0696` |
| `psxrs_cpu.h` | `3fd211e335e353f5751767b76b9a621de38a24186bca0080151a04f5c4f9ed63` |
| `lift-image.dylib` | `9d43da74752a1c867e1446fcbd389c69d6f562700eda6a69723f5d904e1720d0` |
| Manifest | `f91cd39a95acb825dfdac092413a9fe50e90616cb7b6b688234dcb759f428d45` |

`target/FirstLight/FirstLight_data` original manifest `32b39fd7…`,
image `6c67e49c…` and cache `c13f1665…` hashes unchanged. No existing
package or store was used as a build destination or cache seed.

**Linked instruction check before launch.** `nm -n`, `xcrun dyld_info
-exports`, Mach-O segment inspection and `xcrun llvm-objdump -d` on
the new image (unslid virtual addresses). Exported `_lx_runner_run`,
`_lx_hook`, `_lx_runner_lifecycle_v2` (little-endian 2 at `__TEXT`
offset `0x125d1c70`), `_lx_request_stop_v2` and `_lx_clock_end`.

* `_lx_request_stop_v2` at `0x12594620` materializes `0x1260c000 +
  0x9d8` (local `_lifecycle_fault`), sets w9 to 1 and executes
  `stlr w9,[x8]` at `0x1259462c`.
* The sampled guest function is now `_f_14060bb40` at `0x8c465e4`
  (`generated/chunk_00055.c:18858,18892,18899–18905`). The initial
  clock read checks the word at `0x8c46a00`. More importantly the
  **repeated** loop loads the same address into x20 at `0x8c46d88–d8c`.
  On continuing past the comparison at `0x8c46e14`, `ldapr w8,[x20]`
  at `0x8c46e18` reloads it; zero branches back to `0x8c46d94` to call
  `_lx_tsc`. Nonzero calls `_lx_clock_end` at `0x8c46e24` and the
  positive answer goes to the return epilogue `0x8c46fac–fc8`.
  Followed both branch islands `0xf836798/7a0` to `0x12594634` and
  `0x125968e4` respectively. The load was not hoisted out of the loop.

### Ownership and observer

`build/play/20261213-023930-flmac-clock-stop`. Observer 97276 exit 0,
harness 97277 exit 1, player 97278 exit 0; checked child relationship
and executable. Launch load 4.81/6.77/6.41, WindowServer, Terminal,
screen sharing and OpenCode active. Harness load 18–38%, 32/34/34/33%
at +345.5/355.7/365.7/376.4 s. M2 Ultra, patched MoltenVK 1.4.2 psxrs
(`player.out.txt:354`), ICD SHA-256 `ca22418e…`, dylib `4b720b6d…`.
No inherited VK or PSXRS overrides. `run.json` confirms host, package,
hashes, scenario and diagnostics. Ordinary history.

720 s + 60 s cleanup. Atomic lock acquired, no cache directory before
spawn. FLMAC-CAPTURE external observer separated complete status replies,
control IDs/ticks, CSV/metrics progress, verified new graphics keys and
timestamped dispatch completions. Checked monotonic deadlines independent
of file activity. Neither 10 s without progress nor 5 s delayed close
triggered; **no sample**. No recovery, second issuer, relaunch, observed
reset/loss/freeze or forced termination. Player gone +493.413, harness
gone +564.233 observer s. All build/run PIDs gone; GPU lock released.

### Active movement and route limits

Sheets 3–8 and guest pad reads. Right stick left/up +284.391/288.676,
forward +347.936–359.955 past officer, booth and light; Circle prompt
034. Circle + forward +362.993–366.041. 035 begins the effect, 036
purple dash, 037 still approaching, 038–040 **at the shed**, not past
the cooler despite steer +367.564–368.760 and W +369.791–373.777.
Red border and healing warning, black 046–047, back on dock 048.
Second interruption by cooler, black 059 and dock again 060. Do not
count those transitions or stationary intervals as active walking.
061–063 dash through the dock, aerial 064–068. Salmon Lake overpass,
tower and street at 069–077, police objective 079, wall run 080,
then a planter at 082–088. Final W +473.909–485.945 does not establish
continued forward motion. Neither the earlier Georgetown street nor
the prior Market District rooftop is a paired later cut.

`play_frames` shift +3.444549 s, nearest ranks, whole intervals between
first capture reply and last request, intermediate captures included.
Counts below are CSV pipeline creates and translations, then dispatch
builds by logged completion time within the cut (a subset of creates,
not additional work). No clock-overhead or speedup inference.

| Capture cut / spawn s | n | FPS | p50 / p95 / p99 / max ms | >100 | Creates / translations | Dispatch builds / ms |
|---|---:|---:|---|---:|---|---|
| 031–033 booth 349.364–355.944 | 95 | 14.558 | 68.22 / 74.24 / 87.48 / 87.48 | 0 | 2 / 28 | 0 / 0 |
| 035–037 first burst 364.458–368.253 | 27 | 7.183 | 87.14 / 556.19 / 616.59 / 616.59 | 7 | 85 / 25 | 81 / 882.0 |
| 061–063 dock dash 421.204–425.687 | 45 | 10.247 | 89.37 / 112.17 / 418.51 / 418.51 | 8 | 13 / 32 | 9 / 359.6 |
| 074–076 street 455.548–460.171 | 45 | 9.815 | 90.11 / 172.95 / 251.26 / 251.26 | 12 | 58 / 184 | 8 / 49.8 |
| 078–080 police/wall 465.509–470.058 | 55 | 12.321 | 64.86 / 246.28 / 256.53 / 256.53 | 6 | 25 / 27 | 13 / 82.2 |

For continuity only, 035–039 +364.458–372.419: 77 intervals, 9.799
FPS, p95/99 177.08/616.59 ms, 92 creates and 49 translations. Reject
as a matched escape. Mixed progress buckets ending +354.400/+374.418/
+464.657: busy/idle/idle before full per flip 31.95/37.72/26.19,
35.42/60.55/37.66 and 38.41/53.82/42.24 ms. Mean GPU states
6.5/7.2/7.2 of 15. Not exact cut timings.

### Cold compilation and stalls

**Cold package cache, not a claim about OS or driver caches.**
`player.out.txt:368–369`: no `pipelines.bin`, zero modules read and zero
graphics/wave pipelines queued. `:8921–8924` agrees with CSV: 4965
translations / 2864 ms and 1540 creates, including eight translations
and eight pipelines in the initial row. 14,513,581 ahead asks; 1151
worker builds, 13 draw-time builds / 80.8 ms, zero waiting at close.
Wave bank 0 read/built/given at boot, 376 dispatch builds / 4066.0 ms.
Observer validated 1164 graphics keys by header, version, length,
payload and order-zero key digests, counting embedded Unix ns only
within the run (+3.463–475.094). Store `modules-dbacdfa94084e0d6`
final kind 1–5 counts 4963/2/1401/1164/375. All payloads and lengths
checked, kind 3–5 keys verified. 375 stored bank records (373 lane
layout, two wave) are not 376 unique keys. The six prior Line digest
prefixes are present; no per-hash execution trace here.

283/23/6/3 completed intervals over 100/250/500/1000 ms; 18 of 23 and
all three over a second had creates. Largest flip 3837 +132.098–133.419:
1321.520 ms, 324 creates, 710 translations, 443.55 ms graphics pipeline
phase. Flip 3566 1269.136 ms, 203 creates, 448 translations. Flip 461
1035.711 ms, 142 creates, 282 translations. Next to 3837, flip 3838
took 669.708 ms with 587 translations but zero creates. First burst
flips 8425/8437 took 616.592/556.191 ms, 40/15 dispatch builds totaling
352.8/334.3 ms respectively, neither overlapping capture. These clocks
can overlap. Saved 64,123,241 payload bytes, wrapper length/checksum
verified. File SHA-256 `825c36a1a446c7406cd7f30ee255c8af3bab71096165d8bf918b13183edc7d88`.

### Presentation, guest and shutdown

* `result.json`: 493.3 s player, 136/136 steps, no step or cleanup
  error. 486 metrics rows, 94 input events, 1823 status replies.
  Game flips / completed GNM submits / accepted presents at +415.23
  9087/18471/9087, +418.07 9141/18580/9141, +465.51 9670/20154/9670,
  +492.18 10095/21557/10095. Final CSV flip 10105 at +492.749.
  Flip 9117 was 31.985 ms at +416.206 during the different dock route.
* 88/88 in-process 1920×1080 PNGs; 796 intact `mac-ctl` records, nine
  per capture and four quit events. No failed replies. Median/p95/max
  ms enqueue→dequeue 0.74/1.15/1.61, host→PNG 24.17/74.52/98.46,
  PNG→publish 392.86/426.96/475.50, enqueue→written 420.54/485.35/
  548.35. Longest 075; 076 ID 1867 completed in 420.392 ms.
* `player.out.txt:8914–8920` quit 2007 enqueued/dequeued/replied/written
  492.684681/492.685763/492.685780/492.685796 on control clock.
  `DONE 1 0 0 0 0 0 7fff000000000163 140a690a0 3`, backend status 0,
  67,028,295 calls, zero leaked mappings/handlers/TLS. Guest log
  `game/lift-run.log:3` clean end. `generated/functions.c:124763` maps
  RIP to host import 355, `chunk_00095.c:9692` loads `0x140e973a8`;
  `runner.c:398` and manifest map it to `9UK1vLZQft4` (libkernel
  `scePthreadMutexLock`). Evidence of host-requested main end at an
  import boundary, **not affirmative evidence of a clock-poll hit**.
  No independent guest halt or named import fault. Individual guest
  worker exits are not enumerated by this diagnostic.
* `:8925–8927` presentation worker stop then surface destroyed at Unix
  1797148063.722 (+492.823 spawn s), cache saved. `game/run.log:2206–2208`
  socket quit 492.69 → detach acknowledged 492.94 → shell closed 492.94.
  This requires presentation worker success and runtime completion/join.
  `quit (quitting), exit code 0`. **Mac G40 true** in `report.md:160`
  and independent `play_close.summary`. No deadline path exercised.
  Zero skipped draws. Two existing lane refusals (binary64, integer
  mask), no unresolved-path refusal. Harness exit 1: 14 MoltenVK
  primitive-restart `VK_ERROR_FEATURE_NOT_PRESENT` warnings, no other
  final runtime faults. Not a clean harness qualification.

Read-only preflight/analysis PIDs 97229, 97245, 97434, 97443 and
97455 exited 0. Next useful check, only under a new grant: replay the
same image with this expanded store to separate repeatable movement
cost from cold builds. If live poll attribution is required, first add
a bounded stop-only reason at the guest ending path with CPU controls
for import versus clock stop. Do not infer it from successful close.

## Warm lift verification — `c4b0b118`, 2026-12-13

**Reuse confirmed.** The first burst lost its large dispatch-build
hitches, but still took 99.7 ms/flip on average. Booth throughput was
effectively unchanged. Mac G40 passed; the guest ended at the particle
join dispatch, with no unique stop-site marker.

### One retained-store arm

`build/play/20261213-025555-flmac-clock-stop-warm`, same M2 Ultra,
ordinary history, patched MoltenVK and CUSA00575 + patch lift package.
From `psxrs-flmac-verify`, docs/14 grant (720 s + 60 s cleanup):

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py flmac-ramp \
  --seconds 720 --source "$PWD/target/FirstLightClock/FirstLightClock_data" \
  --exe "$PWD/target/release/psxrs-build" --label flmac-clock-stop-warm \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --env PSXRS_DIAG_GPU_GAPS=1 \
  --env PSXRS_DIAG_GPU_PSTATE=1 --env PSXRS_DIAG_PAD_READS=1 \
  --env PSXRS_DIAG_MAC_CAPTURE=1
```

* No rebuild. Cold/warm `run.json` source, definition, steps and three
  hashes equal. Post-run host/image/manifest SHA-256 again
  `7b41e337…0696` / `9d43da74…20d0` / `f91cd39a…8d45`; same ICD and
  driver verified before launch. Launch load 2.23/3.59/5.09; WindowServer,
  screen sharing, Terminal and OpenCode active. Harness 9–37%, 26/28/29/31%
  at +346/356/366/376 s, 29/31/37/36% at +457/467/478/488 s.
* Observer 97514 exit 0, harness 97515 exit 1, player 97516 exit 0.
  Player gone +494.857, harness finished +561.116 observer s. Independent
  PID and GPU lock checks clear. Neither 10 s without flip/build progress
  nor 5 s delayed close triggered a sample. No safety event, intervention,
  retry or relaunch. Read-only analysis PIDs 97606/97622/97742/97760/
  97763/97776/97819 exited 0.

### Cache acceptance and remaining builds

* Starting wrapper SHA-256 matched cold save `825c36a1…7d88`; starting
  store records validated, counts exactly as above. `player.out.txt:368–391`
  loaded 64,123,241 bytes in 133 ms, read 4,965 modules and queued
  1,164 graphics + 375 wave-bank pipelines in 1,028 ms. CSV cumulative
  creates already 1,539 before +3 s, unchanged through +16 s. Preloading
  rebuilds device objects; file acceptance gives no driver hit ratio.
* `:3899–3902`: 6,367 store records given, 268 misses, 447 kept.
  268 translations / 164 ms vs cold 4,965 / 2,864 ms. 14,986,097 ahead
  asks, 1,244 worker builds, zero draw builds or outstanding waits at
  close. No aggregate worker build duration or graphics preload-take
  count here. Wave bank 375 read and built at boot, **348 given to
  dispatch**, 23 built at dispatch / 262.7 ms vs cold 376 / 4,066.0 ms.
  CSV 1,642 creates (eight initial) = 1,244 + 375 + 23. These counts
  exclude a separate timing of `compute_lane.rs::compile_lane`, which
  bypasses `phases::translated`; zero CSV events cannot exclude that work.
* Final kinds 1–5: 5231/2/1478/1244/397; length and payload checks and
  kind 3–5 keys verified. 80 new order-zero graphics keys (+169.040–
  461.871), 77 new kind 3 records and 22 new bank keys with distinct
  SPIR-V digests absent at start. Their mtimes fall 0.7–2.0 ms after
  22 distinct logged builds; +17.047 (1.2 ms) has no new matching file.
  Timing isn't identity. Saved 67,961,458 payload bytes, wrapper length
  and digest verified, file SHA-256
  `760fb675cf37eb6b2212137c56015434e6160c4234994b4ae924adfb341cca91`.

### Landmark comparison

Same whole-interval and nearest-rank rules as cold; warm shift
+1.518016 s, 9,909 rows. Sheets 3–4 and guest `pad-read`: forward
+346.868–358.912 past officer to booth/light, prompt 034, Circle +
forward +361.963–365.040, neon 035, shed approach 036, gap 037.
Steer +366.395–367.626, forward +368.622–372.614. Warm clears the
shed by 038, passes coolers to rack 040, aerial 042. Cold was blocked.
Pair only the booth and initial effect/approach, not identical poses.

| Warm cut / spawn s | n | FPS | p50 / p95 / p99 / max ms | >100 | Creates / translations | Dispatch builds / ms |
|---|---:|---:|---|---:|---|---|
| 031–033 booth 348.301–354.843 | 94 | 14.563 | 69.390 / 75.038 / 82.471 / 82.471 | 0 | 0 / 0 | 0 / 0 |
| 035–037 burst 363.384–367.124 | 36 | 10.031 | 87.563 / 202.267 / 224.393 / 224.393 | 5 | 0 / 0 | 0 / 0 |
| 035–039 warm escape only 363.384–371.293 | 84 | 10.785 | 86.037 / 142.517 / 224.393 / 224.393 | 8 | 0 / 0 | 0 / 0 |
| 074–076 warm descent to street only 456.582–461.087 | 45 | 10.185 | 76.149 / 192.605 / 251.279 / 251.279 | 18 | 6 / 26 | 0 / 0 |

Cold booth 14.558 FPS; burst 7.183 FPS, p95/99 556.191/616.592 ms.
Burst median barely moved (87.14 → 87.56); cold's 81 dispatch builds /
882 ms disappeared. Small samples: both burst p99s are maxima. No causal
speedup estimate. Warm 078–080 turns into a pillar by public parking;
083–088 ends against a Georgetown fence despite forward input. Reject
these and the differently timed aerial/street route as paired movement.

* Warm burst flips 8519/8521/8522/8524 took 193.467/202.267/224.393/
  173.911 ms outside capture; 8526 (111.375) overlapped 036. Programs /
  reads / batch waits on 8521 were 88.81/60.64/43.28 ms, but on the
  longest only 27.42/30.92/9.04. No single attribution. Neither cut
  discarded a >100 ms boundary interval.
* Whole run >100/250/500/1000 ms: 661/16/3/0, with creates 25/5/0/0.
  Flips 3589/463/3859 took 841.353/710.577/705.865 ms, zero counted
  translations or creates; only 3859 overlapped capture (006). More
  >100 ms intervals than cold on a different route; not a paired tail.

### Steady draw, queue and device costs

Exact booth/burst CSV means in ms/flip: programs 15.46/27.48,
reads 20.49/28.92, descriptor reads 5.45/11.35, read looks 12.07/19.01,
pipeline phase 4.23/5.52 and batch waits 11.66/10.74. Nested and
concurrent timers. For context, complete ~10 s `play_buckets` groups
(`player.out.txt:2357,2425,2523` onward), **not** exact cuts, no
counted creates/translations in their complete intervals:

| Per flip unless noted | +351.978 end | +361.983 | +371.991 |
|---|---:|---:|---:|
| Flips in group | 145 | 135 | 105 |
| Draws | 3188 | 3391 | 3851 |
| Command submit wall ms | 66.74 | 71.90 | 92.80 |
| Programs / exclusive dispatch ms | 15.96 / 12.33 | 17.68 / 14.17 | 26.79 / 23.29 |
| Looks / reads / binds ms | 32.41 / 21.26 / 9.40 | 35.66 / 23.01 / 10.11 | 44.48 / 27.72 / 11.87 |
| Hand-off / bind wait / batch wait ms | 8.39 / 11.19 / 10.03 | 9.95 / 10.26 / 11.75 | 11.17 / 8.57 / 10.62 |
| Submissions / queue calls | 54.94 / 39.88 | 54.93 / 41.84 | 62.23 / 50.61 |
| Device covered / idle ms | 30.92 / 37.77 | 33.82 / 40.02 | 37.19 / 57.78 |
| Idle before full / wave dispatch ms | 26.22 / 5.78 | 29.80 / 5.50 | 40.62 / 12.73 |
| Mean GPU state / 15 | 7.7 | 7.7 | 6.9 |

In the burst group 229 command submits occupied 9,744 ms of ~10 s;
403,995 draw packets cost 741.1 ms exclusive, 21,272 dispatches
2,445.4 ms. Label/dispatch bind drains took 601.6/252.0 ms. Full
batches carried 368,819 draws in 3,525 batches (~105 each); full GPU
time 22.81 ms/flip, wave 8.87. Present submit 1.51 ms/flip, acquire
and queue present each <0.02. Idle ≥100 µs is named for the submission
ending the gap, not a diagnosis of batch capacity. Command work nearly
fills the interval while the device waits; summing threads or assuming
all gaps recoverable would overstate savings. Even covered device time
at observed clocks exceeds the entire 16.67 ms target.

### Highest-value next experiment: one draw-stage descriptor pass

Target command-side `renderer/stages.rs:122–143` before `modules.seconds`.
`stage_second.rs` reads T#s for texel number, again for forced degamma,
then resolves indirect shapes through `image_tables`. Propose deriving
all three from one fresh full-width T# per eligible image in one stage
evaluation, using the existing read plan/scratch and borrowing direct
words. Keep short/exceptional paths on the original implementation
(`Plan::images` can read four words where `numbered` requests eight).
Preserve ordering, first error, sampler forcing, integer type, shape
mask and binding order. No cross-draw reuse, binding snapshot changes,
watch or retirement edits. Unlike the prior stage cache in `FLWIN-DRAW`,
this removes repeated work **before** a hit can be proved.

First CPU differential gate: count actual duplicate reads/allocations
and time complete second passes; compare keys and failures on direct,
indirect, short, faulting, sRGB, integer and changed-between-draw inputs.
Reject if ordered reads cannot be preserved or the saving is negligible.
Programs alone take 5.0–7.0 µs/draw in the outer groups; 1 µs saved
would be 3.2–3.9 ms/flip of work, not a predicted FPS gain. This is a
larger target than the prior borrowed queue probe (~0.2–0.3 µs/adopted
ask), with more evidence than changing the batch cap. Duplicate share
is unmeasured. Require separately granted matched warm movement to
show lower command wall, pre-full idle and tails with correct captures.

### Quit and guest end

* 494.8 s, 136/136 steps, 486 metrics rows, 94 input events, 1,822
  status replies. +493.54 flips/submits/accepted 9902/21804/9902;
  final CSV flip 9909 +494.151. 88/88 in-process 1920×1080 PNGs,
  796 control events. Median/p95/max ms enqueue→dequeue 0.62/1.17/1.98,
  host→PNG 35.45/112.37/645.20, PNG→publish 395.55/430.91/435.89,
  enqueue→written 437.09/529.78/992.98. Longest 006.
* `player.out.txt:3892–3898` quit 2006 enqueue/dequeue/reply/written
  494.160649/494.161700/494.161714/494.161723 control s. Interleaved
  `DONE 1 0 0 0 0 0 14018de50 140480f97 4`, status 0, 66,478,821 calls,
  zero leaked mappings/handlers/TLS. `game/lift-run.log:3` clean.
  `generated/chunk_00040.c:23216` dispatches from that source to
  `chunk_00013.c:8820` (kind 4). Hook 4 at `0x14018de64` is particle
  join; it precedes the first clock poll and can resume past it.
  `runner.c:186–192,211–215` and `single_process/hooks.rs` allow both
  hook cancellation and clock cancellation to reach `lx_ending` with
  the same dispatch fields. Host-requested end on quit, no distinct
  instruction reason or individual guest worker exits. **No proof of
  a live clock hit** or need for a guest counter change.
* Worker stop and surface destroyed +494.262 spawn s, cache saved.
  `game/run.log:2205–2207` socket quit 494.16 → detach acknowledged
  494.39 → shell closed 494.39. **Mac G40 true** (`report.md:161`,
  independent `play_close.summary`), no surface or cleanup errors.
  Zero skipped draws, same two lane fallbacks. Harness failure solely
  14 MoltenVK primitive-restart warnings, not a clean qualification.
