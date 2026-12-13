# FLMAC-SAVE — E4b First Light, Mac lift, 2026-12-13

Plan before code. `flmac-save` from `macos` `b2112135`. CPU only.

## Offline findings

The prior read-only assessment checked FirstLightClock `CUSA00575` base
and patch, manifest `f91cd39a…8d45`, image `9d43da74…20d0`. All 22 relevant
function imports from eboot are marked `missing` in the guest manifest.
They have host handlers (`cli/lift_run.rs:105–161`, `os/src/startup_hle.rs:41,57–59`,
`save_data.rs:145–197`). The initializer comment is stale: writable mounts,
SFOs, icons, search, unmount and delete exist. Transfer mounts are read-only.
The 53 Fios2 imports go to the bundled guest PRX; file contents travel through
kernel calls, not through the save API. No First Light-specific save override
found. A well-formed save/message/error dialog Open refuses by name (no
surface); save dialog result cannot finish (`startup_dialogs.rs:169–185`,
`startup_error_dialog.rs:58–78`). Whether progression needs one is unknown.

Across 98 prior marked isolated title runs including nine with that exact
manifest (eight complete ramp routes), no `game/savedata` directory and no
files in data/download/temp. A new save's space check creates the save root
(`save_data/space.rs:16–28`); absence does not exclude probes, searches,
errors or initialization. The existing commonest-240 import count can miss
rare operations. No owner data or dump needed for this wave.

## Plan

Only `crates/build/src/cli/lift_run/{single_process.rs,single_process/save_trace.rs,`
`single_process/tests/save_trace.rs}`. Observe just the verified library/NID
pairs, per run, only for `PSXRS_DIAG_SAVE=1`. Record attempts before actual
dispatch, outcomes, monotonic times, per-operation counters and omissions.
Reserve detail independently per operation so status polling cannot crowd out
mounts or faults. No guest argument/payload logging or additional reads.
Test selection, bounds, ordering, privacy and result preservation. Run docs/14
CPU gates sequentially with the Mac validator and 600 s per gate. Windows owns
the restore harness. A future post-walk probe requires a separate grant.

## Built

`single_process.rs:99,114,162` owns a trace per run, observes the actual
bound call and reports after removing the active run and requesting lifecycle
stop. `single_process/save_trace.rs:8–39` lists all 22 exact pairs by name:
9 SaveData, 5 SaveDataDialog, 1 CommonDialog, 3 MsgDialog and 4 ErrorDialog.
Only the literal setting `1` enables it. One dispatch per call, including
when disabled or unmatched. The normal fault/lifecycle path sees the original
result. Neither the registry nor the Windows protocol changed.

Read `save-trace` records in player stderr. `us` is monotonic elapsed time
from trace setup, not Unix time or the frame clock. A begin marker precedes
guest execution. Per operation, the first four attempts include thread and
caller PC before dispatch. `end` uses the same operation-local ordinal even
when calls finish out of order. Integer return codes are hexadecimal, including
guest error codes. Registry faults carry the operation and static error kind,
not its potentially sensitive import/detail strings. One extra named fault
after each operation's budget is reserved; its attempt counts as omitted.
No arguments, guest payloads or extra guest reads. Counter and output lock
released before dispatch. Lines use the existing whole-line trace writer.

At most **222 records** per run: begin, 22 × (four pairs + one late fault +
one summary), snapshot-end. Saturating totals count attempts, normal returns,
faults, omitted attempts and omitted ends, including zero-use summaries.
`attempts - returns - faults` is outstanding at snapshot, not proof of a hang.
No final accounting claim if the footer/rows are missing, inconsistent or
followed by late events. Outputs are best effort; inspect the original fault
report separately. An omitted return is not evidence of success.

## Tests

New diagnostic; no failing product baseline claimed. Five `save_trace` tests:

* `exact_inventory_matches_registered_functions`: all 22 distinct pairs and
  names against real silent kernel and save registration, without file I/O.
* `default_off_and_unrelated_bindings_do_not_trace_or_change_calls`: unset,
  0, true and 01 stay silent; wrong library or NID excluded; actual bound
  return `0x809f0008` preserved. Fixture arguments reject any access.
* `attempt_is_visible_inside_handler_and_no_trace_lock_survives_dispatch`:
  handler sees attempt and can take the trace lock; original error returned
  intact without its path/detail appearing in the new log.
* `overlapping_calls_pair_by_attempt_not_completion_order`: two threads
  complete Mount2 in reverse order, returning busy then success, with 5 s
  channel bounds and matching ordinals.
* `polling_cannot_hide_a_late_fault_or_a_different_save`: 1,002 status calls,
  two faults and a subsequent Umount. One late fault shown; 998 attempts and
  997 outcomes omitted, rare call visible, monotonic stamps and footer.

## Verified

Mac lift, 2026-12-13. Sequential 600 s per Cargo PID, opt-ins unset,
`PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3` subprocess waits; 1/5/15-minute
load at launch. `cargo fmt -p cli` during editing, `git diff --check` passed.
Wrapped lengths 199 / 168 / 243. Initial focused gate PID 27716 exit 0,
load 2.38/3.19/4.14, four passed before adding the overlap control.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p cli --bin psxrs-build save_trace
cargo test --locked -p cli
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

