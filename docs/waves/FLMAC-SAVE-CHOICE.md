# FLMAC-SAVE-CHOICE — Mac lift, 2026-12-13

Plan before code, `flmac-save-dialog` at `2d6a1063`. The E4b probe in
FLMAC-SAVE-DIALOG saw LIST/SAVE, zero directories, a new item with icon
and default label, focus 4, style 0, default Back. Provide exactly this
interactive flow on an empty isolated test root. No automatic selection,
slot allocation by the host, profile use, overwrite or invented success.

1. In the approved OS startup dialog and pad files/siblings: validate ABI and
   outputs, provide an owned generation-scoped prompt and result, atomically
   gate pad state/history and suppress held inputs through release.
2. In CLI lift registration/families and play/run: bridge the enabled host
   and registry, invalidate on close and runtime end. Preserve default
   opt-out and the published front trait signatures.
3. In the approved Mac front/adapter paths: show a nonblocking choice surface,
   capture the same generation, require fresh input and keep status/quit live.
4. Exercise validation, lifecycle, cancellation, controls, races, shutdown
   and capture through CPU fixtures. Run docs/14 gates serially, 600 s each.
   No device, live profile or game. Propose cancellation-only verification.

## Built

* Diagnosis and ABI: FLMAC-SAVE-DIALOG, especially generated
  `chunk_00019.c:30009–30042,30109–30146,30517–30635` and live
  `player.out.txt:2533–2538`. The actual title polls for 3, checks common
  result before the directory, and chooses its own free slot on OK + empty
  directory. A successful Open without a UI would strand it or invent a choice.
* `os/src/startup_dialogs{.rs,/save_dialog_session.rs,/save_dialog_abi.rs}`,
  `startup_common_dialog.rs`, `startup_hle.rs`: one opt-in session per
  registry, retaining service exclusivity. No session preserves the named
  refusal and the existing diagnostic. Only an initialized LIST/SAVE, current
  user/title, zero directory count (non-null unused pointer permitted),
  new item, default label, focus 4/style 0, null userData, matching ABI sizes
  and address-derived magic are supported. Check animation and optional Back
  policy. No guest pointer is handed to the window. Invalid parameters,
  existing roots, unsupported operations or malformed icon fail by name.
  The icon is validated, not logged or added to the text-only front API.
  Bounds: 16 MiB encoded (existing save icon policy), 8-bit PNG at most
  1024 × 1024, decoded via `front::icon_size`. These are support limits.
* `pad.rs`, `pad/choice.rs`: generation, single winning answer and the
  pad's current/history view use the same pad mutex. Open clears prior
  samples and serves neutral, preserving connection and outputs. The raw
  physical state stays available for suppression. While open both reads
  return neutral; on withdrawal clear history again, mask held buttons,
  axes until neutral and touch until release. Acceptance invalidates the
  generation atomically. Back-disabled, invalid row, duplicate and stale
  answers fail. No guest memory or UI calls while holding this lock.
* Status 1 initialized → 2 running → 3 finished, never advanced by poll
  count. GetResult requires an actual answer. Check mapped spans, overflow,
  page protection overrides and aliasing before the guarded writes. Committed
  guest stack pages can have no HLE protection record (`single_process/access/gfx.rs:9–24`);
  the actual copy remains fallible. No atomicity claim against a concurrent
  guest unmap. Preserve pointers, padding and reserved bytes, mode 1,
  common result 0 New or 1 Back, button 0, null userData, 32 zero directory
  bytes if supplied. No SFO output for New or Back. Terminate invalidates
  and releases ownership. A programmatic close never selects New.
* `build/src/cli/play/run{.rs,/choice.rs,/host.rs}`, `lift_run{.rs,/families.rs}`:
  the published API remains unchanged. A prepared window opts in before
  launch, only for an isolated test root with no savedata entry. Registration
  passes the same pad and save root. Check freshness again on Open and
  successful selection delivery. No host mount/file creation. Quit and a
  worker lifetime guard (including unwind) invalidate even a noncancelable
  generation. Normal stop and fault reporting remain in place.
* `front/adapter/appkit_{internal.h,panel.m,window.m}` and Mac platform
  `window`, `adapter`, `choice_surface`, `choice`, `message_loop`, `presses`,
  `capture`: a nonmodal AppKit layer above the Metal view, title and one
  highlighted row, select and optional Back hints. The UI observes edges
  before and during Open, requires a neutral tick after display, tracks held
  inputs by source, and discards pending answers on focus changes. Physical
  input requires key focus; explicit control presses require a visible window.
  The same rendered BGRA bitmap and generation are used for the centered
  in-process capture. Mismatched generations refuse readback rather than
  label a stale picture. No frame counter updates or extra guest presents.
  Status exposes `choice_generation` and `choice_ready` only while displayed.
  The UI never holds the guest-call lock or blocks on a modal dialog.

## Tests

New controls, not a live rerun of the original failure. All passed.

* OS `save_dialog` (13): seven prior diagnostic and no-consumer controls;
  new ABI shape, count, icon, pointer, protection and overlapping-output
  negatives with no writes; existing destination refusal; actual registered
  init, contention, polls, early result, New, Back, reopen, stale answers,
  disabled Back, active termination and service release. Two pad tests use
  both `scePadRead` and `scePadReadState`, including pre-open history,
  held controls, motion, touch, neutral/repress and connection, and race
  two answers for exactly one winner followed by forced invalidation.
* Front `choice` (4): default opt-out, release before fresh choice,
  Back-disabled, focus loss/stale generation, shutdown withdrawal, and
  matching or stale capture pixels with no invented present. CPU surface
  double exercises the production input and composition state machine.
* CLI `save_choice` (1): empty marked test root vs normal/existing root,
  real PNG path and malformed signature, registered OS → RunHost prompt,
  invalid row, worker guard drop and quit invalidation. CLI close regressions
  included in the combined gate.

## Verified

