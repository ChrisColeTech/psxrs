# W-FL60-ROUTE — X9 Windows lift, unscored scout

Report only on `wave-fl60-source-live` from `22960834`. One bus 02
`city-route-01` operator watch on the pinned replay package, default
scan with pad reads only. Verify pins and health before and after,
strict first missed status / 4 s presentation guard, scoped awake,
PID-owned PrintWindow and cleanup. 720 s + 90 s outer. No retries.

Inspect Continue, flashlight alignment, move, booth and Circle before
attempting Studio's angled shed entry and rack detour (`62f1e6ce`).
Use timed controls only, no menus or save actions. Look for Evade the
Police on foot, then an open walk or neon corridor. Reject blocked,
reset or scripted travel as continuous movement. Keep each hold separate
(30 s clamp); record guest edges, landmarks and first boundary. No score.

## First safety boundary — aerial ramp, not the city

**Stopped by strict presentation guard.** `20261213-181549-city-route-01`
reached the aerial ramp (105), not grounded Evade the Police. No more
input after the final timed dash. Watch failed 1/2 steps, supervisor
exit 1, player and lift exit 0. Sole grant spent. No continuous city leg.

* `steps.jsonl`: strict supervision +0.00, 904 status replies. Accepted
  presents 11 at +1.33, last advance seen to 7544 at +330.58, still
  7544 through +333.27 (running, frame 7544, 104 captures). No missed
  status recorded. Guard requested quit during watch capture 105;
  capture path reply and `no presentation progress for 4 s; quit:
  quitting` logged +335.69. 104 full capture records, 105 PNGs. 105
  exists and was inspected but has no completed capture metadata event.
* `frames.csv` start 1797203750895 ms, spawn 1797203749.826775 s.
  A 4,470.219 ms interval spans about +330.548…335.018. Two dispatch
  wave pipeline creations logged at unix ms 1797204082578 and
  1797204084616 took 2,182.9 and 2,025.6 ms. Both overlap this gap;
  CSV continued for two shorter intervals. This is a cold-build lead,
  not proof the capture blocked presentation or of a permanent hang.
  337 waves read/built at boot, 11 made at dispatch overall. No guard
  relaxation. Next test, only under a fresh grant: verify the warmed
  staging pins below and check whether the same ramp still stalls.

## Route evidence

Inspected window and watch images, using the prior Windows restore
and Draw routes for aim and `62f1e6ce` FLMAC-SAVE-CHOICE 580–610,
706–730, 801–818 for shed/rack geometry. FLMAC-CLOCK-STOP 254–282,
438–445 excludes aerial, overpass, tower and descent; require the
grounded brick courtyard, searchlight and objective before city input.
No planters, parking pillar, fence or wall run tested here.

Times in seconds. Ack and numbered capture replies are harness-relative;
guest pairs are first active and next neutral `pad-read read_us` samples,
not exact physical durations. `C` = Circle (0x2000); angled left stick
116,0, forward 128,0, right 255,128. Commands via watch `commands.txt`,
each `press` separately acknowledged. Watch automatically takes before
and three after shots; paired commands still have separate neutral gaps.

| Timed control | Ack | Guest → neutral | Inspected landmarks |
|---|---:|---:|---|
| Cross~0.18 | 46.25 | 46.192→46.346 | 003 +34.84 yellow Continue, 011–012 Georgetown flashlight instruction |
| RLeft~0.20 | 75.05 | 75.004→75.193 | 018 light above/left of reticle |
| RUp~0.20 | 91.12 | 91.085→91.251 | 025 still left |
| RLeft~0.24 | 109.42 | 109.382→109.616 | 032 almost centered horizontally, still high |
| RUp~0.16 | 125.53 | 125.461→125.659 | 038–039 officer, 040 +142.62 left-stick prompt |
| LUp~12 | 154.20 | 154.137→166.299 | 043–048 past officer and booth to floodlight; 049 +171.41 Circle prompt |
| C+L-0.09/1~3.4 | 186.08 | 186.074→189.518 | 053–056 neon, Escape Docks, blue cooler on right; stopped short of shed |
| C+LUp~5 | 209.77 | 209.727→215.515 | 060 shed, 061–062 fade, 063–065 back on dock to stacked boxes; not through shed |
| C+L-0.09/1~3.4 | 249.20 | 249.150→252.539 | 071–073 straddled another fade; 074–075 beside boxes |
| C+LUp~5 | 255.12 | 255.118→260.065 | 076–079 neon over roofline to gap; 080–082 boards right of green canoe rack |
| LRight~1.5 | 273.61 | 273.568→275.060 | 083–085 moved to water edge, healing warning |
| C+LUp~4.5 | 280.47 | 280.471→284.991 | 087–090 blocked at cabinet by net bin; 091 black before left correction |
| C+L-0.09/1~3.4 | 315.00 | 314.937→318.426 | 096 Georgetown light, 097–100 beyond shed facing rack with boxes on right |
| C+LUp~10 | 322.00 | 321.939→334.808 | 101–103 past rack toward far lamp, 104 +328.89 washout, 105 aerial |