| Cargo line | PID | Load | Wall s | Exit | Result |
|---|---:|---|---:|---:|---|
| 1 | 28039 | 6.50/4.19/4.46 | 2.33 | 0 | 5 passed |
| 2 | 28044 | 6.14/4.16/4.45 | 12.00 | 0 | 198 passed, 0 ignored |
| 3 | 28470 | 5.78/4.15/4.44 | 14.13 | 0 | clean |
| 4 | 28474 | 4.86/4.03/4.39 | 19.37 | 0 | translator manifest warning about runtime dependency |
| 5 | 29314 | 10.74/5.39/4.87 | 22.74 | 0 | release host built |

`ps -p` confirmed all six gone. Release `target/release/psxrs-build` SHA-256
`d51efd1e15630d09e59ca2f300443d7a8da789b790f6977352459c378ace2b53`.
`single_process` is gated `cfg(not(windows))`; the Mac filter is not a
Windows execution gate.

### Original unmeasured proposal (one initial probe granted later; no reload)

1. Obtain one M2 Ultra lift grant, 720 s + 60 s cleanup. Verify release
   host, retained `psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data`
   image `9d43da74…20d0`, manifest `f91cd39a…8d45`, v2 stop export,
   patched MoltenVK and CUSA00575 base + patch. Check both worktrees idle;
   under the exclusive GPU lock use an APFS clone of **cache only** from
   verified `638a9299…` seed, original wrapper `cfacb28a…`. Exchange only
   under lock; restore on every exit after PID cleanup, verifying original
   inode and hash as in FLMAC-KEPT-HIT. Never use that cache as a save.
2. Fresh private absolute root outside Git, dumps, package and owner storage,
   e.g. `/Users/chris/Projects/FLMAC-SAVE-local/<unique>/game`. Reject links.
   No place overrides, real saves or owner profile. Use the verified lift
   host `play "$PACKAGE" --test-run "$ROOT"` with `PSXRS_DIAG_SAVE=1`,
   patched ICD, normal lift scenario prerequisites, isolated metrics and
   bounded FLMAC-CAPTURE supervision. One control issuer. Preserve original
   stderr, status, attempts, capture times and all faults. Stop on loss,
   freeze, hang or fatal error. No automatic relaunch.
3. Follow `scripts/scenarios.toml:526–535` through initial walk and stopped
   capture 034. Neutral 10–15 s, capture objective and storage inventory.
   Tap Options once (~0.2 s), capture the game's own pause menu. Only follow
   visible choices to a new slot. Otherwise resume, reach a visible new
   objective/checkpoint and observe autosave and scene transition. No forced
   progress. Record any dialog refusal by name. Socket quit, G40 and PIDs gone.
4. Preserve the stopped test root privately. Hash relative names, sizes and
   bytes under `savedata/<user>/CUSA00575/` and distinguish title payloads
   from SFO/icon metadata. Under a separate reload grant, verify an independent
   disposable copy of just that isolated save tree plus the test marker, with
   timestamps preserved, in a fresh real directory. No stale logs or settings.
   Use a fresh verified cache clone and the same host/package. Verify Continue
   or Load reaches the saved objective/location and subsequent movement.
   Mark origin restored, never fresh (`scripts/play_lift.py:106` defaults to
   fresh; coordinate with Windows before using its restore harness).

### Live E4b — one unmeasured Mac lift probe, `0f2686ab`, 2026-12-13

**Save Game is selectable. The first refusal is `sceSaveDataDialogOpen`,
before any mount or slot selection.** The guest stopped, so no further
gameplay, autosave attempt or reload. Clean process exit is not save success.

Stopped private root, outside Git, retained in place:
`/Users/chris/Projects/FLMAC-SAVE-local/e4b-0f2686ab-01/game`.
All evidence paths below are relative to its parent. New empty root mode
0700, umask 077, no inherited PSXRS/VK/DYLD overrides, no owner profile
or previous saves. Exact player command from `psxrs-flmac-save`:

