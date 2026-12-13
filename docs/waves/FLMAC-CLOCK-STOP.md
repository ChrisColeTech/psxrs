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
