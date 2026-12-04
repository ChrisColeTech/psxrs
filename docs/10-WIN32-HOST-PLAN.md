# 10 — Win32 host parity and scenario implementation plan

## 1. Decision, baseline and evidence rules

**Owner priority correction, 2026-12-03:** stop repeated host verification cycles and prioritize
finishing controllable gameplay. The core-key milestone is implemented; deliver the existing
host-only build for owner testing. Advanced parity below (including cheats, recording, framegen
and native interaction) is a backlog, not a prerequisite for gameplay/performance patches.
Use focused checks for changed behavior and one bounded gameplay acceptance run at a meaningful
milestone. No more full host-key matrices for this handoff. Resume docs/09 with its established
execution agent; preserve truthful route/input/FPS results rather than expanding the harness.

Dormant source branches are retired to `archive/2026-12-03/<branch-name>` tags; only main remains
as a branch/worktree. Historical branch references below denote archived source, not active waves.
The owner's later fresh-agent request supersedes the earlier same-agent preference.

**Finish the usable Win32 host and trustworthy scenarios before resuming the remaining 60fps
optimizations.** First deliver visible F1, complete key dispatch, correct input ownership and a
repeatable host-only build loop. Then complete the remaining host features and scenario gates.
Keep the already-merged P01–P04 improvements. Integrate docs/09's P07a lifecycle correction before
expanded window stress; resume P05, P06, P08 and P07b after the host/scenario handoff below.

This is an implementation plan, not product code or a new runtime acceptance result.

| Evidence | Revision / location |
|---|---|
| psxrs source baseline | `050ce59c8ca16774dc0c07f467bbb071ce626e6d` |
| Planning branch / checkout | `wave-win32-host-plan`, `D:\Projects\psxrs` |
| Read-only nxrs reference | `57cfca4f8bc67d012d6bb69e3670b7cd9fce053f`, `D:\Projects\RecompLauncherEngine`; clean at inspection |
| Governing contract | `AGENTS.md`; docs/00 §§1–5; docs/04; docs/01 P1/X8/X9/R3; docs/02 §§2.8, 3.2, 6.2; docs/03 §§5,8 |
| Existing implementation history | waves/P1, HOST, PLAYER, X9-CONTROLS, RELEASE-BUILD; docs/09 current queue and §§7.2–7.4 |
| nxrs reference docs | `AGENTS.md`, `docs/ARCHITECTURE-AND-STYLE-GUIDE.md:8–54`, `docs/INTERFACES.md:1614–1670`, `src/front/README.md` |

All implementation citations below are **source facts at these revisions**. Historical runtime
claims are identified as such. This audit launched no product executable, window, compiler, relinker,
test, GPU workload or input command. The owner's player PID 27872 was not queried or disturbed.
Source line numbers apply to the baseline, not future patches. CLI recipes were checked against
parsers, Cargo manifests and release scripts; they were not executed here.

### 1.1 Citation prefixes and parity notation

| Prefix | Exact root |
|---|---|
| `NF` | nxrs `src/front/src/` |
| `NC` | nxrs `src/config/src/` |
| `NO` | nxrs `src/os/src/` |
| `NG` | nxrs `src/graphics/src/` |
| `NS` | nxrs `scripts/` |
| `F` | psxrs `crates/front/src/` |
| `I` | psxrs `crates/input/src/` |
| `B` | psxrs `crates/build/src/` |
| `G` | psxrs `crates/gpu/src/` |
| `O` | psxrs `crates/os/src/` |
| `R` | psxrs `crates/runtime_native/src/` |
| `S` | psxrs `scripts/` |

**Implemented** means the source reaches an effect, not that this audit observed it. **Partial**
names the missing connection. **Absent** means no corresponding route in the inspected host.
**N/A** means console-specific behavior or an unassigned reference key, not a hidden parity pass.
Within citations, `F/.../` abbreviates `F/services/platform/` and `G/.../` abbreviates
`G/services/platform/`; bare filenames in the F-key table are under `NF`.

**Native column rule for every host matrix below:** all interactive host rows are **absent in
native at this base**. `B/cli/play.rs:30–38` rejects a non-lift manifest; `S/play_native.py:11–23`
rejects interactive steps/routes. `R/bin/native-run/real.rs:79–114` registers a headless registry
with silent audio, not a `FrontHost`, window, pad or present adapter. Shared Rust primitives are
reusable, but are not native player parity. The separate native slice in §7 must wire and verify
the same rows; it must not duplicate the UI or mark inherited code as executed.

## 2. Causal findings: why F11 works, why other keys appear absent

### 2.1 Dispatch is smaller than the advertised product contract

`F/services/platform/message_loop.rs:79–149` first applies test-window filtering, then handles
only **Escape, F1, F3, F11 and Alt+Enter**. `F/model/host.rs:72–79` has exactly those key variants
plus Close. F4/F5/F6/F7/F8 do not merely lack text: they fall through to
`I/formats/keyboard.rs:4–21`, which returns None for them. There is no action to execute.
F2/F10/F12 are not nxrs features either. Neither host uses `RegisterHotKey`; these are focused
window message handlers, not global system shortcuts.

`B/cli/play/run.rs:109–122` ignores `key_down`, `focus_changed` and `quit_requested`.
That does **not** make every key ineffective: the front executes F11 and F3 itself.

| Layer | F11 / Alt+Enter | F1 | F3 | F4/F5/F6/F7/F8 |
|---|---|---|---|---|
| Recognized / delivered | yes | yes | yes | no |
| Executed | Win32 style/placement change | flips `state.help`, logs, invalidates | gets frame and writes PNG | no |
| Visible while game renders | window geometry really changes | GDI paints underneath swapchain | no in-window success notification | no |
| Persistence / output | fullscreen saved on normal front exit | transient bool only | run-directory `captures/screenshot-N.png` | none |

F11 reaches `sizing::toggle` → `fullscreen::{enter,leave}`
(`F/services/platform/sizing.rs:21–42`, `fullscreen.rs:16–67`), independent of the ignored
runtime key callback. F1 reaches `commands::toggle_help:127–135` → `paint::paint:73–77`.
But `RunHost::window_shows` returns `Shows::Frames` while covered and running
(`B/cli/play/run.rs:152–161`); `Shows::takes_panel` excludes Frames (`F/model/shows.rs:17–21`).
`WM_PAINT` only forwards a panel to the GPU when `takes_panel` is true
(`message_loop.rs:94–106`). Thus F1's state change has no rendered live-game UI path.

This matches the mechanism historically verified for the **stop panel** in
`docs/waves/PLAYER.md:15–45`. Do not reuse that stop-panel API as a live overlay:
`G/services/platform/present/panel.rs:15–17` permanently sets `self.panel = true` to suppress
later game presentation. Opening help must be reversible and must not stop future frames.
Use an owned help window first, as nxrs does, rather than hijacking terminal presentation.

F3 is already a real action: `commands.rs:137–145` calls `screenshot.rs:12–44`, which prefers
`RunHost::video_frame` → `Graphics::last_frame` (`B/cli/play/run.rs:136–143`,
`B/cli/lift_run/graphics.rs:58–61`). It falls back to PrintWindow only when no game frame exists.
Its success goes to a file and log, not a toast. **The owner's particular F3 outcome is unknown**;
source establishes an implemented path, not a successful capture from PID 27872.

There is a second, conditional F3 defect: with a relative package path and no absolute run-dir
override, `B/cli/play.rs:40–49` and `F/services/session.rs:37–38` retain a relative run directory.
`commands::hotkey_capture:138` prefixes that directory, then `screenshot::capture:13–17`
prefixes it **again** because the resulting path is still relative. For a launch from the repo
using `target/packages/tetris-slots`, the intended `target/packages/captures/screenshot-1.png`
becomes `target/packages/target/packages/captures/screenshot-1.png`. The writer creates parents
(`F/services/capture.rs:9–15`), so this can silently write in the unexpected nested folder.
Absolute package/run paths avoid that branch. Counter-based names also restart at1 per session
and can overwrite an earlier capture. These are source deductions, not observations of the
owner's launch arguments or files; fix path resolution and collision handling in H04.

There is also no bit-30 repeat suppression in psxrs's `key_down`; a held F1/F11 can toggle
repeatedly and F3 can write repeatedly. nxrs suppresses repeats before host actions
(`NF/window.rs:587–648`). Test-run filtering deliberately drops keys before dispatch; that is
not a valid manual F-key test. Since F11 is reported working in normal play, missing handlers
and hidden F1 are the direct source explanation, not an assumption of global input isolation.

### 2.2 Exact nxrs function-key and modifier inventory

The definitive dispatch census is `NF/window.rs:587–655`, not README/help text. Ctrl/Shift do
not change the other F-key meanings; Alt+Enter and Alt+F4 are special, and Shift reverses F9
only when multi-screen support is enabled. Other system F-key messages enter the same hotkey
handler. Unassigned F keys are consumed by the key-state path with a zero mapping.

