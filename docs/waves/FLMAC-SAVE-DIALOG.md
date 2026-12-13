# FLMAC-SAVE-DIALOG — First Light, Mac lift, 2026-12-13

Plan at `37b62e25`, branch `flmac-save-dialog`. E4b's single live
Options → Save Game selection reached `sceSaveDataDialogOpen` at
`0x140227e25` and stopped before any mount. Determine what the title asks
for before proposing UI. Check reference ABI against independent evidence
and generated FirstLightClock `chunk_00019.c`; distinguish request, selected
result, cancel and unobserved paths.

Only `crates/os/src/startup_dialogs.rs` and focused `startup_dialogs/save_dialog*`
and tests. Add a checked minimum decoder, bounded `PSXRS_DIAG_SAVE=1`
observation without private data, and retain the named refusal. Exercise
malformed/truncated pointers, disabled mode and existing behavior. Run
docs/14 sequential CPU gates (600 s each), no game or device. Propose
another bounded unmeasured probe and separately coordinated front work.

## Built

### ABI and evidence

Reference-matched, not console-measured. Under `shadPS4-main/src/core/libraries/`,
`system/commondialog.h:14–24,49–53` and `save_data/dialog/savedatadialog_ui.h:20–74,115–195`
define the statuses, result and 64-bit layouts. `savedatadialog.cpp:34–43,51–88,123–139`
checks service ownership, status, non-null parameter and both sizes. Cross-checks:
`PS4Recomp/pkg/runtime/modules/libSceSaveDataDialog/ps4_savedata_dialog.h:16–78`
and `.m:35–94,192–225,304–318,606–608,835–853` (also derived from the first
reference); `iss_mac_port/port/src/runtime_services.c:263–281,330–386,431–445`;
independent title-side code below. No automatic choice behavior imported.

* Little-endian byte offsets. Common base 48 bytes, u64 size +0, magic +44.
  Request 152 bytes, s32 size +48, mode +52 (1 list, 2 user message,
  3 system message, 4 error, 5 progress), display +56 (1 save, 2 load,
  3 delete). Pointers +64 animation, +72 items, +80/+88/+96/+104 mode
  parameters, +112 opaque user data, +120 options (back 0 enabled, 1 disabled).
* Items 96 bytes: user +0, title pointer +8, array of 32-byte directories
  +16, requested count +24, optional new-item pointer +32, focus +40,
  named focus pointer +48, style +56. New item 56 bytes: title pointer,
  icon pointer and size at +0/+8/+16. Requested count does **not** include
  the separate new item and is not a count of existing files or visible rows.
* Result 72 bytes: mode +0, common result +4 (OK 0, USER_CANCELED 1),
  button +8, caller's output pointers +16 directory and +24 save parameters,
  opaque user data echoed +32. `savedatadialog_ui.cpp:49–60,83–96,132–154,362–376,491–497,576–581,640–643`:
  offer New only on SAVE with newItem, skip empty/missing entries. A clicked
  list row finishes OK with button INVALID (0); a new row has **empty**
  directory, no existing SFO to copy. Back finishes USER_CANCELED, button 0,
  empty directory. Preserve output pointers. Existing row returns its actual
  directory/parameters. ISS port uses button 1 for list selection instead;
  both other implementations use 0. The title ignores that button for LIST.
  For messages the chosen button matters (affirmative 1, No 2; SDK-specific
  cancellation semantics must be checked before supporting a message).

### Generated caller, not live mode evidence

Retained FirstLightClock `FirstLightClock_data/generated/chunk_00019.c`:

* `30009–30042`, `30517–30557`: parameter at object +8, sizes 0x30 and
  0x98, magic derived from parameter plus 0xc0d1a109 (low word), display
  from object, items at object +0xc8. The latter path sets mode 1, directory
  array/count, focus 4 and style 0. `30558–30621` conditionally supplies a
  new-item record after searching the occupancy mask for a free slot.