Mac lift CPU only, 2026-12-13. No game, GPU, dump or owner profile.
Sequential Cargo commands supervised by `PYTHONDONTWRITEBYTECODE=1
/usr/bin/python3`, 600 s per PID. Load at launch is 1/5/15-minute average.
`cargo fmt -p cli -p os -p front` during editing. `git diff --check` clean.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p os --lib save_dialog
cargo test --locked -p os -p front -p cli
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
```

Focused development, including compile corrections:

* First command 31647 exit 101 (missing test Mutex import), 31672 exit 0,
  13 passed. Loads 1.64/1.98/2.74 and 2.42/2.07/2.66.
* `cargo test --locked -p front --lib choice`: 31686 exit 101 (CATransaction
  import), 31718 exit 101 (test doubles missing touch_changed), 31778
  exit 0, 4 passed. Loads 2.63/2.11/2.67, 2.07/2.04/2.62, 1.90/2.00/2.60.
* `cargo test --locked -p cli --bin psxrs-build save_choice`: 31783 exit
  101 (test bridge visibility), 31810 exit 0, 1 passed. Loads 1.90/2.00/2.60
  and 2.14/2.03/2.58. Added negatives and layer layout/flush before final gates.

| Gate | PID | Load | Wall s | Exit | Result |
|---|---:|---|---:|---:|---|
| 1 | 31854 | 1.60/1.78/2.34 | 2.33 | 0 | 13 passed |
| 2 | 31874 | 3.32/2.13/2.46 | 46.90 | 0 | 827 passed |
| 3 | 32977 | 9.81/4.21/3.22 | 14.26 | 0 | clean |
| 4 | 32988 | 12.75/5.16/3.57 | 9.11 | 0 | no denied lint |
| 5 | 33368 | 15.39/5.97/3.88 | 176.96 | 0 | 9,985 passed, 43 ignored |
| 6 | 36870 | 13.60/12.99/7.56 | 17.67 | 0 | release host |

Gates 4–5 emitted the existing unused runtime dependency warning in the
translator manifest. Host SHA-256
`c70827fea0c32c4d81e1dcf565ad461d5ccd52967d4cc8585848529166b808ab`.
Only provenance comments added to OS code after these gates. Source and
test line caps checked, including adapter source. All owned PIDs gone.

Default host compatibility: Mac workspace includes unmodified ShowHost
and other hosts; `cargo check --locked --target x86_64-pc-windows-msvc
-p os -p front -p cli --all-targets` PID 36927 load 6.96/11.32/7.34
exit 101, libmimalloc-sys C++ missing MSVC `wchar.h` on this Mac. Same
command without `-p cli`, PID 37150 load 8.25/11.42/7.44 exit 0. Windows
rerun gates 1–2 natively and the CLI `save_choice` filter above. No Windows
platform or harness edits.

### First grant: cancellation only — command and bounds

One unmeasured M2 Ultra Mac lift, 720 s plus 60 s cleanup. Verify release
hash above, CUSA00575 + patch, retained FirstLightClock v2 `9d43da74…`,
manifest `f91cd39a…`, patched driver, free users and exclusive GPU lock.
Use the FLMAC-SAVE-DIALOG verified APFS cache-only clone/exchange procedure
(`638a9299…`), restore original inode and hash after player exit. Fresh
private 0700 `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/<unique>/game`,
outside Git. One bounded supervisor/control issuer, no owner input or data.

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

Follow calibrated ramp 1–62, wait 11 s, capture Circle objective, Options
~0.20, inspect pause. Only when Save Game visibly selected, Cross ~0.18
**once to open**. Verify release, neutral guest pad, pending polling,
stable generation with ready 1 across status and a retained capture showing
New Save / Back. Within 30 s of Open, only if visible and unchanged, Circle
~0.18 once for Back. Never confirm New. Verify disappearance, finish/result/
terminate, guest returns to menu or gameplay, no mount or files. Preserve
trace omissions and any first fault. Respect existing capture and progress
deadlines; stop immediately on refusal, unsafe ambiguity, loss, hang, reset
or freeze. Socket quit, G40, PID cleanup, no relaunch. No creation or restore
grant inferred.

### Live cancellation — `ce592417`, 2026-12-13

**Passed the scoped Back check.** The guest waited for the choice while
real presents continued. One fresh Circle removed the visible prompt,
GetResult and Terminate succeeded, and the title returned to Options.
No New selection, file creation, overwrite, restore, retry or second launch.

* Exact command above. Stopped private 0700 ROOT retained at
  `/Users/chris/Projects/FLMAC-SAVE-local/back-ce592417-01/game`.
  Paths below are relative to its parent. Empty at launch, no savedata,
  no profile overrides. `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3`
  supervisor/control issuer **37430 exit 0**, verified player **37442 exit
  0** after 402.632 s. One private decision FIFO to the supervisor, not
  a second player control client. Launch load 1.55/4.10/5.28, WindowServer,
  Terminal and screen sharing present. Supervisor load samples 6–29%.
  1,643 checks, status 2 s, progress 60 s, Back required within 29 s of
  initiating Open, overall 720 s + 60 s cleanup. No safety stop, loss,
  reset, freeze, hang, recovery or deadline. No build for this grant.
* Verified the release hash above, FirstLightClock CUSA00575 base + patch,
  v2 stop export, image `9d43da74…20d0`, manifest `f91cd39a…8d45`, ICD
  `ca22418e…`, driver `4b720b6d…`. Verified no conflicting users before
  and under the exclusive GPU lock. APFS cache-only clone and atomic
  exchange; seed, clone, active seed and restored original SHA-256
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** and wrapper `cfacb28a…2628` restored after
  exit; clone **34370721** retained at `used-cache`. `player.out.txt`
  (P) 359,373–374,385,394,404,2652: patched MoltenVK 1.4.2 psxrs on
  M2 Ultra; 70,920,416 bytes loaded in 352 ms; 5,324 modules and
  1,268 graphics/430 wave pipelines queued in 1,112 ms. Ten new graphics
  keys verified during observation; 70,931,632 payload bytes saved to clone.
  P:378–383,397–403,405 retain 14 primitive restart warnings, zero
  `[mvk-error]`. Not a clean performance qualification or an FPS test.

#### Action, display and real presentation evidence

`steps.jsonl` (S) 1583–1726: calibrated ramp through 034, wait 11 s.
Inspected 035 (pier and Circle light-speed objective) then Options ~0.20
at +374.14. Inspected 036: **OPTIONS → SAVE DATA → Save Game — Press ✕**
highlighted, above New Game and Load Game. Only then one Cross ~0.18 at
+387.79 (S:1800–1802). `game/run.log` (G) 1729–1732 shows press and
release at front 387.41 → 387.59. P:2529–2535 shows Cross `0x4000`,
Open and then connected neutral pad. S:1804–1871: 63 status samples
with generation **1** and ready **1**, maximum sample gap 0.28 s.

Inspected **037-choice.png**: centered dark Save Game dialog, highlighted
yellow **New Save**, “✕ / X Select” and **“○ / Z Back”** over the Options
menu. Supervisor verified released Cross, neutral guest pad, running poll
and unchanged generation/ready before and after readback and immediately
before Back. G:1741, S:1812, `supervisor.log:90–96`. Only after inspection
and matching generation, **one Circle ~0.18** at +397.77 (S:1870–1872),
9.973 s after initiating the opening Cross. G:1799–1802 shows Circle
397.38 → 397.56. No choice in S:1873 onward. Inspected **038-after_back.png**
at +400.20: original Options menu, Save Game highlighted, no overlay.
38 successful in-process captures, no error reply. SHA-256:

| Capture | Hash |
|---|---|
| 035-objective | `6f459448599bddacaa33d96305266c6b559315832ce50fb89cf821a0e668f19d` |
| 036-pause | `b0a3f4d9c746b12b08a03a2aacb5c92af2ab588b200018338da6957b8cfa1ae2` |
| 037-choice | `534ae9c5f5c3a7f47ed6a2983e182d343f496492df926118343c18d99bc3c6f6` |
| 038-after_back | `4c8e69d65ac2e23fc78dd1ce094f198114178deb3c25c751f55e6fe49f33e97e` |

**Guest pause vs display:** the guest dialog thread spent **9.844051 s**
between Open return (trace us 386454865) and GetResult entry (396298916).
This is a guest poll interval, not a stopped renderer. First and last
generation-1 replies S:1804/1871 (+388.05/+397.77) show `game_flips` and
`accepted_presents` **8822 → 8943 (+121)**, GNM submits 17846 → 18088
(+242). `frame`, flips and accepted presents agreed on every active sample.
037 was bracketed by 8841/8845. S:1871/1873 immediately across withdrawal
both report **8943**, generation 1 → absent, no extra present for hiding
the layer. S:1892 at +402.25 shows 8999 accepted, 18200 submits. These are
host presentation counters (`graphics/diagnostics.rs:21–32`), not inferred
from overlays, PNGs or monitor scanout. No gameplay resume was requested.

#### ABI, result and shutdown

* P:2530–2534 thread 24: Initialize and Open both returned 0. Sample
  mode/display 1/1, animation present, no message/error/progress/userData
  or option override, items present, default title, non-null dirs count 0,
  new item present, no custom label, icon and size set, focus 4/style 0.
  Reaching RUNNING implies the actual request passed header, user, range,
  animation, item and bounded PNG decode checks. No icon bytes or private
  contents logged. P:2535–2598: all 11 sampled reads after Open before
  Back were connected, neutral sticks/buttons/triggers; P:2603–2616 stays
  neutral after Back. No Circle edge in these guest samples.
* P:2536–2544,2599–2602,2621–2643: 39 UpdateStatus calls, first four
  returned 2, 35 pairs omitted. FINISHED is inferred from the title
  leaving its poll loop and the guarded GetResult succeeding; the final
  poll value is not directly logged. GetResult and Terminate each returned
  0 once. API success is not the selected row: Back maps to cancellation
  (common result 1), covered by CPU tests, not a dump of guest output.
  52 trace lines including all 22 summaries and footer: 52 attempts,
  52 returns, zero faults, 38 pairs omitted (35 polls and three of seven
  searches). No first refusal. Zero mount, icon-save, parameter-write,
  delete or unmount calls. No savedata entry throughout checks or at exit;
  no files in data/temp/download. No save or reload candidate.
* Release cleanup clean. Single socket quit acknowledged at +402.260.
  P:2616–2620 quit ID 1738, DONE splits the written row; P:2645 lift
  status 0, zero leaked mappings, handlers or TLS. Worker stop and surface
  destruction P:2650–2651 at Unix 1797192493.548; G:1834–1836 front quit
  401.88 → detach acknowledged 402.10 → shell closed 402.11. **G40 true**
  in supervisor and independent `play_close.summary` (analysis PID 37519
  exit 0). Both run PIDs gone, GPU lock absent, restored hashes verified.

### Live New Save — `34a7961b`, 2026-12-13

**One new slot created and unmounted.** The title wrote a 131,072-byte
payload as well as an icon and SFO. No second prompt, additional
confirmation, overwrite, refusal, restore or relaunch. This is save-side
evidence, not a successful reload.

* Same exact player command, environment and verified release host as Back.
  `ROOT=/Users/chris/Projects/FLMAC-SAVE-local/new-ce592417-01/game`;
  parent and root required absent before creation, outside Git, private
  0700, umask 077. Paths below relative to the parent; P `player.out.txt`,
  S `steps.jsonl`, G `game/run.log`. No inherited PSXRS/VK/DYLD settings.
  Same absolute Python and bytecode suppression. No build. Supervisor and
  sole socket issuer **37630 exit 0**, verified child **37642 exit 0**,
  404.423 s of 720 s plus 60 s cleanup. Launch load 3.58/3.56/4.42;
  WindowServer, Terminal and screen sharing present. Supervisor load samples
  15–30%. 1,667 checks, 2 s status, 60 s progress, 29 s decision bound,
  45 s mount/unmount observation bound. No recovery, timeout, hang, loss,
  reset, freeze or forced kill.
* Verified v2 export, package CUSA00575 + patch, image `9d43da74…20d0`,
  manifest `f91cd39a…8d45`, ICD `ca22418e…`, driver `4b720b6d…`.
  Checked both worktrees before and under GPU lock. APFS cache-only clone
  and atomic exchange; source, clone, active seed and restored tree SHA-256
  all `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  Original inode **33322475** and wrapper `cfacb28a…2628` restored after
  exit, used clone **34380135** retained separately as `used-cache`.
  P:359,373–374,385,388,404,2697: patched MoltenVK 1.4.2 psxrs, M2 Ultra,
  70,920,416 bytes loaded in 148 ms, 5,324 modules and 1,268 graphics/430
  wave pipelines queued in 1,129 ms. Ten verified new graphics records,
  70,931,632 payload bytes saved to clone. P:378–383,397–403,405 still
  show 14 primitive restart warnings; no `[mvk-error]`. Not a speed run.

