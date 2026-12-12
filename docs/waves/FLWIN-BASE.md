# FLWIN-BASE — First Light gameplay, Windows lift, 2026-12-12

Windows lead, `gameplay-60fps` at `78774cb75`, single checkout `D:\Projects\psxrs`.
Establish the current default on the controllable pier before changing performance settings.
Use FLWIN-REF round 5's `firstlight-play` route, check the shots for movement and scene
changes, and report only gameplay frames, with draw count, CPU load and pacing. Do not
attribute a change between light and heavy views to a speedup. Target: 16.67 ms per frame.
Only this report and docs/05 are in scope. Stop on hang or device loss; no automatic retry.

`cargo build --release -p cli --locked` and
`target/release/psxrs-build.exe relink --outdir games/FirstLight -o FirstLight --machine`
both exited 0; the existing lift image already holds the current runner.

## Built

Release host SHA-256 `16015865ed3379dba6b46b3457b2c87d22e22697ee76423336d47721dc6cec9f`;
lift image `e93953f171991a8612856e8bc148544050279c51e98be9ab086eb8a6372e2af5`.
No changes to runtime or settings. Git listed only the primary checkout; `psxrs-rules`
was an empty directory, removed non-recursively (0 bytes of files).

## Tests

One real-title baseline, no code changes. `PYTHONDONTWRITEBYTECODE=1` throughout:

```powershell
py scripts/play.py firstlight-play --exe games/FirstLight/FirstLight.exe --bus 04 --seconds 340 --label flwin-base
py scripts/play.py frames build/play/20261212-174130-flwin-base 259 319
py scripts/play.py summary build/play/20261212-174130-flwin-base 259 319
```

## Verified

RTX 5090 bus 04 verified by log and nvidia-smi. 420 s outer limit. PIDs 65104/66120
(harness), 27432 (player), 61236 (lift), all gone. 175/175 steps, 47 captures, 321.5 s.
Player quit and exited 0; **harness failed (1)**: 32 F6 mutex unlock refusals
(`80020001`, thread 17) and a lift-image exit 1 (`DONE 1`). No observed device loss.

Shot 032 at 238 s is still cinematic. Shots 036, 040 and 044 show the pier with HUD and
changing camera under input; PID-verified PrintWindow at 040 agrees with the game shot.
Use 259–319 s only: 2,500 guest frames, **41.681 fps**, median/p95/p99/worst intervals
22.254/31.510/33.140/39.108 ms, zero stalls over 100 ms. Away from captures 42.076 fps.
Presentation samples: 2,454 shown in 58.5 s (41.949 fps). Machine load 25–27%, mean 25.7%.
Coarse 10 s buckets: 2,660,240 draws / 2,515 flips, about 1,058 draws/frame (light).
Reads 22.5 s, looks 22.2 s and programs 15.0 s overlap across workers; not additive.

## Unproven

No heavy-pier measurement or proof of stability. At 41.681 fps the mean interval needs to
fall from 24.0 to 16.67 ms. Next test: bus 04 interleaved frames-ahead off/on/off/on,
matching draw counts and views before comparing. Check for the same runtime faults.

## Slips

None.

## Questions

None.