```sh
ROOT=/Users/chris/Projects/FLMAC-SAVE-local/e4b-0f2686ab-01/game
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

* One supervisor/control issuer **29723 exit 1** (latched runtime refusal),
  verified child **29736 exit 0**, 393.708 s. No rebuild or relaunch.
  `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3`, existing
  QuietRun/control and capture-retry code, private decision FIFO for the
  supervisor only. 720 s + 60 s cleanup, 2 s status, 60 s presentation
  bound; recovery 60 s to advance, then 30 s file bound. 1,550 checks.
  Launch load 2.94/4.56/4.76; WindowServer, Terminal and screen sharing
  present. No observed device loss/reset, freeze, hang or forced kill.
* Verified current release SHA above, v2 `_lx_request_stop_v2` export,
  image `9d43da74752a1c867e1446fcbd389c69d6f562700eda6a69723f5d904e1720d0`,
  manifest `f91cd39a95acb825dfdac092413a9fe50e90616cb7b6b688234dcb759f428d45`,
  ICD `ca22418e…`, driver `4b720b6d…`. `player.out.txt:359,373–374,954–955`:
  patched MoltenVK 1.4.2 psxrs, Apple M2 Ultra, 70,920,416 payload bytes
  loaded in 110,880 ms; 5,324 modules, 1,268 graphics and 430 wave queued.
  Fourteen primitive-restart warnings (`:378–383,396,438–443,956`), no
  `[mvk-error]`. Ten new verified graphics keys observed before stop.
* Both worktrees checked free before and under exclusive `psxrs/build/gpu.lock`.
  APFS clonefile of cache only and atomic `renamex_np(RENAME_SWAP)`. Original,
  clone and active seed tree SHA-256 before launch and original after return
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** and wrapper `cfacb28a…2628` restored after
  exit, hashes rechecked; used clone **34131989** retained at `used-cache`
  (`player.out.txt:2606` saved 70,931,632 bytes). GPU lock released;
  both PIDs and lock independently checked gone.

#### Visible action and first fault

* `scripts/scenarios.toml:526–535` expanded `flmac-ramp` steps 1–62 through
  `shot stopped`. Intro capture 001 got an explicit no-frame error
  (`game/run.log:114`); responsive status, frame/accepted presents 456→457
  at +30.74 s, one recovered retry +31.19 s (`steps.jsonl:110`, 3.5 s).
  36 saved in-process captures, 37 capture replies including the busy one.
* `steps.jsonl:1592–1733`: LUp for 12 s at +352.77, stopped capture 034
  +367.38, 11 s neutral. Inspected 035: pier, **PRESS AND HOLD ○ TO RUN AT
  LIGHT SPEED**. Options `~0.20` +379.26; 036 pause requested +381.84,
  delivered +382.20. Pad samples `player.out.txt:2310–2385,2455–2456`.
  SHA-256 `035-objective.png` `92b27ca7fa2438f74ad67ee6a39eba46b1c2f9233395d9d1b3141d3542402bf4`,
  `036-pause.png` `15e90e82fce6fd2777ca43ef84b3b78dd5f646e02deef94cb17911d89bfd95b1`.
* Inspected **OPTIONS** between L2 CHALLENGES and MAP R2. Under **SAVE DATA**
  the highlighted first entry was **Save Game — Press ✕**, then New Game,
  Load Game. Below: GAME → Difficulty Normal; CONTROLS → Aim Sensitivity,
  Vertical and Horizontal Normal, Photo Mode Disabled; SOUND & VOLUME.
  Controller diagram at right, ○ Back. No slot, overwrite or network choice.
  Only one selection: Cross `~0.18` +393.03 (`steps.jsonl:1791–1793`,
  `game/run.log:1719–1722`, guest `scePadReadState` buttons `0x4000` at
  `player.out.txt:2566`). Last status 8,409 flips/accepted, 17,033 submits.
* `player.out.txt:2–7,386–394`: CommonDialogInitialize and SaveDataInitialize3
  each returned 0. Seven DirNameSearch calls returned normally, first four
  logged with code 0, three pairs omitted (codes and hit counts unknown).
  `:2567–2571`: thread 24, `sceSaveDataDialogInitialize` at caller
  `0x140227e1c` returned 0. At trace us **391745989** thread 24 caller
  **`0x140227e25`** attempted `libSceSaveDataDialog:4tPhsP6FpDI`;
  **391745993** fault: `sceSaveDataDialogOpen dialog: the front has no
  surface to show a dialog on`. Matches `crates/os/src/startup_dialogs.rs:175–180`.
  The trace clock starts at setup; it is not the front or spawn clock.
* Complete 40 trace records, 22 summaries and footer `:2573–2595`: 11
  attempts, 10 returns, 1 fault, no pending call. Zero Mount2, transfer
  mount, Umount, SetParam, SaveIcon, Delete, dialog UpdateStatus/GetResult/
  Terminate, message or error dialog calls. No `savedata/` observed or
  present at exit. `data`, `download`, `temp` contained only empty title
  directories. **Zero save files, no save fingerprint or restore candidate.**
* `game/lift-run.log:3` and `game/run.log:1722` confirm named guest stop.
  Input release cleanup clean, socket quit once +393.310 s → `quitting`
  (`player.out.txt:2596–2599`, id 1642). Worker stop then detach/surface
  destroyed `:2604–2605` Unix 1797188601.016. `game/run.log:1736–1738`
  front +392.94 socket quit → +393.16 detach acknowledged → +393.17 shell
  closed. **G40 true**, no surface errors, supervisor and independent
  `play_close.summary` (analysis PID 29832 exit 0). No save restore.

## Unproven

Dialog mode, slot parameters, subsequent mount/write path, autosave bypass,
persistence and resumed state remain unverified. Next scope: implement and
CPU-test the actual save dialog lifecycle, visible user choice and result
delivery before repeating this action in a fresh isolated root under a new
grant. Do not assume a slot choice, auto-confirm or substitute success.

## Slips

None.

## Questions

None.