#### Visible decision and input

Calibrated ramp 1–62, 11 s neutral (S:1590–1713). Inspected 035, pier
Circle objective. Options ~0.20 at +373.31, inspected 036 with **Save Game**
highlighted above New Game and Load Game. Opening Cross ~0.18 +386.89
(S:1807–1809), released G:1736–1739. Confirmed successful Open, running
polls, released opener and neutral connected guest pad. Inspected 037:
**Save Game** layer, sole highlighted yellow **New Save** row, Select and
Back hints. Same generation 1, ready 1, before and after capture and just
before selection; absent savedata rechecked immediately. Only then sent
**one fresh Cross ~0.18** at +399.45, 12.562 s after initiating Open
(S:1893–1896; G:1822–1825, released 399.54 front s). No confirmation
after it. P:2528 opener `0x4000`; all 13 reported guest pad samples between
Open and selection neutral, no leaked selecting press in later pad samples
through P:2660. 038 +400.83 shows return to the original Options screen.
38 successful in-process captures and written replies. SHA-256:

| Capture | Hash |
|---|---|
| 035-objective | `f852fb730a0f0f92f51a330ecd6580461f93914afff91203c466a32b56c12932` |
| 036-pause | `632149bc9a4015ff46fab6aa896ecb7fcaa903cd227f9c389c4ad7ccb7375a06` |
| 037-choice | `6250c7ca079897b388e0f212fd029e6686eb43cc1ae9bf85694f9faba61ac593` |
| 038-after_new | `0bee823e6dbcbfac31944821ab9dc1cd848bf667131c2217e5623f336673b8ea` |