| Key / context | nxrs executed effect and source | psxrs lift parity / implementation target |
|---|---|---|
| F1 | `window.rs:630` → `help.rs:355–419`: owned Controls window, suspend guest input, clear held keys, temporarily leave fullscreen and restore it | Partial: hidden live-game GDI page; H02 |
| F2 | No handler in `window.rs:601–650`; zero in `keys.rs:22–47` | N/A; do not invent a settings key |
| F3 | `window.rs:638–640` → **`capture.rs:247–255` requests next game picture**, writer in `NG/vk/shot.rs:81–155,156–264` | Partial: synchronous last-frame PNG, no feedback; H04 |
| F4 | `window.rs:388–400,641`: `fps_limit` toggles 0↔1 (unlimited↔60), title state and persisted config; `NG/vk/present.rs:176–215` consumes it | Absent; H03, preserve console vblank semantics |
| F5 | `window.rs:402–435,642`: gap report, pads, guest threads to `captures/threads.txt`; `NG/lib.rs:51–67` adds render-target inventory and requests next-frame pass dump | Absent; H05 |
| F6 | `window.rs:643` → `NO/cheats.rs:1156–1239`: single cheat panel, real toggles/value changes, input shield | Absent; H08, includes actual cheat service, not a blank button |
| F7 | `window.rs:644` → `rec.rs:61–69,313–455`: toggle H.264 recording, optional AAC, title state, finalize on stop | Absent; H07 |
| F8 | `window.rs:645` → `capture.rs:258–265` → next-present full-resolution readback/PNG | Absent key and unavailable pipe command; H04 |
| F9 / Shift+F9 | Only 3DS: `window.rs:601–637`, `ds/screens.rs:77–101`; forward/back through layouts, persist, create/merge screen window | N/A for PS4/PS5 single-screen output; retain capability boundary |
| F10 | No product action; consumed rather than starting system-menu keyboard mode (`window.rs:650–651`) | N/A; keep non-disruptive handling |
| F11 | `window.rs:219–229,628`: foreground game/screen window borderless on its monitor; restore placement; save preference | Implemented main-window path, missing repeat guard; H02/H03 verification |
| F12 | No handler / zero key mapping | N/A |
| F13–F24 | No handler / zero key mapping in the same complete dispatch | N/A |
| Alt+Enter | `window.rs:590–595`: same fullscreen action, once per physical press | Implemented, missing repeat guard |
| Alt+F4 | `window.rs:597–599`: DefWindowProc → WM_CLOSE, even in test mode (`441–446`) | Implemented forwarding `F/.../input_events.rs:9–13`; lifecycle incomplete, H01 |
| Escape, main window | `window.rs:614–626`: quit, optionally ignored with `NXRS_ESC_QUIT=0` | Quits even with help bool open; H01/H02 |

**Reference corrections:** nxrs README/INTERFACES still call F3 a window screenshot and F7 a
window grab. Current `capture::screenshot` uses game readback; current `rec::start` subscribes
to `shot::set_frame_sink`, whose completion callback owns the frame (`NG/vk/shot.rs:724–759`).
`shot` remains the separate window capture (`NF/ctl.rs:195–223`). F3 and F8 currently differ
primarily in names, not capture resolution. Port actual behavior and document it accurately.
Do not copy obsolete claims of screen-copy capture, old deadlocks or unimplemented framegen
from historical documentation as current facts.

## 3. Remaining window-feature matrix

Every row's native status follows §1.1. Hxx references are implementation slices in §7.

| Feature / exact operation | nxrs implementation and user-visible effect | psxrs lift source / gap |
|---|---|---|
| Help navigation | `NF/help.rs:124–157,285–341`: Up/Down or W/S selects; Left/A decreases; Right/D/Enter/Space/X increases/toggles; R resets sensitivity; hover selects; right-click decreases; left-click changes, footer click closes | `F/.../help.rs` is a painter; no settings or navigation dispatch; H02/H03 |
| Help dismissal / shielding | `NF/help.rs:296–298,344–419`: Esc/F1/Backspace/Z/X-close returns; parent disabled, held keys cleared, fullscreen restored; `NF/window.rs:307–324` suspends pads | psxrs Esc destroys game, other help inputs reach game; H02/H06 |
| Four editable help settings | `NF/help.rs:96–157`: mouse vs IJKL, inversion 0..3, sensitivity 0.10..5.00 in 0.10 steps, smooth audio slowdown; actual consumers `NF/keys.rs:73–110`, `NO/options.rs:86–92` | Config only width/height/fullscreen (`crates/config/src/ini.rs:11–17`); H03/H06/H07 |
| Cheat-panel navigation | `NO/cheats.rs:1040–1089,1175–1239`: arrows/D-pad wrap rows; A/Return toggles; left/right steps values; B/Esc closes; wait for close-button release | No panel/service; H08 |
| Shared prompt keys | `NO/ui.rs:504–528`: Enter confirms, Esc/X-close cancels, arrows navigate, digits1–9 publish a selection for prompt consumers | No shared host prompt service; H08; digits must stay local to prompts, not become global game commands |
| Controller host chords | `NF/window.rs:329–385`: Home+Minus opens cheats once; Home held 2s opens Quit prompt, A/Return confirms, B/Esc/Home cancels; `home_quit=0`/`NXOS_HOME_QUIT=0` disables | PS/Create are discarded in `B/cli/pad_route.rs:72–94`; map host PS+Create and PS hold in H06/H08, never send them as guest gameplay buttons |
| Keyboard buttons | `NF/keys.rs:22–47`: arrows D-pad; X/Space=A, Z=B, C=X, V=Y; Q/E=L/R; 1/3=ZL/ZR; Enter/Backspace=Plus/Minus | `I/formats/keyboard.rs:4–21`: same positions with Cross/Circle/Square/Triangle/L1/R1/L2/R2/Options/Create; Create has no guest bit; mapping exists but its live-game help is covered |
| Keyboard sticks | `NF/keys.rs:38–45,120–133`: WASD left, IJKL right, opposite directions cancel | Absent keyboard axes despite scripted and physical axes working; H06 |
| Raw mouse stick / cursor | `NF/window.rs:235–259,657–679,758–764`, `keys.rs:73–110`: relative raw motion, speed curve/inversion, clip while focused, release on help/focus loss, hide client cursor in fullscreen/mouse mode | No WM_INPUT or mouse-stick route in `F/.../message_loop.rs:82–125`; H06 |
| Mouse touch / modifiers | `NF/window.rs:501–545`: left down/drag/up, SetCapture/ReleaseCapture, map client to 1280×720; Ctrl+drag pinch, Shift+drag rotate chosen at down (Ctrl wins) | Only pipe single-touch → `PadRoute::touch:47–59`; no physical mouse or two-contact route; H06 |
| Controller discovery / hotplug | `NO/input/mod.rs:1149–1248`: Sony, XInput, Nintendo Pro/Joy-Con/NSO, Switch2 BLE, WinMM fallback; `NF/window.rs:500` requests rescan | `I/services/monitor.rs:142–170` only Sony/XInput, 8ms polls; `monitor/sony_pads.rs:31–52,74–108` 2s scan; add portable physical-device support in H06b |
| Slots, layouts and remapping | `NO/input/mod.rs:1251–1327,1381–1400`: stable player slots, paired Joy-Con, press-to-join, merge, keyboard-own/shared, remap generation; `NO/input/layout.rs` applies positional mapping | `RunHost::button_changed` discards device identity; `F/.../presses.rs:14–25` retains only last real axes; no slots/remap; H06b |
| Rumble / light / motion | `NO/input/mod.rs:227–249,1330–1379`: settings/gain/minimum and HD policy, physical dispatch; disconnect clears slot/motion (`1297–1327`) | `I/services/monitor.rs:76–90,157–170`, `sony_pads.rs:111–122`: motor/light output to every pad, best-effort writes; event route contains no motion/touch contacts; H06b, hardware proof separate |
| Input focus and overlap | `NF/window.rs:261–325,548–553`: foreground plus help state; clear held keys on loss; separate keyboard/physical/script states | `F/.../input_events.rs:15–40` logs focus, `RunHost::focus_changed` does nothing; key held across loss can stick, one source's release can clear another's button; H06 |
| Test isolation | `NF/window.rs:439–457`, `NO/input/script.rs:134–175`, `NS/play.py:321–326`: physical input disabled by default but pipe/replay available | Stronger no-activate/behind window, no controllers opened: `F/.../test_window.rs:26–115`, `services/session.rs:48–55`; preserve; never use for manual keys |
| Focus pause / mute | `NO/services/oe.rs:105–150`: guest focus follows `pause_on_focus_loss`, sound `mute_on_focus_loss`, harness keep-focus override | No host policy route; audio device exists but RunHost focus is ignored; H03/H06/H07; guest notification belongs in OS adapter |
| Keep display awake / power | `NF/window.rs:266–287,487–499`: focused-thread execution-state request; suspend/resume logged; logoff silences input | No counterpart in front message match; H01/H06; release power request on blur/exit |
| Window size / DPI / title | `NF/window.rs:37–103,560–585,687–785`: 3/4-workarea 16:9, integer picture fit until manually resized, per-monitor DPI, title FPS/limit/record/FG states | `F/.../window.rs:47–104`, `sizing.rs:44–54`, `title.rs:32–49`: configured size and FPS; DPI only repaints, no picture-fit or status slots; H02/H03 |
| Minimize / resize / fullscreen | `NF/window.rs:149–200,555–558`: placement and per-monitor borderless; renderer notified; minimized frames handled by present path | Real fullscreen path; renderer queries surface extent in `G/.../present/swapchain.rs:75–123`; lifecycle/semaphore debt remains; H01 |
| Close / timed / console exit | `NF/window.rs:469–499`, `NF/lib.rs:163–305,384–391`: X/Alt+F4/Esc/pipe/console handlers, timed shot/exit, bounded drain, input quiet, recording finish, audio pause, metrics/cache/config flush, deadline | `F/.../message_loop.rs:108–120`, `commands.rs:113–119` destroy immediately; RunHost quit no-op; job kills child at process exit, not graceful GPU detachment; H01 |
| Script close overrides | `NF/window.rs:469–481,614–626`: `NXRS_CLOSE_QUIT=0` ignores first close, second within 10s quits; Escape override logs ignore | No equivalent; H01 adds explicit run-only policy while retaining close escape hatch and default normal close |
| Settings persistence / reload | `NC/lib.rs:20–29,165–202,223–280,283–361` and `NF/lib.rs:354–362`: schema4 migration, separate persistent/run maps, generation/listeners, live poll, comments/aliases/unknown preservation | Strict three-field ini loaded once, saved on loop exit (`F/lib.rs:35–61`); development packages share parent `psxrs.ini`; H03 addresses per-game scope and migration |
| Logs / diagnostics | `NF/lib.rs:51–58,113–137,368–383`: redirected stderr or per-exe log, periodic threads, opt-in F5 at 20/40s; `NO/watch.rs:44–98,285–313` heartbeat/stall dumps | Front run.log plus runtime stderr/lift-run.log; no detached-runtime log aggregation or F5; `B/cli/play/run.rs:83–95` writes final stop, not all runtime diagnostics; H05 |
| Metrics / stats | `NF/metrics.rs:64–142`: enabled setting, per-second CPU/private bytes/frame deltas, dynamic counter columns and per-frame rows | Accepted-present title/status works; `F/services/metrics.rs:23–28,44–55` still hardcodes shell/unavailable and zeros; `F/model/status.rs:50–80` always says GPU unavailable; H05 |
| Game / window captures | `NF/capture.rs:29–42,99–145,247–265`, `NF/ctl.rs:195–230`: PrintWindow for shot, next game readback for F3/F8/fullres; async PNG writer | `F/.../screenshot.rs:23–33` conflates capture/shot with last game frame; synchronous readback/encode on UI; no new-frame identity; H04 |
| Recording / audio | `NF/rec.rs:313–455`: completed-frame sink + pre-mix tap, H.264/AAC, CFR 15..60, smooth clock policy, encoder stall detection (`76–108`) | No recorder; real waveOut per port (`O/services/platform/audio.rs:108–181`), no mixed recorder tap, smooth or focus controls; H07 |
| Pacing | `NF/window.rs:388–400` → `NC/lib.rs:124–143` → `NG/vk/present.rs:176–215` → `NG/nvn/window.rs:207–232` sleeps on texture acquire; forced-vsync selects mode (`present.rs:301`), distinct target/limit/interval semantics | `G/.../present/surface_choice.rs:35–40` mailbox→immediate→FIFO; `O/video_out_vblank.rs:57–103` fixed vblank/flip-rate completion; no configurable host limiter; H03 |
| Frame generation / external app | `NF/lsfg.rs:361–470`, `NG/vk/framegen.rs:48–120` and present/queue call sites: optional builtin or LSFG shaders; missing DLL falls back in graphics; optional LosslessScaling process | Absent; H09. Generated display frames never satisfy docs/09's real-game 60fps gate |
| Multi-screen window | `NF/ds/screens.rs:39–119`, `NF/screen_window.rs`, nxrs `src/front3ds/src/ctl.rs:19–66`: layout, secondary placement/fullscreen, closing secondary merges | N/A for single-screen PS4/PS5; do not import 3DS dimensions or a dead F9 label |

