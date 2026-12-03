# W-PLAYER: the stop panel, sticks through the control pipe, and missing functions

## W-X9 G33 plan (2026-12-02, before code)

**Superseded 2026-12-03 by `X9-PRESENT.md` (P07a).** The recovered fixture is preserved;
the GPU0 choice and execution permissions below are historical, not current authorization.

Bounded slice on `wave-playability`, base `ff6da4c`, in `D:\Projects\psxrs-playability`.
Own GPU present/swapchain code and its tests only, plus this document. G33 reports four
`VUID-vkQueueSubmit-pSignalSemaphores-00067` messages in `present_in_window`.

1. Reproduce with a meaningful background/test-run window regression before changing product
   code. The existing `present_in_window` uses an ordinary foreground window, so use the
   existing front `TestRun` API in a GPU-owned test instead. Exercise repeated frames, blank
   flips, resizes/recreation, the stop panel and destruction. Select GPU 0 explicitly in the
   test (PCI `00000000:02:00.0`); the product currently hardcodes GPU 1.
2. Trace acquire -> submit -> present and retirement. The current single `drawn` semaphore is
   reused after a submit fence, which does not prove presentation has consumed it. Read
   Khronos's semaphore-reuse guide and normative lifetime rules; implement our own fix with
   image-indexed synchronization and account for recreation separately.
3. Expected files: `crates/gpu/src/services/platform/present/{swapchain.rs,mod.rs}`,
   focused synchronization/recreation modules and tests beside them, and GPU test dependencies
   if needed. GPU context extension setup only if presentation retirement requires it.
4. Acceptance: zero 00067 and zero new validation faults over repeated present/recreate loops,
   including resize and acquired-image ordering; unchanged frame counts, last-frame/panel
   behavior; GPU suite passes. Run focused validation first, then the relevant suite, fmt,
   workspace clippy/tests, release build and Python gate. Record exact commands and captures.
5. Before every device launch recheck `nvidia-smi`. Correctness may share the machine; GPU 1
   belongs to W-BATCH's title tests. Never use an owner's game GPU or send desktop input.
   Initial check: GPU 0 5% / 5291 MiB (desktop applications), GPU 1 0% / 134 MiB (Claude),
   driver 616.92; no game listed. This slice makes no speed or gameplay-completion claim.

Reference: https://docs.vulkan.org/guide/latest/swapchain_semaphore_reuse.html (read today).
The guide also warns that device-idle alone is not a normative presentation retirement proof;
that distinction must remain explicit in the implementation and report.

Branch `wave-player`, from main b821eb6.

## Plan (written before the code)

1. **The stop panel after frames.** First a real-window test on the unchanged code, then the
   panel presented through the swapchain by a thread of its own, if the swapchain is the cause.
2. **Sticks and triggers** through the control pipe, tested as far as `scePadRead`.
3. **Functions.** A new static import diff of each source. Then batches: G14's items,
   Neptunia's small functions, those that most titles need, and X8's gaps.

## 1. The stop panel

