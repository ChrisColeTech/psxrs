# W-FL60-SAVE-VERIFY — X9 Windows lift, a25993fd

Static plan only. Sole file: `docs/waves/FL60-SAVE-VERIFY.md`. Trace Windows registration,
rendering and capture, raw and injected input, status, supervision and teardown. Check Studio's
provisional `ChoicePrompt` API against the actual call paths. Propose the smallest visible
consumer and tests; await observed mode and API confirmation before implementation. No run,
build, package access or device grant.

## Decision and handoff

The proposed API fits Windows. Use a non-activating owned popup above the live Vulkan
window, not a modal loop or the stop panel. Two shared requirements matter: neutralize
buffered as well as current guest input at Open, and keep the title presenting while it
polls. The Windows UI cannot make a title that stops presenting pass strict supervision.

Evidence boundary: `37b62e25:docs/waves/FLMAC-SAVE.md`, “Visible action and first fault”:
035 Circle objective, Options ~0.20, 036 SAVE DATA with **Save Game** highlighted,
Cross ~0.18, Initialize 0, Open `4tPhsP6FpDI` refusal, no mount. Same refusal in
`crates/os/src/startup_dialogs.rs:103,175–180`. `f05ebdba:docs/waves/FLMAC-SAVE-DIALOG.md`
tests structural sampling only. LIST + SAVE, sole New item and Back enabled are a
hypothesis. Await the live request. Unsupported modes, unsafe existing-slot writes and
no consumer must refuse by name; no automatic choice. No Windows reproduction yet.

### Studio contract (shared OS, CLI and FrontHost)

* `front::model::host::ChoicePrompt` is reachable (`front/src/lib.rs:13`,
  `model/mod.rs:7`); no re-export needed. Owned `generation: u64`, `title: String`,
  `rows: Vec<String>`, `can_cancel: bool`, Clone/Debug/Eq/PartialEq work with the
  `&mut dyn FrontHost` in `message_loop.rs:18–39`. Defaults `enable_choices(&mut self)`
  false, `choice_prompt(&self)` None, `answer_choice(&mut self, generation: u64,
  row: Option<usize>)` false keep unrelated implementations inert. Nonblocking, no
  guest pointers or locks held across callbacks, Win32 messages or guest polling.
* Studio: allocate one channel per enabled RunHost before `window_ready` launches the
  worker (`build/src/cli/play/run/host.rs:87–89`, `play/run.rs:75–93`); pass its other
  end through Devices. System libraries and window share the player process (`run.rs:1–6`).
  No child IPC needed. Each generation immutable, unique for the run, bounded display text,
  nonempty rows **all selectable**, original displayed order. `Some(i)` indexes that order
  from zero; `None` means Back only if allowed. One atomic acceptance; reject stale,
  out-of-range, forbidden and duplicate answers. Withdraw on acceptance, guest close,
  termination or worker exit. `None` from poll must mean absent, not transient lock contention.
  Pending on quit must be invalidated by `quit_requested`, even if Back is disabled.
  No extra trait method needed if a lost surface can fail closed via existing shutdown.
  Disabled rows, distinct message bodies or required initial focus need richer metadata
  **only if observed**; never infer these from strings.
* Input handoff gap: `build/src/cli/pad_route.rs:26–65` updates individual fields;
  `os/src/pad.rs:106–119,154–174` appends history even on release. `pad/port.rs:81–114`
  drains history for Read but samples current for ReadState. Front releases alone cannot
  clear older Cross samples or cover the Open-to-UI-tick race. Studio should gate guest
  pad reads/updates at publication under the pad lock, retire queued pre-dialog edges,
  neutralize buttons/axes/touch and stale sensor motion while preserving connection and
  output, and resume from neutral. Ensure no queued dialog input reappears after withdrawal.
  Verify both read forms. Do not change ordinary sampling outside this handoff.

## Windows-only implementation map

Paths below relative to `crates/front/src/services/platform/` unless qualified. Register
Windows-only `choice`, `choice_window`, `choice_input` and `choice_capture` in `mod.rs`.
Keep policy pure, Win32 calls in platform, strings/limits in front constants. Split by
concern within 200 lines; update State literals in `window.rs:29` and `tests/window_state.rs:63`.

### Surface and pump

1. `window.rs:75–113`: after parent creation, show, update and a **successful** 16 ms
   SetTimer, prepare a hidden owned `WS_POPUP` with `WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW`,
   its paint resources and usable layout. Only then call `enable_choices()` immediately
   before `window_ready`. Failure leaves consumer disabled; false destroys unused popup.
   No process-global registration. Own it on the UI thread, keep paint data independent
   of parent State (synchronous re-entry, `message_loop.rs:70–81`). No parent disable,
   focus transfer, topmost flag or nested pump. `help_window.rs:12–38` does those focus
   operations and refuses tests, so cannot serve this role.
2. `commands.rs:13–51`: after close poll, before draining input, refresh generation;
   refresh also before each input/command and keyboard dispatch so the next item in a
   batch cannot answer an unseen prompt. Build a single opaque BGRA card using
   `canvas.rs:8–47`, Unicode text with literal ampersands, title, visible selected row,
   explicit confirm and conditional Back hints. Row zero highlight is not consent.
   Keep selection in view. Invalidate on change only. Center in owner client coordinates,
   track movement/size/fullscreen/DPI; hide and disarm when minimized or layout invalid.
   Popup procedure blits cached pixels for paint and print-client, rejects activation.
   Require successful visible paint for this generation before arming. On unrecoverable
   creation/paint failure report and close, never leave a hidden answerable prompt.
3. `commands.rs:95–100,152–162` and `actions.rs:82–99`: keep status, capture, quit,
   metrics and game diagnostics flowing. Append bounded scalar lines for generation,
   visible/armed, row count/index and Back policy; omit user text. Do not replace
   `window_shows`, runtime or frame fields. `closing.rs:8–35` hides/disarms once,
   calls normal quit, pumps detach then destroys windows. No extra cancel answer on
   shutdown, no WSI wait on UI thread. Keep Alt+F4, Escape and WM_CLOSE shutdown.

### Input ownership

* Use idle → opening → armed → draining. Track raw holds by source from **before**
  Open, independent of effective guest snapshot. On new generation consume the opening
  batch without answering, shield once and emit neutral guest state. Arm only after a
  visible paint, queue drain and release of all opening choice buttons. A held or
  repeated Cross, even on a second device, cannot select. Up/Down moves only on fresh
  edges, Cross confirms, Circle cancels only when allowed. Ignore ambiguous chords.
  On submit consume the edge even if rejected, refresh state, never replay on a new
  generation. Block through prompt disappearance and release of dismissing holds;
  discard latched axes/keys/touches rather than restoring them. Require fresh input.