Settings specifically tied to Switch GPU/console behavior are **not portable host semantics**:
`docked`, Switch language numbering, `game_dynamic_resolution`, NVN `image_noflag`, guest
memory sizing, Switch keyboard/user/controller applets, and `ds_*`. Their table is
`NC/options.rs:26–143`; do not copy the table wholesale and claim it executes on psxrs.
Web-only `key_map`/`stick_deadzone` (`53–56`) are not additional Win32 key bindings.
Renderer quality knobs (`resolution`, dynamic resolution, shadows, frame skipping) are not
allowed shortcuts for this owner's native-resolution/no-skipped-draws 60fps goal. Capability
metadata must explain unsupported settings; adding a key to an ini does not implement it.
Host UI requests for text/users/errors should use the same owned-window/input-shield service
when corresponding psxrs OS services need them, not Switch applet code in `front`.

## 4. Control-pipe census and execution contract

nxrs registry calls were followed from `NC/ctl.rs:17–58` into the registrations below, rather
than counting help lines. `NF/ctl.rs:34–49,138–174` serves one line/connection, full reply then
disconnect. psxrs uses `\\.\pipe\psxrs_ctl_<pid>` (`F/constants/control.rs`), parsed commands
on worker threads → UI queue → `commands::tick` (`F/.../pipe.rs:114–161`, `commands.rs:39–42`).

| Commands (exact grammar) | nxrs executor / effect | psxrs lift status and planned adapter |
|---|---|---|
| `help`, empty/unknown | `NC/ctl.rs:32–58`: registry help, unknown named | `F/services/control.rs:8–25`: help; empty is error, unknown named; retain clear errors, enumerate only real capabilities |
| `status` | `NF/ctl.rs:179–194`: frame/seconds/limit/record/fullscreen/focus/LSFG | Exists with backend/pads/captures/test state, misleading GPU reason; H05 |
| `shot [path]` | `NF/ctl.rs:195–223`: window PNG (second window too when split) | `capture`/`shot` require path, prefer game frame; H04 restores explicit window mode and keeps legacy capture alias |
| `fullres [path]` | `NF/ctl.rs:224–230`: queued next present | Explicit unavailable even during lift play (`F/services/control.rs:20–22`); H04 |
| `get <key>`, `set <key> <value>`, `run <key> <value>` | `NF/ctl.rs:232–256`: read, persist, run-only override | Unknown; H03 adds validated settings service, reports effective value and application status |
| `record start\|stop` | `NF/ctl.rs:258–264` → recorder | Explicit unavailable; H07; reply must reflect actual encoder state, not requested state |
| `fullscreen 0\|1` | `NF/ctl.rs:265–279`: posts window-thread change; unlike F11 this does not itself persist config | Unknown despite working F11; H02/H03 share action and preserve explicit persistence semantics |
| `press <buttons/sticks>[~seconds]`, `P2`…`P8` same | `NO/input/script.rs:16–18,179–221`: default 0.15s, runs release before reply; players connect at first press | `press` implemented, **without duration holds until release**, PS aliases and partial triggers; no P2–P8, and nxrs LS/RS aliases missing (`I/model.rs:26–46` only L3/R3). Preserve existing psxrs hold grammar; H06b adds aliases/players with guest-supported slot limits |
| `release <inputs>` | No standalone nxrs registration in this census; timed presses clear script path | psxrs extension, required by current controlled harness; retain |
| `pads` | `NO/input/script.rs:223–235`: device, player, buttons, axes | Unknown verb; status lists names only; H06b/H05 |
| `touch x y [seconds]` | `NF/ctl.rs:280–302`: single contact, default0.1s, bound30s; 3DS overrides coordinate system | psxrs implemented and clamped1280×720 → guest touchpad; H06 validates finite values and per-contact release |
| `drag x0 y0 x1 y1 [seconds]` | `NO/watch.rs:216–233`: 120Hz interpolated contact, default0.3s,0.05..10s | Unknown; H06 |
| `pinch x y r0 r1 [seconds]`, `rotate x y r deg0 deg1 [seconds]` | `NO/watch.rs:234–274`: two contacts, default0.5s,0.05..10s, release both | Unknown; H06, extend real touch state instead of reducing to one point |
| `threads`, `gaps` | `NO/watch.rs:19–23,277–283`: live guest wait/stack and gap ledger | Explicit unavailable; H05 captures real backend snapshots, never synthetic counts |
| `gfx`, `counters` | `NG/lib.rs:163–172`, `NF/ctl.rs:303–308`: replay and engine snapshots | Explicit unavailable; H05 connects PS4 and PS5 sources separately |
| `passdump`, `pcache` | `NG/lib.rs:147–162`: next-frame color targets, cache save now | Unknown; H05 adds equivalent shared-GPU operations with no-device reply |
| `a2c 0\|1`, `alpha_test 0\|1`, `image_noflag 0\|1` | `NG/lib.rs:113–145`: live NVN diagnostic controls (last one affects new textures) | N/A NVN switches; equivalent psxrs diagnostic controls require own semantics, never aliases that silently do nothing |
| `peek <hex> [hex bytes]` | `NO/watch.rs:24–42`: readable-range hex words, max0x1000 | Unknown; H05 uses leased `GuestAccess`, range checks |
| `memdump <hex> <hex bytes> <file>` | `NO/watch.rs:145–183`: bounded256MiB readable memory dump, partial-read reason | Unknown; H05 typed range/result, test-run path containment |
| `addr <symbol>` | `NO/watch.rs:138–144`: loaded guest symbol / host takeover | Unknown; H05 maps psxrs module/NID/function symbols, unsupported stripped symbols named |
| `wpage <hex>`, `wtrace <from hex> <to hex>`, `wclear` | `NO/watch.rs:112–137` → `wwatch::arm/disarm`: write diagnostics, max64MiB and default600 logged writes; `wwatch.rs:1–10,60–65,111–143` explains protection/single-step and concurrent-write limitations | Unknown; H05b separate diagnostic watches from correctness write-watch; cannot reset texture epochs |
| `env <NAME>` | `NO/watch.rs:184–191`: process environment query | Unknown; H05 exposes effective requested runtime metadata |
| `speed [rate]` | `NO/watch.rs:192–201` → `NO/clock.rs:36–67`: shared monotonic guest clock, finite0.05..4, nonfinite→1 | Unknown; H07 clock service with explicit experimental state; never use to pass 60fps |
| `focus [1\|2\|3]` | `NO/watch.rs:202–215`: **guest focus**, not foreground activation | psxrs `focus` requests SetForegroundWindow, refuses in test-run (`F/.../commands.rs:83–90`); preserve old no-arg action, add explicit guest-focus form/capability |
| `cheats [reload]`, `cheat on\|off <name>`, `cheat set <name> <value>` | `NO/cheats.rs:936–1017`: load/list/toggle/value/persist real VM state | Unknown; H08; no successful unsupported code writes |
| `quit` | `NF/ctl.rs:309–315`: reply before delayed graceful quit | Exists but destroys before worker completes reply (`F/.../commands.rs:113–119`); H01 replies before close and drains |
| `layout [stacked\|side\|top\|bottom\|split]`, `pad` | nxrs `src/front3ds/src/ctl.rs:45–66,84–94`: actual 3DS layout/state; overrides threads/gfx/gaps/fullres/touch | N/A 3DS behavior; shared psxrs pad snapshot still belongs in H06 |

