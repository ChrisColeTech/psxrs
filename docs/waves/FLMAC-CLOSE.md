# FLMAC-CLOSE — macOS lift front, CPU only

## Plan

`flmac-close` from `macos` `59a73c12077f44ad203d7b03dd3621dea04dc1e7`,
`/Users/chris/Projects/psxrs-flmac-close`. A2 did not establish that quit
reached the close decision. Fix the independently verified detach bug.

1. Isolate the existing Mac loop decision in a sibling of
   `crates/front/src/services/platform/macos/message_loop.rs`. Exercise
   the production decision with fake readiness and elapsed times in a
   Mac-only test file. Demonstrate the existing failure before correction.
2. Keep pumping events without ordinary ticks while detach is pending.
   Only readiness may release the window. Preserve logged fail-stop on
   error or pending at the existing deadline. Check the caller and event path.
3. Per docs/14, sequential CPU gates, 600 s each, GPU and dump opt-ins unset:
   `cargo test --locked -p front --lib close` before and after correction,
   `cargo test --locked -p front`, `cargo fmt --all --check`,
   `cargo clippy --locked -p front --all-targets -- -D warnings`.
   Record PIDs, outcomes and remaining CPU diagnostic scope here.

## Diagnosis and correction

`FrontHost::close_ready` permits destruction only on `Ok(true)`. The lift
host can return pending while the panel stops or the presentation worker
detaches (`crates/build/src/cli/play/run/host.rs`, `play/closing.rs`).
The old Mac loop treated pending **before** 20 s as permission to return
and pending at or beyond 20 s as permission to keep waiting. Its caller
`macos/window.rs:49–51` closes the window on either return value.

`macos/message_loop.rs` now enters `macos/close.rs::wait` with the original
request instant. While pending before the deadline it drains one AppKit event
per poll (`adapter/appkit.m` dispatches native events). No new Rust key,
capture, resize or normal tick work runs during detach. Only confirmed
readiness returns success, even if observed at the deadline. Pending at
or after the deadline, detach error or pump error goes to the logged abort
path without unwinding the window. A normal event-read error now requests
close and defers returning that error until detached, instead of bypassing
the gate with `?`. The existing request guard notifies the host once.

## CPU verification

Sequential, 600 s limit each. The launcher checked no `PSXRS_*` or `VK_*`
variables were inherited and exec'd Cargo in place. All listed PIDs gone.

| Command | PID | Load 1/5/15 | Exit and result |
|---|---:|---|---|
| `cargo test --locked -p front --lib close` (original decision extracted) | 67355 | 2.68/3.57/4.20 | 101, 4 failed, 1 passed |
| `cargo test --locked -p front --lib close` (fixed) | 67498 | 2.84/3.54/4.17 | 0, 5 passed, 21 filtered |
| `cargo test --locked -p front` | 67518 | 2.77/3.52/4.16 | 0, 26 unit + 23 integration passed, 0 ignored |
| `cargo fmt --all --check` | 67543 | 2.94/3.53/4.16 | 0 |
| `cargo clippy --locked -p front --all-targets -- -D warnings` | 67563 | 2.51/3.41/4.10 | 0 |

`macos/close_tests.rs` calls the production loop with fake callbacks and
elapsed times. Before correction pending/pending/ready exited after one poll
and zero pumps instead of three polls and two pumps. At the boundary it
called an extra pump. It also missed a later detach error and a pump error.
Confirmed readiness at the deadline passed both times. The fixed suite covers
pending at zero, one ns before, exactly at and one ns beyond the deadline.
Tests exercise errors returned to the fail-stop branch; the abort and native
window lifetime were reviewed in source, not exercised. No device or game run.

## Next CPU scope

A2 lacked evidence of main-loop quit dispatch. This correction cannot
unblock a capture that prevents the loop reaching close. Propose a separate
CPU-only front diagnostic in `platform/pipe_macos.rs`, `macos/message_loop.rs`
and `macos/capture.rs`: correlate enqueue, dequeue, capture phase and reply
with a bounded request ID and last pump time. Emit one timeout snapshot from
the worker without acquiring host locks. Distinguish channel disconnect,
timeout and write failure. Use socket pairs and a fake dispatcher to exercise
no dequeue, blocked capture, abandoned reply and a subsequent independent
request. Keep GPU/window/game work suspended.