Guest dialog wait: Open return → GetResult entry **12.596670 s** (trace
us 385839937 → 398436607). S:1811–1894, 79 active generation replies,
maximum gap 0.31 s: **8,677 → 8,828 real accepted presents (+151)**,
matching game flips, submits 17,569 → 17,871. Front `frame` was one
behind both on S:1857,1865,1885; not used to infer presents. Capture 037
bracketed by 8,696/8,700. Same 8,828 immediately across withdrawal
(S:1894/1896); no overlay redraw counted. S:1916 +403.91: 8,882 accepted
and 17,979 submits.

#### Save, close and verified private snapshot

* P:2529–2542 same LIST/SAVE empty new-item shape, Open returned 0.
  50 UpdateStatus returns, first four 2; 46 omitted, finished inferred
  from subsequent successful GetResult. P:2600–2611 thread 24: GetResult,
  dialog Terminate, Mount2, SaveIcon, SetParam and Umount all returned
  **0 once each**, in order. Mount2 attempt → Umount return at trace us
  398436814 → 398438635. First inventory at +399.708 observed all three
  files. P:2666–2688: 60 trace records, 22 summaries and footer; 69
  attempts, 69 returns, 0 faults, 51 pairs omitted (46 polls and five
  of nine searches). Zero Delete, transfer mount, message or error dialog
  calls. No first failure. No files under data, temp or download.
* Release cleanup clean, socket quit once at +403.919, `quitting` reply
  (P:2661–2664 ID 1762). DONE and lift status 0, no leaked mappings,
  handlers or TLS (P:2665,2690). G40 **true**: P:2695–2696 worker stop
  then detach Unix 1797193257.348, G:1858–1860 front socket quit 403.83
  → acknowledged detach 404.14 → shell closed 404.15. Supervisor and
  independent `play_close.summary` agree. Both run PIDs gone, GPU lock
  absent. Read-only analyses 37801/37814 exited 0.
* **Only after** successful writes, unmount, clean G40, verified PID exit
  and no open users, PID **37815 exit 0** took an exclusive nonblocking
  marker lock and created the new private sibling
  `/Users/chris/Projects/FLMAC-SAVE-local/new-ce592417-01/snapshot`.
  Only marker and complete `savedata` tree. Rejected symlinks, hardlinked
  files, foreign devices/owners and special entries. Exclusive file creation,
  no-follow opens, flushed files, 0700 directories/0600 files, preserved
  access and modification times to ns including directories. Rechecked
  source before/after and copy: nine entries (five directories, four files),
  same relative paths, sizes, mtimes and hashes; distinct inodes.
  Stopped source and private snapshot both retained. No payload inspection.

Relative inventory, `SLOT = savedata/10000000/CUSA00575/infamousssUser0`:

| Path | Bytes | mtime ns | SHA-256 |
|---|---:|---:|---|
| `psxrs-test-run.txt` | 63 | 1797192853371566646 | `69d28742dfc3e146deb2149baf4eef14defe3296461e2e7f5b1c367b00abb5ce` |
| `SLOT/dis.dat` | 131072 | 1797193252988401045 | `cde50c562a7fc28545bfe9a4ea30f52f68512146928c957d6c985ecd194e7735` |
| `SLOT/sce_sys/icon0.png` | 25898 | 1797193252987412378 | `8b27da7cdcef3e21e3ebf32033bf893b3bd3116f0c4f514915cc8834b104b769` |
| `SLOT/sce_sys/param.sfo` | 1596 | 1797193252987753586 | `f6c8292bad9fd02dd5a76ecfb39615029adb45b035969daa9349250d86f14362` |

SHA-256 over sorted root-relative file paths (including `savedata/`),
each UTF-8 path then NUL then binary file SHA-256:
**marker + savedata** `d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`;
**savedata only** `ea694f03224c59c41b05422233087944dc82d8fb3615feb0dff9ba07cdfd7a01`.

### E4b disposable restore — Mac lift, 2026-12-13

**Continue worked, but resumed earlier than the save.** The long opening
was bypassed. Georgetown restarted at the flashlight tutorial, before the
officer and booth. Fresh camera input and a new walk were needed to reach
the saved light-speed prompt. This seed shortens the route; it does not
put the player directly at New capture 035.

#### Isolation and commands

Started at `cf323c6e`; observed `cd895627` after close (external ledger and
handoff additions only). Same release, CUSA00575 + patch and hashes as
Back/New, including v2 stop export. No build, inherited PSXRS/VK/DYLD
settings, save overrides, `--save-seed` or synthetic harness result.
Exact copy and player commands below, with shell equivalents for Python
directory setup. Historical paths only; both destinations must be absent.

```sh
cd /Users/chris/Projects/psxrs-flmac-save
umask 077
BASE=/Users/chris/Projects/FLMAC-SAVE-local
MASTER="$BASE/new-ce592417-01/snapshot"
RUN="$BASE/restore-ce592417-01"
ROOT="$RUN/game"
mkdir -m 700 "$RUN"
/bin/cp -cRp "$MASTER" "$ROOT"
# After inventory, exclusive GPU lock and cache exchange, under supervisor:
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

* Copy validator 38145 and cp 38148 exited 0. Master 34398091, copy
  34398987: only marker and savedata as inventoried above. Ten entries
  including root, disjoint inodes, private modes, no links or special
  files; names, sizes, ns mtimes and hashes matched before launch.
  After exit master identities and inventory still matched; independent
  recheck of both trees (excluding new run artifacts) found the same four
  files, five directories, matching mtimes and the same marker-inclusive
  `d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