`pause/resume/step/hide` in nxrs INTERFACES:1648 are a request to register graphics commands,
not registrations found in this host census. Do not manufacture parity requirements from that
sentence. No standalone settings/debug/metrics key beyond the F table is implemented in nxrs.

**Timing defect to correct:** psxrs `pipe::exchange:139–157` schedules release when it enqueues
the press, before the UI executes it. A blocked UI can consume press and release in the same
tick, making the effective hold near zero. An old timed release can also clear a newer hold
of the same input. This is a proven queue design, **not proof that it caused this Tetris run**.
Move holds to a monotonic, tokenized input scheduler; start duration at application, acknowledge
that timestamp, and release only the matching lease. UI capture must not block this scheduler.

## 5. Scenarios: current routes, failure modes and completion contract

### 5.1 Normal Tetris title screen versus failed automation

Normal `psxrs-build play target/packages/tetris-slots` only probes metadata, starts RunHost and
runs the front (`B/cli/play.rs:30–54`). The guest continues past startup
(`B/cli/play/run.rs:72–95`), but **no Python registry, route, press or replay is loaded**.
`main.rs:24–33` gives a renamed player the same route. Waiting for player input at Tetris's title
is therefore expected for a normal interactive start, not evidence that a scenario failed.
X or Space supplies Cross; Enter supplies Options (`I/formats/keyboard.rs:6,15`). Whether the
owner tried a mapped confirmation and whether it worked is unproven here.

The actual automated route is `S/scenarios.toml:107–143`, selected only through
`play.py tetris-gameplay` or the inherited `tetris-controlled`:

1. Match title twice (limit15, settle5s, wait≤300s), then Cross.
2. Menu (32,3s,60s) → Square; library (25,3s,60s) → Cross;
   page (25,3s,60s) → Cross; Time Warp title (30,3s,120s) → Cross.
3. Select (15,3s,60s, typehead≥60) → Cross; type (19,3s,60s,
   typehead≤50) → Cross; setup (20,3s,60s) → Cross.
4. `tetris-gameplay` **watches**; it has no sustained piece-control policy. `tetris-controlled`
   (240s) performs three lateral/rotation/landing cycles, then observes until end/unknown.

Route holds are0.3s; default non-Tetris route hold is1.2s; post-press settle is2.5s
(`play_lift_run.py:18–22,145–159,240–247`, `play_screens.py:17`). Controlled piece pulses are
0.15s (`play_controls.py:129–150`). Current timing was calibrated at older frame rates and
cannot simply be stretched or shortened globally as performance changes.

**No new scenario root cause is asserted for PID27872.** The demonstrated source-level causes
of weak scenario acceptance are disconnected normal/scenario launch routes, watch-only defaults,
non-authoritative route outcomes and incomplete active-control evidence. A title-screen *test*
result must be diagnosed from that run's selected scenario, route stage, capture scores, actual
applied input and release—not assumed to be the normal launch issue.

### 5.2 Harness parity matrix

| Concern | nxrs evidence | psxrs evidence / finding |
|---|---|---|
| Registry and startup | `NS/play.py:178–190,314–359`: title resolved from library or explicit game exe; `scenarios.toml:9–53` real gameplay/replay/HUD checks | `S/play.py:37–74`: deep-copy inheritance, source package, backend dispatch, dist then target/release default; explicit exe avoids stale fallback |
| Isolation and saves | `NS/play.py:321–344`: default test input, copied real/scenario save unless real-save; run-local metrics/replay | `S/play_lift.py:38–70,120–125`: isolated --test-run, silent by default, real-save refused; fresh run save root, **no seed-copy facility**. `B/cli/lift_run/families.rs:38–104` resolves normal saves/data to LOCALAPPDATA, test saves/data to run root |
| Route checkpoints | `NS/play_route.py:51–65,198–250`: whole-frame or named/inline region signatures, known-good checkpoint capture | psxrs `play_route.py:11–16` rejects regions; checkpoint scans only top-level two-digit PNGs (`29–49`); lift emits nested three-digit captures (`play_lift_run.py:128–140`), so checkpoint does not record them |
| Live route | nxrs ordinary steps are mostly timed; later report checks detect route deviation (`NS/scenarios.toml:27–53`) | psxrs improves menu timing with two matches, settle, bounded screen wait, guarded skip dialogs (`play_screens.py:81–134`) |
| Route failure | nxrs reports OFF-ROUTE when compared shots mismatch; absent refs remain unknown | `play_screens.drive` returns False; only **controlled** runs stop on it (`play_lift_run.py:228–237`); watch benchmark continues. Lift metadata omits `checks` (`play_lift.py:108–114`); report gets empty checks, route appears only as prose |
| Input replies / cleanup | nxrs keeps replies but generic `run_steps` does not assert every success (`NS/play.py:248–269`) | psxrs controlled routes/probes validate replies and finally release (`play_controls.py:50–75`); generic steps merely record errors and count step (`play_steps.py:58–91`). Scripted acknowledgement is not guest-observed response |
| Active-state validation | nxrs HUD route checks are stronger than blanket image change, not proof of continuous controllability | `play_activity.py:15–48`: consecutive play observations, advancing frame count, ≤10s gap; unknown/game-over/frozen frames excluded; first game-over closes accounting; observation mode forces no verified interval |
| Tetris board effects | nxrs examples do not provide a psxrs Tetris board oracle | `play_controls.py:129–150`, `play_board.py`: independent board model, direction/rotation/landing tests; historic X9-CONTROLS:310–326 reports 8/9 effects and +8-cell ambiguity at ninth; not a renderer failure or a proven input-repeat diagnosis |
| Neptunia | nxrs model of checkpointed active route is reusable | strict mode needs reviewed HUD/action pairs; observation mode deliberately cannot award response/FPS (`play_controls.py:77–116`, `play_activity.py:55–65`). External reference directory listing has tutorial/loading and route folders but **no neptunia-controls.json** at audit time |
| FPS validity | `NS/play.py:348–351`, route report: declared timing window plus OFF-ROUTE labels; do not assume nxrs perfect | `S/play_report.py:20–45` falls back to all rows if requested window empty and averages FPS; `scenarios.toml:116` still300..590 for Tetris. Neither guarantees active state |
| Controlled FPS | no direct equivalent to psxrs's strict interval accounting | `play_activity.py:72–100` selects whole progress rows inside positive intervals; source is guest flips, accepted presents/PS5 submits uninstrumented; eligibility always false. Preserve conservative behavior |
| Diagnostics / faults | `NS/play.py:293–311,327–334`: stall diagnostics, fault-shot env, pipeline/render modes | psxrs accepts `--stall`, `--diag`, `--faults`, but lift startup does not apply them; shell only creates fault dir/records flags (`play.py:76–84`); no equivalent fault hook. Implement or explicitly refuse, not silently accept |
| Replay / run options | `NS/play.py:248–263,345–346`: replay file and run-only options; engine script reader consumes it | `S/play_steps.py:58–64`: replay logs unavailable even when inherited by lift; `play.py:65–67` explicitly refuses options/A-B lanes. Implement replay and real supported options; renderer-specific A/B lanes remain N/A |
| Native | nxrs retail window path lives with its host library | `S/play_native.py:11–23,40–70`: headless empty route, isolated VFS, timeout, imports, hardcoded first_flip=False; no host parity or native Tetris gameplay claim |
| Report coverage | nxrs reads engine log, anomaly timeline, sheets and route signatures | `S/play_report.py:91–105` reads game/run.log and steps, **not player.out.txt**, which holds lift runtime errors; `play_progress.py` separately scans it. Report may omit runtime faults until unified |
| Deadline / child lifetime | `NS/play.py:98–116,271–305,357–376`: harness job binding, separate watch/step thread, stall limit | psxrs checks timeout **after** status succeeds (`play_lift_run.py:82–95`); missing status returns before deadline; matcher readline has no bound (`play_screens.py:41–59`); `play_control.py:5–27` bounds pipe open only, not blocking reads; player is not harness-job-bound. Its job owns the guest, not the harness's ownership of the player |
| Artifacts / completion | report.json/md and contact sheets after exit | psxrs writes result before report (`play_lift.py:150–158`); expensive PNG/sheet decoding can fail after player ends; watch steps_done can remain0. H10 must distinguish route, observation, cleanup, report completion |

### 5.3 Required scenario design

H10/H11 implement a single typed run result: backend/package/host hashes, save origin and seed
hashes, route stage and verdict, capture kind/frame ID/time/dimensions, applied input timestamps,
acknowledgements, observed effects, active intervals, faults and shutdown/report outcomes.
Persist environment **values**, not only names (`play_lift.py:111` currently stores names).

- Maintain separate named **smoke**, **route**, **controlled**, **sustained** and **owner-play**
  purposes. Retain historical watch routes for diagnosis but mark them performance-ineligible.
