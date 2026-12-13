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

## Warm renewal from `876dcd14`

One identical 02 command above with label `city-route-warm-02`, 720/810 s.
Before launch require the original pins, the **after** replay and cache
hashes above and preserved failed-run evidence. Inspect alignment before
the two separate timed presses. A repeat ramp stall falsifies avoidance;
failure to reach that landmark is inconclusive. Compare boot and dispatch
wave counts, timestamps, presentation gaps and resulting cache. Require
grounded courtyard before city steering; same strict stop and exclusions.

### Outcome — crossed the old boundary; new stop by courtyard bench

**155 aerial ramp → 156 beyond ramp → 171 grounded Evade the Police.**
The earlier 4,470.219 ms ramp interval did not recur here. The run
subsequently failed the same strict guard on a **6,277.091 ms** city
interval with neutral controls. No continuous city qualification.

`build/play/20261213-182558-city-route-warm-02`, private supervisor
and PrintWindow under `D:\Projects\FL60-local\city-route-warm-02`.
Dec 13 UTC−05, 18:25:57–18:37:54. Exact command and environment above
with only `--label city-route-warm-02` substituted. `run.json` verified
bus 02, pad reads and standard lift settings. Single launch, no retry.

### Landmark and input ledger

Same conventions as above. Inspected 003 yellow Continue (also owned
window), 011 flashlight, 017/024/031 aim, 039–040 officer, 042 move,
046–050 through booth, 051 Circle. Cross ack +45.25; RLeft~0.20,
RUp~0.20, RLeft~0.24, RUp~0.16 at +74.88/94.34/113.75/132.97.
LUp~12 +168.55, guest 168.520→180.780. 25 acknowledged timed presses,
25 guest active→neutral pairs. No menu or save action.

Dock pairs were submitted together after visual checks, still separated
by watch captures and neutral returns. `A` = `Circle+L-0.09/1~3.4`;
`F(n)` = `Circle+LUp~n`. Times are individual acks, not joined legs.

| Ack s | Input | What actually happened |
|---|---|---|
| 199.23, 206.23 | A, F(10) | 054–064 past shed, stopped at water facing green rack |
| 236.38, 243.25 | LRight~1.3, F(5) | 067–076 healing warning, water edge, fade, dock reset |
| 269.91, 275.97 | A, F(10) | 080–081 black despite earlier restored alignment; 082–091 past boxes to right of rack |
| 311.97 | Circle+L0.10/1~5 | 095–100 healing warning, flash and reset |
| 342.69, 349.67 | A, F(14) | 103 at Georgetown light, 104–112 over roof to water gap, blocked |
| 378.62, 383.62 | LRight~1.05, F(7) | 116–124 fade, reset, reached shed wall; 127 black |
| 428.64, 435.78 | A, Circle+L0.06/1~12 | 132–142 from light over roof to red cooler on right; blocked |
| 469.08, 474.59 | LLeft~1.3, F(10) | 146–148 reset during correction; 149–150 **back at light**, 151–154 straight past boxes along right, 155 ramp |

The crossing was **not** a clean reproduction of the angled pair.
Guest left 468.994→470.272 straddled reset. From the inspected 149–150
alignment the already queued straight dash read 474.577→484.528. No
steering through the transition. 155 +486.58 aerial, 156 +491.56 red
trees across water, 157–159 helicopter/street, 162–165 Salmon Lake,
overpass and Space Needle, 167–169 street approach. Exclude all of it.
170 +563.30 objective with residual neon; 171 +568.28 on foot between
planters, 172–173 looking up at helicopter searchlight in brick courtyard.

| Ack | Timed press | Guest read → neutral | Evidence |
|---:|---|---|---|
| 593.66 | RDown~0.65 | 593.671→594.872 | 179–180 camera down, planter ahead |
| 616.50 | RRight~1.10 | 616.487→617.975 | 185–190 turned to brick alley, no travel credit |
| 635.22 | LUp~12 | 635.144→647.289 | 191–195 along brick wall through opening left of mesh fence; 196–200 stopped against concrete planter |
| 663.67 | LRight~3 | 663.638→669.862 | 201–204 cleared planter laterally, 205–207 by bench, wall vent and meter |