* `30104–30146`: optional directory/0x530-byte parameter outputs, Init,
  Open, delay and poll **until 3**, GetResult, Terminate. Checked veneers
  in `chunk_00095.c:10110–10139` against manifest slots: Initialize
  `s9e3+YpRnzw`, Open `4tPhsP6FpDI`, UpdateStatus `KK3Bdg1RWK0`,
  GetResult `yEiJ-qqr6Cg`, Terminate `YuH2FA7azqQ`. The helper returns -1
  for nonzero common result; for OK, LIST returns 1 and other modes check
  button == 1. `30622–30635` distinguishes an empty directory (use the
  preselected free index) from a named existing slot. Thus returning a
  made-up directory or success without a choice would change control flow.
* `30047–30089` also constructs mode 2, button type 1; `31172–31202`
  constructs mode 3, system type 1. The same Open caller PC cannot identify
  which path ran. The first observation must decide.

### Diagnostic change

`startup_dialogs.rs:148–185` instruments only the save Open after existing
initialization and null checks. `startup_dialogs/save_dialog.rs`: literal
`PSXRS_DIAG_SAVE=1`, at most **four** sampled Opens per registry via atomic
budget, including failed decodes. Zero queries/reads when off or exhausted.
One best-effort `save-dialog sample=n/4` line per sample. No guest writes.
The named no-surface refusal still follows, even for a failed observation.

Check non-null and overflow, `Args::is_mapped` over each fixed record,
field bounds and fallible `read_memory`; never use a guest pointer directly.
Mac backs these by page queries and guarded copies (`single_process/import_args.rs:31,103`,
`access.rs:77–86`, `runner_macos_c/transport.rs:151–152`). Size and mode/display
gates precede nested reads. Decode only structure: flags, enum fields, requested
count and mapping status. At most 256 directory records for the mapping query
(diagnostic limit, not a console limit); never read the directory array.
No user ID, strings, icons, message contents, system value, error code, magic,
addresses or raw read errors in this line. Active descriptor only; opaque
pointer presence is not pointee validation. This is not a production Open
validator. Earlier CLI trace remains separate. No front, host, profile,
script or save behavior changes.

## Tests

New CPU controls (`startup_dialogs/tests/save_dialog.rs`), no pre-change
success claimed. All seven passed:

* List layout, requested count and array mapping without reading names,
  user or payloads; empty list + new item vs no new vs absent items.
* Active message descriptors across modes 2–5; inactive and content pointers
  never followed.
* Null, overflow, truncated request, wrong full-width sizes, invalid mode/display;
  truncated items/new/message, invalid options, short directory array and
  excessive count. No nested reads on failed headers.
* Disabled/exhausted samples perform no queries or reads; mapped but unreadable
  field reports only a fixed reason. Registered Open still refuses by name,
  UpdateStatus stays initialized and no result is available.

## Verified