- Preflight every declared screen/region/seed and package hash before launch. Snapshot scenario
  definitions and reference hashes into metadata. A missing reference is an explicit inconclusive
  outcome, never an on-route pass. Checkpoint must find actual nested captures by metadata, require
  the declared shots, and only record independently reviewed known-good states.
- A failed required route terminates probe input, releases held leases, records the precise
  stage, and invalidates all performance claims. A short post-failure capture is diagnostic,
  not completion of gameplay. Missing control replies, repeated/stale frames and failed releases
  likewise cannot pass. Process exit0 is separate from scenario success; CLI exits nonzero on
  required-route/control/report failure after artifacts are flushed.
- Start an independent monotonic overall deadline at spawn, regardless of pipe/matcher health.
  Bound pipe, matcher, capture, encode and report operations; bind the owned player tree to the
  harness lifetime. Gather diagnostics once before bounded shutdown, never an endless retry.
- Retain strong test-run input/storage isolation. Add explicit copied save-seed support under
  external references; verify source unchanged. Owner-play is a separate normal interactive
  process, not disabling a few safeguards on an existing quiet player.
- For Tetris, add capture frame IDs and input applied/released times, then sample until the
  first verified state transition within a fixed bound. Resolve single-drop versus multi-piece
  capture ambiguity with causal timestamps; do not relax +4-cell assertions to accept arbitrary
  changes. Add line-clear/score and hold coverage; a bounded board-aware placement policy must
  keep play active. If the chosen mode ends too soon, define a different sustained-mode route
  and its own baseline, not splice game-over or restarted segments into600s.
- For Neptunia, retain observation-only acquisition and reviewed strict references as distinct
  evidence. Reacquire only the needed bounded HUD/move/camera/attack/hit checkpoints; previously
  deleted run screenshots are not existing inputs. Use real encounter movement/hit feedback,
  not the tutorial's animated preview. A changed background alone is insufficient.
- Count accepted real game presents separately from guest flips, panel/duplicate/generated
  display frames and framegen outputs; report distributions with monotonic timestamps.
  Empty/mixed/off-route intervals produce **no eligible FPS**, no whole-run fallback. Include
  all runtime-error streams. Matching a menu says only that navigation reached that menu.

## 6. Correct minimal host build / relink loop

### 6.1 What is actually loaded

| Artifact | Code and load relationship | Minimal change path |
|---|---|---|
| `psxrs-build.exe` | Cargo `cli`, statically carrying front/input/OS/GPU and shader dependencies (`crates/build/Cargo.toml:11–26`); `play` owns HWND and HLE/GPU in-process | Build this binary for front/HLE/GPU-only iteration |
| `<name>.exe` | Copy of psxrs-build; no-args finds `<name>_data` (`B/main.rs:24–33`) | Refresh through `relink --outdir <dir> -o <name>` before testing launcher copy |
| `psxrs-lift-run.exe` | Copy of host; name selects headless lift-run; **not spawned by current play** | Relink refreshes it for developer/headless entry |
| `lift-image.exe` | Child guest C code plus runner, started directly (`B/cli/lift_run/lift_protocol/image.rs:35–65`); host handles imports through pipes/slots | Keep bytes for host-only UI changes; regenerate/link runner only if contract/key changed |
| `lift-part-NN.dll` | Generated chunk DLLs linked against each other/core; `B/lift/toolchain/split_link.rs:24–86` | Preserve on compatible runner relink; no `nxfront.lib` is loaded in psxrs |
| `generated/*.c`, `objects/*.o`, `psxrs_cpu.h`, `.def`, `liblift-part-*.a` | Kept translation and link inputs; object key includes source/compiler/header/flags | Preserve; never prune as Cargo caches |
| Native `app.exe` and module images | Loaded by separate `native-run` runtime, not by the lift player (`R/bin/native-run.rs:24–38`) | Build `runtime_native --bin native-run` for current headless host changes; native relink explicitly refused |
| Distribution DLLs/toolchain | `scripts/build/package.ps1`/`dependencies.ps1`, RELEASE-BUILD:42–48: VCRUNTIME140, bundled llvm-mingw closure; Vulkan/Media Foundation supplied by system | Full release script for packaging; do not copy a lone exe over a hashed published dist |

Contrast nxrs: its game loader loads `<name>_code.dll` containing statically linked
`nxfront.lib`/GNU equivalent (`docs/INTERFACES.md:1583–1589`, `src/front/Cargo.toml`). Rebuilding
nxrs's library requires relinking that game DLL. **That is not psxrs's current host topology.**

`B/cli/lift_run.rs:55–64` checks image SHA256 and protocol before executing guest code;
protocol/code are both2 (`B/constants/relink.rs:3–13`). Direct play does not compare the selected
host's hash to the packaged headless runner's hash. Consequently an old package runner is not
evidence that direct play loaded stale host code. Conversely building a new CLI does not refresh
the dist or launcher player automatically.

At audit time the Tetris manifest records backend lift, protocol2/code2, image
`986b73a3826944de1693d0d0e23e4561157571ba5db2b3d6fcc4bf817b7f3f2c`, runner
`bb3fdb434134149667c9162ccff68c3092163c9062321bf0699b40d4dff59624`
(`target/packages/tetris-slots/manifest.json:33538–33542,35129`). These are **read metadata**,
not fresh binary hash measurements. RELEASE-BUILD:139–149 records a newer dist host and normal
launch. No full kept-object compatibility check was executed; matching protocol alone is not
proof that relink will succeed.

### 6.2 Future commands, checked against source, not run by this audit

Run only when the lead has assigned the relevant build/window slot and the owner has finished
with the occupied player. Keep the normal `target/` packages. From `D:\Projects\psxrs`:

```powershell
# Narrow developer build: explicit target path avoids inherited CARGO_TARGET_DIR ambiguity.
cargo build --release --locked --offline --target-dir target --target x86_64-pc-windows-msvc -p cli --bin psxrs-build

# Cheapest visible host-only test: run this exact fresh binary with existing translated image.
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe play .\target\packages\tetris-slots

# Refresh the packaged headless copy and, only if required, its embedded runner.
$env:PSXRS_LLVM_MINGW = 'D:\Projects\psxrs\dist\psxrs\toolchain\llvm-mingw'
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe relink --outdir .\target\packages\tetris-slots --machine

# Named launcher layout, substitute its actual existing build directory/output name.
.\target\x86_64-pc-windows-msvc\release\psxrs-build.exe relink --outdir '<buildDir>' -o '<outputName>' --machine

# Final packaged delivery; retain cache during this series for incremental host compiles.
pwsh -NoProfile -File scripts/build/build.ps1 -KeepCache
.\dist\psxrs\psxrs-build.exe play .\target\packages\tetris-slots
```

The developer command is the release script's Cargo build narrowed to `cli`
(`scripts/build/build.ps1:45–55`); explicit target gives the path shown. Building `front` alone
does not relink the executable. The full script also builds native-run, stages toolchain/legal
files, validates relocated contract/doctor/C smoke/hashes, then publishes and optionally prunes
(`build.ps1:58–71`). It is a release gate, not necessary for every F-key edit. Do not create an
unmarked `target/cargo-release` by hand; that directory belongs to the release script.

Compiler selection is explicit override → executable-relative bundle → developer fallback
(`B/lift/toolchain.rs:88–104`, `toolchain/discovery.rs:5–27`). The env override above is for
relink/build only; restore its previous value before the scenario harness, which rejects inherited
PSXRS options. A different compiler identity may require a full game build. No compiler is needed
just to use an already-compatible image with direct `play`.

**Evidence recipe for each implementation handoff:** record source commit/dirty state, actual
Cargo output path, selected executable's SHA256 and file path, manifest hash, image and every
part DLL hash, compiler identity, link protocol/code and command/result. Use `Get-FileHash
-Algorithm SHA256 -LiteralPath <file>` for those explicit files; enumerate package translation
inputs and compare before/after inventories. For a pure host change require image, parts, chunks,
objects, game source, settings and saves unchanged; packaged runner/player hashes must equal the
chosen host only when refreshed. Record process image path and own PID at the later launch; a
title-bar change or a successful cargo command alone cannot rule out a stale player.

### 6.3 Compatibility and failure paths

`B/lift/relink/mod.rs:36–111` prechecks held files, compiler identity, recorded/parsed runner
entry/addends, header/objects/dispatch, builds a sibling stage, and publishes manifest last.
`kept.rs:15–74` recomputes each object's name/key and checks nonempty existence; it does not
cryptographically validate every object's bytes. `record.rs:44–65` keys compiler/flags/runner.
`toolchain/split_link.rs:89–142` validates part files and core exports; compatible part DLLs stay.
Relink still reads/checks kept sources and objects even when it ultimately keeps the image;
do not promise a constant-time binary copy on large titles.

- Same runner/key/protocol and matching image hash: copy host, keep image, emit
  `lift-image.exe: unchanged ... not linked` (`constants/relink.rs:41`).
- Runner/protocol differs but generated-code contract/objects remain compatible: compile runner
  and link against kept objects (split case reuses part import libraries/DLLs); no chunk compile.
- Header, code contract, fixed dispatch, compiler-key objects, part exports or legacy entry/addends
  fail: named full-build requirement, do not remove checks or edit manifest to force acceptance.
  Code-generation-only changes deliberately do not regenerate old chunks through relink.
- Running/in-use file: named refusal; `replace.rs:15–39` prevents rename-over-live-image tricks.
  Never close the owner's player to make a recipe pass. Failure returns exit1, malformed CLI exit2
  (`B/cli/relink.rs:19–43`); `--machine` emits the contract result.
- Replacement failure: reverse rollback (`replace.rs:42–101`). Process death mid-swap may leave
  `.psxrs-old-<pid>` backups; keep and diagnose them, do not prune as disposable cache.