**Candidate only:** 192 +636.62, 193 +638.72, 194 +641.25 and 195
+642.19 show successive displacement through the alley. By 196 +647.31
blocked; exact contact time unknown. Reject the full hold. Lateral input
was already neutral in status +666.94; delayed guest neutral is not
extra travel. `commands.txt` has one additional `Circle+L-0.85/1~6`
line appended at +693.64 after the stop and player exit, before I saw
the failure. No corresponding control dispatch or guest input; no city
neon trial. Use steps and pad evidence, not command file length.

### Pipeline and presentation reconciliation

Spawn 1797204358.438273, CSV epoch 1797204359500 ms, shift +1.061727 s.
10,778 rows including initial row without interval. Below: completion
timestamps from `in the frame: wave pipeline created at its dispatch`
and CSV end times in (start,end]. Sums are logged work, not additions
to frame time or a causal decomposition.

| Harness s | Wave creates | Sum ms | Longest interval ms (end s) |
|---|---:|---:|---:|
| 0–474.59 | 6 | 507.1 | 2,129.115 (19.035) |
| 474.59–491.56 ramp | 4 | 546.3 | 522.881 (491.422) |
| 491.56–568.28 scripted to grounded | 63 | 10,063.7 | 1,273.627 (506.282) |
| 568.28–635.22 | 0 | 0 | 437.995 (571.108) |
| 635.22–663.67 | 0 | 0 | 436.491 (636.857) |
| 663.67–682.41 | 25 | 4,071.7 | 4,316.547 (670.448) |
| 682.41–end | 33 | 5,855.9 | 6,277.091 (688.613) |

Ramp completions +485.378/485.467/491.060/491.333 took 75.7/71.3/
152.2/247.1 ms. Accepted presents advanced 9314→9363 between +483.16
and +487.94. Neither prior multi-second build appears. Different route
and new work elsewhere: consistent with warming, not proof of sole cause.

First long city interval +666.132…670.448 contained 21 completions
(3,650.7 ms). Guard observes **status**, not CSV duration: 10685 first
seen +666.94, still there +668.38, 10688 by +670.88, inside 4 s.
Second interval +682.336…688.613 contained 33 completions +682.431
through +688.393 (5,855.9 ms). Last advance seen +682.41 to 10773,
unchanged through +686.25, effective input neutral. No missed status
recorded. Guard's quit pipe timed out (logged +688.42); 207 capture
path reply +689.27, no final capture event. 206 completed records,
207 PNGs. 207 inspected: still facing bench. CSV resumed briefly.

All 131 dispatch lines total 21,044.7 ms, matching terminal count.
Prior wave read/built/given/made 337/337/289/11, now **347/347/317/131**.
Kind-5 records 337→347→477. Dispatch counts are events, not distinct
persisted keys (`1f7c0358` `wave_bank.rs` checks store presence before
keeping); each launch added one fewer distinct record than dispatch
creates. No per-key attribution or `wave pipeline not kept` error.
48,030,227-byte pipeline cache loaded in 20 ms. Graphics 919 read,
1,191 built on workers, six at draw. Saved 59,018,529 bytes.

### Pins and custody

Pre helper 86876 checked both package inventories, cache and pipeline
against the exact hashes above. Post 50500 compared the full private
pre-inventory: 1,316 additions (574 Draw modules, 334 SPIR-V, 278
graphics pipelines, 130 wave pipelines), only `pipelines.bin` changed,
none removed. Original inventory, replay noncache pins, release and
both snapshots unchanged; staged save and marker verified. All seven
prior evidence hashes and 105 PNG count verified before/after. Offline
checks 76300, 64676, 32788, 62292 (excluded blank first interval).

Active RDP #7 session 1 Default; no owner game, Chrome 32428/35696
on 02. Log and nvidia-smi confirmed +1.4. CPU 7–35%, mean 25.84%
over 67 samples. Supervisor 86420 (+68448) → py 69592 → Python 61696
→ player 82064 (+85076) → lift 81208; reports 79228/73140. PrintWindow
85340, HWND 14944488, 1252×676. Awake thread 83032 set/restored
(previous 0x80000000, restore returned 0x80000001). Strict guard
+0.02, 1,896 statuses. Harness 691.5 s failed 1/2, supervisor 1,
close recorded command timeout, player exit 0, lift status 0. Detached
before DestroyWindow true. Sole cleanup error supervision; no reported
leaks or runtime faults. Owned processes gone (nvidia-smi PID 84848
reused by SearchFilterHost). Both 5090s healthy code 0; 02 72→95 MiB,
0% after. No new System 42/153/4101/141. Grant spent.