## One-time release and Mac window verification — 2026-12-12

Docs/14:207–220 superseded the hold for this check at
`57ed938adb3a439f53b4af81ed78813a7fa64b15` only. Release host build
`cargo build --release --locked -p cli --bin psxrs-build` (600 s, PID 67760,
load 3.03/3.29/3.97) exited 0 in 22.74 s. Used the existing CUSA00575 lift
package. Preflight passed: manifest/image match, ten steps (five waits and
five boot captures), no inherited PSXRS/VK variables, no competing player
or GPU lock. Host and image SHA-256 before and after:

* Host `6166802d89991627c1c5c6b038e2c6c326f72616e4fabb5f26ec3287d1738166`
* Image `64595a30d816634a92c6ce5f507a6f72376099cd16ab88277b7284ea43534a35`

```sh
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-smoke \
  --seconds 120 --source /Users/chris/Projects/psxrs/target/FirstLight/FirstLight_data \
  --exe "$PWD/target/release/psxrs-build" --label flmac-close
```

`build/play/20261212-214747-flmac-close`, 120 + 60 s cleanup. Harness 68075,
player 68076 (PPID and executable verified), event-driven log monitor 68088.
Load 8.21/4.64/4.44, 27–31% sampled; screen sharing, WindowServer, Terminal
and Chrome active. Apple M2 Ultra, patched MoltenVK `1.4.2 psxrs`, native
AppKit window, lift backend. `player.out.txt` reports 84,187,845 cache bytes
being loaded, no completion line; 0 pipelines and 0 wave pipelines read at
boot in the closing summary. Driver cache acceptance unconfirmed.

**Smoke failed, delayed detach observed.** 3/10 steps, 456 flips, 29.9 s.
`game/run.log:66–68` records socket capture and publication of `001-boot.png`
at front 12.29–12.34 s. 1920×1080, SHA-256
`50a7d6d0a37553bf1c33adbbab9e1b312f08f24995a5d003903f414e0f408010`;
sheet 1 shows the Sucker Punch logo. Last completed flip at spawn +18.137 s.
Capture 002 requested at front 22.50 returned `no retained game frame` at
25.50. Status still answered at frame 456. Stopped immediately; no retry.
The 3 s duration is consistent with presenter contention, not proof of it.

* `game/run.log:112–113`: monitor socket quit received and dispatched at
  25.51; monitor received `quitting`. Harness recovery status at 26.01 went
  unanswered during close; harness cleanup quit at 28.01 had no second
  dispatch. `steps.jsonl` explicitly records capture not retried.
* `player.out.txt:439–445`: final logged wave creation at Unix ms
  1797130097778 (441.7 ms), then presentation stop and `presentation detached:
  swapchain retired, surface destroyed` at Unix 1797130097.815. These lines
  do not isolate which work consumed the close interval.
* `game/run.log:116–118`: `presentation detached; closing window` at 29.28,
  **3.77 s after quit dispatch**, then `psxrs shell closed` at 29.29 and
  a broken-pipe reply. `macos/window.rs:49–51` calls `window.close()` after
  the loop returns. The worker's detach, front readiness and shell close
  establish the Mac order. `report.md:65–69` reports G40 false because
  `scripts/play_close.py` also requires the Windows `DestroyWindow returned`
  marker; no automated G40 pass claimed.

Player exit **0**, no forced termination or cleanup errors. Harness exit
**1**: required capture failed, steps incomplete, 13 primitive-restart warnings
and the capture error; zero skipped draws. Its cleanup quit reports `error:
command timed out`, distinct from the acknowledged monitor quit. No logged
device loss, reset or fatal detach failure. All four PIDs verified gone,
lock absent. No second launch. This checks delayed close, not the cause or
resolution of A2's unresponsive capture.