- Direct play mismatch: refuse image/protocol before guest starts; source/probe failures name path.
  Native manifests cannot enter lift play/relink. Native integration needs a different adapter,
  not coercing backend metadata.

## 7. Bounded implementation sequence and exclusive ownership

All paths marked **new** are proposals. Every slice gets its own wave doc, exact accepted-base
brief, meaningful tests and commit; the lead creates/merges branches and transfers shared files
sequentially. No agents/worktrees were created by this audit. Each implementation row owns its
tests, constants, module wiring and a `PROVENANCE.tsv` row for every copied/materially ported
nxrs file, pinned to the reference commit in §1. Preserve psxrs's 200/250-line limits, platform
unsafe boundary, neutral front/build and shared HLE `Args` interface. Nxrs's monolithic modules
are behavioral reference/port material, not exemptions from these rules.

### H00 — Reproducible host iteration and identity (half day)

**Own:** `scripts/build/host.ps1` (**new**), `scripts/build/tests-host.ps1` (**new**), narrow
existing build helper integration, **new** `B/constants/identity.rs`, **new** `B/cli/identity.rs`,
`B/cli/mod.rs`, README, docs/03 and its wave doc.
Wrap §6's exact developer command and print absolute fresh artifact/hash; optional explicit
package relink invokes the real CLI. Preserve the release script's directory ownership and
active-process refusal. No game translation in the default host loop. Add host commit/build
identity to startup/status/report metadata (not a launcher version gate).

**Accept:** temporary packaging fixtures distinguish cargo output, dist and renamed player;
failure leaves old package/dist intact; host-only synthetic package run uses new host with
unchanged generated image hash. CPU tests first, visible fixture only under a later grant.
H00 is not a reason to delay running the already-supported narrow command.
Update docs/03's old child-host description to the in-process HLE/GPU topology proven in §6.1.

### H01 — Window lifetime, replies and P07a integration (1–2 days)

**Own:** `F/model/host.rs`, `F/services/platform/{message_loop,commands,pipe}.rs`,
`B/cli/play/{run,panel}.rs`, relevant lift cancellation entry points, and transferred
`G/services/platform/present/{mod,swapchain}.rs` ownership. Read/reconcile existing
`archive/2026-12-03/wave-playability` tagged work via lead review before editing these files;
preserve its maintenance1
fence/detach design rather than blindly merging or rewriting it.
The cancellation ownership set is `B/cli/lift_run/lift_protocol.rs` plus
`lift_protocol/{closed,context,image,workers,slot_workers}.rs`; add **new**
`B/cli/play/shutdown.rs` for the coordinator instead of growing RunHost beyond its limit.

Introduce explicit running→closing→detached→destroyed state. Stop accepting actions, publish
quit reply, cancel/join runtime work with bounded escalation, stop recording/input/audio writers,
drain/detach present surface, persist settings and final metrics, then DestroyWindow on its
thread. Avoid blocking that thread on GPU work. Handle every close origin and setup failure;
console/logoff callbacks request the same shutdown. Add power-state logging and request cleanup.

**Accept:** actual complete reply before disconnect; no submit/present after HWND destruction;
close during startup/capture/resize/stop-panel/recording; bounded stalled-device mock; owned child
and worker exit. Granted resize/minimize/fullscreen/close fixture shows no new VUID/surface-loss.
Existing G40 cannot be marked fixed from process exit0 alone.

### H02 — One action dispatcher and visible help (1 day; first user-visible milestone)

**Own:** `F/model/{host,events}.rs`, **new** `F/model/actions.rs`,
`F/services/platform/{message_loop,commands,help,window,title}.rs`, **new**
`F/services/platform/help_window.rs`, `B/cli/play/run.rs` adapter/tests.

Use typed action/request/result instead of ignored runtime key callbacks. Decode modifiers and
repeat once; route keyboard and pipe into the same action executor. Local window actions stay
on the window thread, expensive actions use bounded workers with completion results. Add
capabilities, visible result/failure text and title state slots. Register F1/F3/F4/F5/F6/F7/F8/F11
as their slices land; unsupported features must say why, never pretend success or count as done.

Implement F1 as an owned DPI-aware Controls window above the game, with focus/input shield,
keyboard/mouse navigation and close semantics matching §3. Leave fullscreen temporarily and
restore without changing saved preference; clear opening/closing held inputs. Keep stop panels
terminal and separate. Pipe `help` remains command help; add explicit UI action for automated
fixture tests without making ordinary quiet mode accept physical keys.

**Accept:** F1 pixels visibly present over continuously changing Vulkan frames; game resumes
after Esc/F1/Backspace and after child X; Esc in help never quits parent. Held F1/F11 fires once;
Alt+Enter once; Alt+F4 closes. Test the real RunHost path as well as pure dispatch. Verify at
100% and300% DPI and fullscreen restoration. A test asserting help labels only is insufficient.

### H03 — Settings, fullscreen controls and genuine F4 pacing (1–2 days)

**Own:** `crates/config/src/{lib,ini}.rs`, **new** config `model/options.rs`,
`services/store.rs`, `services/reload.rs`; `F/lib.rs`, settings/help/title actions;
`B/cli/run_args.rs`; `G/.../present/{mod,surface_choice,swapchain}.rs` after H01 ownership release;
**new** `G/services/pacing.rs` and adapter wiring.

Migrate current three-field ini losslessly; keep size/fullscreen and unknown future keys.
Add typed host settings, persistent/run-only layers, validated ranges, atomic save, one-second
reload with last-good retention and named error. Per-game identity must stop two developer
packages sharing `target/packages/psxrs.ini`; import legacy parent settings once, preserve file.
`get/set/run`, CLI run-only overrides and UI use one store; unsupported/restart-needed options
report that fact. Decide the effective override precedence explicitly: run overrides remain
run-only; a user action updates the effective session and persistent preference deliberately.

Wire F4 to a real host limiter and actual title/status state, default60, off=unlimited host
cap. **Do not disable console vblank, change simulation time, skip game draws, or force a30Hz
game to60.** Unlimited removes only host-added cap and may remain guest-limited. Forced vsync
changes supported present mode with safe recreation; never infer it from a label. Add picture-fit
and manual-size ownership, correct DPI rect handling, window state restoration and capture paths.

**Accept:** fake monotonic clock proves actual deadlines/cancellation/no busy-spin; synthetic
producer above cap shows60±tolerance then uncapped output; guest vblank/flip completion tests
unchanged. Settings survive restart, run-only values do not; invalid reload preserves last-good;
no extra cap compounds slower games. Visible F4 evidence includes timings and saved preference.

### H04 — Capture identity, F3/F8 and asynchronous readback (1 day)

**Own:** `F/services/{capture.rs,platform/screenshot.rs,platform/capture.rs}`, host action model,
`B/cli/play/run.rs`, `B/cli/lift_run/graphics.rs`, `G/services/platform/present/` capture functions,
**new** `F/services/capture_jobs.rs`, **new** `G/services/capture_request.rs` and tests.

Separate window PrintWindow, retained last-game frame and next-completed-game-frame requests.
F3/F8 follow actual nxrs readback behavior with different descriptive names; `shot window` is
window verification. Keep `capture` compatibility for existing matchers. Return requested and
completed frame IDs, dimensions, monotonic times/path; write PNG atomically. Encode off UI/GPU
critical thread with bounded queues; timeout/no-frame/device-lost/write-denied errors must be
visible. Provide reusable completed-frame subscription for H07 and bounded fault-ring H05.
Resolve run paths to absolute once and use run-relative capture requests exactly once; include
relative-package/absolute-package/override/test-run path tests. Use collision-resistant filenames
and create-new publication so a second session cannot overwrite the first session's capture.

**Accept:** window capture contains help/title at window dimensions, game capture excludes UI
and retains native dimensions; next-frame request is demonstrably newer than request sequence;
stalled/no-frame does not return an old file as success; input/status stays responsive while PNG
encoding; late capture/quit safe. Retained game image must not be overwritten by help/stop UI.

### H05a / H05b — Operational diagnostics and complete pipe adapters (1–2 days each)

**Own H05a:** `F/services/{metrics,log,control}.rs`, `F/model/{status,control,host}.rs`,
`B/cli/play/run.rs`, `B/cli/lift_run/{graphics,graphics_rate,gfx10_times}.rs`, existing runtime
thread/history snapshots, `G/services/{host,shown}.rs`; **new** neutral diagnostic snapshot model
and backend adapters. **H05b:** new bounded memory/watch/pass-dump/cache adapter modules under
`B/cli/` and `G/services/`, platform code only under existing platform roots; same command owner.
Concrete additions: **new** `F/model/diagnostics.rs`, `B/cli/host_diagnostics.rs`,
`B/cli/lift_run/diagnostics.rs`, `G/services/diagnostics.rs`; existing
`O/registry/history.rs`, `O/startup_thread_records.rs`,
`B/cli/lift_run/lift_protocol/{called,progress,guest_access}.rs` supply snapshots.
H05b additions: **new** `B/cli/host_memory.rs`, `B/cli/lift_run/diagnostic_watch.rs`,
`G/services/pass_dump.rs`, `G/services/platform/present/fault_capture.rs`.

Implement F5 and every applicable debug/control row in §4. Snapshot threads with guest PC,
current import/wait and backend; expose gaps/refusals and PS4/PS5 submit/present counts, actual
availability, no-device reasons. Add per-frame CSV, CPU/memory, frame source/dimensions and optional
periodic diagnostics. Fix shell-only metadata in live play. Aggregate runtime stderr, front and
stop information with a common monotonic origin and bounded records. F5 writes text plus target/
pass captures through real GPU hooks; optional stall/fault dumps are bounded once-per-event.