| SHA256 | Value |
|---|---|
| Replay after (7,938) | `62850a825c3111f7d23d4f9a6a2648136d328620dd727242c7ad758c5d75a8be` |
| Cache after (7,691) | `240f06df125269bf0d0998c0ae98c7106e8ce0fbbf7c16a6d8126c9523ae03f7` |
| pipelines.bin | `969f537f50dfc9bd897b968e662c693532dc8081636a77395dac8f3f145eeaf4` |
| player.out.txt | `2b50082e2ad1d89f89115fd70981f002f8da675fce37add3d94778caf1ad1014` |
| steps.jsonl | `86a2d1c1e6a1e606bde3f90a540530aa3c08272a10bbe8a3182e501ba3e4831e` |
| frames.csv | `457aaa84f0d335f26bbc2b5666eb849613317cce5bcfd9ac7c0ccf9d771cbdb1` |
| commands.txt | `9647d0f63b41d8ec373c357ab3523d8c228f6aa20add7c36aab2db45956974a8` |
| owned.png | `5d8bc9e31a15769eaf39d503e8d2f6d63055c96e8e2c257699ac6c980ae3bc97` |
| 155-watch.png | `c8ccbbba2c7c40d972bdf749e0194e110040df2bbec62832c2d8a36a9b665173` |
| 171-watch.png | `8ac5143ef11079e9aa9851438d3a3bfd1342db89362ec66965ef528700a2eb70` |
| 195-watch.png | `2012b7f3f128667bb974cddf0e64e0bd87e051c63edd4db7b6605088a9adb0b2` |
| 196-watch.png | `2fa624907c8aa0051bd5a87d44adb66ab331290c1767dbce9ad40673e40364f3` |
| 207-watch.png | `99e5bb6c76d0be1fd1b251193a79781f655e145419ad240c2ddd72d80d161d7f` |

Next falsifier under a separate grant: pin this cache and revisit the
bench approach with the same guard. Check for recurrent dispatch work
and steer around the planter before claiming any longer alley segment.

## Bench renewal from `6fffa87c`

One unscored Windows lift watch on 02, same command as above except
`--seconds 900 --label city-bench-03` (990 s outer). Require warm-02
post pins and preserve both prior evidence sets. Check live identity,
fresh advancing status, guard and consumed command history before each
operator submission. No input into a stall. Compare to warm-02 149–155
straight dash from restored light, 171 grounded, 191–196 alley and
205–207 bench. A repeat guard trip there falsifies safe passage; a
different landmark is not a matched bench test. Separate timed holds,
resets and scripted travel. No menu, save, build, relink or retry.

### Blocker — device loss at Continue, before any operator submission

`20261213-184344-city-bench-03` stopped at +28.39 s. **No bench
comparison.** Inspected the only watch capture, 001: title screen,
yellow Continue selected. Request +23.562, path reply +24.39, prior
status frame 673. No `commands.txt`, no press or release, all recorded
pad states neutral. No dock, Circle, ramp or city evidence. The
PrintWindow helper (77564) waited for 003 as on warm-02, then refused
on finding `result.json` (assertion, exit 1). No owned window capture;
001 is an in-game capture only. No retry.

* Strict first missed status / 4 s guard from +0.00. 99 status replies,
  98 with accepted presents, 9 at +1.33 → 674 at +23.56 → 715 at
  +24.66, unchanged through +28.19. Fatal **device lost** latch, not
  the 4 s deadline. CSV epoch 1797205426305 ms, spawn 1797205425.210837,
  715 rows ending +24.524. Longest completed interval 2,065.794 ms;
  no completed interval brackets the terminal plateau.