* `message_loop.rs:98–113,160–178`: keep `test_window.rs:14–60` filtering first and
  repeat suppression. Intercept interactive mapped key down **and up** before the
  ordinary keyboard path; X/Space map to Cross, Z to Circle, arrows to navigation,
  Return to Options (`input/src/formats/keyboard.rs:7–23,71–87`). Track X and Space
  separately. Focus loss disarms physical input; reconcile on return without synthetic
  downs. Block Help opening while choosing; if already open, shield immediately and
  defer arming until help closes. Include choice/drain in `input_events.rs:15–23`
  modal comparison so focus reconciliation cannot unshield early.
* `commands.rs:17–40`, `presses.rs:22–32,73–115`: intercept real pad change events
  before `Sources` drops them. Track each device's releases and disconnect, even while
  shielded (`input/src/services/monitor/link.rs:81–98` sends changes only). Ignore
  unfocused downs and suppress motion; require held axes back at neutral before reuse.
  Do not turn sensor traffic into navigation or a release barrier.
* `commands.rs:109–151`: handle pipe Press/Release and Key/unkey as distinct sources
  before normal forwarding, including unfocused quiet control. Suppress touch/motion
  direct callbacks too. `presses::shield` clears physical input but retains CONTROL
  and scripted axes (`presses.rs:36–69,96–110`, `input/src/model/source_state.rs:29–64`).
  Clear both overrides on entry; consume delayed releases without guest replay.
  Preserve normal replies and release cleanup. `pipe.rs:147–169` schedules followups
  independently (`services/control.rs:103–137`); no overlapping timed presses.
  Existing press messages have no generation: they are live input, not a safe delayed
  answer RPC. For scripted decisions require a matching visible armed generation at
  dispatch; if asynchronous targeting is needed coordinate a generation-bound command
  with Studio rather than sending a blind press into a replacement prompt or gameplay.

### Capture and actual progress

Vulkan targets the owner HWND (`gpu/src/services/platform/present/swapchain.rs:23–32`).
Parent GDI paint is covered. `RunHost::window_shows` uses Frames while running;
`gpu/src/services/shown.rs:40–49` makes `show_panel` a lasting replacement for game
presentation. Do not call it. The owned popup avoids touching the swapchain.

`screenshot.rs:30–59` takes `video_frame()` first for compatible `capture`. This is
retained game BGRA, not the popup. During a visible prompt composite the **same painted
card** onto a copy of the game frame fitted to client size with black bars (centered
fit, `gpu/src/services/platform/present/blit.rs:27–45`), then PNG under existing path
checks. Check dimensions, strides, clipping and generation; fail explicitly on missing
game image or changed prompt. Leave raw `game-shot`/fullres and ordinary captures alone.
`shot window` uses `capture.rs:8–60` PrintWindow; owned popups are separate HWNDs.
Verify actual UI with PID-checked PrintWindow of both owner and popup, not a desktop
copy or just the composite. Keep raw evidence distinguishable. Never fetch game pixels
on every tick: `gpu/src/services/host.rs:91–96` can wait up to 3 s for retained access
alone (`gpu/src/constants/present.rs:6`).

`scripts/play_lift_run.py:26–38` caps status at 2 s and other commands at 4 s.
`play_supervise.py:45–70` advances the 4 s bound only on rising `accepted_presents`:
`build/src/cli/lift_run/graphics/diagnostics.rs:22–31` → `gpu/src/services/diagnostics.rs:13–19`
→ `platform/present/mod.rs:124–144` increments only on accepted swapchain presentation.
Keep Open asynchronous, worker rendering and UI pumping. Sample status before/after
captures, keep one issuer polling during human inspection, and do not credit redraws,
polls, submits, guest status changes or repeated frames from a host timer. If guest
presents cease, strict stop stands; record last present and dialog state for Studio.
No Windows evidence yet that the guest presents while waiting.

## Verification sequence after separate grants