**Cause (proven on a real window, with the player's code unchanged).** The same quiet window
showed its painted panel before its first frame, its frames while they went on, and **the last
frame after the stop**. `run.log` shows that the window had been given the reason by then. So a
window that has had a swapchain shows the swapchain's picture, and not what GDI paints.

**Fix.**

- The window's painter draws into memory (`front`, `canvas.rs` and `paint.rs`). The picture is
  copied to the window, as before. Once the run has stopped and its swapchain covers the window
  (a blank flip is enough), each paint also hands it to the host.
- `gpu::Host::show_panel` presents it through the swapchain from an image of its own, at the
  window's size. From then on, frames and blank flips are not shown or counted, so a late one
  cannot cover the panel. A late frame still becomes the last frame that captures give.
- A thread presents it (`cli/play/panel.rs`), so **the window's thread never waits for the
  device**. It shows the newest picture, and tries again every 250 ms while the window cannot
  show it (it is minimised, or its size has just changed). It waits a second at most for a back
  buffer. The first error (a lost device, for example) ends the thread, and is printed on
  stderr. `status` and `run.log` then say so. The panel is still painted with GDI, and is likely
  hidden, so the reason is in the logs.
- A resize, fullscreen or a change of DPI repaints the window, and so shows a new picture.
- **Text.** It is as large as the screen's scale asks (20 pixels at 96 DPI), and made smaller, down
  to 14 pixels, so that all of it fits. The icon gives up space first, down to a quarter of the
  window or its own height, and is hidden if there is still no room. If the text does not fit at
  14 pixels, its middle is cut, and its last 400 characters are kept (the log's path is there).
  This also changes the panel's look before the first frame. The F1 help's text was not changed.
- **The reason is whole, with the log's full path.** A missing function's details were left out
  before, and a normal run's log was only "beside the game". If the run's thread panics, the
  panel now says so; before, it went on saying that the game was running.
- **`status` has a new line, `window_shows`,** before the `test_run` lines: `panel`, `frames`,
  `last_frame (...)` or `panel (the run has stopped; captures give its last frame)`. Changes are
  also logged. Captures still give the last game frame once there is one, and not the panel.

The player's host has no code for one console only, so PS4 and PS5 runs, and every kind of end
(the guest's exit or crash, or a refusal), take the same path: the run's thread ends. **No title
was run.**

### The stop panel's window test

`crates/build/tests/stop_panel_window.rs`, opt-in, each scenario in its own process. Use it only
when no title, game or device test is running. It does not look for games other than
`lift-image.exe`, or at the GPU. Like `test_run_window`, it ends itself (exit code 99) if the
foreground window changes. From the repository, in PowerShell:

```powershell
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'; $env:PSXRS_STOP_PANEL_WINDOW = 'frames'; cargo test -j 4 -p cli --test stop_panel_window a_run_that_stops_after -- --nocapture; Remove-Item Env:PSXRS_STOP_PANEL_WINDOW
```

For the other scenario, use `no-frames` and `a_run_that_stops_before`. Each ran once (GPU 1,
1280 x 720 window, 288 DPI), and the captures of the stop and both resizes were looked at:

| Capture (`PrintWindow`) | Unchanged player code | Now |
|---|---|---|
| before the first frame | 390 text texels | 10,497 (larger text) |
| while frames go on | 0 | 0 |
| **after the stop** | **0: the last grey frame** | **48,380: the panel** |
| after a late frame and a blank flip | - | 48,380 |
| after 50 repaints and a DPI message | - | 48,380 |
| made smaller (864 x 397), then larger (1664 x 847) | - | 10,815, then 48,380 |
| the last game frame (as the player captures) | - | 320 x 180, grey |
| a stop with no frame | - | 10,497 running, then 48,380 |

The "unchanged" column is an earlier version of this test, with no panel code, run in this
worktree before any product file was changed. The run's end in the test is made up: a refused
flip, then the stop. **Not tried:** a real fullscreen switch, a real move to a screen with
another scale, a minimised window, a device that is really lost (the thread's handling of the
error is tested without one), and the player's own `RunHost`, which the test's host copies.

## 2. Sticks and part-pressed triggers through the control pipe

`press <inputs>[~seconds]` and `release <inputs>`, with the inputs joined by `+` in any mix:

| Input | Meaning |
|---|---|
| `Cross`, `L2`, ... | a button, as before |
| `LUp`, `LDown`, `LLeft`, `LRight`, and the same with `R` | a stick, all the way on one axis |
| `L<x>/<y>`, `R<x>/<y>` | both axes of a stick, each -1 to 1, with y up: `R0.5/-0.25` |
| `L2:<n>`, `R2:<n>` (or `ZL:`, `ZR:`) | a trigger, part way: above 0, up to 1 |

- **nxrs's words are used for the sticks** (`src/os/src/input/script.rs` at `780b0b5`; there is a
  `PROVENANCE.tsv` row). Here upper and lower case are the same. nxrs has no word for a
  part-pressed trigger, so `L2:<n>` is ours. nxrs also releases a press after 0.15 s by default,
  and here a press without `~seconds` is held, as it already was for buttons.
- **Values.** A stick's value gets nxrs's range and rounding, and then the conversion that real
  XInput sticks have: -1 is 0, 0 is 128, 0.5 is 192, 1 is 255, and y is turned over. A trigger's is
  `n x 255`, rounded. There is no dead zone. A pull does not press the trigger's button: for both,
  use `L2+L2:0.5`. **The button alone still reads as a full pull (255),** so a pull that rounds to
  0 is refused. To end a pull, use `release`.
- **Holding.** `~seconds` is 30 at most. The pipe takes one command for each connection, and
  **buttons stay held when the client goes away, so sticks and triggers do too**. Nothing resets
  them. A release goes by axis, whatever the value: `release L0/0` centres the left stick, and
  `release LUp` only its y. A timed release also ends a newer press of the same axis, as it does
  for buttons.
- **Refused by name, with no effect at all** (not on the buttons beside it either): a value that
  is out of range or not a number, an axis given twice (`LUp+LDown`), and an unknown word.
- **Real pads are not changed.** With nothing held, their axes pass through as they were. A held
  axis takes the place of the real one, whose last value comes back when it is released. A quiet
  run opens no controllers, so there only the pipe moves them.
- **The log** has the command, and a line with all the axes as they are sent on
  (`input: control axes left 128,0 right 128,128 L2 0 R2 128`). The pipe's `help` and
  `quiet_play.py --help` (`--at`) explain the words.

**Tests.** `input/tests/scripted_axes.rs` (5): each direction; 201 positions of a stick, each the
same byte as an XInput stick's there; the triggers; the refusals, and the words that are left to
the buttons; holding over a real pad's axes, and letting go. `front/.../tests/press.rs` (2): the
grammar, the timed release and the refusals. `cli/tests/pad_route.rs` (1 more): the words, as far
as what `scePadReadState` writes (centre, near the centre, part way, full, with buttons).
`os/tests/pad_axes_queries.rs` (2): all 256 values of each axis through `scePadRead` and
`scePadReadState`, with a PS4 title's functions and with a PS5 title's (they are the same two
functions); a part-pressed trigger beside its button. `scripts/test_quiet_play.py` (2 more): the
help, and a command sent as it was given. The old code refuses all of these words as unknown
buttons, so the new tests cannot pass on it (not run: their functions do not exist there).

**On a real window** (W-QUIET's window test, run once): the pipe's
`press LUp+R2:0.5+Cross~0.1` reached the host as left 128,0 and R2 128 with Cross, and all were
released 0.1 s later. `press L0.5/-0.5` was still held 0.3 s after its client had gone, until its
release. `press Cross+L2:2` changed nothing. `status` said `pads none`, and every change came
from the pipe. **No title has read these values.**

## 3. Missing functions

**The import diff** (`psxrs-build bringup`, at main 9d79963, before the batches; 705 functions
registered). It only reads the titles. The listing (name, size, time) of all 36,589 files in
`P:\Games\PS4\DUMPS` and in Tetris's folder on `E:` was the same before and after.

| Title | Source | Covered | Missing | Of those, GnmDriver or AGC |
|---|---|---|---|---|
| Neptunia | folder | 313 | 258 | 96 |
| Estival Versus | folder | 354 | 216 | 40 |
| Burst Re:Newal | folder | 381 | 177 | 80 |
| Peach Beach Splash | folder | 374 | 144 | 77 |
| Gravity Rush 2 | patch over base (the base's counts are the same) | 361 | 406 | 65 |
| Bullet Girls Phantasia | update (the base's counts are the same) | 313 | 304 | 96 |
| Gal Gun Double Peace | update (the base's counts are the same) | 273 | 205 | 47 |
| Tetris Forever (PS5) | folder | 247 | 228 | 210 |
| Samurai Maiden | both packages | not read then | not read then | - |

929 different functions are missing. Samurai Maiden's packages were refused at `0x10000`, field
`dirent`, until W-PKG's fixes (it is in "Where the import diff stands" below). Burst's and Peach
Beach's updates need an application package beside them.

**Order.** Only G14's ids 3 to 5 are recorded as asked for by a title (Estival). Burst's next
stop is libSceDepth, which is left out. No order is known for the rest of any title, and no run
is recorded for Bullet Girls or Gal Gun, so the rest goes by the number of titles.

### Batch 1: G14's `sceSystemServiceParamGetInt` (no import fewer: it was already registered)

- **2, 3, 4 and 5 are answered** (`startup_system_service/parameters.rs`): day, month, year; 24
  hours; the zone's minutes east of UTC without summer time; and whether it is summer time now.
  rps5e, AnyPS5-ps4 and PS4Recomp agree on the units and on the summer time rule, and titles add
  them up as UTC + zone + 60 minutes. The sum is the offset that Rtc's local clock uses. While a
  host zone's summer time is not one hour, 4 and 5 stop by name, because the references differ.
- **7 (parental level) is still refused:** the PS4 references answer 0, and rps5e (a PS5's)
  refuses it.
- **The two user names were not changed.** `PS4User` is not a user's name: it is what
  `sceSystemServiceParamGetString` gives for ids it does not know, from PS4Recomp (X5's recorded
  decision). rps5e and AnyPS5-ps4 refuse those ids (the former measured a PS5).
- **Tests:** three beside the code, with zones that are given to them (New York, Berlin, India,
  UTC and Lord Howe), and one through the registry. The last one fails on the old code.

### Batch 2: Rtc's texts, and what else Neptunia needs (4 functions)

The order in which titles would reach these is not known. Neptunia, Bullet Girls and Gravity
Rush 2 import `sceRtcParseDateTime` only from their NP toolkit, and Estival from its eboot.

- **`sceRtcParseDateTime`** (`startup_rtc/date_text.rs`, `date_text/`, `text_calls.rs`): the
  standard RFC 3339, RFC 2822 and asctime texts as a UTC tick. **The zone is subtracted.**
  shadPS4Plus adds it. Against that: rps5e, AnyPS5, AnyPS5-ps4 and PS4Recomp subtract it;
  pspautotests' expected results
  ([convert.expected](https://github.com/hrydgard/pspautotests/blob/master/tests/rtc/convert.expected))
  have `07:12:15.00+01:00` as `06:12:15`; a PS5 (13.60) subtracts it from an RFC 3339 text
  (AnyPS5's notes); and both RFCs define it so. **The RFC 2822 offset has no console result of
  its own.** It is settled by the RFC and by those four, and shadPS4Plus's sign is wrong in its
  RFC 3339 code in the same way. The same results settle the refusals (no zone, a space for the
  `T`, no weekday, extra spaces) and the whole weekday. A shadPS4 fork also made this change,
  without console evidence ([kaaburgh/shadPS4 #24](https://github.com/kaaburgh/shadPS4/pull/24)).
  Looser forms stop by name (the list is in the module), because the references differ on them.
- **`sceRtcGetDayOfWeek`:** the four references that were read agree, for years 1 to 9999.
  Later ones depend on the title's SDK version, and stop by name.
- **`sceRtcFormatRFC2822`:** the four agree, and so does the one format in pspautotests. Zones
  that they write in other ways or refuse, and years outside 1000 to 9999, stop by name.
- **Skipped in Rtc, because the references differ:** `sceRtcTickAddMonths` and `...AddYears`
  (shadPS4Plus starts from the destination's tick, and 29 February and results out of range
  differ); `sceRtcConvertUtcToLocalTime`, `...LocalTimeToUtc` and `sceRtcFormatRFC2822LocalTime`
  (shadPS4Plus applies the zone's summer rule at all times, and rps5e and AnyPS5-ps4 take the
  offset at that moment).
- **`sceNpUnregisterStateCallbackForToolkit`** (`startup_np_account/toolkit.rs`): AnyPS5 and
  PS4Recomp agree (0, or `0x80550009` when nothing is registered). A callback now stays
  registered after it has been told once. Before, the module only kept it until then.
- **Left failing by name:** the in-game message calls (only PS4Recomp has code for them, and its
  `Terminate` and `Prepare` answer 0 and do nothing); `scePthreadAttrGetstack` (a running
  thread's stack address is not kept); `sceKernelChmod` and `sceKernelUtimes` (our mounts keep
  no modes, and no times that can be set); `sceKernelMlock` (not studied).
- **Tests:** `rtc_date_text_queries.rs` (5: each settled form, with pspautotests' texts among
  them; the refusals and pointers; 24 forms that stop by name and write nothing; the formatted
  text, parsed back; the day of the week), and one more in `np_toolkit_queries.rs`. Before, the
  four calls stopped as "no sourced implementation" (not run on the old code).
- **Outside this wave's files:** `ps5_rtc.rs`'s `guest_text` is now `pub(crate)`.
- **Imports fewer:** Gravity Rush 2 3, Neptunia 2, Bullet Girls 2, Estival 1, Gal Gun 1, the
  others 0 (705 to 709 functions registered; the titles' files did not change).

- **Public sources read for this batch** (2026-12-01, through a page reader that quotes them):

| URL | What it shows |
|---|---|
| https://raw.githubusercontent.com/hrydgard/pspautotests/master/tests/rtc/convert.expected | the expected results of PSP tests: `sceRtcParseDateTime`'s texts and results named above, and the form `Mon, 30 Jan 2012 02:12:15 +0000` |
| https://github.com/kaaburgh/shadPS4/pull/24 | a shadPS4 fork changes the sign, because of the RFCs and the formatter; no console result |
| https://github.com/boykopovar/AnyPS5/pull/782 | AnyPS5 subtracts because of RFC 2822 and its own RFC 3339 parser; no console result |

### Batch 3: NP's older calls (3 functions; order not known)

- **`sceNpRegisterStateCallback` and `sceNpUnregisterStateCallback`** (Estival and Gal Gun;
  `startup_np_account/older.rs`): one callback, told once by `sceNpCheckCallback` that the user
  is signed out, before the `A` callbacks, and with no id. rps5e, AnyPS5 and PS4Recomp agree;
  shadPS4Plus does not have them.
- **`sceNpCmpOnlineId`** (Gravity Rush 2): shadPS4Plus, AnyPS5 and PS4Recomp agree.
- **Skipped, because the references differ:** `sceNpCmpNpId` (AnyPS5 refuses ids without its
  flag byte, such as the cleared id of a signed-out user, and compares the platform in another
  way); `sceNpCheckNpAvailability`, `sceNpGetParentalControlInfo`, `sceNpGetAccountId`,
  `...Country` and `...Language` (signed out or user not found); the reachability callbacks
  (told or never told); `sceNetCtlTerm` (whether it drops the callbacks).
- **Not added:** `sceNetCtlInit`, which would only return 0.
- **Tests:** `os/tests/np_older_queries.rs` (2). Before, the three calls stopped as "no sourced
  implementation" (not run on the old code).

### Batch 4: the dialogs' status (2 functions, for Gravity Rush 2; order not known)

- **`sceMsgDialogGetStatus` and `sceSaveDataDialogGetStatus`** (`startup_dialogs/status.rs`)
  answer what the two `UpdateStatus` calls do: 0, or 1 once the library is started. The
  references differ only on how a running dialog goes on. None runs here, because an open stops
  by name.
- **Test:** one in `dialog_library_queries.rs`: both calls, through each library's start, an
  open that stops, and its end. Before, both stopped as "no sourced implementation" (not run on
  the old code).

### Batch 5: AppContent with nothing installed (2 functions; order not known)

- **`sceAppContentGetEntitlementKey`** (Bullet Girls, Gravity Rush 2 and Gal Gun) **and
  `sceAppContentGetAddcontInfo`** (Bullet Girls; `startup_app_content/entitlements.rs`): no
  entitlement (`0x80d90007`), and PARAMETER for a null pointer. shadPS4Plus, rps5e and PS4Recomp
  agree on both, and AnyPS5-ps4 on the second. Before Initialize they differ, so it stops by
  name.
- **This is right only while psxrs installs no add-ons.** Some of these titles have DLC
  packages beside them in `DUMPS`. Nothing reads those, and `sceAppContentGetAddcontInfoList`
  already says that there are none. Installing add-ons would be a wave of its own.
- **Skipped, because the references differ:** `sceAppContentAddcontMount` (rps5e answers no
  entitlement, the others not found) and `...AddcontUnmount` (all differ).
- **Not done:** `sceAppContentTemporaryDataMount2`. Three references clear `/temp0` when asked to
  format it, and shadPS4Plus ignores that option. A second mount differs too.
- **Test:** `os/tests/app_content_queries.rs` (1). Before, both stopped as "no sourced
  implementation" (not run on the old code).

- **Imports fewer, measured after batch 5** (missing before batch 2, after it, and after batch 5;
  716 functions registered; the titles' files did not change):

| Title | Before | Batch 2 | Batch 5 |
|---|---|---|---|
| Neptunia | 258 | 256 | 256 |
| Estival Versus | 216 | 215 | 213 |
| Burst Re:Newal | 177 | 177 | 177 |
| Peach Beach Splash | 144 | 144 | 144 |
| Gravity Rush 2 | 406 | 403 | 399 |
| Bullet Girls Phantasia | 304 | 302 | 300 |
| Gal Gun Double Peace | 205 | 204 | 201 |
| Tetris Forever | 228 | 228 | 228 |

### Batch 6: Ngs2 with the title's allocator (2 functions, for Gravity Rush 2 and Gal Gun)

The order is not known. `ngs2/allocator.rs` and `ngs2/handlers.rs`:

- **`sceNgs2SystemCreateWithAllocator` and `sceNgs2RackCreateWithAllocator`** get their buffer
  from the title's handler. It is given the size (the same as the `QueryBufferSize` calls answer;
  each reference has its own sizes) and the title's data. **There is no alignment field,** and
  so nothing asks for one.
- **The two destroy calls** now free such buffers through the other handler, with the
  information as the first one left it. A system's racks go first, and then the system. rps5e
  and AnyPS5-ps4 agree on that, on clearing the caller's output, and on the handler's answer
  being the call's. They free the racks in different orders; here it is by handle.
- **Stops by name** (rps5e answers with a code, and AnyPS5-ps4 throws): no allocator or a
  missing handler, a handler that fails, and one that gives no buffer. Nothing is made then, no
  handle is written, and the freeing handler is not called. So does a rack that cannot be freed
  with its system (rps5e goes on, and AnyPS5-ps4 stops there).
- **The handlers are called with nothing locked,** because they are the title's code and may
  call the library. The information is in a slot of a mapped guest page that no other call
  uses. The slot is given back even when the call fails (a later commit, after the lead's
  review: before, such a slot was lost). Its test makes more calls that fail than a page has
  slots, and only one page is mapped.
- **Tests:** `os/tests/ngs2_allocator_queries.rs` (5): what the handlers are given, for a
  system and three racks; the order of the freeing, and nothing freed twice; the checks that
  come before a handler; a handler that fails or gives nothing; a freeing that fails; a buffer
  that the title supplied. In each, the handlers call the library. Before, both calls stopped
  as "no sourced implementation" (not run on the old code). **No title has called them.**
- **Skipped in X8's gaps, because the references differ:** `sceAudioOutGetPortState`. It always
  writes the volume, which is 127 in shadPS4Plus and AnyPS5-ps4, -1 in PS4Recomp, and 127 only
  for the controller's speaker in rps5e.

### Batch 7: POSIX forms of calls that are already here (3 functions; order not known)

- **`mkdir`** (Bullet Girls) **and `rename`** (Bullet Girls and Gravity Rush 2) are the
  `sceKernel` calls in the POSIX form: -1, and errno. Like `rmdir`, which only libkernel had,
  they are now in libkernel and libScePosix (`startup_file_tree.rs`). shadPS4Plus and rps5e also
  use one function for both forms of `mkdir` and `rename`. **What fails with which errno is X8's
  decision,** and shadPS4Plus differs in places (a null path to `mkdir` is ENOTDIR there and
  EFAULT here).
- **`sleep`** (Gal Gun; `startup_sleep.rs`): a u32 of seconds, and 0 at the end, since no sleep
  here ends early. shadPS4Plus and rps5e agree.
- **Skipped, because the references differ:** `sched_get_priority_max` and `...min` (256 and 767
  are the other way round, and rps5e checks the policy, as a PS5 does). **Not done:** the
  libScePosix sockets (`socket` to `select`), which need a decision about sockets (the list of
  waves below).
- **They stay in the mounts.** Both forms are one function, and `Vfs::resolve` checks each path
  before any folder is touched. Tested with `mkdir`, `rmdir` and `rename`, both forms, and both
  of `rename`'s paths (`os/tests/posix_tree_mounts.rs`):
  - a path that would leave its mount (`..` with either slash, a drive, a full host path) is
    refused by name, and so is a mount that is not there or not served;
  - the game's own folder (`/app0`) is EROFS, for a rename in either direction;
  - the game's folder, the mounted folder and one beside them are the same afterwards.

  A test run's `/data`, `/temp` and `/temp0` (both calls) and its saves are in its own folder,
  and a dump beside it does not change (`cli/lift_run/tests/families.rs`; the saves' folder is
  now chosen in `save_root`, by the same rule). **Not covered: a link that is already inside a
  mounted folder,** as in W-QUIET. It would have to be there already: a search of `crates/os`
  found no code that makes a link. Its calls to the host open, write, make, remove and rename
  files and folders, and the only link call that is registered is `unlink` (with its `sceKernel`
  form). That is a search of the source, not a test.
- **Tests:** `os/tests/posix_tree_queries.rs` (2): the three tree calls from both libraries,
  each with its errno, and `sleep`. Then the two above (1 each). Before, the three functions
  stopped as "no sourced implementation" (not run on the old code).

### Batch 8: the commerce and invitation dialogs' libraries (9 functions; order not known)

`startup_dialogs/online.rs`: each library's start, end, status and result. **Nothing can show
these dialogs, so their opens are not registered, and still fail by name.** No dialog ever runs,
and so a started library stays at "initialized".

- **Invitation** (6 titles: `Initialize`, `Terminate`, `UpdateStatus`, and `GetResult` or
  `GetResultA`): as the message dialog, it needs the dialog service and holds it. The result
  calls check for a start, then for a finished dialog. AnyPS5 and PS4Recomp agree (PS4Recomp's
  says it is a port of shadPS4's, so it is not independent of that). AnyPS5-ps4's calls are
  marked as not implemented, and a search of shadPS4Plus and rps5e found none of them.
- **Commerce** (7 titles: `Initialize`, `Terminate`, `UpdateStatus` and `GetResult`): it does not
  use the dialog service. rps5e, AnyPS5, AnyPS5-ps4 and PS4Recomp agree. They also agree on a
  result after a start (a null pointer is ARG_NULL, and then NOT_FINISHED). Before a start they
  differ, so it stops by name.
- **Skipped, because the references differ:** `libSceSigninDialog` (rps5e's codes are
  `0x8135....` and AnyPS5's `0x80b8....`, PS4Recomp accepts a second start, and shadPS4Plus's
  are stubs) and `libSceNpProfileDialog` (PS4Recomp takes the dialog service and AnyPS5 does
  not; shadPS4Plus only returns 0). **Not added:** the PS Store icon's three calls. There is no
  icon to show, and the references differ on bad positions.
- **Tests:** `os/tests/online_dialog_queries.rs` (3): both libraries' calls, in order, with
  the message dialog before, during and after the invitation library; nothing is written; the
  three opens are not registered. Before, the calls stopped as "no sourced implementation" (not
  run on the old code). **No title has called them.**

### Where the import diff stands (2026-12-01, after batch 8; 734 functions registered)

The listing of 36,589 files was the same before and after each pass (SHA-256 `F3E7D3E9...`), and
the same in all of them. "Unnamed" functions have a name neither in our tables nor in rps5e's
`merged_exports.tsv` (no other source was searched for their names). All others have a name there
but are not implemented. The counts of missing functions include both.

| Title | Before | Batch 5 | Batches 6 and 7 | Batch 8 | Of those, GnmDriver or AGC | Unnamed |
|---|---|---|---|---|---|---|
| Neptunia | 258 | 256 | 256 | **248** | 96 | 0 |
| Estival Versus | 216 | 213 | 213 | **205** | 40 | 0 |
| Burst Re:Newal | 177 | 177 | 177 | **173** | 80 | 0 |
| Peach Beach Splash | 144 | 144 | 144 | **140** | 77 | 0 |
| Gravity Rush 2 | 406 | 399 | 396 | **388** | 65 | 9 |
| Bullet Girls Phantasia | 304 | 300 | 298 | **290** | 96 | 0 |
| Gal Gun Double Peace | 205 | 201 | 198 | **194** | 47 | 0 |
| Tetris Forever (PS5) | 228 | 228 | 228 | **228** | 210 | 0 |
| **Samurai Maiden (incomplete)** | - | - | 504 | **496** | 96 | 21 |

- **Samurai Maiden's row is incomplete.** The diff reads 12 executables, and the 8 modules under
  `Media/` that the lead named are not counted yet. W-MODULES gives the whole counts,
  and has the module calls (`sceKernelLoadStartModule`, `StopUnloadModule`, `Dlsym`).
- **The unnamed functions:** Gravity Rush 2's 9 are all in `libSceSecure`. Samurai Maiden's 21
  are all in `Il2CppUserAssemblies` (which has 26 missing). That name looks like one of its own
  modules and not a system library, but this was not checked; W-MODULES' diff will show it.
- **Named, but not known:** `fJgP+wqifno` in `libSceDiscMap` (6 titles). Its name in our table is
  a placeholder, and the references differ on what it does. `ulobjmgr`'s two calls (3 titles)
  are named only in `merged_exports.tsv`. Only shadPS4Plus has code for them, which always gives
  object 0.
- 1,067 different functions (library and NID) are missing in all, with Samurai Maiden. Before
  batch 8, it was 1,076, or 913 without Samurai Maiden (929 at the start).
- **An import that is covered is not proven.** Its calls can still stop by name for some
  arguments, and no title has run through any of these batches.

**Missing functions by library** (after batch 7, except for the dialogs of batch 8, which are the
current counts). GnmDriver and AGC are in the table above, and there are many other small ones.

| Library | Neptunia | Estival | Burst | Peach | GR2 | Bullet | Gal Gun | Samurai | Tetris |
|---|---|---|---|---|---|---|---|---|---|
| libkernel | 12 | 11 | 9 | 11 | 21 | 12 | 12 | 21 | 11 |
| NpTus | 41 | 19 | - | - | 17 | 41 | 12 | 41 | - |
| NpMatching2 | 18 | 15 | 10 | 12 | 15 | 18 | 5 | 18 | - |
| NpScore | 13 | 10 | 6 | 7 | 14 | 13 | - | 13 | - |
| NpUtility | 10 | 17 | - | - | 17 | 10 | 10 | 10 | - |
| NpWebApi | 11 | 16 | - | - | 14 | 11 | - | 11 | - |
| NpManager | 8 | 9 | 1 | 1 | 15 | 8 | 4 | 8 | - |
| NpAuth | 5 | 3 | 5 | 5 | 3 | 5 | 5 | 5 | - |
| NpTrophy | 5 | 3 | 1 | 1 | 4 | 5 | - | 5 | - |
| NpCommerce | 3 | 1 | 4 | 4 | 1 | 3 | - | 3 | - |
| InvitationDialog | 1 | 1 | - | - | 1 | 1 | 1 | 1 | - |
| ImeDialog | 6 | 5 | 5 | 5 | - | - | 4 | 5 | - |
| SigninDialog | 5 | - | - | - | 6 | 5 | - | 5 | - |
| NpProfileDialog | 5 | - | - | - | - | 5 | 5 | 5 | - |
| WebBrowserDialog | - | - | 6 | 6 | - | - | - | 4 | - |
| Net | - | 2 | - | - | 23 | 4 | 23 | 22 | - |
| libScePosix | - | - | - | - | 8 | 13 | 12 | 23 | 1 |
| Http and Ssl | 2 | 1 | - | - | 25 | 4 | 7 | 26 | - |
| AppContent | - | 2 | 2 | 2 | 2 | 11 | 3 | 7 | - |
| SystemService | - | 3 | 2 | 2 | - | - | - | 9 | - |
| VideoOut | 2 | - | - | 2 | - | - | 2 | 3 | - |
| Camera, Depth, Hand, HandTracker | - | 22 | 31 | - | - | - | - | 8 | - |

### Proposed waves (nothing was started)

**No order is known from runs,** except where one is given. Sizes are the number of different
functions in the last import diff, then the evidence for how hard they are. Reference lines are
counted with `wc` and include comments and, in rps5e's files, tests; "stubs" counts shadPS4Plus's
STUBBED lines, and "marks" AnyPS5's and AnyPS5-ps4's "not implemented" marks, by a search.
**This counts code. It doesn't show that the code is right or that the references agree.**
Small, medium and large are judgements from those counts.

1. **Signed-out online services.** NpTus 62 (6 titles), NpScore 29 (7), NpMatching2 26 (8),
   NpWebApi 22 (5), NpUtility 22 (6) and NpManager 20 (8) different functions.
   *Evidence:* all would answer "signed out", so each library needs its own order of checks.
   shadPS4Plus's NpScore has 51 stubs in 364 lines and its NpWebApi 99 in 671. AnyPS5 has no
   marks in NpTus (1,151 lines) and NpScore (588), and 39 in NpMatching2. AnyPS5-ps4 has 32
   in NpTus and 29 in NpMatching2. *Size:* large; one library per batch, NpTus first (most
   titles and functions). *Needs first:* one set of request states, as X8's NpManager has.
2. **Sockets and HTTP without a network.** Net 31 different functions, `libScePosix`'s socket
   calls 15, Http 29 and Ssl 11, mostly for Gravity Rush 2, Samurai Maiden and Gal Gun, and some
   for Bullet Girls. *Decide first* whether a title gets host sockets, loopback sockets
   inside psxrs, or only sockets that can't connect. X8 made the last choice for its four
   calls. *Evidence:* rps5e's `net.rs` has 4,936 lines, and shadPS4Plus's `net.cpp` 182 stubs
   in 1,916, its `http.cpp` 112 in 971. *Size:* large, and it also affects safety (a title
   that could reach the network). Don't start it without the owner's decision on that.
3. **Dialogs that are shown.** ImeDialog 6 (6 titles), and the opens of message, save, error,
   commerce and invitation dialogs; Signin 6, NpProfile 6 and WebBrowser (3 titles). The missing
   part is a surface to show a dialog on, and text entry. W-PLAYER's stop panel presents text
   through the swapchain, but takes no input. *Evidence:* for ImeDialog alone, rps5e has 1,192
   lines, AnyPS5 1,280 and shadPS4Plus 772. *Size:* large; the surface first. Then ImeDialog,
   and the opens of the other libraries. *Settle first:* the sign-in and profile dialogs'
   codes (batch 8).
4. **Add-ons and temporary data.** AppContent 11 (Bullet Girls 11, Samurai Maiden 7). *First,*
   a reader of installed DLC in `crates/package` (some titles have DLC packages beside them).
   *Settle* `AddcontMount`/`Unmount` and what `/temp0`'s format option clears (batch 5).
   *Evidence:* rps5e 669 lines; shadPS4Plus 31 stubs in 528. *Size:* medium. **Until then,
   answering "no add-ons" stays right only because none are installed.**
5. **One map of guest memory.** `sceKernelVirtualQuery` (Neptunia, Peach, Bullet Girls, Samurai
   Maiden), `sceKernelBatchMap` (Neptunia and Peach), `ReserveVirtualRange`, `IsStack`,
   `ReleaseFlexibleMemory`, `SetVirtualRangeName` and `munmap`, and `scePthreadAttrGetstack`/
   `Setstack` (they need each thread's stack). *To check first:* which parts of psxrs keep
   records of mapped memory, and whether these calls need them in one place. Neither that nor
   the references were studied. *Size:* not estimated. No run is recorded as stopping at them.
6. **GnmDriver:** the section below, after W-BATCH.
7. **Trophies' text.** NpTrophy 5 (`GetGameInfo` in 7 titles). *Needs* each trophy set's text
   from `TROPCONF.ESFM`, which is encrypted. *Evidence:* shadPS4Plus's has 1,257 lines (77
   stubs). *Size:* not known until it is clear whether that file can be decrypted.
8. **Fibers.** 6 functions (Bullet Girls and Gravity Rush 2): they switch stacks inside lifted
   code. *Evidence:* shadPS4Plus 574 lines, rps5e 708, AnyPS5 805 (no marks). *Size:* few
   functions, but probably changes to both backends' runtimes (not checked). Try it with one
   small program first.
9. **Media and text:** Gravity Rush 2's PngDec 5, JpegDec 5, JpegEnc 4, Json2 24, Font 19 and
   FontFt 2; Gal Gun's Voice 12; and Audio3d 13 (Gravity Rush 2 imports 12 and Samurai Maiden 7,
   6 of them the same). *Evidence:*
   rps5e's PNG decoder has 1,304 lines, its JPEG ones 600 and 1,115, its Audio3d 920; AnyPS5's
   Font has 7,057 (85 marks), and its Json2 4,134 (88 marks). shadPS4Plus's Voice has 30 stubs
   in 202 lines. *Size:* PNG and JPEG are separate and medium. Audio3d, Font and Json2 are each
   large. Do them when Gravity Rush 2 is the title that is worked on.
10. **Samurai Maiden's own libraries, after W-MODULES:** Hmd 22 and VrTracker 15 (and it has Move
    7), Ajm 12, 8 of AvPlayer's, save data memory 4, AudioIn 4 and Remoteplay 3. *Find out
    first* whether the title can start without VR. *Size:* not estimated; no reference was
    read for it.
11. **Small ones:** VideoRecording 8, GameLiveStreaming 9, VideoOut's output mode (HDR, and
    Neptunia's and Peach's two), DiscMap and `ulobjmgr` (above), `libSceSecure` 9 (no names),
    and Camera 11 with Hand, HandTracker and Depth (Depth was left out of this wave).

### What remains of this wave's list

- **G14:** `ParamGetInt` id 7. Its other items (see the ledger) are still open.
- **X8's gaps:** `docs/waves/X8.md`, "What is still missing (W-PLAYER)".
- **libkernel calls that all nine titles import** (`signal`, `getrusage`, `sceKernelMlock`,
  `__pthread_cxa_finalize`, `__elf_phdr_match_addr`): not studied, and they come after those that a
  run stops at. **Being imported by all titles is no reason to return success.**
- **Skipped, because the references differ:** what each batch above lists.
- **Not settled:** `sceKernelReleaseFlexibleMemory`, and the two music player calls (every
  reference that was read only returns 0).

### G16: `CondDestroy` refused a condition that nobody was blocked on any more

W-BATTLE's gate failed once at `a_condition_wait_frees_and_retakes_its_mutex`, where
`scePthreadCondDestroy` answered `0x80020016`. **Our code had a fault, and the test could reach
it because of a check that was wrong.**

- **The fault:** a thread that a signal or broadcast had woken still counted as a waiter until it
  ran, and so a destroy right after the signal was refused. In shadPS4Plus the signal takes the
  thread out of the condition's queue, and in rps5e each waiter has a wake count of its own.
  POSIX lets a condition be destroyed when no thread is blocked on it (what is said here about
  POSIX is general knowledge, and its text was not fetched). shadPS4Plus, rps5e and AnyPS5
  don't check for waiters at all. **The destroy alone could not be changed:** the woken
  thread looked its condition up again. With it gone, its wait would have answered EINVAL
  without the mutex, and with a new condition at the same address it could have slept on.
- **The fix:** each wait has its own flag, which a signal sets as it takes the waiter out of
  the queue. A woken thread never looks the condition up again (`startup_cond_waiters.rs`,
  `startup_cond_wait.rs`). The order of the wakes and what a timeout does are as before.
  **A condition with a blocked thread is still refused** (X6's rule, and its test is the same).
  Neither POSIX (undefined there) nor the references settle that, and it was not changed.
- **Wake-ups that nobody asked for:** a host wake-up of this kind never ended a wait, before or
  now. POSIX allows a wait to return early. No path was found for it in shadPS4Plus's wait,
  and rps5e's loops, as ours does. So a title does not see them.
- **The test's fault:** it took the third sleep for the wait for the mutex, but a wake-up that
  nobody asked for adds a sleep on the condition. The test then destroyed the condition before
  the signalled thread ran. It now looks at where the last thread fell asleep, and fails if
  that does not become the mutex in time (before, it went on).
- **Made to happen:** in a scratch copy of the old code, a forced wake-up before the signal gave
  the same answer in its second round. The same test body on the fixed code passed 5 times
  200 rounds. **Not forced,** on the old code: 17 of 800 runs of the test program failed, all
  with this test. With the fix and the new tests, 0 of 800 did (8 programs at a time, with the
  destroy and stress tests beside it, Below Normal, on a PC that was also used by others).
- **New tests** (`tests/sync_destroy.rs`, 2): a woken thread that has not run yet, its condition
  destroyed and a new one at its address, with and without a time limit, for a signal and
  for a broadcast (it fails on the old code with `0x80020016`); and 20 wake-ups that nobody
  asked for, which end no wait, with the destroy refused (this one passes on both).
- **No title is known to have met this fault.**

### G17: `a_wake_releases_the_count_it_names` could hang for ever

**The test was wrong, and not our code.**

- **Our wait cannot lose a wake.** It compares the word, joins the queue and falls asleep in
  one hold of the sleepers' lock, and a wake takes the same lock. AnyPS5 does this with one lock
  too (`WaitOnKeyLocked`), and rps5e uses the host's wait-on-address, which compares and sleeps
  in one step. A thread that comes after the only wake, with the word unchanged, sleeps on in
  all three.
- **The test** gave three threads 100 ms to fall asleep, woke them once, and joined them without
  a limit. One that came later slept for ever. **Made to happen:** with the old test's second
  half in a scratch copy, and one of its threads 500 ms late, two ended and the third never
  did (stopped at 30 s). The new test passes with the same delay.
- **Now** each thread's arguments say when the wait reads the word for the first time. That is
  under the sleepers' lock, so a wake after it finds the thread asleep. Each result comes
  through a channel with a limit of 20 s, so a failure is reported and cannot hang. After the
  wake, a stop ends the others' waits. A wait looks for its release first, so one that was
  released too many would answer 0. It does this for 1, 2 and all of three, with and without
  a timeout (the old test's timed half relied on 400 ms). The timeouts running out is still
  tested by `an_equal_word_times_out`.
- **It still finds the fault that it is for:** with a product (in the scratch copy) that wakes
  everyone, it fails in 0.5 s with "only the stop ends it: Integer(0)".
- **Under load:** 800 of 800 runs passed, 8 at a time at Below Normal, with other agents' builds
  running. The old test was not run in that way.

### Other tests that can hang

The workspace's Rust tests and `scripts` were searched for sleeps, `join`, `recv`, `wait`,
`output`, reads from pipes, scoped threads and loops that wait for something. Each wait for
another thread that the search found was read. The GPU code's waits for fences were not
searched, and compiled test programs that could run for ever by a translation fault (those run
with `output()` and without a limit) were not looked at one by one.

- **Fixed: `sync_cost.rs`** (opt-in, `PSXRS_UNLOCK_COST`). Its busy threads run until a flag
  that only the normal way out set. After a failed check, the scope waited for them for ever,
  so the failure never came out. A guard now sets it on every way out. **Made to happen:** with
  a check that fails in a scratch copy, the old test did not end (stopped at 60 s), and the
  fixed one failed in 1.2 s.
- **Not changed, because no late thread can make them hang:**
  - `event_queue_queries.rs` and `event_flag_semaphore_queries.rs` sleep 20 ms before an event,
    flag bits or a count. These stay until a late thread comes. **The semaphore's delete does
    not:** a late thread would fail its check with another code, but it would not hang.
  - `a_changed_word_releases_the_sleeper` and the two lifecycle stop tests (60 and 200 ms): the
    changed word and the stop stay too. A late thread passes without testing the sleep.
  - `condition_variables.rs` and `cond_wake_order.rs`: the waiter holds the mutex until it
    waits, and the signal needs that mutex.
  - The timed lock in `libc_and_loader_calls.rs` ends after 20 s. `startup_sync.rs`,
    `sync_stress.rs`, `sync_destroy.rs`, the panel's tests, `ps5_posix_thread_queries.rs`,
    `monitor_tests.rs` and `runner_threads.rs` wait with limits.
- **Not changed, because they could only hang if something else fails:**
  - `av_player_fixture`: joins a call back into the library, so a held lock would hang it.
  - `runner_protect.rs` (opt-in): reads the runner's answers and its end without a limit.
  - The opt-in window tests (`present_in_window.rs`, `title_fps.rs`, `test_run_window.rs`,
    `stop_panel_window.rs`): read the control pipe's answer and join the window's thread
    without a limit.
  - `scripts/play.py` waits without a limit for the process that it has just ended. That is in
    the harness, and not a test.

### No test ends a process by its ID (asked for by the lead)

`lift_child_end.rs` ended its guest with `taskkill /F /PID`, and by then that ID could have
been another process's. Nothing shows that this ever happened. Now:

- **The guest ends itself.** The test makes `guest-end` in the package's folder, and a thread
  of the guest calls `std::process::exit(1)`. Main is still waiting then and doesn't return,
  and nothing is written to `lift-run`. **This is `ExitProcess`, and not the forced
  `TerminateProcess` of before:** the file system and the pipe still see it end at once, but
  the end of a process from outside is not tested in this direction any more. The other
  direction (`lift-run` is ended and the guest goes too) still uses the child's own handle.
- **The same things are checked:** `lift-run` ends with code 1, and the guest is gone (its
  program can be removed, and that fails before it is asked to end).
- **`style.rs` refuses the program's name** in any `.rs`, `.c`, `.cpp`, `.h`, `.py`, `.ps1` or
  `.yml` file, in any case.
- **Both fail when they should.** In a scratch copy where `lift-run` goes on after its guest's
  end (`Event::PeerExit`), the first says "lift-run went on". A script there with the name
  in it fails the second.

### GnmDriver, for a wave of its own after W-BATCH (nothing was started)

These 65 functions are missing in at least five of the seven PS4 titles that were read. The
numbers before the names are how many titles import them. The references are shadPS4Plus
`gnmdriver/gnmdriver.cpp` (the line of each is given) and PS4Recomp
`libSceGnmDriver/ps4_gnmdriver.c` (which was only searched for nine of them, and has all nine).
**Only whether shadPS4Plus has code was checked, and not whether the two agree.**

- **Code of more than 8 lines (27), which is where a wave could start:**
  - 7: `DingDong` 287, `DispatchInitDefaultHardwareState` 410,
    `GetTheTessellationFactorRingBufferBaseAddress` 1001, `InsertPopMarker` 1028,
    `InsertPushColorMarker` 1040, `InsertPushMarker` 1063, `InsertSetMarker` 1089,
    `InsertWaitFlipDone` 1116, `MapComputeQueue` 1164, `SetEsShader` 1526, `SetGsShader` 1562,
    `SetHsShader` 1590, `SetLsShader` 1620, `UpdateGsShader` 2315, `UpdateHsShader` 2346
  - 6: `SetEmbeddedPsShader` 1405, `SetEmbeddedVsShader` 1474
  - 5: `DispatchDirect` 365, `DispatchIndirect` 382, `DispatchIndirectOnMec` 398,
    `DrawIndexIndirect` 479, `DrawIndirect` 594, `ResetVgtControl` 1280,
    `SetCsShaderWithModifier` 1372, `SetVgtControl` 1757, and
    `SubmitAndFlipCommandBuffersForWorkload` 2146 and `SubmitCommandBuffersForWorkload` 2165
- **Start with these 21 of the 27: in shadPS4Plus they only write command packets.** The packets
  define them completely, so they can be checked against the executor. This is from a search of
  each function for what it writes and what else it uses. They were not read one by one.
  - the markers: `InsertPushMarker`, `InsertPushColorMarker`, `InsertSetMarker`,
    `InsertPopMarker`
  - the shaders: `SetEsShader`, `SetGsShader`, `SetHsShader`, `SetLsShader`, `UpdateGsShader`,
    `UpdateHsShader`, `SetEmbeddedPsShader`, `SetEmbeddedVsShader`, `SetCsShaderWithModifier`
  - the dispatches: `DispatchDirect`, `DispatchIndirect`, `DispatchIndirectOnMec`,
    `DispatchInitDefaultHardwareState`
  - `DrawIndirect`, `DrawIndexIndirect`, `SetVgtControl` and `ResetVgtControl`

  Of the other 6, `InsertWaitFlipDone` writes packets with the address of a VideoOut label.
  `DingDong`, `MapComputeQueue` and the two workload submits use the queues, and
  `GetTheTessellationFactorRingBufferBaseAddress` answers an address.
- **8 lines or fewer, mostly one fixed answer (21). This is not evidence of what a console
  does:**
  - 7: `sceRazorCaptureImmediate`, `IsUserPaEnabled`, `DriverTriggerCapture`,
    `DriverCaptureInProgress`, `UnmapComputeQueue`, `MapComputeQueueWithPriority` (calls
    `MapComputeQueue`)
  - 6: `DriverTraceInProgress`
  - 5: `GetGpuInfoStatus`, `GetGpuBlockStatus`, `GetShaderProgramBaseAddress`,
    `GetShaderStatus`, `GetLastWaitedAddress`, `GetProtectionFaultTimeStamp`,
    `ValidateOnSubmitEnabled`, `ValidateGetVersion`, `ValidateResetState`,
    `ValidationRegisterMemoryCheckCallback`, `CreateWorkloadStream`, `BeginWorkload`,
    `EndWorkload`, `DingDongForWorkload` (calls `DingDong`)
- **Stubs in shadPS4Plus (17), which need another source:**
  - 7: `DebugHardwareStatus`, `DisableMipStatsReport`, `FlushGarlic`, `GetEqTimeStamp`,
    `InsertSetColorMarker`, `LogicalCuIndexToPhysicalCuIndex`,
    `LogicalCuMaskToPhysicalCuMask`, `RequestFlipAndSubmitDone`,
    `RequestMipStatsReportAndReset`, `SetGsRingSizes`, `SetupMipStatsReport`
  - 5: `DestroyWorkloadStream`, `DrawIndexMultiInstanced`, `DrawOpaqueAuto`,
    `GetNumTcaUnits`, `RequestFlipAndSubmitDoneForWorkload`, `SetWaveLimitMultipliers`

A packet writer is only useful once the executor runs its packets. So compute queues, the
tessellation and geometry stages, and indirect draws need work in the executor and renderer
too.