* `player.out.txt` 349–355: `device lost at fence wait`, instruction
  pointer unknown at `0x201ece9f0`, precision `0x10`. Two subsequent
  binding 7 refusals (`0x21dfe000` bytes at `0x848022000`), then draw
  command buffer 6 at `0x84a6d2000` reports earlier submission failure
  (also `game/lift-run.log:3`). Similar post-loss refusal in
  `FLWIN-REF.md:1504–1513`; not evidence that this binding caused loss.
  Lines 356–417 retain queue 16705–16716: 16705 and 16714 ready **or
  failed**, others not observed ready. No attribution to a specific draw.
* System 11871, nvlddmkm 153 at 18:44:13.443 UTC−05 (`\Device\Video11`,
  GPUID 200); 11872, Display 4101 at 18:44:14.599 confirms driver
  recovery. Application 1001 records 12529/12530 at 18:44:22 report
  LiveKernelEvent 141, same `WATCHDOG-20261213-1844.dmp` reference.
  No new System 42. Guard quit acknowledged `quitting`; close requested
  unix 1797205453.607. Presentation retirement failed `VkResult -4`
  at .640; fatal at .764 (`game/run.log:128`). No successful detach or
  DestroyWindow proof. Player exit 3221226505 (`0xC0000409`); lift guest
  stopped, separate lift exit code unverified. Harness 30.3 s, 1/2
  steps, exit 1. Report and sheets complete, supervision cleanup error.
* Loaded 59,018,529-byte pipeline cache in 26 ms. Graphics 1,197 read,
  1,197 worker builds, zero at draw; wave 477 read, 477 built, 30 given,
  one made at dispatch (`player.out.txt:230`, unix ms 1797205444292,
  +19.081 s, 0.4 ms). No dispatch creation logged at loss. Zero
  translations, 1,831 module records given, none missing or kept.
  This does not reproduce the earlier bench build burst.

### Bench-03 custody and preservation

Exact command on `wave-fl60-source-live` `6fffa87c`, outer 990 s:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-replay/FirstLight_data `
  --exe target/packages/fl60-replay/FirstLight.exe --bus 02 --seconds 900 --label city-bench-03 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Dec 13 18:43:44–18:44:16 UTC−05. Private run under `build/play/`,
supervisor logs `D:\Projects\FL60-local\city-bench-03`. Active RDP #7
session 1 Default, no owner game, only Chrome 32428/35696 on 02.
Bus confirmed by log and nvidia-smi +1.4. CPU samples 7/17/16%.
Window use counter 1→3→4, focused 0, dropped events reported.
Supervisor 47916 (+70984) → py 84704 → Python 79176 → player 50488
(+79492) → lift 85632; report 77488. Thread 83868 awake previous
0x80000000, restore returned 0x80000001. Tracked processes gone.
Both 5090s healthy code 0 after reset, 02 back at 77 MiB and 0%.

Pre/post helpers 75548/85292, offline 82644. Original 6,574 files and
6,327 cache entries match original pins. All 7,938 replay files match
warm-02 post hashes above **before and after**, including 7,691 cache
entries and `pipelines.bin` (zero inventory differences). Host pair,
release, image, manifest, generated files, both snapshots and staged
save files/marker verified. Prior 7/10 listed evidence hashes and
105/207 PNG counts preserved. Single grant spent.

| Private evidence | SHA256 |
|---|---|
| player.out.txt | `52843538a66870e663e50a488dd56ae21e8ea3a52985b4d68ac6b4159b3c67f8` |
| steps.jsonl | `00592a6778e331ab69e3f48558a60cec2fbedbcd602c61a0b18466ed634d650c` |
| frames.csv | `680ae7c7545cd82f0e60ff49785fb062867466b16bcacb6cd702f72f9531eb26` |
| result.json | `35e33adcb1f76f1c2d026bcdf0da2d16b30b3d65d77c00881e936e6a26743865` |
| game/run.log | `654ad5e90db0410e661bb7dca2958e2a8f585c1fa3cf26e2fcb79a3ab4f60081` |
| game/lift-run.log | `db5671737ce8673fea5458c57dde366602ea6e68a0ddd017369da2d824431fc3` |
| game/captures/001-watch.png | `a757327b0b561e89bbb770fb79cd819c1dde7ef0d25ead85b2e8f763b3a9fd18` |

Next boundary: correlate the preserved fence and queue tail with the
Windows watchdog report before a separately granted title-screen check.
No evidence yet that warming changed the bench outcome.