The first interrupted entry followed review at the cooler (057–060).
Healing warning and resets at 066–068, 070–073, 091–092 and 094–096
are in-game setbacks, not relaunches. In particular 093 showed the
restored dock but another fade occurred before the next press. No
blind left correction after the cabinet disappeared. The final two
commands were selected together from the restored alignment. Host
effective input still active +331.92, neutral by +332.19; guest neutral
read delayed across the gap (sample_us 331947202). Do not credit the
delay, aerial view or intervening resets as travel. Best walking
candidate remains the individual booth approach; stills establish
displacement only. No menu/save operation or segment concatenation.

## Custody and reproducibility — Dec 13 UTC−05

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-replay/FirstLight_data `
  --exe target/packages/fl60-replay/FirstLight.exe --bus 02 --seconds 720 --label city-route-01 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

810 s outer. 18:15:49–18:21:38, harness 337.9 s. Supervisor 86308
(+74292) → py 86336 → Python 78660 → player 62852 (+79648) → lift
86424; report helpers 84804/85704. Awake set/restored on thread 85056
(previous 0x80000000, restore returned 0x80000001). Active RDP #7
session 1 Default, no owner game; Chrome 32428/35696 on 02. Log and
nvidia-smi confirmed 02 +1.4. CPU 8–30%, mean 24.12% over 33 samples.
PrintWindow helper 80992, PID 62852 HWND 6294092 1252×676. Private
`build/play/20261213-181549-city-route-01` and
`D:\Projects\FL60-local\city-route-01` (supervisor, PID log, window).
Guard failure is the sole cleanup error; timed inputs neutral before
quit, no separate cleanup presses. Detached before DestroyWindow true,
no reported runtime faults or leaks, tracked PIDs gone. Both 5090s
healthy code 0, 02 58→72 MiB, 0% after. No new System 42/153/4101/141.

Helpers 85140 pre, 86284 post, 63560 offline. Both snapshot trees,
staged save files and marker verified. Original `fl60` unchanged
(6,574 files, 6,327 cache bins). Replay pre matched `22960834`
FL60-DRAW-LIVE pins; after, release and host pair, lift image, headers,
runtime, runner, manifest and all other noncache files still match.
`run.json` confirms no replay, indexed primary or source diagnostics.
**Replay cache changed naturally:** 48 new files and `pipelines.bin`
updated, nothing removed. Preserved as found. No build or relink.

| SHA256 | Value |
|---|---|
| Original inventory | `1097b3ce10c4ce52a1ae09702e8c6bd10a727fd1168590ff2ee7cb8b517b238c` |
| Replay before | `e4f78dd7dd32f2c5c21a3a619c187746dc9e417f1f1becca4f11feea4c82d514` |
| Replay after (6,622) | `9022ae2e9366b281a74f0c88e985d480f2863ea2c5d46f1352f07beb84332607` |
| Cache before | `1fcff945f6b9a415ef2316bb3912adf20a72567b99a32a59dbf5f857116712da` |
| Cache after (6,375) | `1547565d3c204527673ebda37d9ac391390b8a4d2682ebc0ee96dbf0794f656f` |
| Replay pipelines.bin after | `7c722fd85e4eb985e626271871d611199633db3555f6df24fee5565f14520b54` |
| player.out.txt | `5139abc4f714f996f4b9e312606a4df876fc0231f23bae2d6c01ed1a709822e9` |
| steps.jsonl | `381a152675ed5b463dc426609209f0aa0e1225b1c472f36742f159c64af9c1c1` |
| frames.csv | `9e9d346c4073f132356e5d65013314543d30a770a2f690bf55ff90bb473988db` |
| commands.txt | `458642754b66df14d1fce2e4b1ad86b9064f403f180766465a5cef42e5d10c0b` |
| owned.png | `d20477af6ca3e1dfaf8022ce9b86b67a56834b49b48c0cbc9341a9d19fc2c9ad` |
| 104-watch.png | `8e690ef8971ce1b294e0a64c94ce2049eba44fb4c498ad9c6793aeb1fc445f45` |
| 105-watch.png | `687073ff7620b69a40f1097439e44bc1a34910fdd029e550ef1bbe3c8b6d21a6` |