* **Deviation:** first inline invocation 38174 exited 1 at the initial
  assertion: I used the old game inode 34380131 as the expected copy inode.
  No FIFO, log, cache operation, lock, socket or player from that invocation.
  I restarted the supervisor with the checked copy and master identities
  and repeated full validation. One player launch, no gameplay retry.
* `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -u -c` inline
  `QuietRun` supervisor 38205 was the only socket issuer. Verified child
  38227 by executable and parent, spawn Unix ns 1797193920318158000.
  720 s + 60 s cleanup, 60 s no-progress cutoff, 682 checks. M2 Ultra,
  WindowServer, Terminal and screen sharing present. Load 2.32/2.54/3.47
  at launch, 8.87/4.67/4.14 at exit; samples 9–39%. Unmeasured.

#### What loaded and when

Under `$RUN`: P `player.out.txt`, G `game/run.log`, `steps.jsonl`,
`supervisor.log` and `game/captures/`. Times from spawn include manual
image review. All 21 in-process captures received written replies.

* P:4–7,386–398,1317–1339: CommonDialogInitialize and SaveDataInitialize3,
  seven DirNameSearch calls (first four returned 0, three detail pairs
  omitted), **one** Mount2 → Umount on thread 22, both 0, trace us
  386609–387998, before title input. Eleven calls returned, zero faults.
  No second mount on Continue, save/message/error dialog, SetParam,
  SaveIcon or Delete. No path/byte read trace in P or `game/lift-run.log`;
  stat-only sampling during play saw no payload atime change. Mount and
  gameplay are evidence of recognition, not proof of a specific `dis.dat`
  read. No privileged tracing.
* Neutral boot captures at +3/7/12/17/22/27 s: black, Sony Computer
  Entertainment presents, Sucker Punch, then title with **Continue**
  highlighted by +17.68. 007 +43.79 confirmed Continue above Battle
  Arenas and New Game, Cross to confirm, no separate Load row.
  `press Cross~0.18` once +54.02 (G:275–278, P:698–700 `0x4000`
  → neutral). 008 +55.66 black, 009 +62.25 **Georgetown, 0% cleared**
  on the nighttime pier, 010 +70.88 **Use right stick to look at the
  flashlight**. No skip inputs. No extended mountain loading sequence,
  seated-character movie or opening close-ups seen; only 8.23 s from
  confirmation to observed pier. Sampling cannot exclude brief transitions.
* G:410–495, P:879–964: `press RLeft~0.20` +81.97, `press RUp~0.20`
  +83.45, `press RLeft~0.24` +95.84, `press RUp~0.16` +97.31.
  Guest right stick alternated 0,128 and 128,0 with neutral releases.
  011–014 show flashlight moving toward reticle: camera response by
  **+83.45**. 015 +111.23 officer on left, booth ahead, boats to right;
  016 +119.84 **Use left stick to move**.
* G:612 `press LUp~12` +119.85. P:1086–1198 connected left 128,0
  +119.874 → neutral +131.910. 017 +121.29 officer moving out of
  frame, 018 +124.86 past him with booth sliding off left, 019 +128.41
  approaching second light. 020 +135.02 and 021 +143.66 face down the
  pier past the light toward lamps, blue float, rope and red cart:
  **Press and hold Circle to run at light speed**, matching New 035.
  Thus new traversal by +124.86 (70.84 s after Continue), not merely
  camera motion. These are observed upper bounds, not first possible
  control times. Stopped here without pressing Circle or opening Options.

| Original capture | SHA-256 |
|---|---|
| 007-inspect | `5ba3270ca7d41a8d812045b05f197162999a361b003ff23dd0c01bb804b33420` |
| 009-inspect | `498affff19cba58d4e23a36645556a0cd262dc9ce13e7d64898fe90e61b97174` |
| 016-inspect | `74a1efb33c88618e3b066902669560d20d7411b9c4fedd43f44c26d1214faebf` |
| 018-inspect | `0112c5ecc3d19399e80c32535afbb035148dd6879d8be51bb4af0a3847e577b2` |
| 021-inspect | `b07ca39579d91962574d8996e39210b66dfd0f8e60a39081bef69d51098cb1b6` |

#### Lifecycle and warnings

* Last status +154.75: lift running, 3,618 flips and accepted presents,
  7,419 submits. Released inputs, `quit` +154.822, `quitting`, ID 721
  written (P:1313–1316; DONE interleaved). P:1341 status 0, no leaked
  mappings/handlers/TLS. G40 true independently via `play_close.summary`:
  P:1346–1347 stop then detach Unix 1797194075.169; G:780–783 socket
  quit 154.74 → detach acknowledgment 155.00 → shell closed 155.00.
  Player exited 0 at +155.168; supervisor exited 0. No forced kill,
  capture recovery, freeze, loss or reset. Run and prep PIDs gone;
  private preview 38303/38304 and reduction 38332 also exited 0.
* P:373–409,1342–1348: same 14 primitive-restart warnings, no MVK
  errors. 70,920,416 bytes loaded in 150 ms; 5,324 modules, 1,268
  graphics and 430 wave pipelines queued in 1,140 ms. Store reports
  3,706 given, 14 not found, 20 kept; one verified new graphics key.
  71,024,194 bytes saved to APFS clone 34399354 retained in `used-cache`.
  Exclusive GPU lock around atomic exchange and restoration. After exit
  original inode 33322475, wrapper `cfacb28a…2628` and full seed
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`
  verified, lock released.

### E4b Continue → Escape Docks — `f93d58d3`, 2026-12-13

**Reached EVADE THE POLICE. No later save observed.** The new objective
appeared in a brick courtyard after the dock ramp and city chase. The
title never mounted again after startup. The stopped copy still matches
the New master; there is no changed checkpoint to snapshot or promote.

#### One unmeasured Mac lift launch

Exact copy and player commands (directory setup shown as shell equivalents).
Historical paths: this run directory is now occupied.

```sh
cd /Users/chris/Projects/psxrs-flmac-save
umask 077
BASE=/Users/chris/Projects/FLMAC-SAVE-local
MASTER="$BASE/new-ce592417-01/snapshot"
RUN="$BASE/escape-ce592417-01"
ROOT="$RUN/game"
mkdir -m 700 "$RUN"
/bin/cp -cRp "$MASTER" "$ROOT"
# After validation, exclusive GPU lock and cache exchange:
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 PSXRS_LIFT_FRAMES="$RUN/frames.csv" \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