Memory inspection uses checked backend access leases; address arithmetic/length/path validation
precedes allocation. Write tracing must not interfere with correctness watch resets or protection
tracking; if a backend cannot supply writer PC, report that limitation rather than invent it.
Add explicit control capabilities for absent/stripped symbols and unsupported tracing modes.

**Accept:** a fixture waiting in a known import appears in `threads`/F5; deliberate refusal
appears in gaps/log/report; known PS5 submission increases its own counter; memory dump exact
bytes and unreadable-range reason; no-device and failed-output tests. Fault-ring reports actual
previous/current frame IDs, capped storage. Tests must fail if adapters are replaced with constants.

### H06a / H06b — Complete input and focus ownership (1–2 days / 2–4 days)

**Own H06a:** `I/formats/{keyboard,scripted}.rs`, input state model, `F/.../{input_events,presses,
message_loop,commands}.rs`, `B/cli/pad_route.rs`; **new** source-state aggregator, raw-mouse,
touch-gesture and applied-input scheduler modules. **H06b:** `I/services/monitor*`, platform HID/
XInput modules, **new** Nintendo/WinMM/slot/motion modules and corresponding `O/pad*` boundary.

H06a implements WASD/IJKL, mouse speed/inversion/clip/reset, drag/pinch/rotate, per-source held
buttons/axes/touches, focus release and modal shielding. Tokenized holds start when applied,
not queued; releases cannot clear newer or other-source input. Preserve explicit psxrs release
and default-held grammar; replay records/replays transitions with timestamps and identity.
Map host PS/Home commands separately, using edge/hold state and release-to-resume guards.

H06b adds backend-neutral player slots, device labels/state command, merge/press-to-join/keyboard
ownership/remap settings, Nintendo/WinMM support, motion and Sony touch contacts, per-device
rumble/light policy and output errors. Translate available physical data to documented psxrs HLE
fields only; unsupported HD/haptic encodings remain named capability gaps until implemented.
Concrete new input modules: `I/model/source_state.rs`, `I/model/slots.rs`,
`I/services/input_schedule.rs`, `I/services/replay.rs`, `I/services/monitor/nintendo_pads.rs`,
`I/services/monitor/winmm_pads.rs`, `I/formats/{nintendo,motion,button_map}.rs`,
`F/services/platform/raw_mouse.rs`, `F/services/touch_gestures.rs`; H06a expands existing
`I/model.rs` and `O/pad.rs`/`O/pad/data.rs` for contacts, H06b owns `O/pad/port.rs`/outputs.
Pad disconnect clears only that source and assigned slot; polling continues while background
policy prevents guest leakage. Default normal play remains usable without a physical controller.

**Accept:** inspect actual `scePadReadState` outputs for every button/stick/trigger/touch mapping;
two sources holding same button, focus loss mid-hold, pad removal, overlapping timed presses and
UI-encoding stall do not stick or shorten holds. Test keyboard axes and two contacts, no input
leaks through help/cheat/quit prompts. Granted hardware checks for Sony/XInput and available
Nintendo/legacy devices show press/release/axes/rumble; absent hardware stays unproven, not passed.

### H07a / H07b — Audio policy, clock and F7 recorder (1–2 / 2–3 days)

**Own:** `O/audio_out*`, `O/services/platform/audio.rs`, **new** shared audio-policy/mix-tap and
guest-clock modules; F settings/actions; **new** `F/services/recording/` and platform Media
Foundation writer; GPU frame subscription from H04, backend adapters in B/R.
Exact new service entry files: `O/audio_out/policy.rs`, `O/audio_out/tap.rs`,
`O/guest_clock.rs`, `F/services/recording/{mod,session,timeline}.rs`,
`F/services/platform/recording/{mod,writer,audio}.rs`. Clock consumers include
`O/{startup_time,startup_process_time,video_out_vblank}.rs` and blocking-wait adapters;
any further consumer must be enumerated in the H07a brief before enabling scaled time.

H07a adds real focus mute with fade, slowdown policy and observable underrun/queue metrics;
preserve queued samples, callback/cancellation behavior and guest audio timing. Provide a mixed
pre-output tap for recording. A shared monotonic guest-clock abstraction must cover guest time
queries/waits/vblank/audio before `speed` or smooth recording is enabled; never scale one timer
in isolation. Normal rate remains1.0; experimental rates are tagged performance-ineligible.

H07b consumes completed frames and audio off critical paths, writes H.264/AAC CFR15..60,
handles even dimensions/resolution changes explicitly, toggles real recording state and finalizes
on stop/quit. Match nxrs smooth recording only after H07a clock coverage; restore clock/taps on
all failures. Encoder start/no-frame/failure/stall produce actual state and named messages, not
`recording 1` solely because start was requested. Port compatible Media Foundation pieces with
provenance; do not import nxrs runtime globals into front.

**Accept:** generated frame/time/audio fixtures produce a decodable file with correct frame count,
duration/audio samples; every failure releases taps and restores clock. Granted short real F7
start/stop+quit recording, visible title state, audible normal play and no cumulative A/V drift.
Recordings or slowed clocks cannot qualify as real-time gameplay performance.

### H08a / H08b — F6/host prompts and real cheat functionality (3–5 / 3–5 days)

**Own:** new `F/services/platform/prompt_window.rs` and neutral panel model; **new** shared
cheat parser/VM/store modules in `crates/os/src/` with platform operations isolated; B/R memory/
module adapters; `PROVENANCE.tsv`; translated-code patch-set interface only in a separately
reviewed H08b. New entry files: `O/cheats/{mod,parser,vm,store,bindings}.rs`,
`F/model/prompts.rs`, `B/cli/host_cheats.rs`. H08b separately owns
**new** `B/lift/cheat_patches.rs`, translator patch emission modules, runtime dispatch patch
selection and native executable-page adapter; do not collide with P08 dispatch work.

First implement F6 and PS+Create through a real service: load per-title/build definitions,
list master/toggle/value/broken state, navigate/close with input shield, persist enabled/value
files, bounded checked data writes at the agreed game-frame boundary. Port nxrs VM/parser
semantics where applicable, but map main/heap pointers and buttons through psxrs adapters.
Reject wrong build/address/opcode and code writes that cannot affect lifted code. H08b implements
validated compile-time patch sets for translated-code cheats (requires full title rebuild): bind
patch definitions to source/build hashes, produce original/patched code variants, select at safe
dispatch boundaries, and restore by selecting original code. Preserve unwind/return ABI and
invalidate incompatible package code contracts. Native code changes require validated page
ownership, quiesced execution and instruction-cache synchronization; otherwise refuse by name.
Tests compare changed execution and restoration, not merely changed guest memory bytes.
Until H08b lands, code cheats remain explicitly unsupported and full cheat parity remains open;
a panel alone is not completion. This separate optional-use feature does not force game rebuilds
for the ordinary F-key loop or enable cheats in baseline scenarios.

Use the same prompt service for Home/PS quit confirmation and eventual OS UI requests. No
Switch applet assumptions or success-only placeholders in shared front.

**Accept:** synthetic guest data changes and restores through VM, keyboard/pad/pipe actions agree,
wrong-build/read-only pages refuse without partial writes, enabled/value persistence round-trips,
input does not leak at dismissal. Test no-cheats state honestly. Title-specific cheats are not
needed for window-key acceptance, and must remain off during scenario/performance acceptance.

### H09 — Optional display framegen / external-app parity (3–5 days)

**Own:** **new** `G/services/platform/present/framegen/`, associated shader data and compile
wiring; **new** `F/services/platform/lossless.rs`, settings/status integration. Present owner
must release H01/H03/H04 files first. No concurrent P05/P07b edits here.
New framegen entry files are `G/services/platform/present/framegen/{mod,history,pacer,flow,
interpolate}.rs`; shader data belongs in a new `crates/gpu/shaders/framegen/` directory.

Implement the bounded history/pacer/completion ownership from nxrs's current builtin path,
then optional user-supplied LSFG resource loading and explicit fallback. Default off. Keep real
guest/accepted base frames and generated display outputs as separate counters. Handle resize,
hitch, below-threshold rates, device loss and shutdown without stale history/semaphore reuse.
External LosslessScaling launch uses explicit installed path/discovery and owned launch result;
do not bundle the user's DLL or make its presence a requirement for normal play.

**Accept:** synthetic motion/output-rate and resize/hitch fixtures, true fallback/error status,
no generated count enters real-game FPS. A missing LSFG installation leaves that external path
unproven while builtin tests can pass. This is host feature parity, not the solution to docs/09.

### H10 — Scenario correctness, timing, checkpoints and reports (1–2 days)

**Own:** `S/{play,play_lift,play_lift_run,play_native,play_steps,play_control,play_screens,
play_route,play_report,play_progress,play_activity,play_paths,play_gpu}.py`, scenario/checkpoint
schema and focused tests. Split large modules by concern rather than adding more nested logic.

Implement §5.3: structured route result, required checkpoints, timestamped input/capture IDs,
positive active validity, seed-copy isolation, unified logs, effective options, bounded worker/
overall deadlines and harness-owned process tree. Wire `--stall/--diag/--faults` to actual
capabilities or refuse unsupported requests at preflight. Add replay and distinguish shot modes.
Fix metrics fallback and incomplete artifact discovery; report-generation failure retains result
and exits failure. Check both GPUs immediately against the assigned grant; current
`play_gpu.py:14–18` is bus04-only with30s looks. Bring it into the binding one-workload-across-both
cards/no-quiet-machine-wait rule without adding another supervisor/approval system.

