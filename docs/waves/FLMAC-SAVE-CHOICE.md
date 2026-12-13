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

## Unproven

No reload, title acceptance of the payload, resumed objective, independent
scanout or overwrite behavior proven. Next coordinate a separate restore
grant with Windows: verify the fingerprint, use a disposable copy only
(never launch against the snapshot or source), same package and fresh
verified warm clone. Observe initial search/automatic resume or visible
Continue; stop at the first unsupported choice or write risk. The current
choice bridge intentionally opts out on existing savedata; an explicit
Load list would need separately scoped read/selection support. Require
title read evidence, resumed objective/location and controlled movement,
then G40, original snapshot hash recheck and cache restoration.

## Slips

None.

## Questions

None.