* One `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -u -c`
  inline `QuietRun` supervisor **38490**, cp **38498**, verified child
  **38512** (executable and parent). All exited 0. No invocation retry,
  build, overrides, harness result or second player. Same verified release
  `c70827fe…08ab`, CUSA00575 + patch, manifest, image, stop v2 export,
  ICD and patched MoltenVK as above. M2 Ultra, WindowServer, Terminal
  and screen sharing present. Launch load 2.58/3.03/3.46, exit
  6.94/5.40/4.41; samples 9–33%. Spawn Unix ns 1797194517101041000.
* Required absent outside-Git run and game, private 0700 parent, marker
  and complete savedata only. Checked owner, device, modes, types, link
  counts, names, sizes, ns mtimes and digests. Compared live inode sets
  dynamically (ten disjoint entries per tree including roots: master
  34398091, copy 34408949). Revalidated both under lock before play.
  No active package, seed or copy users. Supervisor alone issued socket
  commands; decisions via private FIFO. 720 s + 60 s cleanup, 2 s status,
  60 s progress limit, 1,344 checks. No missing capture, timeout, guest
  stop, device loss, reset or freeze.

#### Visual route and first obstacle

Paths relative to `$RUN`: P `player.out.txt`, G `game/run.log`, S
`steps.jsonl`. Numbers refer to `game/captures/NNN-view.png` (37 socket
captures, 37 written replies; `/usr/bin/sips -Z 700` previews in `review`).
Times below are seconds from spawn including inspection. Each input is
`press` plus the indicated socket argument. Exact capture waits and
decision groups are in `supervisor.log`; S records request/reply times.

* 001 +22.60 Continue highlighted over Battle Arenas and New Game.
  `Cross~0.18` +31.17 once; 002 +39.79 Georgetown 0% cleared, 003
  flashlight prompt. `RLeft~0.20` +53.50, `RUp~0.20` +55.12, then
  `RLeft~0.24` +63.05 and `RUp~0.16` +64.62 brought the light to
  the reticle. 008 +79.89 **Use left stick to move**. `LUp~12` +88.03
  took the character past the officer and booth (009–011); guest left
  128,0 → neutral +88.075–100.078 (P:875–942).
* 011 +102.86 light-speed prompt. `Circle+LUp~3` +110.75 (P:999–1048
  `0x2000`, left 128,0 then neutral). 012 +112.27 pink trail and
  **ESCAPE DOCKS**; 013 red-roof shed on right. `L-0.10/1~1.2`
  +124.64 then `LUp~4` +126.71 through the cooler gap. **First obstacle:**
  014–016 “Your fast-healing power is failing! Run away!” near green
  canoe rack. During review the title returned to the earlier pier;
  `Circle+L0.16/1~2.5` +139.07 reached the shed's waterside post
  instead (017–019). `LLeft~1.65` +159.09 and `Circle+LUp~5` +161.19
  straddled black/fade back to Georgetown (020–022). `Circle+LUp~7`
  +174.90 met the shed wall (023–025); 026 +194.85 back at the light.
  These were in-game setbacks within one process, without menu input.
* From that visible alignment `Circle+L-0.09/1~3.4` +201.68 then
  `Circle+LUp~5` +205.51 carried the character over the roof, beyond
  the rack to the far shed (027–029). P:1562–1639 Circle with left
  116,0 then 128,0, neutral between and by +210.60. `Circle+L-0.33/1~2`
  +220.67 then `RLeft~0.45` +223.21 (P:1695–1746); already in the
  elevated camera sequence by 030, so the ramp crossing cannot be
  attributed to the last camera input. Neutral from +223.694 onward.
* 030–031 ramp to broad illuminated pier, 032–034 helicopter, Salmon
  Lake neon, overpass and Space Needle. **035 +260.81 EVADE THE POLICE**
  on foot between planters and brick buildings with fire escapes.
  036–037 through +278.91 same courtyard, overhead searchlight and
  **EVADE POLICE** HUD. Stopped at that objective. No manual save,
  New, overwrite, delete or further objective attempted.

| Original | SHA-256 |
|---|---|
| 012 | `15f5f6e253d52f859ba03e5a67d6f56d269b5442d338ce1f4b2c06570c161e05` |
| 029 | `bc15c62b0aee3e0b5031d2030a6dcfce81a9c015a7e8f389109f36ca8daf2f87` |
| 031 | `8f66129b3c35267ec74cb648e21d06724a96b86bc9cc59bab75bb6be93e748be` |
| 035 | `8323f47f7fc54f924d1e9f1e29f1b90bb34d2050d728be5150d7eb117f109e7b` |
| 037 | `d6d2df7abfe8109346c5bad605a4b9ead3ee1566ce6960e9853497ede360f6c0` |

#### Frame observations, save boundary and close

`frames.csv` SHA-256 `a979513d2d1ed41c3ad16433f4c0a3a0cd041ec74d8abaf4f816c982d4136772`,
4,710 rows of flip data, epoch 1797194518614 ms (+1512.959 ms).
Descriptive only. Whole intervals inside active pad windows, away from
capture requests, no trimming; nearest-rank percentiles, zero counted
modules/pipelines in these slices:

| Spawn seconds | CSV lines | n | FPS | mean / p50 / p95 ms |
|---|---|---:|---:|---|
| 89–91.9 walk | 2137–2174 | 38 | 13.66 | 73.23 / 72.62 / 78.34 |
| 202–204.8 dash | 3685–3718 | 34 | 12.54 | 79.76 / 80.02 / 85.51 |

The largest interval **1,999.506 ms** ended at CSV 207046.681 ms
(spawn +208.560), during the next forward dash, with 12 pipelines
counted. It overlapped capture 028 (+207.556–208.831). Cause unresolved;
not a capture-free sample. Last status +285.65: 4,708 accepted presents
and flips, 10,906 submits.

