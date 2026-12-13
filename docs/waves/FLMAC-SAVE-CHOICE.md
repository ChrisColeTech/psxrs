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

## Unproven

Real AppKit presentation, the title's supplied icon and full ABI validation,
actual poll behavior and cancellation, subsequent dialogs, writes and reload.
The probe observed icon presence, not its format. Unsupported requests
remain refusals. A successful cancellation would not prove persistence.

### First proposed grant: cancellation only, not executed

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

## Slips

None.

## Questions

None.