Mac lift, CPU only. No device/game or dump access. Sequential 600 s per Cargo
PID, `PYTHONDONTWRITEBYTECODE=1 /usr/bin/python3` subprocess waits, opt-ins
unset. One-minute / five-minute / fifteen-minute load at launch. First focused
compile 30105 load 1.23/2.97/4.43 exit 101 E0716: captured a borrow of the
temporary library list. Fixed by copying the static library reference before
closure capture. `cargo fmt -p os` and `git diff --check` clean. Wrapped
lengths 199 / 196 / 247. Windows CPU rerun: same first two Cargo lines.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p os --lib save_dialog
cargo test --locked -p os
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo build --release --locked -p cli --bin psxrs-build
```

| Gate | PID | Load | Wall s | Exit | Result |
|---|---:|---|---:|---:|---|
| Focused | 30164 | 1.37/2.72/4.23 | 4.87 | 0 | 7 passed |
| OS | 30169 | 1.74/2.78/4.24 | 36.50 | 0 | 560 passed, 0 ignored |
| Format | 30779 | 6.34/3.81/4.56 | 14.49 | 0 | clean |
| Clippy | 30798 | 7.93/4.29/4.72 | 7.59 | 0 | existing translator manifest unused runtime warning |
| Host | 31130 | 9.29/4.64/4.84 | 18.86 | 0 | release built |

All six PIDs verified gone. Release host SHA-256
`f36443d5d6aac36ee56c2e8d777a21d9c60c884c812751beb86ad5969a9dfe95`.

### Separate grant — command and procedure

One unmeasured M2 Ultra Mac lift, patched MoltenVK, 720 s + 60 s cleanup,
one bounded supervisor and control issuer as in FLMAC-SAVE. New private
0700 outside-Git `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/<unique>/game`.
Verify above host, v2 `9d43da74…` image and `f91cd39a…` manifest, title and
patch, free users and exclusive lock. APFS cache-only clone of `638a9299…`
seed, swap back and verify inode and hash after exit on every path.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

Repeat calibrated ramp steps 1–62, 11 s neutral, capture Circle objective,
Options ~0.20, inspect retained pause capture. Only if Save Game visibly
selected, Cross ~0.18 once. Require the structural sample, original refusal,
trace accounting and no mount side effect. Respect capture recovery and
progress bounds, stop on fatal/hang/loss/reset/freeze. Socket quit, G40,
PID and lock cleanup; no relaunch, profile, overwrite or restore.

### Granted live mode probe — `f05ebdba`, 2026-12-13

**LIST + SAVE, zero existing rows requested, one new-item descriptor.**
The command and procedure above were subsequently granted and executed
once, unmeasured, Mac lift. Private empty 0700 ROOT, umask 077:
`/Users/chris/Projects/FLMAC-SAVE-local/mode-f05ebdba-01/game`.
Stopped root retained. Evidence relative to its parent. No rebuild,
relaunch, profile access, overwrite or save restoration.

* Single supervisor and control issuer **31265 exit 1** on the named
  refusal, verified player **31278 exit 0** after socket quit, 390.691 s.
  `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3` with QuietRun,
  single approval via private FIFO after visual inspection. Load
  2.39/3.24/4.13 at launch, WindowServer, Terminal and screen sharing
  present. 720 s + 60 s cleanup, 2 s status, 60 s no-progress bound,
  1,557 checks. No recovery, deadline, observed hang, reset, loss, freeze
  or forced kill. No inherited PSXRS/VK/DYLD overrides.
* Host SHA above, v2 `_lx_request_stop_v2` export, manifest title CUSA00575
  base + patch and lift backend, image `9d43da74…20d0`, manifest
  `f91cd39a…8d45`, ICD `ca22418e…`, driver `4b720b6d…` verified. Both
  worktrees free before and under atomic `psxrs/build/gpu.lock`. APFS
  cache-only clone and `renamex_np(RENAME_SWAP)`; original, clone, active
  seed and restored tree SHA-256 all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** restored, wrapper `cfacb28a…2628` and hashes
  rechecked; used clone **34175995** retained as `used-cache`.
  `player.out.txt:359,373–374,386,404,2573`: patched MoltenVK 1.4.2 psxrs,
  M2 Ultra; 70,920,416 bytes loaded in 139 ms, 5,324 modules and 1,268
  graphics/430 wave keys queued in 1,091 ms. Ten new graphics keys checked
  during observation; 70,931,632 bytes saved to clone. Fourteen primitive
  restart warnings `:378–383,397–403,405`, no `[mvk-error]`.
* Steps 1–62 through 034 stopped, then 11 s neutral. Inspected retained
  035: pier, **PRESS AND HOLD ○ TO RUN AT LIGHT SPEED**. Options ~0.20
  at +374.29, 036 pause delivered +377.20. Inspected **OPTIONS → SAVE DATA**
  with **Save Game — Press ✕** highlighted above New Game and Load Game;
  ○ Back. Only then one Cross ~0.18 at +390.05 (`steps.jsonl:1586–1797`;
  `game/run.log:1524,1590,1638,1643,1657,1724`; guest pad reads
  `player.out.txt:2455–2456,2532`, buttons 0x8 and 0x4000). Last status
  8,780 flips and accepted presents, 17,785 submits. 36 in-process captures,
  36 written replies. SHA-256 `035-objective.png`
  `f7c4e1d1ec4b4332e324899e144e4cb90e96cba84c9115bc30f90bbc31f6cc47`,
  `036-pause.png`
  `94043f06062ea42a52f72db2186d0751a0039769796dae7acd2bf3fd41cbb736`.

`player.out.txt:2536`, only sample (wrapped here):

```text
save-dialog sample=1/4 mode=1 display=1 animation=true user=false system=false
error=false progress=false user_data_set=false option_back=absent detail=list
items=present title_id_set=false dirs=true slots=0 span=empty new=present
new_title=false new_icon=true icon_size_set=true focus=4 focus_dir_set=false style=0
```

`dirs=true` is a non-null array pointer with **zero** entries. No names or
icon bytes were read. Presence is not proof of valid image data. No title
override or custom new-item title. Absent option uses the reference Back
default (`savedatadialog_ui.cpp:631–645`); focus 4 (latest) falls back to
row 0 with no existing entries (`:582–604`). No system UI was shown.

`player.out.txt:2–7,387–394,2533–2539,2540–2562`: 40 save-trace lines,
all 22 summaries and footer, 11 attempts, 10 normal returns, one fault.
CommonDialogInitialize, SaveDataInitialize3 and SaveDataDialogInitialize
each returned 0. Seven DirNameSearch returns, four logged as 0, three
attempt/end pairs omitted (their codes unknown). Thread 24 attempted
`sceSaveDataDialogOpen` once at trace us 388733454 and faulted at 388733478:
`the front has no surface to show a dialog on`. `game/run.log:1727`
confirms the stop. Zero UpdateStatus/GetResult/Terminate, message/error
dialog, Mount2, transfer mount or other save calls. No `savedata` root or
files under data/temp/download; no save hashes or reload candidate.

Input cleanup clean. Quit acknowledged `quitting` at +390.337 supervisor s,
`player.out.txt:2563–2566` ID 1648, worker stop then surface destroyed
`:2571–2572` Unix 1797189896.731. `game/run.log:1741–1743`: front quit
+389.97, detach acknowledgement then shell close +390.20. **G40 true**
in supervisor and independent `play_close.summary` (analysis PID 31341
exit 0). Both run PIDs gone and lock absent independently verified.

## Unproven

UI interaction, cancellation, output writes, subsequent guest requests,
persistence and reload remain unverified. Clean quit is not save success.

### Smallest subsequent user-choice wave, coordinate first

The sample supports a narrowly gated **New Save / Back** flow. Require
LIST + SAVE, zero requested directories even if pointer non-null, new item
present, current title, supported options and a fresh isolated destination.
Validate animation and bounded icon size, mapped span and decoding before
publishing owned display data; use the default new-item label. Neither
existing-slot selection nor a follow-up confirmation mode was observed.
Reject unsupported shapes rather than infer a choice. Proposed files relative
to `crates/`:

1. `os/src/startup_dialogs.rs`, `startup_dialogs/save_dialog*`, `startup_common_dialog.rs`,
   `startup_hle.rs`, `reexports.rs` and focused tests. Per-run typed request
   and response channel, generation token, common service ownership, validate
   readable sizes, ABI, counts, mode, user/title, allowed slot set and
   required structures. Copy only owned display data; never expose guest
   pointers to UI. Reject unsupported modes and existing-slot writes by
   name. Open publishes RUNNING (2) only with a real consumer. UpdateStatus
   remains 2 until explicit choice, then 3. No blocking guest/UI handshake.
2. `build/src/cli/{play/run.rs,play/run/host.rs,lift_run.rs,lift_run/families.rs}`:
   connect the same channel to RunHost and the run's registry. Cancel on
   close; discard stale responses, preserve lifecycle stop order. No
   changes to the shared Python harness.
3. `front/src/model/host.rs` and `front/src/services/platform/macos/`
   `{message_loop,presses,adapter,capture}.rs`, `front/adapter/`
   `{appkit_panel.m,appkit_window.m,appkit_internal.h}` and focused tests:
   generic nonmodal in-window choice layer above the Metal view, matching
   in-process capture composition (current capture sees only the retained
   frame). Neutralize guest inputs and wait for release of the opening
   Cross. Route fresh pad/keyboard/control edges to visible New Save or
   Back, suppress through release, keep status/quit pumping. Never use a
   hidden default, automatic timer choice or nested modal wait.
4. On GetResult validate the whole output and non-null output spans for
   writability, aliasing and overflow before writing. Preserve pointers;
   echo userData, return mode, button 0, empty 32-byte directory if supplied,
   leave absent existing-save parameters untouched. OK only after New;
   USER_CANCELED on Back. Terminate frees service. Test cancellation first,
   then a separate empty-root new-slot grant. The title must perform its
   own mount and writes; verify hashes and later independent reload before
   claiming persistence.

## Slips

None.

## Questions

None.