* P:386–398,2093–2115: seven searches (three detail pairs omitted),
  one Mount2 → Umount on thread 22 at trace us 384296–385691, both
  returned 0 before title input. Including initialization, 11 attempts,
  11 returns, no faults. No later mount, SaveIcon, SetParam, Delete
  or dialog. Live metadata monitoring saw no changes. After clean exit,
  independent reduction 38637 verified the full **New inventory above**
  including marker, three slot files, five directories, ns mtimes and
  every file hash. No other files in data, temp or download. Master
  before/after and stopped copy fingerprint
  `d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
  Private disposable output retained separately. No new snapshot.
* Release clean, `quit` +285.771, `quitting`, ID 1427 written, DONE,
  lift status 0 and no leaked mappings, handlers or TLS (P:2091–2117).
  **G40 true** independently via `play_close.summary`: P:2122–2123
  stop and detach Unix 1797194802.928; G:1525–1528 quit 285.68 →
  acknowledged detach 285.97 → shell closed 285.97. Exit +286.164,
  no forced termination. Supervisor, cp, player and offline reductions
  38637/38638 checked gone.
* P:359–409,2118–2124: 14 known primitive-restart warnings, no MVK
  errors. 70,920,416 bytes loaded in 152 ms; 5,324 modules, 1,268
  graphics/430 wave pipelines queued in 1,126 ms. 6,251 records given,
  14 not found, 44 kept; one verified new graphics key. 71,868,045 bytes
  saved to isolated APFS `used-cache` inode 34408959. Cache-only clone,
  atomic exchange under GPU lock, original inode 33322475 and wrapper
  `cfacb28a…2628` restored after exit. Source, clone at start, active
  seed and restored tree all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.
  GPU lock released.

### City New — `b209dd7a`, Mac lift, 2026-12-13

**Stopped before opening Save Game.** Reached **Evade the Police** from
an empty root. Unlike the earlier pier pause, the city pause opened on
**MAP**. Cross meant **Place Waypoint**. The screen offered **L2 OPTIONS**
but did not show Save Game. The supervisor required a visible Save Game
selection at this point. No menu Cross, L2, save dialog, autosave, payload
or snapshot. This does not establish whether saving is available on the
Options tab.

#### Command and isolation

From `/Users/chris/Projects/psxrs-flmac-save`, one inline
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -u -c` supervisor
using `QuietRun` as sole socket issuer. Historical launch command:

```sh
ROOT=/Users/chris/Projects/FLMAC-SAVE-local/city-ce592417-01/game
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

* Required absent run parent and root outside Git; created both 0700,
  umask 077. Verified game inode 34418624 empty immediately before launch.
  No seed, inherited PSXRS/VK/DYLD variables, frame CSV, build or retry.
  Checked users before and under GPU lock. Verified release SHA-256
  `c70827fea0c32c4d81e1dcf565ad461d5ccd52967d4cc8585848529166b808ab`,
  v2 stop export, CUSA00575 + patch and same image, manifest, wrapper,
  ICD and driver hashes as New. No earlier game or snapshot root used.
* Supervisor **38736**, verified child **38752**, spawn Unix ns
  1797195188222292000. Unmeasured M2 Ultra, WindowServer, Terminal and
  screen sharing present. Launch load 2.26/3.05/3.57, exit 7.07/6.48/5.10,
  samples 9–41%. 720 s + 60 s cleanup, 2 s status, 60 s progress guard,
  2,184 checks. No timeout, guest fault, device loss, reset or freeze.

#### Route and gate evidence

Relative to `$ROOT/..`: P `player.out.txt`, G `game/run.log`, S
`steps.jsonl`. Times from spawn include visual inspection. 52 successful
socket captures with written replies, originals in `game/captures/`,
`sips -Z 780` review images from 035 onward. S records exact input and
capture timings; `supervisor.log` records decision groups and waits.

1. `flmac-ramp` steps 1–62 through 034, including `press LUp~12` +346.46,
   then 11 s neutral. 035 +373.209 confirmed the Circle light-speed prompt.
   `press Circle+L-0.09/1~3.4` +379.79 and `press Circle+LUp~5` +383.70
   passed the red-roof shed on its left (036–038, **Escape Docks**).
2. `press Circle+L0.17/1~2.5` +398.47 and `press Circle+LUp~3.6`
   +401.61 reached the water gap facing the green canoe rack (039–040),
   the first movement obstacle. `press LRight~1.6` +414.69 and
   `press Circle+LUp~4.5` +417.23: bin, fast-healing warning, fade,
   then back at the Georgetown light (041–045). In-game setback only.
3. From 045, `press Circle+L-0.09/1~3.4` +444.48 then
   `press Circle+LUp~5` +448.35. P:2917–2983 shows Circle `0x2000`,
   left 116,0 then 128,0 with neutral between and by +453.464.
   046–048 over the roof, down the boards right of the rack, then aerial
   ramp view. No further steering. 049–050 Salmon Lake and Space Needle;
   **051 +489.600 EVADE THE POLICE** entering the brick courtyard.
4. Rechecked absent `savedata`, then `press Options~0.20` +497.51
   (G:2337; P:3208–3209 `0x8` → connected neutral at +497.744).
   **052 +500.450**: Georgetown 0% cleared, Current Memory **Two Years
   Earlier / Evade the Police**. MAP active, L2 Options and R2 Upgrades,
   Cross Place Waypoint, Circle Back. No Save Game row. At +511.664
   sent `stop-map-not-save` to the supervisor, deliberately failing its
   `visible-save` assertion. **Supervisor exit 1** is this gate stop,
   not a title refusal. No second menu action. Opener release, ready
   generation and sole-New gates were never reached.

| Original | SHA-256 |
|---|---|
| 035-objective | `900cfeae10f83768f46fb386408a300c3c78357e0dab5f7233636bd99524bd75` |
| 047-view | `d7df103a1eefce8ddd721f35412938ee26bf897c25df2be6399a7f1f44e4b50f` |
| 051-view | `9f406ca8ba32e498df3e74d8b31d94223ff384d40ff601ddc2577e36d3c82f7d` |
| 052-pause | `559a798ff76ceddf2b30d44602675067ae9fe114c68b5e5692a694dc64f9fbd9` |

#### Save trace, close and cache

* P:3289–3311: eight attempts, eight returns, zero faults. Two
  initializations and six searches (two detail pairs omitted). Zero
  dialog opens, mounts, SaveIcon, SetParam, unmounts or deletes.
  No choice generation in S. `savedata` absent throughout and after
  close; no files in data, temp or download. No snapshot eligible.
* Last status +511.66: 10,225 flips and accepted presents, 21,437 submits.
  Released inputs, socket `quit` +511.688, `quitting`, ID 2309 written
  (DONE interleaved, P:3286–3288). **Player exit 0** +512.163, lift
  status 0 and no leaked mappings/handlers/TLS (P:3313). **G40 true**:
  P:3318–3319 worker stop then detach Unix 1797195699.942; G:2439–2442
  socket quit 511.60 → detach acknowledgment 511.86 → shell closed
  511.87. Independent `play_close.summary` agreed (38894). Run PIDs gone.
* P:359–405,3314–3320: patched MoltenVK 1.4.2, 14 known primitive
  restart warnings, no MVK errors. 70,920,416 bytes loaded in 143 ms;
  5,324 modules and 1,268 graphics/430 wave pipelines queued in 1,097 ms.
  6,500 records given, 19 not found, 99 kept; 11 verified new graphics
  keys. 72,837,916 bytes saved to separate APFS clone `used-cache`
  inode 34418629. Atomic exchange reversed after player exit; original
  inode 33322475 and wrapper `cfacb28a…2628` restored, GPU lock released.
  Source, initial clone, active seed and restored tree SHA-256 all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.

### City Options — `bf3d033f`, Mac lift, 2026-12-13

**Options opened directly. Save Game was highlighted with “Press X”.**
Capture `048-map.png` is named for the expected step, not its contents:
the actual active tab was **OPTIONS**, with **L2 CHALLENGES** and
**R2 MAP**. Unlike City New 052, this was not a Map → L2 Options case.
I made that transition mandatory in the inline supervisor, so it had
no path to accept the already-visible Save Game row. I stopped at
`direct-options-L2-is-Challenges` without L2 or menu Cross. This was
a supervisor limitation, not a title refusal. No retry or reload.

#### Command, route and evidence

From `psxrs-flmac-save`, one `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -u -c`
inline `QuietRun` supervisor, sole socket issuer. Same verified City New
release `c70827fe…08ab`, CUSA00575 + patch, image, v2 stop export,
manifest, ICD, driver and wrapper hashes. Historical player command:

```sh
ROOT=/Users/chris/Projects/FLMAC-SAVE-local/city-options-ce592417-01/game
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