**Accept:** fake processes show missing status/matcher/hung capture cannot bypass overall timeout;
failed route sends no later inputs; bad/missing checks/seed fail before launch; report catches
runtime stderr errors; empty windows yield None; nested captures recorded; unknown/game-over
rows excluded; failed cleanup/report exits nonzero. Input release and other-source isolation
survive exceptions. CPU fixtures do not open owner's devices or query/control their player.

### H11 — Real routes, active controls and visible normal handoff (1–2 days plus granted runs)

**Own:** `S/scenarios.toml`, `play_controls.py`, `play_board.py`, `play_observe.py`, focused
tests, external reviewed reference manifest and wave evidence summaries. H10 owns shared driver
files until merged. Maintain hash-pinned stable packages, not temporary game rebuilds.

Resolve Tetris single-drop ambiguity with H04/H06 timestamps and a bounded first-transition
observer. Add sustained placement/hold/line progression and game-over negatives; add calibrated
Neptunia encounter/HUD/control checks from actual acquisition. Each planned route has a total
bound, named expected states, declared save origin, required effect and failure result. Never
promote observation flags just because an agent viewed a plausible image.

**Accept:** one granted route/control run per title after CPU fixtures; stop on unexpected fault
or device loss, no automatic retries. Inspect individual before/after PNGs plus sheets. Then
perform §8's normal-play key/controller/audio handoff. A failure produces the exact smallest
correction, not a loop of longer diagnostics. Sustained60fps remains docs/09's later gate.

### H12 — Shared native interactive adapter (3–5 days, first-flip boundary explicit)

**Own:** `R/bin/native-run/`, `R/services/platform/execution*`, native package loader, B's
backend-neutral player factory (**new**, separate from lift runner), front capability adapter,
native S scenario route after H10. Reconcile the lead's unmerged native-graphics work before
assigning ownership. Keep address reservation before GPU/driver initialization and lifetime
leases before mapping teardown.
New adapter files: `B/cli/player_backend.rs`, `B/cli/native_play.rs`,
`B/cli/native_play/{run,devices,diagnostics}.rs`; add the `runtime_native` dependency in
`crates/build/Cargo.toml` only after checking the graph stays acyclic. Shared services stay
below both adapters; `runtime_native` must never depend on the CLI. Keep `native-run` headless
tests separate from this interactive entry.

Attach native runtime to the same window/actions/input/audio/capture/metrics services. Publish
actual backend, mapped-image hashes and faults. Preserve headless probe as its own mode; do not
relabel `app.exe` as lift or put native HLE forks in front. First deliver synthetic native GUI
parity, then a bounded first-flip/real-route run. Native first-flip/startup failures remain named
R3 work; do not promise frontend changes solve them or invent a native FPS comparison.

**Accept:** the same synthetic/manual host matrix passes against native adapter, guest pad data
and diagnostics are real, teardown revokes memory access; real-title acceptance requires first
flip and the same state-verified route. Native absence cannot be hidden behind shared source.

### Scheduling and realistic finish line

Order: **H00 → H01 → H02 → H03 → H04 → H05 → H06 → H07 → H08 → H09 → H10 → H11 → H12**.
H10's CPU-only schema/tests may proceed after H04's interface is fixed if the lead gives distinct
ownership; H11 requires H06/H10. First visible milestone is H02, not waiting for every advanced
feature. End-to-end full host parity is **several weeks of bounded slices**, not an afternoon of
F-key labels. Estimates exclude exclusive test-slot waiting and native guest-correctness fixes.

After H11's lift operational handoff and disposition of H12's native first-flip boundary, return
to docs/09 **P05 → P06 → P08a/b and P07b** using trustworthy active scenarios. Native completion
continues as an explicit R3 dependency for any native parity claim, consistent with docs/09's rule
that native does not block lift X9. Any unfinished applicable H08/H09/hardware capability stays
on the accepted work list; do not claim “all nxrs window functionality” while it remains absent.
No change to the no-skipped-draws/native-resolution/real-game600s60fps acceptance bar.

## 8. Verification recipes and normal launch handoff

### 8.1 CPU/static gates for the implementation agent

Use actual package names (`front`, `config`, `input`, `cli`, `os`, `gpu`, `runtime_native`).
Target changed-crate tests first; at milestone run fmt, all-target clippy and workspace tests
under the assigned heavy CPU slot. Device/window opt-ins remain unset. Script tests:

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
$env:PYTHONDONTWRITEBYTECODE = '1'
py -m unittest discover -s scripts -p 'test_*.py'
pwsh -NoProfile -File scripts/build/tests.ps1
git diff --check
```

Future host tests use independent expected behavior: real file pixels/timestamps, actual guest
pad state, known waiting thread, encoder contents, deadline/cancel and lifetime ordering. Do not
mirror the action enum/help string and call that F-key acceptance. Mutation checks should fail
if the RunHost adapter is disconnected, framegen counts are substituted for game frames, a
route failure is ignored, or input applied-time scheduling is changed back to enqueue-time.

### 8.2 Granted visible/manual key matrix

Use a **normal** owned player (no `--test-run`, no silent-audio, no inherited instrumentation or
speed/cheat overrides). One workload across both GPUs, assigned bus and time bound. Do not touch
PID27872; arrange the later test only after its slot is released. Capture through PrintWindow,
not screen copying, and inspect the image. Suggested bounded test: ≤180s synthetic host scene,
then one≤240s normal title check; expensive media tests receive their own explicit command bound.

1. Record selected exe/package/parts hashes and process path/PID, window/render dimensions,
   backend, audio mode, effective config and device bus. Start with a moving patterned scene so
   stale images/stop-panel substitution can be detected.
2. F1 open, navigate/change one implemented option, close with each supported dismissal in
   separate cycles; verify visible pixels, no guest inputs and resumed frame progression.
3. F3/F8: inspect new PNG contents/frame IDs and visible path feedback; `shot window` includes
   host UI, game capture does not. Check failing path produces a visible error.
4. F4 twice: verify effective cap/timings/title and preference persistence; an already slower
   title is not sufficient to test limiting—use the synthetic producer too.
5. F5: open produced diagnostics and correlate known thread/wait/counters/target images, not
   just file existence. F6: navigate real fixture cheat state and verify memory effect/refusal.
6. F7 start/stop: visible recording state, decodable advancing frames and audio, finalization;
   no-frame/encoder failure and quit-during-recording covered by isolated fixtures.
7. F11 and Alt+Enter out/back: restore placement on correct monitor; hold key to prove one action.
   Try unassigned F2/F9(single-screen)/F10/F12 and Ctrl/Shift combinations: no invented actions
   or system-menu hang. Resize/minimize/DPI/focus changes preserve valid presentation.
8. Keyboard WASD/IJKL/buttons, mouse mode/touch, physical Sony/XInput as available: demonstrate
   actual guest state and control response; focus loss/modal/disconnect releases only its source.
   Confirm Home/PS quit cancel and confirm semantics in disposable owned fixtures.
9. Exit through X/Esc/Alt+F4/pipe on separate fixture runs; verify reply, surface detachment,
   persisted settings, silent motors/audio, and no owned processes left. Never kill by image name.

A quiet scenario intentionally rejects these physical keys; it can test actions over a declared
test adapter but cannot replace the normal/manual verification above.

### 8.3 Scenario and owner delivery commands

After H10/H11, run explicit host path, named purpose and bounded duration under grants:

```powershell
py scripts/play.py --list
py scripts/play.py tetris-controlled --exe D:\Projects\psxrs\dist\psxrs\psxrs-build.exe --seconds 240 --label host-tetris-controls
py scripts/play.py neptunia-controlled --exe D:\Projects\psxrs\dist\psxrs\psxrs-build.exe --seconds 360 --label host-neptunia-controls
```

The Neptunia command currently needs missing reviewed response references; do not run it expecting
an automatic pass at this baseline. Observation-only acquisition remains the named bootstrap.
Current image hashes are pinned in scenarios; if a compatible runner relink changes an image,
use the supported `--image-sha256 <verified new hash>` and record why it changed, never replace
the expected hash merely to silence an unexplained mismatch. Read report/activity/route states,
all runtime error streams and before/after images. A script exit0 at today's base is not proof
of required-route/control/report success.

Final normal launch is the last command of §6.2 with the selected title package, **without test
mode**. Visibly confirm window and audio, show controls, and distinguish title/menu from actual
play. For Tetris, navigate the documented route with normal input and demonstrate piece control
if delivering gameplay; title-only launch must be described as title-only. Leave that normal
player for the owner only when requested and transfer its PID/GPU slot to the lead. No automated
workload follows beside it. Report direct visual observation separately from process/control
status. Handoff includes exact executable/hash, ini/save paths, key map, capture/recording paths,
current limitations and the next docs/09 slice.

## 9. Audit completion and explicit unproven work

This document's source census covers main Win32 F keys/modifiers, contextual help/cheat/quit
commands, keyboard/mouse/controller routes, focus/audio/pacing/window lifecycle/settings,
registered control commands and backend/harness packaging boundaries. Reference help strings
were checked against action and render consumers; significant differences are recorded above.
Number10 was free before creation; only this file and `docs/waves/X9-WIN32-HOST-PLAN.md` belong
to this wave. The wave report records final Git verification and commit.

Unproven here: exact live F1/F3 effects in the owner's binary; physical controller behavior;
current binary/part/object integrity beyond read manifest metadata; fresh relink compatibility;
new feature timings; latest route success from normal saves; single-drop cause; sustained active
Tetris/Neptunia60fps; native first flip and interactive play; recording/LSFG hardware support.
Those have bounded implementation/acceptance steps above. No new GPU/CPU timing, screenshot,
successful build, scenario or product fix is claimed by this planning audit.
