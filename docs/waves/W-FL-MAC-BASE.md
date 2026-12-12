# W-FL-MAC-BASE — First Light lift, 2026-12-12

Mac lead on `macos` at `fe607e5f`, matching fetched origin. Measure the current default
against 16.67 ms/frame. Verify the release host and patched CUSA00575 lift first.
Use ISSREF's patched MoltenVK and one locked firstlight-walk. Check the in-process pier,
turn and movement captures; compare windows 22–40 with ISSREF only where gameplay is
confirmed. Separate later views, report interval tails, GPU gaps, clock and faults.
Stop on hang, device loss, reset or freeze; no automatic retry. Quit via socket and check PIDs.

`git worktree list` showed only this checkout and `psxrs-issref` (8543c987, merged,
clean tracked files). The latter holds the patched driver and game build, so it is live.
Reclaimed 0 B; 355 GiB available. Item 6 remains on `issref-item6-wip` at `53bd15bf`.

Release host: `cargo build --release --locked -p cli --bin psxrs-build`, PID 55633,
exit 0 in 19.39 s. Both old image hashes match their manifests but neither runner.c
contains lx_hook. Keep both builds; build the current lift in target. Sequential grants:

```sh
target/release/psxrs-build build /Users/chris/games/inFAMOUS-First-Light/CUSA00575 \
  --backend lift --outdir target/FirstLight -o FirstLight --jobs 8 --machine
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/play.py firstlight-walk \
  --source "$PWD/target/FirstLight/FirstLight_data" --exe "$PWD/target/release/psxrs-build" \
  --env PSXRS_DIAG_GPU_GAPS=1 --env PSXRS_DIAG_GPU_PSTATE=1 \
  --env 'PSXRS_LIFT_FRAMES={run}/frames.csv' --label w-fl-mac-base
```

CPU 1200 s; M2 Ultra 660 s plus harness cleanup. Finish the movement steps beyond
ISSREF window 41. Lift preflight refuses `--faults`; inspect the run logs directly.

## Built

PID 55724 exited 0 in 64.738 s. Manifest: lift, CUSA00575 and CUSA00575-patch;
runner.c now has lx_hook. SHA-256 host, image (matches manifest and after run), driver:

```
7fb1b24437f4caebf66541025e6473e9e15d6a806826239b4f46c407968088a0
64595a30d816634a92c6ce5f507a6f72376099cd16ab88277b7284ea43534a35
4b720b6dd7509069a1494112b9d83262a1ff789c9aea4f7f579a70c4bffc71ea
```

## Tests

`build/play/20261212-174804-w-fl-mac-base`: harness 55816 **failed** (1), 49/49 steps,
34 input events, 24 captures. Player 55817 accepted socket quit at 527 s, exited 0;
both gone, build/gpu.lock released. 14 primitive restart warnings, three unavailable
captures (001/006/007 recovered), lift-run.log reports guest halted (exit 1).
No device loss seen. No rerun. Host load 10–25%; WindowServer, Terminal and OpenCode
active at launch. Driver log confirms psxrs MoltenVK 1.4.2, concurrent dispatch, chain
render, two frames in flight and third slots ready.

## Verified

008 still cinematic; 009–016 flashlight prompt. RRight rotates through glare to the boat
and clears the prompt (017–019). 020–024 show the same boat and post after W, pad back,
A, pad right and S. Camera control verified; no clear sustained player displacement.

frames.csv end_ms plus 3.460707 s to align with spawn; only whole intervals inside each
range. FPS = 1000 / mean ms; median FPS = 1000 / median ms; nearest-rank tails.

| View (seconds) | n | FPS | median FPS | median/p95/p99 ms |
|---|---:|---:|---:|---|
| Pier 252–435 | 4670 | 25.52 | 25.66 | 38.97 / 40.88 / 46.53 |
| Turn 435.83–443.29 | 205 | 27.73 | 28.63 | 34.93 / 43.30 / 50.78 |
| Boat inputs 443.29–526.64 | 1764 | 21.17 | 21.15 | 47.27 / 51.67 / 57.29 |

ISSREF windows 22–40 median of medians 39.0 ms (38.3–39.3); window 40 includes
the turn. For unmixed 10 s windows ending 270–430 vs 460–520 s, per flip: queue
submits 21.83 vs 26.77, busy 22.65 vs 22.71 ms, idle 16.26 vs 24.44 ms, idle before
full batches 7.42 vs 15.79 ms; mean state 8 vs 6.49. The heavier view adds queue
gaps, not appreciably more busy time. Even busy time alone exceeds the 16.67 ms target.

## Unproven

Check movement away from the boat with intermediate shots; isolate guest shutdown
status and profile batch preparation before attributing the gaps to a specific thread.

## Slips

None known.

## Questions

None.