* Both private directories required absent outside Git, created 0700
  with umask 077. Root inode 34428477 checked empty at launch. No seed,
  inherited PSXRS/VK/DYLD settings, build or earlier profile access.
  Checked users before and under lock. Supervisor **38966**, verified
  player **39006**; spawn Unix ns 1797196034801186000. Unmeasured
  M2 Ultra; WindowServer, Terminal and screen sharing present. Launch
  load 4.22/4.81/4.76, exit 9.50/7.60/6.07; samples 15–46%.
  720 s + 60 s cleanup, 2 s status, 60 s progress, 2,073 checks.
* Relative to `$ROOT/..`: P `player.out.txt`, G `game/run.log`,
  S `steps.jsonl`. All 48 in-process captures had written replies.
  `flmac-ramp` steps 1–62, 11 s neutral, 035 Circle prompt. At
  +381.56 `press Circle+L-0.09/1~3.4`, +385.41 `press Circle+LUp~5`
  past the shed to the canoe rack gap (036–038). +399.13 `press LRight~1.5`,
  +401.43 `press Circle+LUp~4.5` reached the cabinet and net bin (041).
  Corrected +415.77 `press LLeft~1.3`, +417.82 `press Circle+LUp~4`
  (G:1896–1909; P:2703–2732 left 0,128, neutral, Circle with 128,0,
  neutral +421.834). 044 aerial ramp, 045–046 Salmon Lake and Space
  Needle, **047 +459.637 EVADE THE POLICE** on foot in the courtyard.
* Verified absent `savedata`; `press Options~0.20` +468.44, release
  G:2157–2160. P:2996–2997 guest `0x8` +468.485 → connected neutral
  +468.675. G:2171, **048 +471.355** confirmed directly in the original
  capture: Save Game selected above New Game and Load Game. No further
  gameplay input. S contains no choice generation.

| Original | SHA-256 |
|---|---|
| 044-view | `a7dd030a8bac15a8b0528859cdcafb7e8c776b40c6716ab47e69c503e7422246` |
| 047-view | `a6c5098d1fe2cc5fa93997123758988ed14a0410c7e663aefa26f2ec60c1b095` |
| 048-map (Options) | `3ffa2fe9361d50c364bce466b324af1885b92d92faffac6813bcc9334919596d` |

#### Save and lifecycle checks

* P:3120–3142: two initializations, six searches (two detail pairs
  omitted), eight returns, zero faults. No dialog, mount, save write,
  unmount or delete. No `savedata` at close or files under data, temp
  or download. Root retained. No snapshot or fingerprint eligible.
* Final S +490.69: 9,743 flips and accepted presents, 20,481 submits.
  Release clean; `quit` +490.712, `quitting`, ID 2190 written and DONE
  interleaved (P:3117–3119). **Player exit 0** +491.113; **supervisor
  exit 1** at the visual gate above. Lift status 0, no leaked mappings,
  handlers or TLS (P:3144). **G40 true** independently via
  `play_close.summary` (39081): P:3149–3150 stop then detach Unix
  1797196525.542; G:2307–2310 socket quit 490.62 → detach acknowledged
  490.87 → shell closed 490.87. Run PIDs gone. No timeout or GPU fault.
* P:359–404,3145–3151: 14 known primitive-restart warnings, no MVK
  errors. 70,920,416 bytes loaded in 153 ms; 5,324 modules and 1,268
  graphics/430 wave pipelines queued in 1,082 ms. 6,509 records given,
  14 not found, 33 kept; 11 verified new graphics keys. 71,063,810 bytes
  saved to isolated APFS clone `used-cache` inode 34428515. Reversed
  atomic exchange after exit; original inode 33322475 and wrapper
  `cfacb28a…2628` restored, GPU lock released. Source, initial clone,
  active seed and restored tree SHA-256 all
  `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`.

## Unproven

City Save Game activation, New, durable resume, direct file reads, separate
Load selection and independent scanout. Keep the walking master. Next
separately authorize a fresh empty-root probe with two first-pause paths:
inspect Options directly if already active, or tap L2 once only on Map
with L2 Options and verify release. Require the same enabled highlighted
Save Game, absent savedata, released opener, neutral pad and stable sole
New gates on either path. Stop otherwise.

## Slips

City Options: I omitted the direct Options path in the inline supervisor,
blocking selection despite the visible row. No source file affected.
City New and Escape Docks: none. Earlier restore: I invoked the supervisor again after
the preflight-only failure described above despite the one-supervisor/no-retry
limit. No second player or repository source change. Only this wave document
edited.

## Questions

None.