* CPU: extend the `tests/window_state.rs` fake host and focused choice tests for disabled
  registration, one visible paint, stale/replaced/duplicate answer, Back disabled,
  held opener and dismiss, mixed sources, key repeat/aliases, focus/help, disconnect,
  delayed followups, scripted axes, touch/motion and clean quit. Synthetic BGRA tests
  for DPI/resize, letterbox, clipping, bad buffers, unchanged raw frame and no stale
  overlay. Guard tests: rising accepted counts pass; active prompt plus constant count,
  bad status, blocked capture or fatal signature still stops. Future gates: `cargo test
  --locked -p front`, Studio's OS/CLI tests, `py -B -m unittest discover -s scripts
  -p 'test_play_*.py'`, then normal workspace gates under lead allocation.
* First granted window fixture: normal and quiet, PID-owned PrintWindow, real surface,
  no focus theft, resize/DPI, explicit reject/cancel and orderly close. Then Windows
  lift 02 only with updated host/package pins, headroom and strict supervision.
  `scripts/scenarios.toml:383–397` ends after 033, so use that exact prefix in a
  separately approved single-issuer probe, **not** a blind timed Cross suffix.
  Inspect 030 Circle and 031–033 Save Game highlight. If confirmed, Cross ~0.18 once,
  observe release, visible matching generation, actual card, status progression and
  captures. Otherwise quit. First exercise explicit Back if offered, verify cancellation
  and no new save. Separate fresh-root run for an explicitly confirmed New row only.
  No overwrite. Record generation/answer, guest result, mount/write/unmount and clean
  exit; hash complete title tree. Restore via `--save-seed RUN` in another fresh run,
  verify original hashes unchanged, inspect Continue, then prove post-walk objective
  and input-driven movement. Neither a dialog result nor copied files prove progress.

## Implementation grant — e30c5cac

Studio `2d6a1063` now supplies the exact three optional methods and owned prompt above.
FLMAC-SAVE-DIALOG:169–223 observed LIST/SAVE, zero requested slots, one New descriptor,
default Back. Implement the Windows-only map above in front platform, constants and focused
tests. Studio owns the shared pad/host handoff. No automatic choice or watchdog changes.
CPU only: front tests, format check, all-target front clippy with warnings denied, CLI style
test, 600 s each. No opt-ins, window, package, game or GPU access.

### Windows CPU result — Dec 13

Checkpoint `59c97187`, then readiness and physical input hardening. `choice.rs` and
`choice/{popup,card,input,capture}.rs` are Windows-only. A successful timer, usable
client layout, offscreen font/paint probe, hidden owned popup and attached paint state
precede `enable_choices`. The popup owns a separate reference to the paint data until
WM_NCDESTROY. Neither topmost nor activation is requested. No nested message loop.
Minimize, insufficient client area, resize and DPI changes hide/disarm the card;
irrecoverable paint failure requests normal shutdown. Use window class `psxrs-choice`
with owner HWND and PID checks for future PrintWindow evidence.

Generation changes clear guest controls and invalidate the painted selection. After
visible paint and input drain, a fresh edge submits exactly one answer to the displayed
generation. Physical buttons accumulate through the input batch to reject simultaneous
chords. Raw per-device and per-key holds survive guest neutralization. Held sticks must
recenter before reuse. Status adds `choice_visible` and, while pending, `choice_generation`,
`choice_armed`, `choice_rows`, `choice_row`, `choice_can_cancel`. `capture` composes the
exact card over a centered fit of retained video in client coordinates. It refuses missing
or stale pictures. Game/fullres remain raw. No progress credit for UI paint or input.

CPU controls, new with this change (no pre-change run):

* Fake host: control opener, overlapping key and release, dismissal and guest resumption;
  keyboard aliases/repeat, focus loss and unpainted navigation; pad disconnect, simultaneous
  chord, Back and stick quarantine; queued edge against replaced/hidden generations;
  no consumer, blocked Back, touch/motion suppression, rejected answer and idempotent quit;
  missing surface closes without an answer.
* Memory DCs: readiness and legibility, conditional Back hint, too-small and corrupt
  pictures, generation changes, 96/288 DPI, letterbox and exact row-by-row card bytes
  on the composite with unchanged source.

Initial test failure was fixture grammar (`touch down 1 1` → `touch 1 1`); first format
diff piped through an early-ending output filter hit broken pipe; formatted with
`cargo fmt -p front`. Clippy requested `as_chunks` in a pixel assertion; corrected.
Final gates, 600 s per command, no opt-ins:

| Command | Result |
|---|---|
| `cargo test --locked -p front` | exit 0, 44 unit + 23 integration, 0 ignored |
| `cargo fmt -p front --check` | exit 0 |
| `cargo clippy --locked -p front --all-targets -- -D warnings` | exit 0 |
| `cargo test --locked -p cli --test style` | exit 0, 2/2 |
| `git diff --check` | exit 0 |

The shared API suffices. This checkout contains its defaults; connection to the real
RunHost and pad history is Studio's work. No live popup, presentation, save file or
reload claimed. Next gate is the separately granted window fixture and then the
post-integration sequence above.

### Return at 479b5166 — repeat creation and live readiness

Fix repeat class registration by checking the existing module and procedure, and verify
the current painted popup before accepting input. Include generation/row in redraw state.
Expected files: `choice.rs`, `choice/{popup,input,window_class}.rs`, focused Win32 tests
and this document. Default CPU gates as above only after lead Clippy exits. One separate
120 s grant with `PSXRS_CHOICE_WINDOW_TEST=1`: `cargo test --locked -p front --lib
choice_popup_window -- --test-threads=1 --nocapture`. Verify inactive owner and popup twice,
PID, PrintWindow, repaint, hide and teardown. No Vulkan/game. No automatic retries.

### Return results — Dec 13, Win32 only (neither lift nor native launched)

The class outlives its HWND. On ERROR_CLASS_ALREADY_EXISTS, look up the local class
and require the expected module, procedure, style and extra storage. A new CPU test
rejects another module or procedure. The popup cache key now includes generation and
row. Poll checks current paint success, owner, visibility and attached data before input;
unexpected loss closes without answering. Capture checks the same readiness.

After lead release, the four CPU gates above passed (600 s each, exit 0): front
46 unit including the disabled window guard + 23 integration, fmt check, all-target
Clippy with warnings denied, CLI style 2/2. New tests had no pre-fix run.

Single fixture command above, 120 s outer. WTS session 1 rdp-tcp#7 active, input
desktop opened and closed, foreground present; no owner game found. Both 5090s OK,
code 0, utilization 0%, llama-server PID 73168 present. RDP display, both physical
display_active flags disabled; no bus-specific scanout claim. CIM event subscription
failed before setting the opt-in or starting Cargo. Logged PIDs via process observation
instead. One Cargo launch, PIDs 75160 and 79472, cached build, front PID 75692.
**Exit 101**, test 0.08 s. All three PIDs absent afterward, opt-in cleared.

At 96 DPI the hidden opt-out popup was destroyed and a second popup created and
painted. PID, owner, inactive/non-topmost style, focus and visibility checks passed.
Owner PrintWindow returned 960×640. The popup PrintWindow call succeeded with expected
dimensions but returned uniform BGR (tests/choice_popup.rs:47 at run time). Cause
unknown. The test stopped before equality, row/generation changes, forced paint loss,
hide, lifecycle assertions or the second visible cycle. No retry. For a renewed grant
the fixture now requests PW_CLIENTONLY without the full-content flag and logs print
callbacks, first pixel and mismatch count. Nonuniform and exact BGR assertions remain.
CPU gates above repeated after that change with opt-in absent. Live result outstanding.

### Renewal at ee29749a — client-only popup verification

Docs only (`docs/waves/FL60-SAVE-VERIFY.md`). One display 02 fixture after desktop,
controller and owner-game checks, 120 s outer, no retry. With `PSXRS_CHOICE_WINDOW_TEST=1`
run `cargo test --locked -p front --lib choice_popup_window -- --test-threads=1 --nocapture`.
Record PrintWindow diagnostics, exact BGR and lifecycle results, PIDs and cleanup.
No Vulkan, title, relink or dump access.

**Passed, Dec 13.** WTS session 1 (rdp-tcp#7) active, input desktop opened and
closed, foreground present. No owner game found. Both RTX 5090 controllers OK/code 0,
02 and 04 at 0% utilization, llama-server PID 73168 present. RDP at 96 DPI; both
physical display_active flags disabled. This verifies Win32 on the active desktop,
not physical scanout, Vulkan composition or either game backend (lift/native).

One launch of the command above: cached build 0.08 s, Cargo PIDs 76000 and 77468,
front PID 73912, **exit 0**, 1 passed, 45 filtered, 0.13 s. PID-checked 960×640
owner `0x6806c0`; hidden opt-out popup destroyed before two visible cycles:

| Popup HWND | Generation/row in capture order | PW_CLIENTONLY result |
|---|---|---|
| `0x8b0728` | 1/0, 1/1, 2/1, 2/1 after hide/show | 4/4 nonuniform, zero BGR mismatches |
| `0x8c0728` | 1/0, 1/1, 2/1, 2/1 after hide/show | 4/4 nonuniform, zero BGR mismatches |

All eight were 440×192, first BGRA `[38, 28, 24, 255]`. Row and generation
redraws changed the pixels. No print callback lines appeared; the evidence is the
PrintWindow output itself. Ownership, visibility and nonactivation checks passed.
Forced repaint without backing pixels cleared readiness. Unexpected hide in cycle 1
and destruction in cycle 2 each blocked the injected in-process control edge and
requested one close without an answer. HWND and paint-reference teardown passed;
`choice fixture teardown complete` printed. All three PIDs, fixture directory and
opt-in confirmed absent afterward. No retry.

### X9 Windows lift portability — 125500e8, Dec 13

Verify the actual Studio New checkpoint from `cf323c6e:FLMAC-LEAD-HANDOFF.md`
on the existing crossing-corrected `fd2a581f` host. Edit `scripts/play*.py`,
`scripts/test_play*.py`, `scripts/scenarios.toml` and this document. Add explicit
paired lift snapshot path and fingerprint, independent of completed-run seeds.
Validate the exact four-file tree, marker, title, private paths and sorted per-file
digest framing before and after disposable copy. Never synthesize run results.
Use bounded watch only; inspect pictures before each deliberate control input.

CPU: `py -B -m unittest discover -s scripts -p 'test_play_*.py'` (180 s), diff check.
Only after passing and preflight: one ledger 15:13 EST restore grant on 02, 600 s
inside 690 s, strict four-second guard. Record original integrity, PIDs, cleanup,
actual movement, skipped content and elapsed time or first blocker. No new save,
relink or retry. Retain private evidence outside Git.

### Dec 13 result — portable partial shortcut, not a post-walk respawn

Windows lift opened the Mac save, offered Continue, skipped the opening story movie
and restored **Georgetown, 0% cleared, on the pier facing the flashlight**. Both the
right-stick tutorial and the walk past the booth were required again. Fresh input
reached the Circle instruction. No new save or subsequent speed run.

`play_snapshot.py` requires a separate absolute root, no linked ancestors, exact
case-sensitive names, singleton user/title/slot, three known file sizes, the real test
marker and private regular files. The SHA256 covers all four sorted slash-relative
UTF-8 names, each followed by NUL and its 32 binary SHA256 bytes. Recheck the original
and independent `--test-run` copy before spawn, and the original after cleanup. The
snapshot path never reaches the player. No prior-run metadata required or created.
`--save-seed` retains its successful local lift run requirement. The restore scenario
requires the pair and has only `wait 22` then bounded `watch`; the operator uses the
run-local commands file after inspecting captures. No automatic menu steps.

`py -B -m unittest discover -s scripts -p 'test_play_*.py'`, 180 s outer, exit 0:
152 passed in 1.985 s before launch. After the run, moved lift preflight into
`play_preflight.py` and snapshot argument handling into `play_snapshot.py` for file
size; added missing-file, wrong-slot and existing/redirected destination coverage.
Final CPU gate 154 passed in 2.027 s. New synthetic tests also cover the spawn path,
independent copy, origin and hash, paired flags, seed/backend/discovery exclusions,
invalid digests, marker, sizes, extras, traversal, junctions, hardlinks and mutation
of either tree. No pre-change test run. `git diff --check` clean.

One launch (690 s outer, `PYTHONDONTWRITEBYTECODE=1`, no retry):

```powershell
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 600 --label studio-restore `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

* WTS 1 rdp-tcp#7 active, input desktop opened/closed, foreground present, no owner
  game. Both RTX 5090s OK/code 0, 616.92. Free MiB 02/04: 32073/25690 before,
  32071/25624 after. Only Chrome on 02 at preflight. No new 153/4101 events;
  last 06:16:19–20 local. Log and nvidia-smi agreed on 02 by +1.5 s.
* Existing `fd2a581f` host pair `ffc2bd0d`, image `f3bb72d8`, manifest `ebe83ad2`,
  runner.c `34217976` matched before and after. Staged runtime cache 6311 → 6327
  bins; no relink. Original imported tree and incoming master independently verified
  after exit against the above fingerprint. Disposable marker and title inventory
  unchanged. Per-file hashes in private `run.json` and the Studio handoff.
* Private evidence: `build/play/20261213-153724-studio-restore` (50 captures, steps,
  logs, report, sheets and result); `D:\Projects\FL60-local\studio-restore-125500e8`
  (supervisor logs, PID observations, inspection thumbnails). PowerShell 72176,
  py 75856, Python 84864, FirstLight 77984, console 81340, lift-image 63500,
  Python helper 64348. `pids.log` includes sampled monitoring helpers. All tracked
  processes gone; scoped system-awake acquired and released on thread 77076,
  opt-in cleared. Strict first-missed-status/four-second supervision, accepted
  presents 0 → 5153. Operator `end`, all four cleanup releases acknowledged,
  quit → quitting, player and harness exit 0, 186.5 s, no runtime or cleanup faults.
  `player.out.txt:2483–2492` shows detach before window destruction and zero leaks.

Capture reply times from `steps.jsonl`, seconds from player spawn, not exact first
frame times. `player.out.txt:48` records `/savedata0/dis.dat` open at +1.334 s.

| Evidence | Windows lift observation |
|---|---|
| 001 +23.84, 003 +34.78, 005 +44.91 | Menu fades in; Continue visibly highlighted above Battle Arenas/New Game. Cross~0.18 once at +44.95. |
| 008–009, 010 +55.47, 011 +60.53 | Two Years Earlier loading → Georgetown pier 10.52 s after Cross → look at the flashlight. No opening story replay. |
| 012–036 | RLeft~0.20 +76.98, camera response 016 +78.50; RUp~0.20 +93.98, RLeft~0.24 +107.56, RUp~0.16 +123.48. Glare clears; officer, boat and booth visible. |
| 039 +140.89, 042 +153.91 | Use left stick to move. LUp~12 once at +153.95. |
| 043–048 | Movement +155.41, booth passes on left, farther down dock facing lamps and blue sign. Circle to run at light speed +171.16. |

Comparison: fresh Windows lift 02 `20261213-060019-looks-qual-b-retry2` in
`psxrs-fl60/build/play`, same image but host `1312f833`, `fl60-watch`. Its 007–008
show the boat story at +162.05/+192.88, 009 flashlight +224.02, 030 Circle +386.22.
The restore captured those prompts **163.49 s and 215.06 s earlier**, respectively.
Sampling, operator dwell, route and hosts differ; these are observed wall-clock
differences, not a controlled speed comparison. Startup before 001 was not captured.
Later checkpoints and existing-slot dialogs remain unverified on Windows.

### X9 repeatable movement qualification plan — offline at 08473137

Scope: this document only. Inspect retained Windows lift captures, actions, frames
and progress groups against FL60-AUDIT and RETIRE. Separate route feasibility on
02 from a future 04 comparison, identify missing harness/host support, and specify
the bounded grant and rejection rules. No launch or grant implied.

**Decision: use Continue for calibration. No qualifying walk or neon block yet.**
The 12 s booth walk is a route check and short diagnostic only. A longer neon
hold is feasible to issue, but the route beyond the rack and exact workload
boundaries are both unproved. Do not open a speed series on the existing evidence.
Basis: lead ledger handoff, `f93d58d3:docs/waves/FLMAC-LEAD-HANDOFF.md` (187ff),
FLWIN-BASE E2/E4 and 1490–1509, FL60-AUDIT A (736–795, 1184–1207),
`fd2a581f:docs/waves/FL60-RETIRE.md` (1384–1418). Studio owns later saves.

#### Proposed 02 route, Windows lift

1. Fresh disposable restore from the pinned tree above. Check the save open,
   then inspect the actual menu. In `153724` **002-watch +29.58** is the first
   clear yellow Continue above Battle Arenas/New Game with Cross Confirm;
   001 is still fading. Poll with `wait 22` then 5 s watch until confirmed
   (abort by +90 s). One operator go tied to the inspected shot, recheck the
   current selection, `press Cross~0.18` exactly once. No blind timer, retries,
   New Game or dialog input. +44.95 is the tested press, not a minimum.
2. Verify Two Years Earlier → Georgetown 0% at the pier → flashlight instruction
   (abort if absent 60 s after Cross). Use the first confirmed flashlight shot
   reply as T. Proposed fixed targets in seconds from T, rounded from 011 and
   the four acknowledgements above: +16.5 `press RLeft~0.20`, +33.5
   `press RUp~0.20`, +47 `press RLeft~0.24`, +63 `press RUp~0.16`.
   Use supervised waits to absolute offsets; shot at +2 s after each pulse.
   Verify camera response, then cleared glare, officer and booth. Require
   left-stick instruction at T+81 and +90, neutral at both; walk at +94.
   Log actual offsets; reject missed gates, don't catch up or aim by hand.
   `game/run.log:312–488` shows front pulse lengths 0.19/0.18/0.24/0.14 s;
   fixed commands do not guarantee identical guest sampling.
3. `press LUp~12 ; 13.5`, verify release, `shot stopped ; 8`, `shot prompt`.
   Require translation past the booth on the left toward lamps/blue sign,
   stopped view and Circle light-speed prompt before the next input. Right
   stick stays centered. Compare 042–048 and fresh `060019` 027–030.
   No game or window captures during holds; bracket with game shots and
   PID-owned PrintWindow outside, finish before pressing, wait >1 s after
   actual release before the next shot. Keep status, load and watchdog live.
4. From confirmed Circle, try **one** `press Circle+LUp ; 36` then
   `release Circle+LUp ; 1.5`, `shot speed-stop ; 3`, `shot neutral`.
   Here `; 36` is supervised settle after acknowledgement, not `~36`:
   `front/services/control/press.rs` clamps timed presses to 30 s;
   `control::followup` schedules no release for untimed presses. Require
   positive press/release replies, effective left (128,0), Circle down,
   right (128,128), then both neutral and Circle up. Keep `play_steps.Run`
   pending-input cleanup on every error, then quit and verify exit.
   No chained pulses, keyboard, steering corrections or mid-hold shots.
5. Observer logs elapsed landmark crossings live without capture: leave booth,
   neon translation to green canoe rack / ESCAPE DOCKS (fresh 031–032 after
   12 s), then continuing displacement against distinct fixed scenery through
   release. Record heading, objective, next landmarks and stopped endpoint;
   freeze these on 02 and reproduce in a separate authorized control before
   comparison. If visibility is inadequate, use a separate unscored landmark
   scout with intermediate shots. Brackets, effects, pad reads or rising flip
   counts alone cannot establish continuous motion. Reject obscured or blocked
   travel, return to pier, reset, scene change, mixed workload or divergent
   endpoint. Prior `fl60-speed` reached roof/pier on a different sequence;
   `210025` diverged by 035 after matching the rack. No known straight 36 s
   corridor. If short, scout another uninterrupted segment and requalify;
   never concatenate across the rack stop or replace the original walk.

#### Measurement and implementation gates

* Define the continuous interior as `[press ack + 2, actual release - 1]`
  on one clock, using the earliest credible release edge, not cleanup time.
  Require >1 s clearance from every capture request-through-reply interval.
  `153724` nominal walk cut +155.95–164.95 intersects 044–046 and the
  margins of 043/047. Front down/up +153.87/+166.07 on its own clock.
  Draw-path stamps 1797194396272, 1797194406288 and 1797194416321 ms
  relative to `spawned_unix=1797194244.4138472`
  put adjacent group ends near +151.86/+161.87/+171.91; both crossing
  groups mix states. Even clean, 9 s cannot contain two ≥10 s groups.
  No evidence of ≥23 s continuous same-state booth walking; padding with
  dwell, walking against geometry or crossing into neon is invalid.
* `play_fl60_legs.py` requires complete successful non-discovery lift,
  exact `fl60-booth`/`fl60-watch` two timed holds or `fl60-speed` 11 spans.
  Keep its separate +2–11 and (long) +14–23 s diagnostics. `play_frames`
  shifts CSV start to spawn and selects whole guest intervals; require
  nonempty intervals and ≥2 front metrics rows spanning ≥6 s per cut,
  positive accepted-present delta and load evidence. Report shown delta
  over its own span, not guest FPS or scan-out. `060019` 02 fresh cuts:
  walk 161 guest intervals, 129 shown/7.2 s; neon 73, 56/7.1 s. Neither
  cuts nor their union qualify a workload. Add a dedicated selector validating
  exact ordered commands, timed walk expiry, explicit neon release, captures,
  complete continuous coverage and gates; reject missing/duplicate edges.
* `PSXRS_LIFT_PROGRESS=1`, `frames=true`, `player.out.txt`, `frames.csv`,
  `steps.jsonl`, front metrics, `game/run.log` and status give existing
  evidence. `play_buckets.py RUN LOW HIGH` uses `play_progress.Window`,
  draw-path wall stamp minus spawn and graphics elapsed, renderer draws,
  measured timer dispatches and counted graphics flips. Screen candidates
  only: `lift_run/graphics_rate.rs` resets on first counted completion ≥10 s,
  renderer snapshots follow reset. `frame_rows.rs` submits are not dispatches.
  Add common-clock reset and snapshot bounds, group IDs and first/last guest
  flip IDs with aligned hold edges on both hosts. Require **≥2 consecutive
  complete interior groups per block**, positive flips, no ambiguous edges,
  gaps, duplicate IDs, truncated counters or cross-boundary work. 33 s usable
  gives phase slack, no guarantee. Reconcile optional per-flip draws and
  dispatches to group totals; supplemental only. Keep all groups and tails.
* `ffc2bd0d` supports the restore, controls and existing coarse data, not
  exact group attribution. `fd2a581f` includes `os/src/pad/read_trace.rs`:
  `PSXRS_DIAG_PAD_READS=1` traces successful guest writes by API, changes
  and periodic samples (32 edges/s per stream, 4096 lines total). Compare
  timestamps, buttons, axes, connection and release against front events;
  reject gaps/skips that obscure edges. This is a diagnostic, not motion proof.
  `play_watch.Watch.operator` accepts press/end only and forces before and
  three after shots plus periodic watch. Add a bounded operator checkpoint
  returning to scripted steps, suppress watch inside the route, retain
  `play_lift_run.wait/check`, verify actual releases and reject incomplete
  routes even on normal watch end. Add synthetic gate, cleanup, clock,
  contamination and group rejection cases before use.

#### Next grant request, not runnable as-is

Proposed new `fl60-restore-motion` extending `firstlight-stall`, lift frames,
`seconds=360`, `window=[0,360]`, `watch_every=5`,
`requires_snapshot=true`, fixed steps above. After harness changes and CPU
checks, one **02 calibration** on the verified staged pair, 360 s harness,
450 s outer, no retry. Exact-group qualification requires instrumented matched
hosts and a new grant; repeat the frozen route diagnostic-off before timing.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-motion --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 360 --label restore-motion-01 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

For every launch verify active desktop, scoped same-thread awake/restore,
no owner game on assigned GPU, log and nvidia-smi bus agreement, owned PID
tree including helpers, cache and save inventories before/after. Stop on first
missed status, 4 s without accepted presents (no redraw/control credit),
freeze, fault, loss, mismatch or failed teardown. Preserve failures, verify
quit/detach/window destruction, zero exits, PIDs gone, both cards and events
42/153/4101/141; cancel remaining arms. No discovery or automatic retry.

**04 only after qualification:** separate grants A1/B1/A2/B2, one change,
both variants qualified on 02, same frozen route, limits, fresh snapshot,
settings, warmed cache inventory, instrumentation and image; pin each host,
manifest and matching relink. Diagnostics off, no competing heavy work or
in-window builds. Predeclare control bands, match state, camera, travel,
pass/target mix and load within 5 percentage points. For both pairs require
draws/guest flip and dispatches/guest flip each within 5% of A per corresponding
group and pooled (sum counts / sum flips). No pooling unmatched runs. Report
both rates, mean interval, p50/p95/p99/max, >16.67/33.34/100/250 ms, slowest
60 s where available and service/waits separately. Require same direction,
≥3% mean interval gain beyond within-arm spread, shown and causal service
corroboration, no repeated >3% median regression or material tail/input/picture
regression. Otherwise inconclusive. Flag either rate <59.5, p95 >17.5 ms or
p99 >20 ms. Neon alone cannot clear a walk+neon comparison or sustained X9.

### X9 straight scout — Windows lift from 97d09e56

Lead's Dec 13 scout grant supersedes the proposed calibration above for this
attempt only. Add `fl60-restore-scout` in `scripts/scenarios.toml`, bounded
single-shot acknowledgements and straight hold in `play_scout.py` via
`play_lift_run.py`, preflight constraints and focused `test_play_*.py` cases.
Prove stale/invalid input, deadline, incomplete route and release handling.
Run the sole 180 s harness gate before one strict 02 scout (360 s, 450 s outer)
on the pinned pair and disposable save. No retry. Inspect Continue, pier, move
and Circle separately. Bracket walk; sample neon about every five seconds.
The first obstruction, failure, reset or cinematic ends usable travel; camera
motion alone does not count. No steering, later save work or speed evidence.

`checkpoint NAME` captures once, prints a fresh challenge after the reply
and gives the operator 35 s within the overall deadline to inspect it and append
exactly `ack NAME FILE NONCE` plus newline to run-local `commands.txt`.
Require unchanged acknowledged history and that one new line. Wrong, duplicate
or queued commands fail; no watch dispatch. A missing line times out in the
supervised loop and does not complete the step. `scout-neon` requires all four
gates and 52 s remaining, issues one untimed press, takes shots relative to its
ack at 5/10/15/20/25/30 s and requests release at 36 s. The `finally` release
uses a one-second pipe bound even on a guard stop if the process is still live.
The original independent watchdog, quit and pending-input cleanup remain.

CPU `py -B -m unittest discover -s scripts -p 'test_play_*.py'` (180 s,
`PYTHONDONTWRITEBYTECODE=1`): initially 3 fixture errors (mock process missing
argv), fixed the mock; 162 passed in 2.108 s, exit 0. Eight new cases cover
the complete control/capture sequence, stale/queued/watch input, supervised
timeout and incomplete steps, replay and missing gates, latched failure during
capture, ambiguous press and failed release cleanup, insufficient time and
preflight exclusions. Scenario census also checks ordered special steps.

One 02 grant, 450 s outer, Windows lift:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-scout --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 360 --label restore-scout-01 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

#### Result: straight travel blocked at the water gap before the green canoe rack

**Reject the 36 s route.** `build/play/20261213-155303-restore-scout-01`,
Windows lift 02, 19 in-process captures. The last translating approach is
012→013; 014 already shows the character standing at the near edge, facing
the rack across water with the continuing planks to the right. Cut credit at
the rack approach, not at the later damage or fade. No exact collision frame
or continuous duration inferred from sampled views. No steering or retry.

* Save open `player.out.txt` +719 ms. `steps.jsonl` seconds from spawn:
  001 yellow Continue +36.38, verified also by PID-owned PrintWindow; confirmed
  +45.09, Cross +45.14. 002–003 pier/flashlight, confirmed +73.48. Camera
  pulses +73.55/+90.83/+105.22/+121.45. Glare at 007, officer/booth and
  move prompt 008–009, confirmed +158.12. LUp +158.17, no interior shot,
  translated view down the dock at lamps and blue sign, Circle at 010–011,
  confirmed +189.22. One Circle+LUp ack +189.28, release ack +225.36.
* Below are **request–reply bounds relative to that press ack**, including
  capture overhead. The scout measures neither FPS nor workload equivalence.

| Shot | Relative s | Visual evidence |
|---|---:|---|
| 012 | 5.20–6.17 | Neon passing boat and small shed, ESCAPE DOCKS. |
| 013 | 10.17–11.03 | Bright neon at end of straight boards, green canoe rack ahead. |
| 014 | 15.14–16.08 | First definite stop, out of neon at water edge beside right-hand pier. |
| 015–016 | 20.17–21.11 / 25.00–25.92 | Same rack, post, blue net bin, plank edge and feet position. Idle pose changes only. |
| 017 | 30.24–31.11 | Red border and purple effect, still at same edge. |
| 018 | 37.70–38.63 | After release: “YOUR FAST-HEALING POWER IS FAILING! RUN AWAY!” Same location. |
| 019 | 41.89–42.49 | Fade to near-black. No restored position, cinematic or objective change verified. |

`game/run.log` front walk 158.11–170.10, Circle and left up 189.21–225.28.
`player.out.txt` guest `scePadReadState` saw Cross `0x4000`, all four right
stick pulses with neutral returns and walk 158.133–170.097 s (`read_us`).
Circle `0x2000`, left 128,0, right 128,128 from 189.237 s (call 5405);
37 held trace rows, no intervening edge or reported skips. Neutral buttons
and sticks at 225.379 s (call 5735). Guest input persisted through the
obstruction. No credit for effects, automatic camera or any later reset.
Neither this path nor the short walk provides two complete movement groups.
Next route would need separate authorization and evidence of a continuous
path avoiding the gap; Studio's discontinuous post-reset route is not a match.

#### Grant closure

* RDP #7 session 1 active, Default input desktop, both RTX 5090s OK (code 0)
  before and after. Only Chrome on 02 at preflight, PCI bus 02 confirmed by
  log and nvidia-smi +1.4 s. CPU 9–34%, mean 26.4% (23 samples). Strict
  first-missed-status/4 s accepted-present guard from +0, explicit status
  counts 13→5787. No new System 42/153/4101/141; 02 back to 114 MiB, 0%.
* `D:\Projects\FL60-local\restore-scout-01` private logs, thumbnails and
  `owned.png` (helper 65392, HWND 10685014, 1252×676). Shell 83404
  (+72692), py 64516 → Python 78672 → player 49556 (+67420) → lift 74032;
  report helper 79080. `pids.log` has sampled monitoring helpers. System
  awake set/cleared on thread 74840, previous 0x80000000/0x80000001;
  supervision env cleared. All tracked processes gone; 37756 and 81084
  reused by unrelated later processes. No forced close.
* Harness/player/lift status 0, 21/21 steps, 234.1 s, explicit release and
  four cleanup releases acknowledged, quit → quitting, detach before
  DestroyWindow (true), no leaks, runtime faults or cleanup errors.
  `eligible_for_60fps=false`. Staged pair `ffc2bd0d`, image `f3bb72d8`,
  manifest `ebe83ad2`, runner `34217976` unchanged by full SHA256; 6327
  cache bins before/after. Independent original and incoming inventories
  verified before/after (helpers 81084/80476); disposable marker and slot
  also match the four-file fingerprint after exit. Grant spent.

### X9 warm draw attribution — offline at 58e18bfa

Scope: this document only. Recompute the two pre-obstruction `155303`
diagnostic cuts, map the CSV to the issuing `fd2a581f` host and compare
current code. Distinguish cumulative worker service from exposed delay;
select one falsifiable next experiment. No build, device, game or test run.

**First experiment: count and time program-source replacements, specifically
the full-map oldest-entry search on insertion.** About six seconds into the
walk, program *load* bytes jump nearly three orders of magnitude and stay
high. This is not the counter for comparing an existing program against
memory. A build-free frame can still reload a source and scan 1,025 entries.
The run does not say which cache missed, whether it evicted, or how much
of that work delayed the next draw. Measure before changing retention.

#### Reproduction and discriminator

Read-only `PYTHONDONTWRITEBYTECODE=1`, `py -B -` from this worktree, exit 0.
For `build/play/20261213-155303-restore-scout-01` (`ffc2bd0d`, Windows lift
02), `scripts/play_frames.py` `read`, `shift`, `select`: add
`1797195184589/1000 - 1797195183.4796524 = 1.109348 s` to CSV ends;
keep only intervals whose start and end are both inside the specified cut.
Mean ms per selected interval, decimal bytes, not accepted presents:

| Harness cut | n | interval | Reads | Programs | descriptor ms / B | program read ms / B | look ms | batch wait ms |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Walk 160.17–169.17 | 149 | 59.831 | 28.387 | 23.402 | 6.410 / 1,568,481 | 0.381 / 655,436 | 17.413 | 5.970 |
| Neon 191.28–193.45 | 17 | 117.427 | 38.912 | 28.463 | 14.133 / 2,038,074 | 0.011 / 11,336 | 22.142 | 14.758 |

Whole rows actually span 160.221–169.136 and 191.308–193.304 (16.714 and
8.516 guest FPS). Both `modules` and `pipelines` zero throughout. First
neon shot requested 194.48; no later neon, rack stop or fade in this sample.
Only 17 early intervals: high Programs without high program bytes here rules
out a general explanation by reloads alone. Neither cut qualifies a block.

Split the walk in time order on `extra['read_programs_bytes'] >= 1_000_000`
(exploratory gap in the data, not a future frame exclusion). First 67 rows
end through +164.107, range 0–16,144 B; all next 82 from +164.176 through
+169.136 are 1,172,224–1,201,664 B. No intermediate rows. Compare older
`psxrs-fl60/build/play` walks using the same whole +2…11 s from `press LUp~12`
ack. Each row below is one consecutive run of the same flag, not an A/B.

| Run, seconds into walk (ends) | n | program B | read_programs_ms | Programs | Reads | descriptor ms | look ms | interval |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| 155303 2.110–5.937 | 67 | 1,440 | 0.001 | 18.221 | 27.854 | 6.601 | 17.482 | 58.003 |
| 155303 6.006–10.966 | 82 | 1,189,798 | 0.691 | 27.635 | 28.823 | 6.255 | 17.357 | 61.324 |
| 060019 02 `1312f833` 2.100–5.900 | 72 | 1,714 | 0.002 | 16.757 | 24.489 | 5.694 | 14.826 | 53.591 |
| same 5.958–7.080 | 20 | 1,196,690 | 0.626 | 25.392 | 26.044 | 5.143 | 14.729 | 58.974 |
| same 7.137–10.951 | 69 | 2,624 | 0.002 | 17.268 | 26.801 | 5.920 | 15.641 | 56.103 |
| 060813 04 `d5293fbf` 2.077–8.079 | 123 | 916 | 0.001 | 19.032 | 24.779 | 7.603 | 20.419 | 49.224 |
| same 8.133–10.982 | 54 | 1,204,199 | 0.687 | 26.946 | 26.754 | 7.226 | 20.276 | 53.765 |

This extends FL60-AUDIT Wk and its 060813 tail split without sorting on
speed. In `155303` Programs rises 9.414 ms while period rises 3.321 ms;
descriptor bytes also change 1.492→1.631 MB. As a check against simple
scene drift, `225753` 02 `4a93fe7a` alternates inside walk end offsets
6.6–9.8 s. Below/above the same threshold: 35/17 rows, descriptor MB
1.630/1.633, submits 2.06/2.18, Programs 20.772/27.332 ms but intervals
59.985/61.711. Conversely `003443` and `005157` each have just **one**
high row in the walk. Never pool these hosts, diagnostics or views. The
pattern is intermittent; different traffic and queue slack remain confounds.

#### What was timed

Paths below at `fd2a581f`, `G=crates/gpu/src/services`, `R=G/renderer`.

* `crates/build/src/cli/lift_run/frame_rows.rs:70–104,127–145` snapshots
  `G/frame_parts.rs::frame_parts` on counted calls; submits accumulate,
  counted flip ends difference the previous totals. `G/phases.rs::timed`
  charges elapsed wall on return less tracked measurement cost where active
  (`measured/open.rs::leave`), to relaxed cumulative `EVER` counters.
  Not CPU samples, device time or an atomic snapshot of one flip's jobs.
  Work straddling a boundary can post in a later row. `MADE` counts
  translation/creation, not cache lookups, source loads or store hits.
* `R/request_draw.rs:85` wraps `stages::load` in Programs on gpu-commands.
  VS/PS program and optional vertex fetch checks, keys, first module lookup,
  second-pass inputs **before** the `seconds` pointer + exact words check,
  pixel routing and both links still run warm. Module miss can decode a
  stored module (`modules_compile.rs`); `compute_wave_store.rs:37` also
  charges Programs, not every compute dispatch. `read_programs_ms` instead
  covers `G/programs.rs::read` around `memory.read` for the 8-byte header
  and full record-bearing range or 256-byte fetch pieces, including
  `Noting` bookkeeping when wrapped. Counts requested bytes, not unique
  code. Includes compute source loads (`compute_codes.rs:59`). Excludes
  allocation before that timer, `shader::find_programs`, fetch parsing,
  `modules.rs:134` code clone/Shared hash and cache insertion.
* Crucial distinction: `R/sources.rs:48–65,92–146` watches sources with
  ≥512 B of recorded reads. Otherwise or on inconclusive/dirty/checking
  paths, validation uses direct `memory.read` into scratch and exact byte
  comparison, **not** `programs::read`. Dirty but equal can return the
  existing Arc. An absent address or failed comparison invokes `make`.
  Unmapped/error, changed bytes, a new address and capacity churn cannot
  be told apart from the CSV. `G/kept.rs:70–92` refreshes on get; only
  over-limit insertion scans `held.iter().min_by_key(used)` for eviction,
  not same-address replacement. Draw programs, fetch and compute each
  have their own 1,024-entry `Sources`; compiled modules are separate.
  `player.out.txt:2502` 38,063/38,063 kept **dispatch** programs refers to
  `compute_codes` numbered reuse in a wider group, not draw hits.
* `R/stage_second.rs` reads T#8 for texel numbers, S#4 for degamma and
  T#8 again when forced; `image_tables` separately resolves indirect
  shape words (short 4 or 8), `untyped_formats` consumes V# word 3.
  `word_path.rs` distinguishes registers from mutable pointer hops;
  `read_resolve.rs` sorts terminals, reads bounded hole-free unions and
  falls back to exact ordered fields on failure. Descriptor time crosses
  these stage reads, binding plans and `kept_ranges` table reads. Repeated
  addresses do not license reusing values. Current `58e18bfa` uses fixed
  arrays in `stage_second::descriptor` for shallow paths and retains deep
  fallback; the issuing host used `words_at` vectors. Do not propose that
  landed change again or suppress the later shape read.
* `R/binds.rs:89–171` sends shell → gpu-looks (`Phase::Looks` first
  pass, descriptor preparation and batched watch) → gpu-binds
  (`request_reads.rs:54` Reads: pool start, consume this draw's answers
  and words, indices/range, streams, both bindings and tail; inline path
  does its own first pass). Returning old requests and recorder handoff
  are outside Reads. `measured/read_kinds.rs::outer` suppresses nested
  kinds on **one thread**, not overlap with enclosing phases or other
  workers. `read_looks_ms` spans batch, lone, texture and program watch
  paths, not `Phase::Looks`. Reads + Programs + read_looks exceeds period
  on 145/149 walk rows: never add or subtract these as a partition.
  Level 1 fine lines of zero are disabled, not evidence of no reads.
  RETIRE:974–1005 `005157` batch/lone/program 10.631/4.941/2.970 ms
  on three workers illustrate Lk, not transferable savings. Current
  `look_batch` uses `spent(Span::Looks)` instead of the host's separately
  bucketed batch; watch internals and queue shutdown also differ. Source
  lookup, Kept, program reader, frame rows and staged binding path match.
* `155303` lines 2469–2503 approximate +161.343–171.351, crossing release:
  163 flips, 562,561 Programs vs 562,598 Reads, 5,017 ms Looks, 1,397 ms
  bind waits including 1,082.2 ms label drains. Neither an interior group
  nor evidence that looks starved. `platform/lent_memory.rs:101–147`
  limits each stage to 512 ahead, `recorder.rs:118` to 640; queued/running
  work can hide command cost, downstream pressure can delay handoff and
  a drain can absorb time saved upstream. CSV `waits_ms` is renderer lock
  wait, not these drains. RETIRE:1420–1426 has the same boundary limitation.

#### One proposed instrument and decision rule (future grants only)

1. Add an off-by-default **source miss** diagnostic at `Sources::get` only
   on the rebuild branch. Tag the three callers (draw, fetch, compute).
   Distinguish absent vs present-unequal vs reread error using the existing
   comparison result, no extra guest access. Record per class counts,
   requested load bytes (sum successful `Noting::read` lengths **before**
   prefix coalescing), inclusive make time and separate insertion time.
   In `Kept::add` time just the over-limit victim search for these maps,
   count evictions and same-key replacements. Search is **inside** insert.
   Keep a bounded diagnostic ring of recently evicted addresses per map
   to count quick returns; unknown history is not a cold-miss claim.
2. Use bounded thread-local records, common monotonic clock, command
   submission/flip sequence and overflow flag. For exposure only, record
   empty-to-enqueue spans at the existing locked worker transitions
   (`command_thread.rs::Shared::serve` actually waiting, `queue` first
   push), separately for looks/binds/recorder. Exclude running jobs,
   idle callbacks, shutdown and wake latency. Intersect the **union** of
   draw/fetch search spans with looks starvation; check whether gaps
   propagate to binds and recorder. Never sum worker gaps. A busy consumer
   may still drain later: compare label drains and whole periods as well.
   No per-draw output or new synchronization. Flush privately outside the
   cut; reject overflow, unmatched edges, builds or perturbation versus
   diagnostic-off control. Reconcile load bytes against aligned CSV totals,
   separately identifying boundary-crossing calls.
3. **Ceiling and falsifier.** Even deleting all counted program reads
   directly saves at most 0.381 ms/flip of recorded walk service, 0.011
   early neon, assuming perfect exposure and no secondary effects. For
   the proposed search change the direct ceiling is measured search
   wall/flip, currently unknown. If the entire 9.414 ms Programs excess
   on 82 rows were removable and exposed, the scenario estimate is only
   5.18 ms averaged over 149; this is an optimistic sensitivity, not a
   causal bound. A 3% walk cut needs 1.795 ms/flip, or 3.26 per high row
   if confined there. Reject this target if replacements dominate without
   eviction, search time cannot cover that budget, or reduced service
   merely moves waits and leaves period unchanged. If scans dominate
   and are exposed, first prototype exact indexed LRU for the implicated
   source map only, preserving capacity, recency, identity and validation.
   No larger cache or changed watch policy on this evidence.
4. Future CPU fixtures: 1,024 vs cyclic 1,025 distinct addresses, refresh
   before eviction, same-address changed/dirty-equal/unmapped and failed
   make, prefix rereads vs retained bytes, separate fetch/compute counts.
   Compare every hit, victim, returned bytes/error and guest read sequence
   against the original. Synthetic clocks: empty vs running-last-job,
   idle callback, delayed wake, overlapping gaps, failed queue and overflow.
   Compare on/off overhead before interpretation. Reproduce on current
   Windows lift 02 under a new grant first. Existing motion, two-group
   and matched 04 gates still apply to any performance claim.
