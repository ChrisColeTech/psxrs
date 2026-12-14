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

## Bench-04 renewal from `8d95b2d5`

Plan: one unscored supervised Windows lift `city-bench-04` on 02,
900 s / 990 s outer using producer-title staging and pinned restore.
Check live PID, advancing status, neutral controls, clear queue and
inspect captures before each timed input. Match warm-02 landmarks;
require grounded Evade the Police before city scouting. Compare bench
builds and gaps, seek sustained visible travel, exclude script, reset,
obstruction and idle holds. Preserve loss trace if any. Report only.

### Built

Existing `8d95b2d5` watch and `1e705a7d` producer host. One Windows
lift launch from `D:\Projects\psxrs-fl60-save`, Dec 13 UTC−05:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-producers/FirstLight_data `
  --exe target/packages/fl60-producers/FirstLight.exe --bus 02 --seconds 900 --label city-bench-04 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

`build/play/20261213-192908-city-bench-04`; supervisor and owned
capture under `D:\Projects\FL60-local\city-bench-04`. Precheck 78184:
original/replay/staging inventories `1097b3ce`/`62850a82`/`343299a0`,
7691 warmed entries `240f06df`, pipeline `969f537f`, host pair and
release `c947ef57`, both snapshots and prior 7/10/7/10 evidence pins
with 105/207/1/4 PNGs verified. Active RDP #7 session 1 Default,
both 5090s OK/0. No residual game or owner game; Chrome 32428/35696
on 02. Supervisor 82988 thread 85996 → py 85172 → Python 83300 →
FirstLight 83552 → lift 14124. Log and nvidia-smi confirmed +1.4.
PrintWindow 66712, HWND 9177706 PID 83552, 1252×676: yellow Continue.

### Tests

No implementation change. Compared warm-02 captures to this watch;
times as above, press ack then guest active → neutral. Single-line
operator submissions, matching executable PID, recent advancing
accepted presents, neutral effective input and previous acks checked.

| Input | Ack | Guest pair | Evidence |
|---|---:|---|---|
| Cross~0.18 |41.25|41.196→41.380|001 owned Continue, 012–013 flashlight|
| RLeft~0.20 |84.84|84.795→84.970|020–021 light high left|
| RUp~0.20 |104.70|104.643→104.929|025–026 still left|
| RLeft~0.24 |123.08|123.039→123.287|035 high|
| RUp~0.16 |146.47|146.402→146.599|041–044 officer, move|
| LUp~12 |172.30|172.216→184.246|047–054 past booth to Circle prompt|
| Circle+LUp~12 |212.73|212.681→224.777|058–066 through shed lane, stopped at water by green rack|
| Circle+LUp~10 |276.00|275.923→285.984|070 restored light, 074–075 black again, 076–081 shed wall and reset; reject|
| Circle+LUp~10 |319.30|319.255→329.333|082 restored, 086 light, 087–090 right past boxes, 091 aerial +331.30|

Exclude 091–102: 092 across water, street, Salmon Lake, Space Needle,
descent; 102 +387.73 objective with neon. **103 +392.69 grounded
Evade the Police** between planters, 104 searchlight, matching
warm-02 171–173. No city input until this confirmation.

| Input | Ack | Guest pair | Evidence |
|---|---:|---|---|
| RDown~0.65 |415.01|414.942→416.472|109–110 sky to planter|
| RRight~1.10 |434.08|434.080→435.584|115–120 past alley to pale wall|
| RLeft~0.38 |463.03|463.063→463.400|125–130 alley left of center|
| L-0.34/1~8 |496.61|496.542→504.944|134–139 past mesh and planter to street bollards|
| LRight~3 |540.84|540.872→544.738|146–151 around tree to planter by news boxes|
| RRight~0.75 |573.16|573.106→574.574|156–161 columns, blue phone and meter behind planter|
| LUp~3 |608.55|608.476→611.902|165–171 past tree and phone to tiled arcade, officer, bench|
| RRight~1.15 |644.62|644.655→646.147|175–180 healing warning, two benches and lit door|
| LLeft~2.4 |678.95|678.920→681.323|185–190 along benches, stopped at column|
| RLeft~1.04 |710.72|710.652→712.217|197–198 opening between columns|
| LUp~6 |735.06|735.087→741.141|202–207 arcade through columns to leaf-covered sidewalk|
| RLeft~0.74 |769.09|769.055→770.457|214–215 washout, 219 black, 220 courtyard reset +796.28|
| RDown~0.65 |824.61|824.559→826.004|220–221 grounded objective then sky; 228 planter|
| L-0.48/1~15 |846.03|845.963→860.939|234–237 to brick vent and bins, still there 239–241; blocked|

### Verified

**Passed the alley obstruction, not a qualified corridor.** The
bench area stayed responsive. The harness nevertheless **failed at
cleanup**, not on the presentation guard. No device loss.

* Offline checks 80088/37756/81616/63700: 23 command lines in order,
  23 press acks and 23 matching guest active → neutral pairs among
  936 pad samples. Last timed press +846.03; final guest neutral by
  860.939. No queued leftover, menu or save input. The eleven releases
  +900.22–900.51 are harness cleanup, not operator commands.
* Best candidate `L-0.34/1` (guest 84,0), **not** warm-02's straight
  hold. 134 +496.56 start, 135 +498.05 stepping off, 136 +499.98
  brick utility boxes facing mesh, 137 +502.51 beside window through
  left opening, 138 +503.38 beyond corner. 139 +508.23 already at
  bollards beyond the planter, not stuck as in warm-02 196. Host
  neutral observed +504.80, guest neutral 504.944. The final crossing
  is bracketed, not timed. 135–138 span 5.33 s versus warm-02
  192–195's 5.57 s; the farther endpoint does **not** establish a
  longer continuous interval. Never count the entire eight seconds.
* Warm-02 205–207 faced one bench between a meter and circular vent.
  Here 157–161 show the planter, columns and meter above foliage;
  167 passes the blue phone into the arcade, 168 has a bench at right,
  177–180 show **two** benches by a lit door. Same area, different
  approach; no exact meter/bench/vent view or identical workload claim.
  187–190 show the end of lateral movement by the column.
* Second candidate 203 +736.48 turning out of the recess, 204 +738.58
  between columns, 205 +741.14 approaching curb. 206 +742.01 already
  beyond the guest neutral edge, 207 +747.19 stopped. No credit for
  camera moves, separate starts, or idle time. 207–210 stationary;
  211 flash, 212–215 washed out, then black and reset. Last hold
  reached a wall by 235 +849.51 and stayed there through 246.

#### Warm comparison

Spawn unix 1797208149.127296, CSV epoch 1797208150297 ms, shift
+1.169704 s. 12,933 rows through +900.509. Same completion/end
conventions as warm-02. `CSV` sums the `pipelines` column, not just
dispatch builds. Wave numbers are the explicit timed dispatch messages.

| Harness seconds | CSV | Wave creates | Sum ms | Max completed interval ms (end s) |
|---|---:|---:|---:|---:|
| 0–319.30 |1675|1|0.3|2555.064 (19.631)|
| 319.30–336.48 ramp |0|0|0|226.523 (326.121)|
| 336.48–392.69 to grounded |3|2|210.0|422.962 (366.608)|
| 392.69–496.61 |0|0|0|167.248 (402.573)|
| 496.61–540.84 alley |18|0|0|435.661 (504.994)|
| 540.84–608.55 tree/planter |2|0|0|718.029 (543.873)|
| 608.55–735.06 arcade/benches |5|0|0|222.534 (645.634)|
| 735.06–747.19 to sidewalk |0|0|0|237.699 (737.540)|
| 747.19–769.09 stationary |6|6|1542.6|1768.456 (750.498)|
| 769.09–796.28 reset |4|0|0|350.848 (790.474)|
| 796.28–end |0|0|0|130.797 (825.311)|

Warm-02 ramp/script had 4/63 wave creates versus 0/2 here.
Its lateral/bench phases had 25+33 (4071.7+5855.9 ms) and
4316.547/6277.091 ms gaps. Neither repeated here. No dispatch
build between +386.020 and +748.807. Consistent with warming;
different host, camera, route and dwell prevent a causal comparison.
At the next gap +748.730…750.498 all six completions fall inside:
+748.807/.883/.955, +749.447/.879, +750.342 (72.2, 74.0, 69.9,
456.1, 419.8, 450.6 ms). Accepted presents 11347 unchanged from
+748.81 through +750.23, then 11348 +750.51. No inference about
the responsible object or time beyond the measured overlap.

CSV total 1713 = 1227 graphics workers + 0 at draw + 477 wave boot
+ 9 wave dispatch (1752.9 ms). Graphics read 1197, wave read/built/
given/made 477/477/388/9. Loaded 59,018,529 bytes in 26 ms, saved
59,887,452 bytes. Postcheck 62712: 113 added (52 kind 1, 23 kind 3,
30 kind 4, 8 kind 5), only pipelines.bin changed in staged cache.
Original, replay, generated assets, hosts, image, manifest, snapshots,
staged save/marker and earlier evidence pins intact.

#### Stop and custody

Strict guard from +0.00. 2512 status calls, last +899.95 at 12925
accepted presents. Largest separation between newly observed counts
3.11 s (+649.61→652.72), no reported safety stop. 246 capture records
and PNGs. CPU 6–31%, mean 23.17% over 88 samples. Close report
`first` 178:179 (72 lanes, 704 bindings, footer present), stale and
uncertain at last run 307186, retired through 307180. Neither mixed
nor truncated, no missed flag; not loss evidence or proof of execution.

**Result failed, harness exit 1.** Both steps done; time limit,
902.8 s with cleanup, sole error `independent deadline ended the
player`. Preserve this verdict despite `quit (quitting), exit code 0`.
Close requested +900.548, detached +900.589, DestroyWindow true
+900.713; shell closed, lift status 0 and zero reported leaks.
`scripts/play_deadline.py:64–85` sets `forced` after a live poll
and before the kill call (timer grace 2 s); `play_lift.py:170–171`
reports that flag. The flag alone cannot distinguish a kill taking
effect from a normal exit racing it. No runtime faults reported.

Supervisor 19:29:08–19:44:46, report children 86448/77840. Awake
set/restored on thread 85996 (previous 0x80000000, restore returned
0x80000001). Owned processes gone; old conhost IDs 71896/62956
reused after exit at 19:44:49. Both adapters OK/0, 02 at 111 MiB,
0%. No new System 42/153/4101/141 or relevant Application 1000/1001.
Grant spent. Preserved raw evidence; SHA-256:

```text
staging 8051   c21c0e537a67913af7baa2f9ef7d3d6622db664613af5d5dd8d7cadfd491cc94
cache 7804     ffec4d722a39bd249627cc451f6f0eb2571fe736949685fd31229b48ca715768
pipelines.bin  330379f3222f952fced8713301585e713dc7f90de772fc90a6c0cce8f3842412
player.out.txt 0b909398be614a1df0af30091bd6dd84fd5eccf6d2dc69397e0578041c40d342
steps.jsonl    ef95337c501032c0d63c924f0f0fcca7eeca821fdcc5dcaca9844edbe4500347
frames.csv     6995c23b2a390404ec6a9cb87bcfdf9046d13d446e2d90910ef2368bc1c93e02
commands.txt   28a1953595c7925ce21ea67d7ada570aab461ae2fc86999121b255e8be30b11d
result.json    1ff4273cd0ce36fdeb7758f83ec6ee35a179d7ebfc332f808898d2e2e0eab6ae
pids.log       d6c19537a207586acc1a9948767dec29e1f9351e198b898b5b0e78aea882419f
owned.png      9e31bbf8ea3d0399a0f73185727fa6887fa3c735d67bb0d5dc0d12b51091c527
103-watch.png  2e5d0a8b72e94796205bb7546858eec5e12ac740cbcf307c7b238167f56001a3
139-watch.png  7bb2d071549d82d0b5ffde703212eca7a1e98c5fde847ca38c4ad30ccf99cc25
168-after.png  c5b319b995a57d08d14c97a193cf0faefd72b4d8ff199ad85a70f711e290779c
180-watch.png  8c14202ad7857908ee914d0037d6d1fe1dcc96de42e5b8a1ec8aaa895dfdc323
207-watch.png  a1c491c187b747affb14c3d3f059d56a36e5173de60632da3ecb205ad1f58959
220-watch.png  23f0cd9c9e0956e7a283d8ea3d9a37c98b9f169546b2fc34afaf7700a9185930
```

### Unproven

No longer continuous movement qualification, identical bench replay,
or FPS claim. Next route candidate: from the confirmed alley exit
at 139, turn along the sidewalk before the police reset rather than
pausing under the arcade. Separately investigate the deadline/exit
race with a CPU fixture before treating teardown as successful.

### Slips

None.

### Questions

None.

## Sidewalk-05 renewal from `e43c4743`

Plan: one unscored Windows lift scout on 02, `city-sidewalk-05`,
900 s / 990 s outer on bench-04 post pins. Verify grounded Evade
the Police, aim for the 139 alley exit, then turn along the sidewalk.
Inspect each move, confirm fresh progress, PID and neutral queue;
count only visibly displaced samples inside a single timed hold.
No new holds from +830; explicitly end by +870 under the same checks.
Compare stalls and builds, verify deadline fields and preserve evidence.

### Built

Existing Windows lift host and watch-close harness, report only.
Exact bench-04 invocation above with only `--label city-sidewalk-05`
substituted. `build/play/20261213-195955-city-sidewalk-05` and
`D:\Projects\FL60-local\city-sidewalk-05`. Precheck 61372 verified
original/replay and all three bench-04 post hashes above, host pair,
release, image, manifest, both snapshots and 7/10/7/10/13 prior
evidence hashes with 105/207/1/4/246 PNGs. Active RDP #7 Default
session 1, both 5090s OK/0, no owner game or residual player; 02
102 MiB 0%, Chrome 32428/35696. Supervisor 73440 thread 73484 →
py 71864 → Python 68352 → player 75316 → lift 76920. Bus confirmed
by log and nvidia-smi +1.4. PrintWindow 75888, HWND 17697358,
1252×676: Continue selected.

### Tests

One unscored lift scout, no implementation change or before/after
test. Dec 13 2026 UTC−05, 19:59:55–20:14:10 including reporting.
990 s outer. Supervisor and harness exited 0.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-producers/FirstLight_data `
  --exe target/packages/fl60-producers/FirstLight.exe --bus 02 --seconds 900 --label city-sidewalk-05 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Operator checks 84544/84980 held a live process handle verified
against the package path and startup PID. Each visual choice required
the prior queue fully acknowledged in order, a post-ack capture,
recent running status with advancing accepted presents, neutral host
and guest, no stop/error and the handle still live before append.
Shot 178 was too old (16.98 s); rejected locally, nothing queued.
Reinspected at 182. `checks.log` records the choices, status times,
three counts and image ages. 23 timed presses acknowledged in order,
23 active/neutral pairs in 856 guest samples, then `end` only.
228 capture replies and PNGs. No menu navigation or save action.

### Verified

**Best single neon run: 26.813 s between capture replies 202 and
209, from a brick wall over the roof to a curved plaza path.**
This is sampled displacement under one input, not 26.813 s of
stall-free rendering. The straight sidewalk attempt was blocked.

#### Route and limits

Seconds from harness start for acknowledgements and captures;
guest edges below are `read_us` in seconds, first active to first
neutral, not exact physical transition times. C = Circle.

* Continue Cross~0.18 +70.06. RLeft~0.20, RUp~0.20, RLeft~0.24,
  RUp~0.16 at +91.95/105.88/123.02/137.22. At the movement prompt
  043, LUp~12 +171.00 led to the light-speed prompt. C+L0.04/1~14
  +197.70 reached stacked boats, C+L0.45/1~5 +231.38 preceded
  the water reset. Back at Georgetown, C+LUp~10 +261.97 and
  C+LUp~11 +305.47. Dock 088, scripted flight through 100,
  landing 101 +373.91, standing between planters with Evade the
  Police 102 +379.09. Exclude all of this from city motion.
* RDown~0.65 +398.08 then RRight~1.10/0.48/0.38 at
  +413.22/436.25/455.84 aligned the red brick alley, circular
  vent on left, open end past pale corner on right (130).

| Press | Ack | Guest seconds | Visible boundary |
|---|---:|---|---|
| L0.32/1~9 |472.34|472.353–481.316|134–137 brick, mesh, corner, planter; 138 already at bench |
| L0.58/1~20 |495.89|495.905–515.870|142–144 along bench then into lit double doors; 145–147 stuck |
| RLeft~1.1 |522.55|522.562–524.041|turn back toward street |
| LUp~4.2 |539.25|539.193–543.423|156–157 tiled apron to leaves and bike rack |
| RLeft~0.45 |557.72|557.712–558.226|165 median ahead, police in road |
| C+LUp~18 |582.80|582.738–600.743|167 healing warning, 171 washout, 172–174 black, 175 climbing after reset; exclude |
| C+LUp~28 |644.08|644.096–672.049|186–193 rooftop crossing into Seattle Center; 195 hanging at pipes |
| C+LUp~80 |711.98|711.922–741.915|202–209 wall to plaza; 210 neutral near tables |
| C+L-0.30/1~30 |787.33|787.366–817.486|220–227 tables, arches, trees, back up facade; 228 after release |

Compared bench-04 139 directly: same leaf-covered sidewalk, raised
median across the lane and white-tipped bollards. Here 137 passes
the rectangular planter; 138–140 face down the walk with a bench,
hydrant and tree nearer and bollards farther right. Same exit area,
different pose. The alley samples 134–137 span +473.73–479.11
(5.38 s vs bench-04 5.33 and warm-02 5.57); 138 +484.25 is after
neutral. The right bias (202,0) carried past the bench but turned
inward by 144. Count only +497.28–501.92 (4.64 s). No sustained
street walk before police reset.

After the reset, 186–193 span +645.422–671.703 (26.281 s):
roof vents, gap, opposite roof terrace, second gap, vertical wall.
68 status samples all C with left (128,0). Several long stalls.
Do not bridge the neutral hang at 195–201 to the next press.

`~80` was an overlong request: `crates/front/src/services/control/press.rs:19`
clamps to **30 s**. Actual guest reads 711921687–741914961 us;
host neutral +742.06. Within +713.250–740.063 all 69 status
samples show C and (128,0), accepted presents 11124→11263; all
26 guest samples agree. 202 leaves the pipes, 203 climbs brick,
204–205 clear the rooftop equipment, 206 passes the tower skyline,
207 descends through yellow foliage, 208 crosses circular paving,
209 follows the curved path. No intervening reset or visible
obstruction. 210 +745.11 is outside. Legacy captures have no
frame ID: reply spans are evidence brackets, not motion clocks.

Final angled hold: 220–227 nominally 26.984 s but **222 and 223
are pixel-identical** during a stall. Exclude the full span;
224–227 (+800.297–815.578) revisit the arches, not a straight
corridor. Do not combine holds.

#### Stalls and builds

Spawn unix 1797209995.555152; CSV epoch 1797209996651 ms,
shift +1.095848 s. 11,768 rows through +823.521. As above, group
by interval end and logged dispatch completion, not start. CSV is
sum of `pipelines`; wave is timed dispatch creates only.

| Harness seconds | CSV | Wave | Wave ms | Max interval ms (end s) |
|---|---:|---:|---:|---:|
| 0–305.47 |1713|1|0.3|2342.711 (19.276) |
| 305.47–316.41 dock |0|0|0|221.179 (312.256) |
| 316.41–384.14 crossing |4|0|0|347.104 (354.646) |
| 384.14–472.34 |0|0|0|203.127 (416.342) |
| 472.34–495.89 alley |3|0|0|529.294 (479.783) |
| 495.89–522.55 sidewalk |0|0|0|224.967 (497.819) |
| 522.55–582.80 curb |9|0|0|490.969 (542.911) |
| 582.80–600.75 reset |38|0|0|698.923 (595.220) |
| 600.75–644.08 rooftop |25|16|3812.1|2409.310 (605.627) |
| 644.08–672.05 crossing |158|19|4569.2|2356.047 (663.588) |
| 672.05–711.98 |44|0|0|467.943 (673.539) |
| 711.98–742 plaza |91|4|374.5|1039.306 (717.700) |
| 742–787.27 |3|2|296.5|445.101 (779.762) |
| 787.27–817.49 arches |85|14|4844.8|3011.851 (794.281) |
| 817.49–end |8|0|0|411.156 (822.740) |

No dispatch builds on the dock crossing through the sidewalk
(warm-02 ramp/script 4/63, bench-04 0/2). No repeat of warm-02's
4316.547/6277.091 ms gaps. New terrain and different dwell;
no causal speed comparison. Best bracket 202–209 contains 144
completed rows, 87 builds, five intervals over 500 ms. Its worst
gap contains **no** wave completion; all four at +731.346–731.635.
Worst overall +791.269–794.281 overlaps four wave completions
(916.8, 779.9, 492.8, 444.4 ms; 2633.9 total). Presents 11632
at +791.39 through +791.94, 11634 at +795.12. Largest separation
between observed advances 3.73 s; not a measured 3.73 s freeze.
Strict first missed status / 4 s guard did not fire.

2181 total = 1636 graphics workers + 4 at draw + 485 wave boot +
56 wave dispatch (13897.4 ms). Draw creates +596.114/655.199/
677.856/811.761 (317.1/0.4/66.7/519.7 ms). Graphics read 1227,
wave read/built/given/made 485/485/395/56. Loaded 59,887,452
bytes in 27 ms, saved 72,766,910. Postcheck 74964: 1573 added
(723/382/413/55 kinds 1/3/4/5), only pipelines.bin changed among
existing files. Original, replay, hosts, release, image, manifest,
generated assets, both snapshots, staged save/marker and all prior
evidence checks intact.

#### End and custody

Last hold +787.33, guest neutral 817.486. Queue clear, neutral
running status +822.03/.31/.59 with 11760/11761/11762 presents;
`end` appended using +822.59 check. Nothing later from operator.
2288 status calls, last +823.14 frame 11765. Twelve cleanup
releases +823.17–823.47. Close requested +823.497, detached
+823.538, DestroyWindow true +823.691. Lift status 0, zero
reported leaks. `asked to end`, `quit (quitting), exit code 0`,
2/2 steps in 825.8 s, success, reports complete, unscored.
`deadline.timer_fired_s` and `timer_poll` null, `attempts` and
`errors` empty, `exit_checked_s` 825.782. No cleanup errors,
failure reasons or runtime faults. Bench-04 remains failed.

Producer close first 177:178 recorded-only, stale/uncertain,
72 dispatches, 704 bindings, footer present, last 272462 retired
through 272453, mixed/truncated zero, missed false. No execution
inference. CPU 9–29%, mean 22.38% over 81 samples. Report children
28840/58948. Awake restored on 73484 (set returned 0x80000000,
restore 0x80000001). Tracked processes gone; old IDs 83296/35908
reused by WUDFHost/analysis. Both 5090s OK/0; 02 126 MiB 0%.
No new System 42/153/4101/141 or Application 1000/1001 observed.
Grant spent. Raw evidence retained, SHA-256:

```text
staging 9624   9b4d5a9bb93072f8fcbb430945edfcb394e0de63e059c463111ab29be5bd9eaa
cache 9377     c3106eff00a5efe502a298d8ff52532ef8658e7d59c9eb0f8474f62b87f87b59
pipelines.bin  c7796643e4ed72a85a756c8d4aae27283571d50ac87cfbe208594ce63273fee7
player.out.txt f02d40387d9a908a12620fe5794699c85e995e5691ca13fa7da7775ab6b9839c
steps.jsonl    24293f54fdceaff3f5da20df09fe036f7fe2ebe47eb3f14449c716bdcb1378cb
frames.csv     71236ef8f081a3f73fae795b5a312369f66ee9e7ff1e0c4fa65e684277c89064
commands.txt   e8ac1de411afa963a7cc047e87535069760b3dd8456ca2737806fb6e57234eef
result.json    c3e21e99729a146c85b5105f932d1842bb438d518302a2988272422a6383c069
pids.log       62b653200fc6c1d306c3eaa84921d3fe32b06f4124f188dbbb753d8e03edcde3
owned.png      ec25c390647a1ab8b737a1900d27058029cb6e8bb7ee376f8161cde36b282a66
checks.log     2c3d7a8f5d33844ae0c1822c91e17f9ad5fc9a367419fd89623d6368f98bb15e
103-watch.png  ebb848bea4847b6b93fb56dc2d09428a0285a9461cc3ad5ed1023cef9523afe7
138-watch.png  f22963f4a50f4588de256d120c762b1db55cd7bccde48b9fa3b664eea7330dca
186-after.png  ea9ab1c16f60940058aea1092679d6975cc08b3f03850f85841a5b567adae61d
193-watch.png  159b40524edba999a58319ad6509f55f7a3d96a1dd98b66244aac90f77586cef
202-after.png  50b7373fde75970bf169382cd55e5d5b97741744c7eea1a2f8ea11902bdd8d01
209-watch.png  d8d44d9aa11e075f460d11156877cb945bd0a58b022b07745748efbc81a5c413
227-watch.png  3b20c59821df255b0ecb42a4508824b26930ba1e57031e3045244b298ea45a4b
```

### Unproven

No continuous frame-by-frame guarantee, 30 s qualification or FPS
claim. For a separately granted repeat, prefer the pipe hang at
195–201 facing the tower, C+LUp~30 to the plaza. For walking,
aim farther left toward the curb at 138 instead of the doors.

### Slips

Some offline analysis shells used `py -B` without explicitly setting
`PYTHONDONTWRITEBYTECODE=1`. Bytecode writing was disabled by `-B`;
the live harness and supervisor used both. No source files affected.

### Questions

None.

## Roof-06 renewal from `d60e9b7a`

Plan: verify sidewalk-05 pins and evidence, then one unscored
Windows lift `city-roof-06` on 02 (900 s / 990 s outer). Inspect
each transition against 175–210. Require matched pipes and heading
before `Circle+LUp~30`. Check live PID, progress, queue, neutral
and stop state before each command. No holds from +830; explicitly
end by +870. Compare single-hold displacement, capture timing,
builds and gaps; record first mismatch and verify teardown.

### Built

Report only. **Blocked before the first image: device lost at
fence wait.** No movement sample, not a failed navigation match.
Reviewed sidewalk-05 raw 175–210 and `route1.jpg`: vented rooftop,
two gaps, dark windows over horizontal pipes on brick (195–201),
then tower, yellow foliage, circular paving and curved path.
None of those transitions was observed in roof-06.

### Tests

One Windows lift run, Dec 13 2026 UTC−05, 20:20:28–20:20:59,
990 s outer. Exact sidewalk-05 CLI and environment above with only
`--label city-roof-06` substituted. `PYTHONDONTWRITEBYTECODE=1`
and `py -B` also for offline work. No code change or retry.
`build/play/20261213-202029-city-roof-06` and
`D:\Projects\FL60-local\city-roof-06`. Grant spent.

* Pre/post 63252/85704: exact sidewalk-05 SHA-256 values above
  for 9624 staged files, 9377 cache files and `pipelines.bin`.
  No additions or changes. Verified original/replay, host pair,
  release, image, manifest, both snapshots, staged save and marker.
  Six earlier sets intact: 7/10/7/10/13/15 pinned files and
  105/207/1/4/246/228 PNGs respectively.
* Active RDP #7 session 1 Default desktop, both RTX 5090s OK/0,
  no owner game or residual player. Bus 02 131 MiB 0%, Chrome
  32428/35696. Confirmed 02 via log and nvidia-smi +1.5.
  CPU load samples 8/16/14%. Supervisor 84164 thread 50288 →
  py 79628 → Python 82312 → player 35008 → lift 58216.
  Report child 49916. Full tree observations in `pids.log`.

### Verified

* Strict supervision stopped on **device loss**, not the 4 s
  presentation guard. Accepted presents 559 +21.52, 566 +21.78
  through last status +23.67 (83 count-bearing replies). First
  watch capture returned no bytes, WinError 109 at +24.56. No
  capture record or PNG. Operator helper 82088 failed its startup
  assertion; PrintWindow helper 35212 refused on existing result.
  Both exited 1. No window verification, `commands.txt`, press
  or operator `end`; no append after stop.
* `player.out.txt:340–342` reports device lost, unknown instruction
  pointer `0x2025faa50` precision `0x10`, completion uncertain,
  submitted owners retained until exit, Vulkan fence wait
  `VkResult -4`. No final producer or queue report. System 11887
  nvlddmkm 153 at 20:20:53.510 (`\Device\Video11`, GPUID 200);
  11886 Display 4101 at 20:20:53.739 confirms driver recovery.
  Application 1001 records 12550/12551 at 20:20:56 both reference
  LiveKernelEvent 141 and `WATCHDOG-20261213-2020.dmp`. No new
  System 42. Same event signature as bench-03, earlier in startup
  (566 vs 715 rows), different unknown IP. No attribution to a draw.
* Offline comparison 63312: spawn unix 1797211229.4071207, CSV
  epoch 1797211230883 ms, 566 rows through +21.640. Longest
  completed interval 2206.744 ms ending +18.200; last 17.407 ms.
  No completed interval spans the terminal stall. Loaded 72,766,910
  bytes in 31 ms; 5264 modules read, 1640 graphics and 540 wave
  pipelines queued in 732 ms. CSV `pipelines` sum 2181; one timed
  dispatch create +18.218 (0.4 ms), none logged at loss.
  Sidewalk-05 first 566 rows ended +21.091, sum 1713, longest
  2342.711 ms, one dispatch create +19.317 (0.3 ms). Its 001
  requested +23.563 and returned +24.407. Here progress had
  already stopped before the watch step +23.66. No comparison
  possible to the later 26.813 s / 87-build plaza bracket.
* Guard quit also hit WinError 109. Cleanup quit exceeded its pipe
  deadline, worker cancelled. No successful detach or DestroyWindow
  evidence. Player, harness and supervisor exit 1; separate lift
  code unknown. Failed 1/2 steps, 29.8 s, reports complete.
  `supervision: device lost` cleanup error. Timer callback/poll
  null, attempts/errors empty, exit checked +29.781. All tracked
  processes gone. Awake restored on 50288 (set returned 0x80000000,
  restore 0x80000001). Both adapters OK/0, 02 132 MiB 0% after.

Retained SHA-256:

```text
player.out.txt b22a78ef7395509e48460dd98d22c6f8b91fd293acf8744c7847a41da96d445f
steps.jsonl    28d6607febb13d3d31351f77c683bccb146d97031e9f952827ec5ec13884b671
frames.csv     66f6f2ccbcc29e1c24859f362664649dcafd8ab7f157a158046c35473a7d44f6
result.json    1923a14fc2b35b7fc56c5d57946ec9ac6e01c8c69909cad1b9a5479e876f925b
run.log        b8de912c3572a631b8220a770802b6e099fbb59f072b85d8f31548ef914de67c
lift-run.log   c727600e3134f6ba880c322e231fa7549a9c70b4ad59b59a5f5999061e92c5f5
run.json       c1b386aa71acbe0c9262d0f6396b6715b7437fe7a1b09c5f5a2090b3bdcf20fc
pids.log       9dfe8acf8df6d33faf5c23cc0fa6f0dc70609beda08ea124da0cb48ab7eb09c1
stdout.log     9aaa91b095e9eb494333657dca24a89e0d539d4d873dfd090ee1730cb0e7747a
```

### Unproven

Pipe-hang repeatability, endpoint and displacement remain unknown.
Compare the two startup fence losses with the successful title
trace before a separately granted attempt. Capture the owned window
earlier during startup; do not wait for watch capture 001.

### Slips

None.

### Questions

None.

## Roof-07 — delivery host `a279ae55`, harness `48898be8`

Plan: one unscored 02 Windows lift scout `city-roof-07` on the
independent warmed `fl60-delivery` stage (900 s / 990 s outer).
Capture the owned window early. Require stable title and inspected
landmarks, fresh progress, live PID, neutral and empty queue. Match
the sidewalk-05 pipe hang and tower heading before `Circle+LUp~30`.
No new hold from +830; end by +870 or earlier. Stop on failure;
keep emergency and ordinary evidence separate and check recovery.

### Built

Dec 13 2026 UTC−05, `D:\Projects\psxrs-fl60-save`. Clean
`wave-fl60-loss-delivery` at `a279ae55`, Windows lift:

```powershell
cargo build --release -p cli --locked --target-dir target/source-pinned-host
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-delivery -o FirstLight --machine
```

Build 86352→69064 20:37:34–38:05, 1800 s bound, exit 0.
78884→67604 copied `fl60-producers` to absent `fl60-delivery`
between commands. Both inventories equal to roof-06 `pre.json`,
9624 regular single-link files, no reparse points. Relink 64684→47716
20:38:35–40, 900 s bound, exit 0; lift-image unchanged, not linked.
84596 verified only two hosts and manifest changed, JSON only
`hashes.runner`. Clean switch to `wave-fl60-sidewalk` `48898be8`.

Initial 47712 confirmed producer inventory before build; optional
snapshot import unavailable on the build branch. Full preflight
45068 on the harness branch verified both snapshots, original,
replay, producers and stage plus seven prior evidence sets
(7/10/7/10/13/15/9 pins and 105/207/1/4/246/228/0 captures).
All Python via `py -B`, `PYTHONDONTWRITEBYTECODE=1`.

### Tests

`build/play/20261213-203953-city-roof-07` and
`D:\Projects\FL60-local\city-roof-07`. Active Default RDP #7
session 1. No owner game or residual player, both 5090s OK/0,
02 139 MiB 0%, Chrome 32428/35696. Supervisor 85988 thread 24016 →
py 82964 → Python 75232 → player 82372 → lift 30936. Confirmed 02
by log and nvidia-smi +1.4. PrintWindow 30560 at 20:40:02,
HWND 12126826, 1252×676: purple streaks on black. Captures 002–005
show Continue highlighted with frames advancing 740→1656.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-delivery/FirstLight_data `
  --exe target/packages/fl60-delivery/FirstLight.exe --bus 02 --seconds 900 --label city-roof-07 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Operator 37756/64128 pinned a live handle to 82372 verified against
the delivery path. Each append required a reviewed capture younger
than 14 s after previous ack, exact queue/ack agreement, running
status with advancing presents, host and pad neutral, and no stop.
First decision +52.28 (2099/2114/2130 accepted presents).

### Verified

**Startup passed. Reached the Science Center curb from the vented
roof, but did not reproduce the pipe hang.** No `Circle+LUp~30`
sent. The best separate hold brackets **25.657 s** of sampled neon
travel, 196–203. Not a replay of sidewalk-05's 202–209.

One supervised run 20:39:53–20:52:43 including reporting, 990 s
outer. 001 requested +23.656, returned +24.484, Continue highlighted;
sidewalk-05 +23.563/+24.407, roof-06 no reply image. Strict first
missed status / 4 s supervision. 2045 count-bearing status replies;
largest separation between observed advances 3.55 s (413 +14.33
to 415 +17.88). No guard trip, device loss, emergency or ordinary
loss report. No loss suffix to normalize.

#### Inputs and landmarks

22 timed presses in order, 22 guest active→neutral pairs in 772
pad samples, 207 capture replies and PNGs. Local checks refused
128 (age 18.88 s) and 190 (final gate assertion); neither queued.
Reinspected 132 and 193 before proceeding. No save or menu actions
beyond Continue. C = Circle, ack in harness seconds, guest `read_us`
in seconds to first neutral, not an exact physical transition.

* Cross~0.18 +53.48. RLeft~0.20, RUp~0.20, RLeft~0.24,
  RUp~0.16 +71.39/83.01/93.25/102.59 tracked the flashlight.
  035 movement prompt, LUp~12 +131.03. 044 light-speed prompt,
  C+L0.04/1~14 +157.81 to stacked boats, C+L0.45/1~5 +187.16,
  washout 058, black 060, Georgetown dock 061. C+LUp~10 +214.50
  through +224.485 guest neutral was sufficient for the crossing
  this time. Exclude scripted 068–079. 080 +287.656 grounded
  Evade the Police between planters matches sidewalk-05 102.

| Press | Ack | Guest seconds | Observation |
|---|---:|---|---|
| C+LUp~10 |297.06|297.044–307.093|083–086 past round planter; 087 at bank sign, 091–092 reset, 093 courtyard |
| RLeft~0.72 |353.48|353.497–354.913|098 pale facade |
| RRight~0.55 |375.80|375.742–376.367|106 fire escape over brick |
| C+L0.26/1~12 |393.19|393.123–405.276|110–114 fire escape, rooftop, gap; 115 landed on elevated rail |
| C+LUp~16 |429.01|429.037–444.992|120–124 rail to windows and tower-facing rooftop; 125 airborne after neutral, 127 street |
| RRight~0.72 |493.11|493.072–494.507|138 steps across road |
| RUp~0.46 |514.47|514.427–514.867|146 alley entrance |
| RRight~0.36 |532.83|532.855–533.175|154 steps left of alley |
| L0.45/1~6 |554.75|554.704–560.947|157–160 across road, mesh door on right |
| RUp~0.85 |578.26|578.211–579.790|168 overhead light, 169–171 washout/reset, 172 courtyard |
| RLeft~0.46 |622.26|622.201–622.635|181 red brick just right of fire escape |
| C+LUp~8 |641.97|641.914–650.117|184–187 bins and wall ascent; 188 vented roof |
| C+LUp~28 |689.33|689.280–717.304|196–203 vented roof to Science Center curb |

The direct approach first overshot the bins to the bank. At 114
the tower was near center, then 115 on rails rather than the
opposite roof. After the next reset, 188–195 show the same vent
box, pipes, skylight and facing buildings as sidewalk-05 179–185,
but farther back by the red cable. **First discrepancy on the
28 s crossing:** by 198–199 the character was low beside the
elevated track and arched windows rather than above the opposite
roof as in sidewalk-05 188–189. 200 cleared roof ducts, 201 rose
past equipment with tower left, 202 descended over yellow trees,
203 crossed the sign at the curb. No observed neutral hang below
dark windows on horizontal pipes (sidewalk-05 195–201). 204–207
already neutral among shrubs by a post, outside the plaza rather
than on the curved path by tables.

196 request/reply +689.875/690.765, 203 +715.531/716.422. All
70 intervening statuses (9299→9467 presents) and 25 guest samples
show Circle with left (128,0). Legacy captures have no frame ID.
Count the reply bracket only; no addition of the earlier ascent
or inference of uninterrupted rendering between samples.

#### Builds and gaps

Spawn unix 1797212393.998990, CSV epoch 1797212395097 ms,
shift +1.098010 s. 9636 rows through +740.326. Same interval-end
and dispatch-completion grouping as sidewalk-05.

| Harness seconds | CSV pipelines | Wave creates | Wave ms | Max completed interval ms (end s) |
|---|---:|---:|---:|---:|
| 0–24.484 |2181|1|0.4|3597.694 (17.840) |
| 24.484–214.50 |0|0|0|845.844 (62.572) |
| 214.50–287.656 |1|0|0|397.868 (265.046) |
| 287.656–393.19 |1|0|0|316.407 (332.231) |
| 393.19–429.01 |8|4|560.5|426.233 (405.119) |
| 429.01–493.11 |9|4|1077.0|1281.040 (450.402) |
| 493.11–641.97 |4|0|0|452.883 (600.998) |
| 641.97–689.33 |5|4|1156.5|742.140 (650.289) |
| 689.33–717.305 |3|0|0|477.791 (716.446) |
| 717.305–end |10|0|0|268.800 (717.890) |

196–203: 171 completed rows, one CSV build +698.897, no wave
creates, no intervals >500 ms, max 373.482 ms ending +708.552.
The single at-draw create (328.7 ms) logged +716.381, but its
nearby CSV row ends +716.446 **after** 203. Sidewalk-05 28 s
crossing 186–193 had 154 CSV builds, 19 wave creates and max
2356.047 ms; its separate 202–209 had 87 builds, four wave
creates and max 1039.306 ms. Different path, timing and host:
consistent with warming but no attribution or speed comparison.

Total 2222 = 1668 graphics workers + one at draw + 540 wave boot
plus 13 dispatch (2794.4 ms). Graphics read 1640, wave read/built/
given/made 540/540/438/13. Loaded 72,766,910 bytes in 32 ms,
saved 73,827,082. Postcheck 85476: 177 new cache entries
(104/32/29/12 kinds 1/3/4/5), only pipelines.bin changed among
existing files. Original, replay, producers, hosts, image,
manifest, generated inputs, snapshots, staged save and marker,
and all prior evidence pins intact.

#### Stop and custody

Last hold ack +689.33. Guest neutral +717.304. Clear queue, live
player and neutral progress 9626/9628/9630, `end` appended on
+739.55 check. Last status +740.06 at 9634. Ten cleanup releases
+740.09–740.34, close requested +740.377, detached +740.467,
DestroyWindow true +740.602. Lift status 0, zero reported leaks.
`asked to end`, `quit (quitting), exit code 0`, success 2/2 in
742.7 s. Timer and poll null; no attempts, deadline errors, cleanup
errors, faults or failure reasons. Exit checked +742.719. Harness
and supervisor exit 0. Reports complete. Normal producer **close
first** 177:178 stale/uncertain, 72 dispatches, 704 bindings,
footer present; last run 240989, retired through 240983, partial,
mixed and truncated zero, missed false. No execution inference.

Report children 78068/82176. Awake restored on 24016 (set returned
0x80000000, restore 0x80000001). Tracked processes gone; nvidia-smi
ID 85476 subsequently reused by postcheck. CPU 10–30%, mean 22.32%
over 72 samples. Both adapters OK/0, 02 144 MiB 0%. No new System
42/153/4101/141 or Application 1000/1001 observed. Grant spent.
Evidence retained; SHA-256:

```text
host pair      b3e9164d849c22032067e8d0d004fec90815e407c3c621f6ed4747cfb57cc1ea
manifest       28476a8c576301c73e43724af4bd2af2b9d394b7f8ab555c29e51ddc59a1caa3
lift image     f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
pre 9624       a3f18c9cb683b8c501dc0e910d3d44c1d6ac48c51b4d8101146e39b8477f362e
post 9801      cb670f9637dda07843454456a23e174836e83ddb7a6843eb09179fabbca0634c
cache 9554     efe9fb576bd506c9cf96f80a8625fc19329721e46cc63d8ba23726c83a17c458
pipelines.bin  0f5936f0c225b85229d268994e4725df3ad819e9b3867bd947cffbdf5e474f43
player.out.txt c55ff421d3c64a427bab4d2f65321e03f5fb4c38d184f8f72d0f5d13d2706434
steps.jsonl    95c5f30c227dddfc6dc4574cdb0ce91ff508d39c9e1d4dd8f23eb4e872b99867
frames.csv     07b3fb6348b5a3b883189dbe927c619872a5d3d0d57367b4753cd5c865bc9b3a
commands.txt   bb5e02c477a9ba8a8da01be63ac646afb79e17a02ea7133ca2f999c2911cc42b
result.json    502c58f7c74926527f1dc872ee1c807796d0ebce48dfc8a0c82cf625de1563ab
pids.log       54603d328891ab6ee466289bb0d59416a0dc47d85fb47f27d29c6742023d110c
owned.png      b747db68c68a9aaa046bbeef13083c00b7f6e27f6a0c68b58738cb538b425b1d
checks.log     4d8786fcb258c0d6bb7bcbc6aaf9b04638b1e844efcd9b7cac9a3d8611296c5e
001-watch.png  95cec70e38217ad84edeeb7d63420738c52251939ad2bf9a65ee52a965fc3b62
080-watch.png  8d3ea08c8097389f059db13a7487d57417bcfb7354762c0a1406c096da97e303
115-watch.png  48f52082706a4004156604aef13d476b3f697b784e518a41d268113bc789f3c3
193-watch.png  c9dee8adc0949433ad44c82924ba94c3e39e56342d9d33c6078f38086c146fcf
196-after.png  288011c0d02340028f48fe11e630483516ca3e26c141227f534c8d809f5303d9
199-watch.png  c8176325c655b375a86967ac3e600657449292f17a073134ade8fef97c0dd68b
201-watch.png  f204e5d5389b2a51c793be4a1f3efb014828adcbca1cfe0ae40335dae304cdeb
203-watch.png  60cc0c9d673c89162c820418e3caa4798cc2f14b905e04d70a4ffb7c1fb566f8
204-watch.png  f88429904cbcf06e9ecacd828104f16c04fee4e6ec8621641f6e88ab476277a9
```

### Unproven

No repeat of the exact pipe start or plaza endpoint. For another
separately granted scout, align closer to the twin vents than 193
and verify height over the track against sidewalk-05 188–189.
No loss occurred to test emergency delivery live. One successful
startup does not establish a fix for the earlier losses.

### Slips

None.

### Questions

None.

## Clock-08 — Windows X9 lift, Dec 13 2026

Plan: one supervised 02 restore watch on independently relinked
`fl60-clock` (`7022ad87e` host, `ce93e4142` harness). Compare fresh
images to roof-07 193–195. Only from the matched vent roof facing
the Science Center, submit one `clean-hold Circle+LUp~28` before
+810, aiming for ack 5.5–6.5 s after a QPC rate reset. No queued
actions during it. Require neutral progress and clear queue before
separate `end` by +870. Preserve strict stop, no retry. Check clock
bounds, packets, builds, guest input and endpoints without scoring.

### Built

`D:\Projects\psxrs-fl60-save`, UTC−05. Clean `wave-fl60-clock-host`
at `7022ad87e`. All Python `py -B`, `PYTHONDONTWRITEBYTECODE=1`.

```powershell
cargo test --locked -p cli graphics_rate
cargo build --release -p cli --locked --target-dir target/source-pinned-host
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-clock -o FirstLight --machine
```

Test 34936→76792 21:29:20–50 CPU 26→5%, 1200 s bound; 14 passed.
Build 49308→59956 21:30:08–39 CPU 16→7%, 1800 s bound. 73516
verified original, replay, producers and roof-07 post-stage and
18 pins (207 PNGs). 65288→85496 copied `fl60-delivery` to absent
`fl60-clock`, 21:30:54–31:04. Identical inventories before relink:
9801 regular single-link files, no reparse points, 9554 cache entries.
Relink 83532→77028 21:31:11–16, 900 s bound. All exit 0.
78716 confirmed only host pair and `manifest.json` (`hashes.runner`)
changed, image unchanged/not linked. Clean switch to
`wave-fl60-clock-route` `ce93e4142`.

### Tests

`py -B -m unittest discover -s scripts` 81800→68208, 21:32:03–35,
CPU 3→0%, 1200 s bound, 268 passed, exit 0. 72968 verified both
external snapshots and the earlier seven evidence sets (7/10/7/10/
13/15/9 pins; 105/207/1/4/246/228/0 captures). 48792 verified
post-relink stage, 10 MHz QPC and bus 02. Active RDP #7 session 1
Default, no owner game or residual player, both 5090s OK/0.
02 95 MiB 0%, Chrome 32428/35696. System baseline 11887/11886.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-clock/FirstLight_data `
  --exe target/packages/fl60-clock/FirstLight.exe --bus 02 --seconds 900 --label city-clock-08 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

`build/play/20261213-213341-city-clock-08`, external
`D:\Projects\FL60-local\city-clock-08`. Supervisor 83084 thread
82428 → py 73708 → Python 50276 → player 34936 (PID reused) →
lift 46412. 990 s outer. Confirmed 02 +1.5. PrintWindow 73624 at
21:33:49.743, player HWND 13961886, 1252×676 purple streaks.
Title 001–003 Continue, frames 623→1190 before input.

Operator 62872/60760 verified the executable and held a live
process handle. Each append required an inspected recent image
after the last ack, exact command/ack agreement, no stop, fresh
running status with advancing presents, host and guest neutral.
Separate precise Unix wall read between performance-counter reads
in `wall.log`. `prior.jpg`/`aim.jpg` derived from actual roof-07
captures; 080 and 172 show the same courtyard, 181 angled up
just right of the fire escape. Target 193–195: twin pipes and
lit vent box left, coiled red cable at feet, skylight and round
vent right, yellow foliage and windows beyond the track.

### Verified

**Route blocked. Zero clean commands.** The eight-second approach
reached the roof edge at a fence beside the elevated track, not
the vent and red cable. No attempt to steer back, no retry. The
5.5–6.5 s target has no clean acknowledgement to measure.

In order, ordinary `press` arguments (each separately checked):

```text
Cross~0.18  RLeft~0.20  RUp~0.20  RLeft~0.24  RUp~0.16
LUp~12  Circle+L0.04/1~14  Circle+L0.45/1~5  Circle+LUp~10
RLeft~0.46  Circle+LUp~8
```

`ascent.jpg` compares roof-07 183–188/193 to 090–095/103 here.
090 matches the courtyard, looking above the windows beside the
fire escape. 092 passes the bins; 093 is already high on the wall;
094 clears the pipes. 095 and 103 show the fence and buildings
across the street. No vent-roof to Science Center curb displacement
demonstrated. Relative to each ascent ack, the roof-07 187 exchange
ended +6.920 s on the wall; 094 here ended +5.938 s at the roof.
Capture cadence differed; these are exchange times, not positions
at exact instants or proof of the cause.

#### Approach diagnostics only

38 ordered complete measured groups, 19 flip triggers, 19 submit;
reset spacing 10.0001225–10.0878205 s. One graphics, renderer and
measured line per pair; graphics counts match flip deltas. Group 1
has no predecessor; 2–38 structural, wall overlap and adjacent.
Raw Unix origin intersection [1797215622548080500,1797215622548080500]
ns. No wall correction. `Bridge` at 10 MHz: QPC origin
[361435091149598,361435091150002] ns. Implied Unix minus QPC
[1796854187456930498,1796854187456930902] ns lies within the
3975 independent wall samples' intersection
[1796854187456930200,1796854187456933200] ns. All 1254 control
exchanges validated and ordered.

Last ordinary ascent press +320.75 harness time, QPC exchange
[361754660580199,361754690995601] ns. Reply upper at rate
319.599846 s, 8.917505 s after reset 31. 19 active host statuses
+320.78 to +328.62, neutral +328.89; last active request through
neutral reply [361762567078199,361762842286301] ns. No group
strictly inside reply upper +2 s to last active lower −1 s.
32 starts before press; 33 ends after neutral. Shots 091–094
also interrupt this ordinary hold. No qualifying group anywhere.

| Group | Rate start → reset (s) | Measures through (s) | Flips | Draw packets | DISPATCH_DIRECT | Renderer draws |
|---|---|---:|---:|---:|---:|---:|
| 32 | 310.6823408 → 320.6835601 | 320.6836761 | 147 | 375574 | 60565 | 417878 |
| 33 | 320.6835601 → 330.7156562 | 330.7157768 | 79 | 280845 | 57292 | 328584 |

402 pad records; 11 active runs each followed by neutral. Last
`scePadReadState` sequence: nine logged 0x2000 left (128,0)
reads at 320667932–328074463 us, sample 320665982 us, right
centered and triggers zero. Neutral read 328670988 us, sample
328646701 us, still neutral 329145680. First active to neutral
read 8.003056 s. Sparse reads do not prove continuous delivery.
No guest IDs inferred from calls, presents, flips or CSV rows.

6616 CSV rows, longest interval 3059.035 ms, 2222 pipeline builds,
last at CSV +19180.851 ms, none around ascent. 5368 modules loaded,
4470 records given, zero missing. 1669 worker builds, zero at draw;
552 wave boot builds and one at dispatch (1797215641720 Unix ms,
0.3 ms). Producer close stale/uncertain, execution and queue unknown.
38 CPU samples 8–31%, mean 23.4%.

#### End and custody

11 acks, empty outstanding queue, 103 inspected, neutral both
sides, 6601→6604→6607 presents at final operator check +381.34.
Separate `end` last line. 104 PNGs. Strict first-miss and 4 s
guard did not trip. 1132 status replies including pre-frame startup;
largest observed gap between changed present counts 3.00 s.
Seven cleanup releases +381.92–382.09. Asked to end, quit, player
exit 0 checked +384.406, no timer, faults or cleanup errors.
Presentation detached before DestroyWindow. Report child 79372;
supervisor exit 0 at 21:40:20.844, awake restored on 82428.
Owned processes gone (later PID reuse checked). Both cards OK/0,
02 116 MiB 0%, no matching System/Application fault since launch.

74412 rechecked original, replay, producers, delivery and clock
inventories. Clock identical pre/post, including 73,827,082-byte
pipeline cache. Both external snapshots still verify. SHA-256:

```text
clock-inventory bbe676510a8602962af8da6a0bb2ed59c070af6167f88f3a2589f24ed40fabba
host-pair b1c73746d6f8e7fd0919afd8fb95855778f14321d7cb9c5b82ff6f6e2110e1a3
lift-image.exe f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
manifest.json 85663b899d18f052b3f624d71ec6b5d2761fc0daec7dc019e89ad59c49c3cadc
pipelines.bin 0f5936f0c225b85229d268994e4725df3ad819e9b3867bd947cffbdf5e474f43
player.out.txt c6cccdc114a745bf97c2b605ab62b182a7f1e22de375b30bad1e83208dd6bfa2
steps.jsonl f0c59d78759e888f9daf4d2dc0797d780d91954943ffa0ad10eb478c5bbd542d
frames.csv 899eec710c1e4585c75425dda73b64ef4ff75146a3e9f55f990ff4136dbd2ca7
commands.txt f0b7a9557c84f136ccd6872a13d277bac8fe9dea3d8a7795934b018cf969b950
result.json b9b84d27a2caeb0d5ab243af743c19fc9f631c250b3efe63bd7db212c067f498
run.json dc8f7566d3ed562e7642d6b0729b8c7fa02898ac3b61cd4349f4f18b7a62a4d7
pids.log 9cc063dd59c1fa6be80a8b22136ee4b288b40a19d1b78c8736f031b56b9a1856
owned.png d77c5a8979a4ae42524b29e6e20ce296cc7aa9275c6b79df0bb333627247e1a2
checks.log f834b2475e06774ab9d95645af6645b95d7432845108cc62f8e644dcca60ba72
wall.log fca9bc6219b94b3ed77ef13f52f44f144192583219c9bcba3fa47d3314d77d47
ascent.jpg d43203a82223e8577cf296a73995bf84dafecbc589ebd421b9f6c950ced1b7ec
078-watch.png e6e6eeeee9671755d113c13415a04a72a5f88f96eb8d19588dd8c39f7a286d82
090-before.png 2a147f8066998ef9409e3962c367c20799d61d3aa5ba3f03897006584bd361d4
094-watch.png d241ebfb82a84066e3ab7427bb07b3dc53f4ea55737413dc5d4e56f0cc0f7f04
095-watch.png b1d2778ad42a670ad09b598298daf68e7784e85ecb9c511f57753d5a17148f6c
103-watch.png 391551273e8cf27406a0d35bec835ec4731e5920880985730a8c8ab713000424
```

### Unproven

Live clean hold, target phase, interior workload and curb crossing.
No score. Grant spent.

### Slips

None.

### Questions

None.

## Court-09 — Windows X9 lift, Dec 13 2026

Plan on `wave-fl60-clock-route` `ae7a8f66`: repeat the supervised
clock-08 command with label `city-court-09` only (02, 900 s,
990 s outer). Match 090/183 high courtyard aim beside fire escape.
Replace the ordinary ascent there with `clean-hold Circle+LUp~28`
once before +810; aim ack reset +5.5–6.5 s. No continuation.
Separate `end` after completion and fresh ownership, neutral,
queue and progress checks by +870; end early on mismatch.
Check wall, QPC containment, packets, builds, pad and endpoints.
No motion assumption or score. Only this report changes.

### Built

Existing `fl60-clock` host and harness. No build or relink.
All Python `py -B`, `PYTHONDONTWRITEBYTECODE=1`. PID 63340
verified all 19 clock-08 file pins above, both external snapshots
`d035597d`, stage `bbe67651` (9801 single-link files, 9554 cache
entries), host pair `b1c73746`, pipelines `0f5936f0`. PID 83256
checked QPC 10 MHz and 02 (119 MiB, 0%, Chrome 32428/35696).
No owner game, both 5090s OK/0, active RDP #7 session 1 Default,
System baseline 11887/11886.

### Tests

Single live Windows lift verification, no code changes or unit gate.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-clock/FirstLight_data `
  --exe target/packages/fl60-clock/FirstLight.exe --bus 02 --seconds 900 --label city-court-09 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

`build/play/20261213-214655-city-court-09` and external
`D:\Projects\FL60-local\city-court-09`. UTC−05. Supervisor
71088 thread 73840 → 30548 → 85940 → 86512 → lift 64132.
Bus 02 confirmed +1.5. PrintWindow 77900 21:47:02.984 player
86512 HWND 11668062, 1252×676 Sony presents. Early window-use
events logged as dropped. Title 007→008 frames 2463→2771 before
Continue. Independent sampler 33476/72112 and operator 82100/87152
on verified PID with live handle. Each command required recent
visual, exact queue/ack match, fresh advancing running status,
neutral host and pad, live wall sampling and no stop.

### Verified

008 Continue, 015–029 four flashlight adjustments, 038 walk,
045 sprint, 053 green boat rack, 065 back down the lit dock.
First nine clock-08 presses in order, all with distinct sampled
active→neutral guest transitions. Dock `Circle+LUp~10` ack +235.02,
active/neutral reads 234937128/244914683 us. 072–074 aerial
transition off the dock. No operator input during that transition.

083 courtyard landing, 085 high view, `RLeft~0.46`, then 090–091
match clock-08 090 and roof-07 183: green fire escape upper left,
reticle just to its right on dark wall above lit windows, moon
above, tree right. No eight-second ascent. From status +336.05
(7186→7188→7191), operator sampled reset 33 +4.398 s, allowing
for watch poll, both progress checks and pre-shot. One
`clean-hold Circle+LUp~28`, ack +337.86, exact reply
`pressed Circle+left stick y 0`. QPC exchange in ns
[362565984283699,362566014813301].

#### Clock and containment

**Groups 35 and 36 strictly inside.** 37 complete ordered begin/end
pairs, each with one graphics, renderer and measured line; flip
deltas match graphics counts. First has no predecessor; 2–37 all
structural, wall-overlapping and adjacent. `play_group_join.Bridge`
accepted all footers without corrections and 1178 ordered control
exchanges. Raw Unix origin intersection 1797216416724371800 ns
(single point). QPC origin [362229267440898,362229267441402] ns,
width 504 ns. Implied Unix minus QPC
[1796854187456930398,1796854187456930902] ns inside independent
precise wall intersection [1796854187456930200,1796854187456933300]
ns. 81 + 3587 external observations (startup gap below); 303
during press through neutral, max successive gap there 95.107 ms.

Reset 33 at rate 330731065500 ns. Reply sample 362566014813200
QPC ns ±101 ns, or **+6.016306197 to +6.016306903 s** from
reset. Pre-shot 093 [362564783696999,362565678611301] QPC ns.
Neutral progress before pre-shot 7193→7196, after 7203→7206.
Only 105 status controls between press and 094: 103 active
Circle, left (128,0), right centered, triggers zero, +337.89 to
+365.84 (7206→7396 presents); then neutral +366.12 at 7398,
still neutral +366.41 at 7401. Maximum successive request gap
in that sequence 370.863 ms. Release bracket from last active
request lower through first neutral reply upper
[362593975180999,362594269866201] ns, width 294.685202 ms.
Observed duration bounds vs press exchange 27.960368–28.285583 s
(rounded). Post-shot 094 [362594551295199,362595486469501] ns,
`complete` +367.34. No capture, queue addition or other control
during the hold.

Strict QPC limits (ack upper +2 s, release lower −1 s):
**(362568014813301,362592975180999)** ns. Tested full envelopes
`since_ns + origin_low` through `measures_after_ns + origin_high`.
35 starts 2.035100197 s inside; 36 finishes 2.856458797 s
inside. 34 begins too early and 37 finishes too late.

| ID/trigger | Since → reset (rate ns) | Measures through | Counted flips | Draw packets | DISPATCH_DIRECT | Renderer draws |
|---|---|---:|---:|---:|---:|---:|
| 34 flip | 330731065500 → 340782472600 | 340782628300 | 82 | 192119 | 56006 | 251661 |
| 35 flip | 340782472600 → 350806407100 | 350806568900 | 60 | 224797 | 48763 | 261417 |
| 36 submit | 350806407100 → 360851118000 | 360851280800 | 68 | 224647 | 42117 | 265109 |
| 37 flip | 360851118000 → 370873043000 | 370873189900 | 89 | 137440 | 54588 | 192494 |

Interior pair 7238→7298→7366, 128 counted flips, measured
449444 draw packets and 90880 direct dispatches. Renderer draws
526526 separately. No mapping to guest IDs.

#### Pad and endpoint

393 logged pad observations; 11 active runs separated by neutral.
Before clean press, neutral `read_us=337046509`. 29 connected
`scePadReadState` observations, 0x2000, left 128,0 right 128,128
triggers 0,0, same `sample_us=337784589`, reads 337872429 through
365053741 us (Unix ms 1797216753559–1797216780740, largest gap
1088 ms). Neutral `sample_us=365759406`, read 365812923 us
(1797216781499 ms), again 366027166. First active to first
neutral read 27.940494 s. These are sampled guest observations,
not an exact press duration. Even the last active logged Unix ms
precedes neutral but is over 3.16 s beyond 36's measures end.

093 confirms courtyard. 094 shows neon against brick looking up,
095 ordinary watch +373.59 shows character on a narrow ledge
along the brick wall, lit building opposite. `endpoints.jpg` in
external folder combines 093–095, last brightened for inspection.
Evidence supports a changed position, not the path or amount
of time moving. No continuation input.

#### Builds and close

CSV epoch 1797216416722 ms, 7474 rows, 2225 pipeline builds,
longest interval 2379.126 ms. **Three late builds**, one each at
CSV ends 349953.094, 355149.295, 355549.910 ms (pipelines_ms
46.807, 4.614, 74.575). By elapsed time one in 35 and two in
36; same split on ordinal slices (7238,7298] and (7298,7366].
CSV epoch and rate origin differ; do not equate individual row
boundaries to resets. No interval >500 ms in those slices.
5368 modules read; 4691 given, 9 missing, 14 kept. 1669 pipelines
read at boot, 1672 worker builds, zero at draw or waiting.
552 wave boot builds, only dispatch creation Unix ms 1797216435197
(0.4 ms, before route). Producer close execution and queue unknown.

Separate `end` last, check +372.56 after 094 with PID live,
all 11 acks accounted, queue clear, host and guest neutral,
7455→7457→7460. 95 PNGs; 1065 status replies, largest observed
gap between changed present counts 2.46 s, no first-miss or 4 s
trip. Seven cleanup releases +373.89–374.06. Asked to end, quit,
lift exit 0 checked +376.375, no timer, cleanup errors or faults.
Presentation detached before DestroyWindow. CPU 37 samples
11–32%, mean 23.6%. Report children 75340/87932. Supervisor
exit 0 21:53:23.976, awake restored thread 73840. Owned processes
gone, later PID reuse checked. Both 5090s OK/0, 02 121 MiB 0%,
no matching System/Application fault since launch.

88900 verified snapshots and delivery unchanged. Clock host pair,
image and manifest unchanged. **Cache advanced**: 14 new files,
only existing change pipelines.bin 73827082→73860955 bytes.
Post-run SHA-256, 9815 files / 9568 cache:

```text
clock-inventory 1ace0d40edcacc2b5ffff84239417c321e03930f4cdf44935656f18a87150307
clock-cache a3679c48c4412ac8941743875391ea0466fe08edeec6d0cdde8de0d0686c39d4
pipelines.bin 3b6e99072518649df45ed9d505274b92b7bc92655dbb01cd35c807906f0ce1c1
player.out.txt 4586f78435aafbcc17b923cf3de5c65acc1f14972d6d03eb3cef0e3179e85240
steps.jsonl 7037176e7a1976226644a326afa6823ad2cd79d574624836bc812b3fdbcdc6af
frames.csv 650247705a495c7b54db3142ee02ddd8e32821eb0ca3e7eadc64f317bc656b05
commands.txt a7e75c1e079255baa24fd9a03b6ee9b57c8a704cce790cef30679d94eef003b1
result.json fe2a50fefafa57a0f0145e90d34646621edd725792466afaf091540067b5f02b
run.json 552703c3c72bf5a4c4f1868f96349c06d1c6415e7e9b5356494f588bdaef5002
pids.log efe921e73b6b22300dcb8456e52535cb1da00a66f6db3c673d93fefa856a341c
owned.png 013574b9d1501d12d947b24ea2f5f3dd90a21fb2a2a4e9e744d2b5ac8b6de28f
checks.log 1893ea9074ab03b2ceb470b57c6495c2f5f20f714807500b02d9bb1743796faa
wall.log 43b88d38aedcae1152d5ce7dce7ab82f2a409de0d9025cae0e2c69ddbdc170e0
wall2.log 552a74560e53ef737190239adaeb547162e0112be260d104d976acb9e9a938f7
choices.log 1450e59e659fc47dc6047a2e88e1d62920d1a514d72c541ba30967e3dd4c7945
083-watch.png 021d9b1121ddf34c9a20be7799b2634a7ab2d131785502598646add21981cbc5
085-watch.png 81c73c8375a564f82f54ea1a6a5a0b89b6b5cf94624474b7741468c71a066782
091-watch.png 5a5cb84aea78fe3b9b2d94b000e97e0c593f9fd55695d211c45d66a5c260b675
093-clean_before.png bcf6ab395737dd8552a33fe70974cc2a7ef29ae018c910cffb118f296bfb2a71
094-clean_after.png 73d6e8f64903584b30a43d2e56c358285a385bb7b4c9d7f8de832e42f2c10633
095-watch.png 2aa1bd51d1fe00d20de022d115e3ddcdf1ab76bafb55c189eb601bf9af75e5c4
```

### Unproven

Continuous movement or pad state between observations, distance,
guest flip identity and workload equivalence. No score. Grant spent.
Any future comparison must account for the changed cache.

### Slips

External observer 86288/83092 exited 1 (`StopIteration` reading
steps before the started record). 26.221 s gap from `wall.log`
to `wall2.log` at startup. Independent sampling resumed before
any input; no gap of that kind during hold. Harness wall anchors,
strict supervision and PID logging continued. One launch only.

### Questions

None.

## City-cost-10 — Windows X9 lift, Dec 13 2026

Plan on `wave-fl60-dispatch-route` from `d42f711f`, ledger `7993442b`.
Only this document changes. Build clean `9f2571a6`, verify court-09
pins, make independent absent `fl60-cost` copy, relink there and
check only host pair and manifest differ. Return here for harness
tests. Serial 1800/900/1200 s gates. Preserve every stage.

Only after all gates and health, desktop, owner, snapshot and probe
checks: one strict supervised bus 02 `city-cost-10` (900/990 s).
Track PIDs, load, scoped awake, wall from startup, early PrintWindow,
status and four-second presentation guard. Repeat court-09 visually;
only at 093 match issue one clean hold before +810, target ack
reset +5.5–6.5 s; separate safe end by +870. No retry or save input.
Check every complete group, DONE census and exclusive cost equations,
renderer and settle separately; require QPC containment for interior
claims. Verify exit, health and pins. No speed or continuous travel claim.

### Built

**Dock divergence. No courtyard, no clean hold, no interior groups.**
One Windows X9 lift launch. The first nine commands matched court-09;
after the ninth, the character was still beside the covered boat.
Withheld the camera turn and hold. Explicit early end, player and
harness exit 0. Grant spent. The census and cost accounting reconcile
in all 24 complete groups, but they describe a mixture of startup,
title, tutorial and dock work, not a repeat of court-09 groups 35/36.

Plan `7439aca9` on `d42f711f`. No code changes. Worktree
`D:\Projects\psxrs-fl60-save`, Dec 13 2026 UTC−05. Clean switch to
`wave-fl60-dispatch-cost` at `9f2571a6` for build through relink.
All Python `py -B`, `PYTHONDONTWRITEBYTECODE=1`.

```powershell
cargo build --release -p cli --locked --target-dir target/source-pinned-host
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-cost -o FirstLight --machine
```

* Build 79528→88360 22:29:54–22:30:26, CPU 7→4%, 1800 s, exit 0.
  87632/83532/85876 verified all court-09 post pins above, including
  18 evidence files, 9815-file clock inventory, 9568 cache entries
  and pipelines.bin. Inventory SHA-256 over default Python JSON of
  sorted (stage-relative POSIX path, lowercase SHA-256) pairs; cache
  uses those same paths. Pipeline size on disk 73,861,011 bytes;
  court-09's size prose differs by 56 bytes but its full hash matches.
* 79312→85596 22:31:18–24 copied `fl60-clock` into absent `fl60-cost`
  and verified equal per-file sizes and digests, regular single-link
  independent files, no reparse points. Relink 87960→86688
  22:31:31–36, CPU 0→5%, 900 s, exit 0, `@result ok`, lift image
  unchanged/not linked. 90144 checked **only** `FirstLight.exe`,
  `FirstLight_data/psxrs-lift-run.exe` and manifest `hashes.runner`
  changed. Clean return to `wave-fl60-dispatch-route` at plan.

```text
release and host pair 3735320b4ec05ddac71863f27e7662de51021c14f6ebdfa63d288d3886a85c6a
manifest 2d32269d781479f2efd4e17f708a2a63416d6d9d19e734900bfa2b4c622bca7f
lift-image f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
cost-pre c72a7463779709b49969275d4c77665745de433727218e5fa7e826f4987c2f22
```

### Tests

`py -B -m unittest discover -s scripts` 90720→13604 22:32:04–37,
CPU 12→3%, 1200 s, **268 passed**, exit 0. Existing harness suite
including snapshot isolation, first-miss and presentation guard,
clock bridge and clean-hold rejection. No new code or pre-change
test failure. One diagnostic run under `7993442b`:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-cost/FirstLight_data `
  --exe target/packages/fl60-cost/FirstLight.exe --bus 02 --seconds 900 --label city-cost-10 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --env PSXRS_DIAG_DISPATCH_COST=1 --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

35908/63560/90556 checked Default input desktop, 10 MHz QPC, host
probe strings including v1, both snapshots (`incoming-d035597d`
and `windows-restore-01/game`), both complete stages, scenario,
02 ownership and no player. RDP #7 session 1 active, both 5090s
OK/0, System baseline 11887/11886. No owner game. Two immediate
02 checks at launch: Chrome 32428/35696 only, 124 MiB, 0%.
Harness verified a fresh isolated restore; normal measured progress
1 and all four probes in `run.json`. No save action.

### Verified

`build/play/20261213-223536-city-cost-10`, supporting logs under
`target/city-cost-10`. Outer 87928 (990 s) → 91128 → 71056
(wall sampler, operator and PID tracking in-process) → 91056 →
71972 → player 89316 → lift 68208. Report Python observed 79228.
Start 22:35:36.262, bus 02 confirmed by log and nvidia-smi +1.5.
Scoped awake thread 62768. PID-verified PrintWindow +7.152 from
supervisor start, HWND 29427444, 1252×676, Sony presents. Early
window-use events dropped. Operator waited for the started record,
checked ancestry, executable and live process handle, inspected
captures, required exact prior queue and replies, neutral pad and
host, three advancing running statuses, live wall sampler, no stop.

#### Route and boundary

Ack times are harness seconds. Guest columns are first sampled
active and following neutral `read_us`, not exact edges. 262 pad
observations, connected, nine distinct active runs.

| Inspected before | Timed press | Ack | Active → neutral |
|---|---|---:|---|
| 003 Continue | Cross~0.18 | 40.98 | 40943361→41128728 |
| 010 Georgetown flashlight | RLeft~0.20 | 58.02 | 57965154→58177568 |
| 014 light high left | RUp~0.20 | 66.53 | 66490372→66688669 |
| 019 left | RLeft~0.24 | 75.14 | 75080505→75314646 |
| 024 high | RUp~0.16 | 85.66 | 85638119→85776634 |
| 033 move prompt | LUp~12 | 109.31 | 109303854→121397423 |
| 042 sprint prompt | Circle+L0.04/1~14 | 137.83 | 137824480→151775942 |
| 050 green rack | Circle+L0.45/1~5 | 164.14 | 164143047→169141539 |
| 062 lit dock after reset | Circle+LUp~10 | 213.02 | 212971627→223042102 |

047–048 past shed; 053–057 rack and healing warning, 058 fade,
059–062 back at dock. `comparison.jpg` pairs prior 065–068/070/073
with current 063–066/068/073. **Pre-press state not identical:**
current 064 and automatic 065 already show intense light, 065 the
healing warning, whereas prior 067 had an officer ahead and red
edges. Current 068–069 still on dock, 070–073 standing beside the
boat, no aerial transition. 074 last watch. No recovery input.

Ninth QPC exchange [365362693709899,365362724546601] ns. Ten
active guest observations (0x2000, left 128,0, right centered,
triggers zero, sample_us 212955724), last read 222066096.
Ordinary captures 066–069 inside this press. Group 22 envelope
[365361085778798,365371127559902] ns starts **before** the press.
No clean command or clean status event, no eligible comparison.

CSV epoch 1797219338290 ms, 5172 rows including first empty interval,
2235 builds. Longest interval 2196.315 ms at startup. In the
nominal 10 s after the ninth QPC reply mapped to Unix time, **74
interval ends vs court-09's 92**; max 2130.082 vs 238.393 ms.
Current row ending 218374.771 ms: 10 builds, pipelines_ms 4.144;
prior window zero builds. Distinct wave log: ten dispatch creations
at Unix ms 1797219554639–1797219556565, durations summing 1937.2 ms.
Don't add those to CSV or command times. Group 22 prepare 2039.9835
ms, **1948.2267 ms in Lane overflow**, so the individual program
attribution is lost there. Time overlap is a lead, not cause.
No equivalence of CSV ends, guest IDs, resets or input duration.

#### Clock and accounting checks

91108/67212: `play_group_join.Bridge` accepted 24 sequential footers
without corrections. 2–24 structural, wall-overlapping and adjacent.
757 ordered control exchanges. Unix origin 1797219338295605500 ns;
QPC origin [365150838674598,365150838675102] ns. Implied Unix−QPC
[1796854187456930398,1796854187456930902] within independent precise
wall intersection [1796854187456930300,1796854187456932300] ns.
3330 samples from before launch through exit, max gap 103.531 ms.

90584 checked **every** complete begin/end pair, ids 1–24, one
graphics/renderer/measured times/timers/v1 header/total per group,
six ordered opcodes, 1205 detail rows. Flip deltas equal graphics
counts. `sample=all`, no missing group, outside-OPEN swaps all zero.
Per group, measured submits match v1; attempts = ok including skips
+ errors. Three legacy draw attempts reproduce timed draw count;
direct attempts reproduce legacy dispatch count and path returns.
Zero skips bounded by ok, indirect only. Every row and total:
own = eleven exclusive parts + residual, invalid 0. All fields
sum from distinct path/program rows to total, including overflow;
≤64 named pairs per group, spill packets match header. Own ns
equals header exactly. Settle count matches timer, nested count
and ns within settle totals. Dispatch and settle within 0.05 ms
of printed timers; timer sum and submit decomposition within
0.05 ms per rounded term. 81280 checked group 22 and take offsets.

All complete groups only; tail after #24 excluded. D = timed three,
I = DRAW_INDIRECT, X = DRAW_INDEX_INDIRECT, Z = skipped subset,
Δ = renderer draws − (D+I+X−Z), N = direct dispatches, O = overflow
packets. No errors. Times ms rounded; settle separate.

|ID|Flips|DONE|D|I|X|Z|Renderer|Δ|N|O|Own|Settle|Residual|
|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|
|1|318|637|641|0|0|0|642|1|0|0|0|0|0|
|2|257|513|37508|176|0|1|37066|-617|8125|0|3107.284|42.792|3.397|
|3|515|1030|199634|1025|0|4|197050|-3605|46144|0|3489.671|0|17.960|
|4|587|1174|226598|1161|0|1|223670|-4088|52244|0|3253.631|0.017|20.094|
|5|245|504|257696|203|1340|3|258337|-899|32855|0|2892.879|113.684|13.057|
|6|330|688|464626|329|2614|0|464405|-3164|61396|0|3734.221|0.032|24.793|
|7|296|627|490940|293|2645|1|491509|-2368|54001|0|3484.991|0.051|23.797|
|8|277|583|544414|262|2609|2|545067|-2216|46341|0|3012.975|0.030|22.886|
|9|280|598|542375|277|2685|1|543096|-2240|45114|0|3078.035|0.055|22.685|
|10|203|438|559253|203|2583|1|560414|-1624|43582|0|2853.213|0.065|20.427|
|11|178|393|566796|178|2546|0|568110|-1410|43513|0|2613.109|0.086|19.936|
|12|170|374|557045|170|2501|0|558526|-1190|38711|0|2324.198|0.104|18.845|
|13|165|375|568845|163|2699|1|570519|-1187|40711|0|2409.131|0.122|18.435|
|14|137|437|486661|137|4628|0|490407|-1019|39404|1716|2980.837|539.072|16.792|
|15|79|650|313583|79|11668|0|324845|-485|42443|5926|3051.373|1572.968|17.267|
|16|103|746|389282|103|18112|0|406879|-618|48809|1269|2667.606|735.295|21.869|
|17|98|958|373528|101|21672|3|394624|-674|49587|5297|2793.712|1075.754|22.360|
|18|103|924|362536|189|21676|94|383649|-658|50361|11183|2478.502|1145.375|21.834|
|19|171|731|457529|125|8458|0|465107|-1005|48868|2678|2434.686|284.857|18.575|
|20|162|851|404436|191|11807|83|416010|-341|51974|6338|2334.747|637.096|18.290|
|21|151|815|528975|167|11967|16|539369|-1724|57059|10449|2835.124|429.428|21.588|
|22|83|712|304153|166|10999|83|314628|-607|43445|3381|3916.849|1673.647|15.784|
|23|92|843|348040|184|15875|92|363455|-552|47086|10719|2321.008|1444.631|19.567|
|24|101|846|381268|143|18799|42|399560|-608|51953|2976|2653.429|866.480|21.876|

5101 counted flips; 16447 DONE submits. Graphics submits coincidentally
sum to 16447 but differ in ten groups (graphics−DONE −5 to +4).
DRAW_INDEX_2 8970657, DRAW_INDEX_OFFSET_2 0, DRAW_INDEX_AUTO 395705:
D 9366362. I 6025 incl. 428 zero skips, X 177883 incl. 0 skips.
9549842 successful non-skip packets vs 9516944 independent renderer
draws. **R−D +150582 becomes Δ −32898**, not equality. Different
take boundaries and packet vs recording semantics; do not backfill
court-09 or assign this difference to one cause.

#### Exclusive command-thread elapsed time

Summed displayed submitting 218276.7 ms: timers 120307.9, phases
96913.8, tracking 953.0, untimed 101.9 (rounding). Direct 1043726
ok, zero errors, short bodies or zero dimensions. Lane 1035427
(66408.6306 ms), Wave 8299 (312.5800 ms); no unknown/missing,
Checked or NoStores. 437 Again, 1044379 lane records, 562050 direct
and 8267812 copied-or-kept binding placements, not bytes or copies.

| Exclusive part | ns |
|---|---:|
| resolve | 23774932300 |
| before | 19284285200 |
| record | 10810114400 |
| prepare | 5711017900 |
| setup | 3044988100 |
| images | 2099961900 |
| program | 1177168300 |
| device | 198846800 |
| send | 124947500 |
| flight_lock | 52833600 |
| checked_run | 0 |
| residual | 442114600 |
| **own** | **66721210600** |

Residual 0.663%. **Separate** 4426 wave settles 10561642800 ns,
of which 1993 / 66278600 ns nested in direct packets, already out
of own. Never add nested context twice. Overflow in groups 14–24:
Lane 60143 / 7541352900 ns, Wave 1789 / 31366400 ns. Combined
61932 packets (5.93%), 7572719300 ns (11.35% of own). Costs retained,
hashes lost. Named Lane observations across takes, not full rankings:

* `00000000a2fcc356` 4302 returns, 16978.2789 ms own, 13870.2893
  before. `00000000a8b68717` 4302, 4477.0526 own, 3603.1998 before.
  `live_reads::before_dispatch` checks unsent reads and can send and
  wait for recorder submission. This is not isolated blocking time.
* `00000000cfe61c5c` 3947, 7700.6641 own, 7519.3859 resolve.
  `000000005b1e2375` 396201, 9260.0875 own, 4214.5250 resolve and
  3327.0794 record. Resolve includes descriptor, guest memory and
  range work; record includes copy commands, not their GPU execution.

#### Close and preservation

Last append separate `end` at status +247.98, live handle, nine
acks, clear queue, neutral host and guest, 5161→5163→5166.
74 capture PNGs, 667 statuses; max changed-present reply gap
3.8971479 s (4891→4908, +217.55 to +221.45). No first-miss or
four-second trip. Seven cleanup releases +248.25–248.42. Asked to
end, quit, exit 0 checked +250.640, steps 2/2, no deadline, cleanup
error or fault. Presentation detached before DestroyWindow.
Producer close execution and queue unknown. CPU 25 samples 11–30%,
mean 24.56%. Supervisor exit 0 22:39:55.954, awake restored same
thread. 81460 confirmed owned exit; both 5090s OK/0, bus 02
118 MiB 0%, same Chrome only; no matching System/Application events
since launch. PID log is a sampled parent census: exclude 77636
`vctip` started 22:17:51, before launch (reused parent PID 79184).
Three other matching numbers started after exit. No PID kills.

89900/87876: both private snapshots, staged marker and save bytes
unchanged. `fl60-clock` **identical** (all 9815 files). Cost noncache
unchanged. 5377 modules read, 3645 given, 0 not found, 20 kept;
1672 pipelines read and built on workers, none at draw or waiting;
552 wave boot builds, 11 at dispatch including early 0.4 ms.
20 new module bins, no removals, only existing change pipelines.bin
73861011→74246777 bytes. Cost post 9835 files, 9588 cache. SHA-256:

```text
cost-post 04ac79deb47319ee0099418727023af1d9a4c3b4ac27d7382f5edf61b6744dea
cost-cache 446ccf0cd9748b68f5fb21d1c5837db02196085a3f6d03946cdf5bcc63e7ddab
pipelines.bin 4357c33870236563570d5c77e6dc736721570428a2d4405006b54be00bdead97
player.out.txt f7962e02d62bc7119e6d6130dfeffb569b9fa2f7345eb9573a5a5445d84be714
steps.jsonl d93a61101e6751f6a01e74b3e2f446fe6407b45dbd028059278f31d21ed41b50
frames.csv 0edfbca5188f5da4649891af9997f7f66dcba75d2cab4a820b092a7f443ee8a5
commands.txt f622ce1afb546b38ff69db8f194564fe522ff795a3bb4bff7ff588b8b3e9662c
result.json 1b6474bb7dc6a7a407b50da6426130c33e62e8e44121df3837b5cf4245b080a3
run.json 6411798e3965ef50c84558f0558a3c509b9dcf9912e73488e734e6e73aadbab6
pids.log c0703a858b5223bb1fbad0e1965f907c2b304ebe06a859a4847604ec704455a9
owned.png d2571ce99488ed3857561a2fd8873b72c408bb4ca467a083e4dd6e4a4a741781
wall.log 0bb39f92304cbff3e7886374e941409389686f6c1a141e55be4a7a87ca873c9d
checks.log cf1f17d011c550193bede5a07d00664cea993b6b0ba6013ff7d5bd41c1926425
comparison.jpg 1bd2596783fd59c915d801efc6d89d3733acc734b31c7d5b05dc02f2858e8fd4
validated.json e276e7ce9c132f1d4635baf1f1a4c2a37d4364f90381673f6b7bb1fd1c07c2cc
003-watch.png f4de2e289b13bb72c4f3d80a77bd4df6ee8eca3c8cff1ac789614961d1f88523
050-watch.png 16cc796432470850e512ea6aeb24d208a9b07a0c03dcbf209f2b9c72d28bdfd3
062-watch.png 0f1a0e34b23f91a5f3f6f8933e70d408b9bc6bc9efaf6a7f1f30f9cd08a62c2b
064-watch.png 4d0399f431b3ba9f5937780f1d086cc78b95ce8e2479ce85e6fc566317228622
065-before.png f4060b78c79adf85114ea93aa3d35ec04353904930876dd7184682d29ebee20f
070-watch.png f2d915d0b2b20a1418aac4b44cc1c5d59b0bcb670d48dd6bade24f2bd6154276
073-watch.png 8315c493c6f67ee00359f11932d9ba0c582aeeca1f41cda373988237bb125d9f
074-watch.png 134f0dd7fb4d803097e5d77078db729fea9d2381e980eccb314ce69ddd68e6a7
```

### Unproven

No courtyard containment, continuous movement, guest flip identity,
speed, counter equivalence, overhead or recoverable fraction. Next
offline: trace the renderer eligibility boundary and separate unsent
checks from recorder submission in the two high-before programs.
Any new route requires a new grant and explicit choice of cache;
the cost stage advanced. No retry.

### Slips

The sampled PID log included one unrelated older process through
parent PID reuse, identified and excluded above. No action on it.
No code edits. Diagnostic evidence kept under the worktree's ignored
target and build trees per the worktree-only brief.

### Questions

None.

## City-resolve-11 — Windows X9 lift, Dec 13 2026

Plan `bc8ae04a`, route from `2e14ab3a`. Only this document changes.
Build clean `560c9116`, verify post-cost-10 pins and independent
copy to absent fl60-resolve, relink there, check only host pair and
manifest change. Return to route plus plan for scripts and play.
Serial bounds 1800/900/1200 s. One supervised 02 restore with all
four probes, 900/990 s, guarded as court-09 including independent
wall, PID, health, awake, PrintWindow and strict status guards.
Match early timing and visuals. Apply `4176e0f2` sustained rack veto
and fresh pre-nine cue before appending. End early on mismatch.
Only at matched 093 one clean hold before +810 targeting reset
+5.5–6.5 s; separate safe end by +870. No retry or save input.
Preserve stages and evidence. Check every complete DONE group, all
three levels, shell vs renderer and early vs later named costs.
No score or continuous-motion inference.

### Built

**Blocked before input.** The one `city-resolve-11` launch failed
during startup on `sceKernelPread` (Windows error 21, device not
ready). Strict supervision sent quit. Player exit 0, harness exit 1,
0/2 steps. Grant spent. One complete startup group, **no direct
dispatches** in it. No route sample or retry.

Windows X9 lift, Dec 13 2026 UTC−05, `D:\Projects\psxrs-fl60-save`.
Plan `b097a20a` on `2e14ab3a`, clean switch to `wave-fl60-resolve-cost`
`560c9116` for build and relink, clean return to
`wave-fl60-resolve-route` at plan for harness and run. No code changes.
`PYTHONDONTWRITEBYTECODE=1`, Python via `py -B`. Serial gates:

```powershell
cargo build --release -p cli --locked --target-dir target/source-pinned-host
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-resolve -o FirstLight --machine
```

* Build 85016→51332 23:12:33–13:04, CPU 0→4%, 1800 s, exit 0.
* 90532→86748 23:13:25–33 verified all 20 cost-10 evidence pins
  above and post-cost-10 `fl60-cost` inventory, cache and pipeline
  against the full SHA-256s above (`04ac79de`, `446ccf0c`, `4357c338`).
  Copied to absent `fl60-resolve`. Compared all 9835 sizes and hashes,
  including 9588 cache files; independent single links, no reparse
  points. Inventory convention as in city-cost-10.
* Relink 83432→89876 23:13:43–48, CPU 1→4%, 900 s, exit 0,
  `@result ok`. 49236 verified only `FirstLight.exe`, staged
  `psxrs-lift-run.exe` and manifest `hashes.runner` changed; both
  hosts match the release. Lift image unchanged. SHA-256:

```text
release and host pair 448086cbc68b47b398ec0ed7b8d3b4857a30942db4701b6d94a14d9ae206e761
manifest 5997568d209dcc1ce144ab88a81dc496ad1bbbb87e48c4d055f3c291f9405685
lift-image f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
resolve-pre 881e6117668ffde78d6c4e9fc50f838da09d1b0057023b5598dbbf0cd126953a
```

### Tests

`py -B -m unittest discover -s scripts` 82088→63800 23:14:13–45,
CPU 4→2%, 1200 s, **268 passed**, exit 0. Existing snapshot,
supervision, clock, clean hold and cleanup tests; no new tests or
pre-change failure. Sole live allocation `bc8ae04a`:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-resolve/FirstLight_data `
  --exe target/packages/fl60-resolve/FirstLight.exe --bus 02 --seconds 900 --label city-resolve-11 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --env PSXRS_DIAG_DISPATCH_COST=1 --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

### Verified

Run `build/play/20261213-231643-city-resolve-11`; supporting logs,
reference sheet, inventories and owned capture `target/city-resolve-11`.
85988 (precheck, exited before PID reuse), 78680, 85696 and 81220:
both snapshots verified, three complete inventories checked, all
four switches and output prefixes present, QPC 10 MHz. Active RDP
#7 session 1 Default desktop, both 5090s OK/0, System 11889/11888.
No player or owner game. Two further immediate bus 02 looks:
Chrome 32428/35696 only, 141 MiB, 0%. `run.json` records isolated
verified copy, lift, normal progress, four probes and bus 02.

Outer 72448 (990 s) → 71056 → 88480 (awake thread 66484, wall and
PID tracking) → 86124 → 90216 → player 85988 → lift 88652.
Report child 76836. Outer 23:16:43.097–23:17:05.959, exit 1.
Both started records identify the same player, checked by path,
ancestry and live handle. Bus confirmed by log and nvidia-smi +1.44.
Inspected PID-owned PrintWindow +7.110 supervisor seconds, HWND
11798420, 1252×676, Sony presents. CPU 6% and 15% at +0.16/+10.42.
All 16 pad records connected and neutral. **No operator command**,
not even `end`: stopped during initial wait before watch. No save
input, rack, ninth cue, courtyard, hold or subsequent append.

#### First failure and storage evidence

`player.out.txt:246`: libkernel `+r3rMFwItV4`, thread 3, caller
`0x14831d2d6`, `sceKernelPread file: The device is not ready. (os error 21)`.
`game/lift-run.log:3` and `game/run.log:95` corroborate the same
stop. `crates/os/src/startup_file_io.rs` maps `source.read_at`
failure to this `file` error. The failing descriptor, path and
offset are not printed. Earlier thread 3 closed file 7, then at
lift 17681 ms opened `/app0/art/cache/world_title.xpps` with result
`0x80020002` (not found; cost-10 got 7). That failed open did
**not** supply a descriptor for the subsequent failing read.

Read-only checks 89612/77776/70732/78084/77712. This manifest
names **E:** for both base and patch. Windows Partition/Diagnostic
event 1006 records 500–503 at 23:17:01.786–787, roughly +17.8 s
from spawn, report **zero capacity and zero partitions** on disks
5–8 sharing a USB parent. Records 504–507 at 23:17:11.261–320,
after exit, show capacity and two partitions each again. Disk 5
returned with 4000787030016 bytes. Postcheck E: disk 5 partition 2,
online; NTFS 98 record 11892 E: healthy 23:17:12.861. Disk 6
(postcheck K:) duplicate identifier warning 11890 and 14 ClassPnP
507 non-ReadWrite failures were also **after** exit. Both E: roots,
eboots and `art/cache/world_title.xpps` visible afterward (base
24005328, patch 24021504 bytes). Strong evidence of a coincident
storage interruption; exact failed file and physical cause unknown.
Saved event XML locally for 23:16:40–23:17:20.

Front stopped +20.33, control quit +20.38, harness +20.44
`safety stop: lift import failed; quit: quitting`. Presentation
detached before DestroyWindow; player exit checked +21.625.
No timer fire, forced attempt or deadline error. `result.json`
correctly failed, cleanup lists the supervision fault, report
complete. Awake restored on thread 66484. PID 42336 found all
sampled owned PIDs gone; both 5090s OK/0, bus 02 141 MiB 0%,
same Chrome only. No GPU reset evidence.

#### Complete group only

68648/82660: `play_group_join.Bridge` accepted footer 1 and 73
ordered status exchanges. Largest changed-present reply gap
2.9904474 s (414→419), last accepted 446. No missed status or
four-second trip. 291 precise wall observations from before launch
through exit, max successive gap 93.9855 ms. QPC origin
[367617656474198,367617656474802] ns; Unix origin
[1797221805113405100,1797221805113405200] ns. Implied Unix−QPC
[1796854187456930298,1796854187456931002] inside independent
[1796854187456930200,1796854187456933300] ns. No adjacent pair.

Group 1 submit trigger through 10028150500 rate ns, 319 flips,
319 renderer presents. 639 DONE submits vs 641 graphics submits.
8259.6 ms submitting vs timers 7847.6 + phases 409.5 + tracking
0.7 + untimed 1.7 ms; individual timer sum 7847.7 ms, consistent
within printed precision. `sample=all`, no missing submit data.
Six opcodes: only DRAW_INDEX_AUTO nonzero, 643 OK = legacy draws.
Zero skips, errors and outside swaps. DONE shell entered 643 =
accepted 643 = successful handoffs 643; local, both scissor exits,
no target, all errors and outside swaps zero. Independent renderer
644 draws, **R−accepted = +1**, not a same-cut identity.

Direct count, legacy own, settles and overflow packets all zero.
No detail rows at any level. All 24 cost, 15 before and 20 resolve
total fields excluding version zero, including invalid, residual
and nested context: empty sums match both parent joins, all count
identities and all three time partitions **only trivially**.
No observations for `cfe61c5c`, `5b1e2375`, `a2fcc356` or `a8b68717`.
No later group. Do not bill the tail to group 1: 447 CSV rows
including first blank interval; close log 562 wave boot builds,
4 given to a dispatch, none made at dispatch. Producer close
execution and queue unknown.

#### Preservation

77384 verified both private snapshots, disposable marker and all
three save files unchanged. `fl60-clock` and `fl60-cost` identical
to preflight. Resolve added 11 module files; no removals, only
existing change `pipelines.bin` 74246777→74280502 bytes on disk.
9846 files, 9599 cache. Evidence SHA-256:

```text
resolve-post e3d882370f297984dd08af5facddf458f44d492cafdf742d82919c76a1c39252
resolve-cache caaaaa15d0d98c450ab4be04445a84fcb8a463d51fa7e0eb3db8b94d6da48ab7
pipelines.bin 6dab68cb91defc794050fce561e203cc474b4267253e45369cc86f73f34f9a6c
player.out.txt 9f4183bc6639088eedca5595cd7d21ec2904bb988682284c4a564c93a3b1998f
result.json 9ba61327f81245c7d0ebc8a20df790d232f439f74ac70d3dedb04ab9b1ce5fbe
run.json ef1aa0485d612a24ca28d95ce568edac5a9f1c2dac0fa95d5b41038695f06095
steps.jsonl 59173c13c2456a28b49dd8645971b5a67a3e8e8003e6984ab3e4531106dbc347
frames.csv bf1e2f47b2fee295977190e888f64eec567f5a01301d82e9870724949d027c23
lift-run.log 93802b0ae37e8260174d639d673f2eb3fa72bad198871397c60f2ffcb21f8e7c
run.log 4a9dd6fc829ec456a7fbceaf2601a4b80bcc3527916f54295f96e18635ac8158
report.json 27ad3a350e5e5380e43461591e3dffa35208cd4343eafbe5a47d474c168549c0
wall.log d2a1f98da9b954b0460f5824bac5a038553201c449252f9a195dec68ac386b63
checks.log 89946e5d4bbc7944afcfe1afd5f4b066eb8ac78f21001db44eb99fd1c06c74d1
pids.log a287d24e71a4894149d3491a6f1816d2d7673e501888f8491f556dbc239c79d5
owned.png 52866349431f89d2d2e7ffa49896cfaf47f4bd2bea0e5778a110418c1d62f1bc
outer.log de277497cd892febb01de63e5a6525832ed0914610c92a9b57eb258ce23d8385
stdout.log d7330fa99a058437a7b748e0544caf66cfd40dbe4694e371f2387bddabb2ad20
storage-events.log b6491503679d6dbfaa660f2fe788b0d58d24bd28f956f7a1531b86a22d31eee1
```

### Unproven

Nonempty live cost attribution, early/later comparison and route
equivalence remain open. Check stability of the manifest's actual
source volume and re-pin the chosen cache before any new grant.
No score.

### Slips

None.

### Questions

None.

## W-FL60-SOURCE — Windows X9 lift, Dec 13 2026

Plan `95b1e6d8`, route from `866c7342`. One storage-only operation,
1800 s. Verify E: disk 5 and P: disk 0 NVMe, paths, absence and
space. Monitor Partition/Diagnostic 1006 on disks 5–8. Read only
the allocated base and patch trees on E:. Stream into an exclusive
new sibling on P:, hash every file and independently reread both
trees. Require stable inventories, sizes, mtimes, hashes, events
and health before same-volume no-replace rename. Stop on any error;
no retry. Record provenance and propose isolated relocation only.
No package, manifest, code, launch or build work.

### Built

**Published** `P:\Games\PS4\DUMPS\inFAMOUS-First-Light` by
same-parent no-replace rename after all checks. Source
`E:\Games\PS4\DUMPS\inFAMOUS-First-Light` opened read-only.
Only `CUSA00575` and `CUSA00575-patch`, no DLC. This external
storage move by copy is the specific `95b1e6d8` allocation after
the repeated USB interruptions. Existing packages still name E:.
Only this report changed in the worktree.

### Tests

Storage verification only. Required exact per-root counts and
bytes from the ledger, regular single-link files, ordinary
directories and no reparse components. Checked path uniqueness,
space and absent destination; created only the missing `DUMPS`
parent and new exclusive staging subtree. Used 4 MiB streamed
reads, SHA-256, exclusive `xb` creation, full-write checks and
per-file flush to disk. Preserved file modification times.

Independent full rereads with newly opened handles on E: and
staged P: matched every copy-time digest. Checked device, file
identity, size and mtime before and after reads, including open
handles. Repeated both inventories before publication, including
directories; verified names, sizes and file mtimes across trees.
Checked final identity and inventory after rename and disappearance
of the staging name. All passed. No code tests or pre-change test.

### Verified

Windows lift storage only, Dec 13 2026 UTC−05. Preflight 77992
23:23:01: E: disk 5 partition 2 WDC WD40 00FYYZ-01UL1B2 USB;
P: disk 0 partition 3 KINGSTON SNV2S1000G NVMe. Both NTFS, online
and healthy. P: free 268873461760 bytes, required 16918219874
plus 1 GiB margin; 251953205248 free at final health check.

One 1800 s PowerShell gate `49328` → `py -B -u -` 91028 →
Python 3.12.5 89132, in memory, `PYTHONDONTWRITEBYTECODE=1`.
23:24:04.764–23:26:38.157, exit 0. Health subprocesses 66744
and 90888 (`Get-Partition`, `Get-Disk`, `Get-Volume`), mappings
and health confirmed both times. 191 total CPU samples via
`GetSystemTimes`, 0.67–9.29%, mean 2.38%.

* Unique sibling `.fl60-source-f1f5d35de3d74e51a4ba3a8f5140039a`
  under `P:\Games\PS4\DUMPS`. Copy 23:24:06.490–23:26:12.692.
  E: reread complete 23:26:24.583, P: 23:26:36.442.
* Baselines Partition/Diagnostic 1006 record 515, System 11901.
  Records 508–511 reported zero capacity for disks 5–8; 512–515
  showed their return at 23:20:05. Monitored the latest 1006
  across **all** disks, requiring it to remain 515, plus new
  storage warnings/errors (disk, NTFS, stornvme, storahci,
  UASPStor, volmgr). Background checks at 750 ms intervals plus
  synchronous gates, abort on monitor or I/O error. 197 checks
  through publish gate, 198 through postcheck, zero failures.
* Rechecked parent device and absence immediately before Windows
  `os.rename` at 23:26:38.024. Postcheck 23:26:38.142. PID
  90436 at 23:26:47 still saw 515 and no new System records.
  No retries, overwrite, external script or dump bytes in repo.

| Root | Files | Bytes |
|---|---:|---:|
| CUSA00575 | 667 | 12680000076 |
| CUSA00575-patch | 267 | 4238219798 |
| Combined | 934 | 16918219874 |

25 directories including both title roots, excluding their parent.
Fingerprint: sort file paths relative to `inFAMOUS-First-Light`
by UTF-8 bytes, preserving case, `/` separators, including title
root. SHA-256 of concatenated `path + NUL + ASCII decimal byte
size + NUL + raw 32-byte SHA-256` records, no newlines. Path-only
hash uses just `path + NUL` per file. No directory or timestamp
fields. Patch subset uses the same paths including its root.

```text
combined tree  99a9ed00f33a3c6b81af7c1b25d6af5fec5f5ad8fc931e549589665ac476e89a
combined paths 2c302e05df3386598c86b8b627a33293c9c44c9307ef58c89ae15fc1305d8c21
patch tree     39fb3e031e8941d9627b0f91eb9c2ce506a4dc4e8a43af540dd224b5c7e33d02
patch paths    d38ed3e71c1c5459c5f11996726b638cb0f77351907c992ce1a8b7a483858983
CUSA00575/eboot.bin 155bd094caa24d2581de0c01d961e5847718d4caf120fa1ec8841e5522ae899b
CUSA00575/sce_sys/param.sfo 5d73b2ef9ce9789ea6147b9eff6ad2aa2c31b89ba18c5a13767bb06727be5513
CUSA00575/art/cache/world_title.xpps de7c89d193a34e6d64b94c1c7e15762333a52e266204c8511814b883a11a3d04
CUSA00575-patch/eboot.bin 693dc18504f30ae106bcd33cbb0c1d29a3dbbdb330754ee9dc2194ca6b56e240
CUSA00575-patch/sce_sys/param.sfo 2a1d8303f6833c3170c5cf4c937652b57278dfa9169c63f84e6251388aeee381
CUSA00575-patch/art/cache/world_title.xpps 18c64093d5841c39777f471c78f0ad46cdf957b16a0b02d82ba0d5de86244fbb
```

### Unproven

Rereads may use the OS cache. This establishes byte agreement,
not physical media reliability, the cause of the USB events, or
gameplay recovery. No launch, build or system configuration change.

**Proposed next stage only:** under separate allocation re-pin P:
against the combined fingerprint. Verify the entire post-resolve-11
inventory `e3d88237…`, cache `caaaaa15…`, pipeline `6dab68cb…` and
manifest `5997568d…` above. Independently copy that package to
an absent isolated stage, retaining the advanced cache explicitly.
Change only the copy's top-level `source` and `patch` drive prefixes
from E: to P:. Require exact JSON equality after reversing those
two substitutions, no residual E: path, unchanged host pair, lift
image and all other files. Re-pin the new manifest and inventory.
`cli/lift_run.rs` calls `app0::root(&manifest.source)` and
`cli/lift_run/app0.rs` resolves sibling layers; verify actual
patch-first, base-second resolution on P: before seeking a run.
Changing `patch` alone would not relocate the source.

### Slips

The optional base-only summary used a bare `CUSA00575` prefix,
also matching `CUSA00575-patch`. Its result was the combined hash,
not a separate base pin. Reported only the combined and patch
fingerprints. The count checks used the trailing slash and all
934 individual digest comparisons used exact paths. No second pass
beyond the authorized gate.

### Questions

None.

## City-nvme-12 — Windows X9 lift, Dec 13 2026

Plan `9f32c03d` from `467b3f05`. Verify P: base, patch and combined
pins; independently copy verified post-11 fl60-resolve to absent
fl60-nvme. Patch only the two manifest drive letters, require exact
inverse and all other files identical. Serial 1200 s layered-folder
test and read-only package probe. No E: access or relink. If clean,
one `866c7342` command with new paths/label, 02 only, 900/990 s.
Require desktop, health, storage, owner, PID, wall, scoped awake,
early PrintWindow and strict first-miss/4 s stop. Match court-09;
veto sustained rack mismatch or absent/late fresh pre-nine cue.
Only on 093 match one clean hold before +810 targeting reset
+5.5–6.5 s. Separate safe end by +870 or early on divergence.
No append after stop. Preserve evidence; no retry, save or score.
Reconcile all complete groups, three cost levels, shell and renderer,
separating early and later observations on this storage baseline.

### Built

**Blocked before launch.** The actual manifest source probed
successfully and returned the exact patch-first P: layers. My
read-only probe then unnecessarily required the patch to probe as
a standalone game. That failed, making the gate nonzero. No retry
or player start. This is a probe design error, not evidence of a
bad copy or failed lift mount.

`wave-fl60-resolve-route` from `467b3f05`, Dec 13 2026 UTC−05.
46916→90156 23:29:42.718–51.376 verified all 15 resolve-11 evidence
pins, post inventory `e3d88237…`, cache `caaaaa15…`, pipeline
`6dab68cb…` against the full pins above and every size/hash in
`target/city-resolve-11/post.json`. Copied `target/packages/fl60-resolve`
to absent sibling `fl60-nvme`. All 9846 files byte-identical before
edit, single links, independent identities, no reparse points.

Editor patch only on staged `FirstLight_data/manifest.json` lines
28368–9: `source` and `patch` drive letters to P:. PID 89536 and
probe wrapper 72424 verified reversing the two substitutions gives
the original bytes plus one terminal LF (638771→638772). Exactly
two P: roots, no remaining E: paths. The other 9845 files match:
host pair `448086cb…`, lift image `f3bb72d8…`, cache including
pipeline unchanged. No relink, E: access or dump writes.

### Tests

Serial CPU gates, 1200 s each, `PYTHONDONTWRITEBYTECODE=1`, Python
via `py -B`. Existing test, no code changes or pre-change failure.

1. `cargo test --locked -p cli layered_folders_serve_the_upper_first_and_show_the_lower`
   28964→88408 23:30:41–31:14, CPU 2→3%, exit 0. **1 passed**:
   upper file wins, lower-only file remains visible in `/app0`.
2. 89180→72424 23:31:34.782–35.511 CPU 7→6%, wrapper exit 1.
   In-memory `rustc --edition=2024 --crate-name nvme_layers -L
   dependency=target/debug/deps --extern package=target/debug/deps/libpackage-136b7ff9487bc7fa.rlib
   -o target/city-nvme-12/probe.exe -` PID 90220 exit 0.
   PID 81716 `probe.exe <manifest.source> <manifest.patch>` nonzero.
   For each argument the observer called `package::probe`, checked
   title ID, then compared `package::services::layers` to
   `[manifest.patch, manifest.source]`. The first iteration passed.
   The second failed at `package::probe` (`<anon>:5:26`, unwrap of
   `NotASource`, field `icon0.png`, offset 0), before its layer call.

### Verified

33240 rehashed 934 files (16918219874 bytes, 8.047 s), using the
preceding recipe with slash-delimited prefixes. Base 667 files
12680000076 bytes, patch 267 files 4238219798 bytes. All three
match the lead pins. Both snapshot verifications passed. 70036:
active RDP #7, both 5090s OK/0, P: and D: healthy, System 11901,
Partition/Diagnostic 515. No `build/play` folder for this label.

`target/city-nvme-12/probe.log` records PS4 CUSA00575 01.00,
`UP9000-CUSA00575_00-FIRSTLIGHTSHIP00`, and these layers in order:

```text
P:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575-patch
P:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575
```

51408 confirmed `sce_sys/icon0.png` present in base (400858 bytes),
absent in patch. `crates/package/src/services/folder.rs:50` requires
the icon for standalone PS4 probing. `overlay.rs:47` uses folder
identity for sibling selection. `crates/build/src/cli/lift_run/app0.rs:25`
probes the manifest **source**, then resolves its layers. Neither
that file nor `crates/package` differs from `560c9116`. The standalone
patch requirement was mine, not the lift's. No missing file inferred
from the prior USB stop.

SHA-256 (stage inventory recipe as in city-cost-10). Logs, probe and
prelaunch inventory retained in `target/city-nvme-12`:

```text
base tree 2cac69c5db573d82d4c80977a360b6769293443e2e845e11bfa1bd3a0ea33d25
patch tree 39fb3e031e8941d9627b0f91eb9c2ce506a4dc4e8a43af540dd224b5c7e33d02
combined tree 99a9ed00f33a3c6b81af7c1b25d6af5fec5f5ad8fc931e549589665ac476e89a
manifest 74642b781bf1dcbe773fc35147c0eae65e36db3441bb82f780dfd09569c1829b
nvme-pre 39e3a3ed1499a9d5756e05e99def4de02489819e236ff7f8e5caabd430ff0ffb
cpu.log a10ddf5d639c69768bd51acb5647b5da27c9fe0517eefa3e7385d62d459d0546
cpu.err cbbe88e4ccdb5b0d005b0d15629f606f67d866312f797f840f40ddd9ec0bb4af
probe.log 52b42d3401f935cea8eb322df835ffb948af88cef1304f08deacb537a76d14c5
probe.exe 7f7b51bc4c912ec77444cf75ca612d0d828127c07224f26a79e121854cb65b27
```

### Unproven

No live NVMe baseline, route, groups, shell comparison or named-key
costs. For a new allocation, re-pin the preserved stage and run
only the manifest-source probe plus exact layer comparison, matching
the lift. Leave the patch contents alone.

### Slips

The in-memory observer added the unnecessary standalone patch check
described above. Retained `target/city-nvme-12/probe.exe` and its
stdout; error transcribed above. No retry or bypass of nonzero exit.

### Questions

None.

## City-nvme-13 — Windows X9 lift, Dec 13 2026

Plan `11dedd4d` from `145c817b`. Re-pin fl60-nvme, P: and restore.
One 1200 s read-only probe of manifest.source and its ordered layers.
On success one supervised bus 02 restore, unchanged nvme-12 command
except label, 900/990 s. Check owner, desktop, PID, health, storage,
wall and awake scope, early PrintWindow and strict status/4 s stop.
Court-09 visuals and timing, `4176e0f2` rack and fresh pre-nine veto.
Only at matched 093 one clean hold before +810 targeting reset
+5.5–6.5 s. Safe separate end by +870 or earlier on mismatch.
No append after stop, no retry or save. Check all complete groups,
shell vs renderer, three cost levels, overflow and named keys by
phase. Preserve evidence and stages. No score or comparison.

### Built

**Windows X9 lift reached the docks on P:. Route veto after press
eight, before nine.** At the rack the healing warning was already
visible in both the second and third after-shots. No matched 093,
no hold. A separate `end` completed normally. This is one unscored
NVMe diagnostic, not a pooled storage or speed result.

`wave-fl60-resolve-route` at `145c817b`, allocation `11dedd4d`.
Only the route document changed in Git. The stdin observer now
calls `package::probe` and `package::services::layers` on the
manifest source alone. The patch argument supplies the expected
upper path only. No player build, relink, package edit or E: access.

### Tests

Dec 13 2026, UTC−05. PID 90972 checked all 9846 stage sizes and
SHA-256s against `target/city-nvme-12/pre.json`, single links, no
reparse points, manifest and inventory pins, both snapshot pins
and 10 MHz QPC. 59792 rehashed P: in 8.109 s; all three full tree
pins in nvme-12 matched (667 base + 267 patch, 16918219874 B).

One read-only CPU probe, 1200 s bound. 84284→77340, rustc 59036
and probe 59212, 23:34:47.447–48.266, CPU 0→1%, exit 0. Same rustc
stdin command as nvme-12 with output `target/city-nvme-13/probe.exe`;
`probe.exe <manifest.source> <manifest.patch>` asserted CUSA00575
and exact ordered path equality. PS4 01.00, content ID
`UP9000-CUSA00575_00-FIRSTLIGHTSHIP00`, layers under
`P:\Games\PS4\DUMPS\inFAMOUS-First-Light`:
`[CUSA00575-patch, CUSA00575]`. This assertion also passed last
time; the separate standalone patch check that failed was removed.
No overlay repair or repeat CPU suite.

### Verified

`PYTHONDONTWRITEBYTECODE=1`, `PSXRS_FL60_SUPERVISE=1`, one launch:

```powershell
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-nvme/FirstLight_data `
  --exe target/packages/fl60-nvme/FirstLight.exe --bus 02 --seconds 900 --label city-nvme-13 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --env PSXRS_DIAG_DISPATCH_COST=1 --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Outer 990 s, 23:35:48.795–23:39:41.107. 90692→90072→68112
(observer)→90556→72488 (harness)→64684 (FirstLight)→79720
(lift-image); sampled descendants in `pids.log`. Active RDP #7,
Default input desktop. Two 02 checks found only Chrome 32428/35696;
131 MiB, 0%. Player log and nvidia-smi confirmed 02 at +1.44.
Thread 88552 set continuous system/display awake and restored its
previous state in finally. PID-owned PrintWindow at observer +7.063,
HWND 22939904, 1252×676: inspected opening Sony title. CPU 22
samples 6–29%, mean 22.73%; GPU samples 131–5817 MiB, 0–63%.

First missed status / 4 s presentation watchdog active. 610 status
replies, longest observed gap between advances 3.276 s (484→493).
No watchdog action, fault or cleanup error. 223.046 s exit check,
quit acknowledged, player/harness/outer exit 0. 87272/76604 health:
both 5090s OK/0, P: disk 0 and D: disk 1 healthy online NVMe,
no new System/Application event observed during run, Partition
1006 still 515. Owned processes gone; 89444/80056 were reused by
later pwsh/py, not surviving nvidia-smi. 02 returned to Chrome
only, 134 MiB, 0%. No retry or bus 04.

#### Route and clock evidence

`build/play/20261213-233549-city-nvme-13` (run) and
`target/city-nvme-13` (observer). Human visual decisions, checked
queue prefix, exact prior replies, PID/window, live stream, recent
running neutral statuses with three increasing present counts,
neutral connected guest read and previous guest edges before
advancing. 63 captures, 233 pad log rows. First active → first
neutral guest read in µs, call counter delta (not frame IDs):

```text
cue  reply s  press                 first      neutral    calls
009   74.97   Cross~0.18          74898433    75052546      5
016   94.91   RLeft~0.20          94843196    95023272      6
019  103.77   RUp~0.20           103724686   103924979      5
025  113.77   RLeft~0.24         113713888   113921795      5
029  122.28   RUp~0.16           122209259   122373917      4
039  149.83   LUp~12             149799965   161866997    200
047  176.58   Circle+L0.04/1~14  176563915   190567940    114
056  206.31   Circle+L0.45/1~5   206278902   211312928     48
```

Same prefix and acknowledgments as court-09, not the same tempo:
eight replied at +206.31 vs +189.95. 056/057 show the straight
rack approach. Automatic 058-before already has a red perimeter
and neon hit, unlike court 055. It is captured after queue append.
`rack.jpg` columns court-09 / this run / cost-10. Relative to
eight reply, 059 (+0.559…1.496 s) is a white burst; 060
(+2.556…3.469) and 061 (+5.093…6.003) both show “YOUR FAST-HEALING
POWER IS FAILING / RUN AWAY!” vs court 057 turning and 058 fading
without that warning. 062 (+6.003…6.978) still warns; court first
shows it in 059 of this sequence. This is an earlier warning,
not a claim of the identical red-edge pattern as cost-10. 063
dark. No further route append; veto precedes the fresh pre-nine
window. `end` alone +220.33 on 062, presents 6394/6399/6404,
neutral, six cleanup releases +220.75…220.91. No save or recovery.

89096: Bridge accepted 21 footers and 687 ordered control exchanges.
First group measured only; 2–21 structural, adjacent and wall
overlapping. Unix origin 1797222950822149100 ns; QPC origin
[368762363706598,368762363707102] ns. Implied Unix−QPC
[1796854188458441998,1796854188458442502] within independent
[1796854188458441900,1796854188458444800], 2996 samples spanning
launch and player exit, max gap 140.596 ms. CSV epoch 1797222950820
ms, 6418 rows, longest interval 3147.427 ms ending 18906.708 ms.
5383 modules read, 3611 records given, zero missing/translations;
1675 graphics and 562 wave boot pipelines, one wave creation at
dispatch (1797222969759 ms Unix, 0.3 ms), 2238 builds in CSV.
Producer close sampled, complete=3148, rejected-count=23, partial=0,
missed=false; not an exhaustive execution witness.

#### Complete-group reconciliation

79344 checked contiguous begin/end IDs 1–21 through 210.206912 s,
excluding the unclosed tail. One graphics, renderer, measured
times/timers and all-sample header per group. 6276 flip deltas
match graphics and renderer presents. Graphics submits 15005 vs
15003 measured DONE submits matching headers. Displayed submitting
188521.4 ms vs timers 107764.7 + phases 79868.0 + tracking 780.1
+ untimed 108.4 (rounding); per-group timer sums within precision.

Ordered OK including skips: INDEX_2 7298265, OFFSET_2 0, AUTO
467515 (legacy 7765780), INDIRECT 8921 including 62 zero skips,
INDEX_INDIRECT 83006, DISPATCH_DIRECT 918737. No opcode errors,
outside-OPEN unclassified swaps or outside shell counts. Each
group: first five minus skips = entered; accepted + no-target =
entered, empty-before/clamp and all shell/local/handoff errors zero.

```text
groups   entered no-target accepted   local  handoff renderer  R−accepted
 1–7     1142601   20440    1122161      0   1122161  1122161       0
 8        161481    1988     159493      0    159493   159493       0
 9–17    4924220   16561    4907659      0   4907659  4908171    +512
18–21    1629343    2799    1626544     47   1626497  1627144    +600
all      7857645   41788    7815857     47   7815810  7816969   +1112
```

Independent renderer deltas: 4/5 +97/−97, 10/11 +496/−496,
13–15 +344/+62/−406, 17/18 +512/−512, 20/21 +923/+189.
Do not assign the uncancelled 1112 to shell errors or assume a
balancing tail. Different sampling boundaries.

All three levels had the same 863 detail keys counted across
groups, ≤64 named pairs per group plus spill. Every field summed
to its group total. Every detail and total passed exclusive ns
identities including residual, before/resolve equal their parent
parts, invalid zero. Direct counts/own match legacy and timed
rows at display precision; no missing submits/keys, short bodies,
zero dimensions or errors. Lane 915770 (62256.49 ms), Wave 2967
(218.40 ms, groups 18–21 only). 381 Again, 927278 lane records,
310665 direct and 7632220 copied-or-kept placements. Settle timer
7096 / 4389655300 ns; nested subset 5964 / 73102500 ns excluded
from own. Do not add child times again.

```text
direct exclusive ns                before exclusive ns
program         994518500          unsent          44041200
before        21029590000          send            21701100
setup          2680265500          device       20865776800
resolve       21027317800          residual        98070900
images         2737727400          total        21029590000
device          180727500
prepare        3628003500          resolve exclusive ns       calls
flight_lock      46966600          formats        625787700  916151
record         9633550700          store_formats  326460700  916151
send            149098600          buffer_memory 3188944200  916151
checked_run             0          known_dwords  2549692800  916151
residual        367123700          lane_inputs   5910993600  915836
own           62474889800          ranges         877295600  915836
                                   land_other     220093800  915770
                                   sent          6987595700    3798
                                   residual       340453700
                                   total        21027317800
```

Before calls 918813 all stored-none = 902626 skipped + 16187
sent/completed. Storage, skip/send, completion and error identities
held per key; no send/device errors. Resolve stage reach counts
nonincreasing through land; no sent errors. Visits are not packet
counts. Resolve sent is `Ordered::queue_words` proof inside land,
distinct from before LiveRead send and direct send. Before device
includes acquiring and dropping the guard, not measured GPU time.

#### Workload split

Group ranges are descriptive: 1–7 startup/menu, 8 straddles Cross,
9–17 later through forward movement, 18–21 mixed Circle/dock work.
No interior hold. Rounded ms, `dev` within before, `proof` within
resolve. Named Lane rows only; dash means no named row.

```text
groups   key        packets      own   before      dev  resolve   proof  record
 1–7     all         267987 20867.94  9239.80  9184.85  4264.83    0.00 3094.35
         a2fcc356      2920  5939.66  3682.05  3675.69   355.90    0.00  202.18
         a8b68717      2920  5954.01  5504.82  5500.14    70.52    0.00  107.23
         929b8015    204400  5686.11    26.68     0.00  2639.56    0.00 2024.40
         cfe61c5c/5b1e2375 —
 8       all          28922  2630.55   865.32   859.43   731.84  244.92  331.01
         a2fcc356       307   914.35   484.36   483.76    73.66    0.00   24.86
         a8b68717       307   437.73   373.36   372.97     7.84    0.00   10.99
         cfe61c5c        51   250.46     0.30     0.14   246.72  244.92    0.96
         5b1e2375      4808   114.62     0.63     0.00    51.88    0.00   39.41
 9–17    all         436350 27129.67  7339.12  7263.32 12333.18 6448.19 4271.67
         a2fcc356      2105  8261.67  7204.86  7198.81   287.90    0.00  174.13
         a8b68717      2105   479.03    53.66    53.02    44.06    0.00   64.70
         cfe61c5c      3646  6729.65    22.70    11.49  6577.15 6448.19   69.08
         5b1e2375    285169  6706.98    37.54     0.00  3075.36    0.00 2352.84
18–21    all         185478 11846.74  3585.36  3558.18  3697.46  294.49 1936.52
         a2fcc356       422  2851.07  2607.92  2606.67    59.90    0.00   35.20
         a8b68717       422  1040.16   952.04   951.22    13.53    0.00   19.01
         cfe61c5c       101   304.90     0.70     0.29   299.21  294.49    2.64
         5b1e2375     41486   992.71     5.51     0.00   456.79    0.00  353.48
```

The paired before keys both sent 2920 times early. In 9–17,
`a2fcc356` sent 2105 times vs `a8b68717` just 26; in 18–21,
422 vs 327. Across named rows, 5820/5755 before calls with
114/2254 skips. `a2fcc356` also spent 2269.74 ms in images.
`cfe61c5c` accounts for **all 3798 resolve sent calls**; 3799
formats visits, 3798 lands, 60.57 ms other land, 6987.60 ms proof
of 7123.08 ms resolve. Its late named row is in 18 only.
`5b1e2375` had 331512 formats visits, 331463 lands, zero proof
calls and all before calls skipped. Its 3584.03 ms resolve includes
1713.58 lane inputs, 918.16 buffer memory, 245.24 known dwords,
169.57 ranges and 46.48 other land. In 9–17 alone the first three
are 1470.93/789.66/209.66 ms. Similar own totals there conceal
different work.

All overflow is Lane, 18–21 only; counts equal each header.

```text
group packets   own ms    setup   before  resolve   record  residual
18       2363   397.421  303.814   0.324   52.861   26.147   0.600
19      11636  1112.970  653.962   1.568  274.292  126.035   2.931
20       1043    45.644    1.369   0.145   27.680   11.430   0.267
21       5297   407.988  192.201   0.700  130.181   58.446   1.294
```

20339 spill packets, 1964.02 ms own, 1151.35 setup of 1480.34
late setup. 20341 before calls all skipped. Resolve 485.01 ms,
20515 formats visits, 20339 lands, zero sent, 194.72 known dwords,
151.86 lane inputs, 88.39 buffer memory. Cannot recover individual
programs from spill or infer absence from missing late named rows.

#### Preservation and SHA-256

85132 reverified incoming and restore snapshots, run marker and all
three restored file hashes. No inventory differences against NVMe
pre or prior clock/cost/resolve pins (`1ace0d40`, `04ac79de`,
`e3d88237`). NVMe pre/post `39e3a3ed…`, manifest `74642b78…`,
cache `caaaaa15…`, pipeline `6dab68cb…`, image `f3bb72d8…`,
host `448086cb…` as pinned above. `validated.json` retains each
group and all three detail maps. Captures digest is SHA-256 of
sorted PNG basenames each followed by NUL and raw SHA-256.

```text
probe.log e671d3a33fde6b46bef5dade3006df60d22ae819fb9c7ee43d5a79aab83d49f5
owned.png 0c391d8cca4aad7de9844a6aca96612ad429715f59222d38d67898d107855585
checks.log 2fab1f45bf69c8863a34465fd170b18e8f0e55c0c4648728db02ab73e162d027
pids.log eff2c76d006101657fd026188d470ecd15128b90ad68c10efba0fe8c3476c1b0
wall.log 324009723bf71a648509fa86d3cf01c54987bdabbf62a45e3f4685780b1d4b0a
rack.jpg b033096095383479b21a2ccfa1003a0ec201912a23f612bc6fb4a9e01e480ccf
validated.json aa66bbf75c4870a30f06ebf9f91155e0b2964d247597d1d6574c6cec78e56c34
post.json c54b025c30658de2669ce51ce7db87797e73f3aa60a9fb3c692fe9945a8723ee
commands.txt 4229840387c0541e0a02653834b852aa5f645723e59b1dbf2179ac0459e5a91a
steps.jsonl 2b09184410b8b7a7c9dd4eea0342363f1edec316b943646e7596017420b553f0
player.out.txt d704c3565af3d7b4e6c50105b502164fa003c2dcee83c1217631d7101174be03
frames.csv 725aceeb55b5d4e75615a609a63d0800cd877c99df887533e79d44a24325580e
result.json 0751aaec11a6b5231b6cad54fb44bd22a2f953993753d532dde46090370dca20
run.json 55f3c0644164ded36506b6d408b36297fe54612758ce021eb214e41f209a3373
report.md d44c01b4343255f6ab16f30e0990b5b54b6cee188d6caf8bed98a3e1eb22ec9c
captures 6bdb5172ea567e8b871b061eaa0aded6d47eda668387da76cb7d99b44e630cf2
```

### Unproven

No matched courtyard, interior hold, causal storage diagnosis or
speed inference. Next, use the preserved captures to examine attack
phase between the last neutral watch and automatic before-eight;
equal guest call counts did not align the encounter.

### Slips

Press timing drifted from the reference as documented above.
The rack veto ended the attempt without corrective input.

### Questions

None.

## City-recorder-14 — Windows X9 lift, Dec 14 2026

Plan `6fc974dd` from `2c5cbf0a` on `wave-fl60-recorder-route`.
This document only. Verify NVMe-13 post.json, stage, saves and
read-only P: pins; independent copy into absent fl60-recorder.
Switch clean to `wave-fl60-recorder-cost` `322f2c18` for locked
release CLI and isolated relink (1200/900 s). Check only host pair
and its required runner hash metadata; return clean to this plan.
Verify source-only base probe and [patch,base], harness tests
(1200 s each), all five diagnostics, progress, full log headroom,
hardware, ownership, storage, desktop and clocks.

If clean, one supervised bus 02 restore `city-recorder-14` with
NVMe-13 controls, 900/990 s. Scoped awake, owned PrintWindow,
Bridge/wall and PID checks. Stop on first lost status, four-second
presentation gap, fault, storage/health issue or divergence.
Verified visual cues through seven only, never eight. Separate end
after neutral guest read, advancing status, clear queue and correct
PID by +870 s. Preserve evidence, verify neutral and owned exits.
No retry, prior-stage edits, E: access or score. Reconcile all
complete groups and keys per `ddf7eca8` §§2–3, including unresolved
ns and dominance bounds for both consumers. No speed inference.

### Built

**Blocked before launch.** `6fc974dd:docs/05-LEDGER.md` says
“Only host pair may change.” The prescribed relink produced three
changed files. Unlike the earlier cost/resolve controls, the latest
allocation does not explicitly allow the manifest. The only JSON
value changed is `hashes.runner`; serialization also removed one
terminal LF. No other byte difference after substituting the host
digest and accounting for that LF. No attempt to restore a stale
digest, hand-edit the stage or relax the launch condition.

Windows X9 lift, UTC−05. Route plan `5376bed1` on `2c5cbf0a`.
PID 89024 rehashed 667 base + 267 patch files, 16918219874 B:
all three full tree pins above matched. PID 84440 matched both
private saves `d035597d…`, all 16 NVMe-13 evidence pins above
including `post.json` `c54b025c…`, and all 9846 stage sizes and
SHA-256s. Copied `target/packages/fl60-nvme` into absent sibling
`fl60-recorder`; verified identical inventories, independent
single links and no reparse points. Clean switch to
`wave-fl60-recorder-cost` `322f2c1872f3515d16de633f0f43beff830e8c13`
for both commands; clean return to `wave-fl60-recorder-route`
at `5376bed1460d0212b34d912198e325c32d2309b8` for harness checks.

```text
cargo build --release -p cli --locked --target-dir target/source-pinned-host
72424→61880 01:12:56–13:29 CPU 0→3% 1200 s exit 0
target/source-pinned-host/release/psxrs-build.exe relink --outdir target/packages/fl60-recorder -o FirstLight --machine
88852→40160 01:13:43–48 CPU 1→1% 900 s exit 0 @result ok
```

### Tests

No new code or pre-change failing test. `PYTHONDONTWRITEBYTECODE=1`.
`py -B -m unittest discover -s scripts` 61064→75796
01:14:25–58 CPU 0→0%, 1200 s, 268 passed, exit 0.
Source-only stdin probe as NVMe-13, 1200 s: 70604→87464 rustc
and 90248 `target/city-recorder-14/probe.exe` 01:15:17–18,
exit 0. `package::probe(manifest.source)` PS4 CUSA00575 01.00
`UP9000-CUSA00575_00-FIRSTLIGHTSHIP00`; exact ordered layers
`[manifest.patch, manifest.source]` under the verified P: root.

### Verified

89860/84324: `FirstLight.exe` and staged `psxrs-lift-run.exe`
match release. `FirstLight_data/manifest.json` 638772→638771 B.
`322f2c18:crates/build/src/lift/relink/mod.rs:124` records the
headless hash. Substituting its one old occurrence `448086cb…`
with the release hash produces exactly the new bytes plus LF.
Other 9843 files including lift image, generated inputs, cache
and pipelines unchanged. Both P: paths unchanged. PID 82024
rechecked both inventories in full and both saves after tests.
SHA-256 (stage convention as city-cost-10):

```text
nvme stage 39e3a3ed1499a9d5756e05e99def4de02489819e236ff7f8e5caabd430ff0ffb
recorder stage cf943109a0875a5688b70136381a80047ee036c8c65c35ef11a0f15df5084396
release and host pair b65487726a4ef26d719491f4ea502420269fe6601d7e95b526d896b62518d5b5
manifest 2420961ff27eaa3142ae8dca2d7b8ce878271b8125b8755438359b9d094abab9
lift-image f3bb72d892ba70e38f847d5122d24c1a48b864b998fa646f427659750889c560
target/city-recorder-14/pre.json cd261a595129fb4d966d7098e612d239ecb67185bcc4a628f7e9d13bac767386
build.err dc089bbc302f508df0c229938abea43a8043a8e6ae250d34ea84c4b4f109a648
relink.log cdc279a55d36abe73caf05eac7f75c501d931ac0aa9dad2744715d8aa82e5556
tests.err 4bf84cf633a4a3556627f6f606a5e43e905887872b8078fe51e81cad63817eca
probe.log d3d2b9e7508a2bdfe873ecf7f3253dec3e37c691e82003cdc9019b92c2cb2da9
```

Binary contains `PSXRS_DIAG_{PAD_READS,PRODUCERS,GROUP_CLOCK,
DISPATCH_COST,RECORDER_COST}` and all five measurement row
prefixes. Both cost checks require exact `1`. No ambient PSXRS
flags. 80216: 639120375808 B free on D: vs prior log 1758736 B
and audit increment ≤37597500 B over 90 takes. Buffered binary
read preserved a 2785-byte test line and split NVMe-13 footer.
QPC 10 MHz. Active RDP #7 session 1, Default input desktop.
76188: both 5090s OK/0, bus 02 Chrome 32428/35696 only, 106 MiB,
0%, no player; P: disk 0 partition 3 and D: disk 1 healthy online
NVMe, Partition/Diagnostic 515. These are preflight observations
only; repeat immediately before any separately confirmed launch.

### Unproven

No `build/play/*city-recorder-14*`, harness launch, awake scope,
player, input, retry, E: access or prior package edit. No live
environment, capture, Bridge, groups or cleanup to certify. All
coverage denominators, unresolved/explained ns and dominant
components for the requested keys are unavailable, not zero.
No speed inference.

### Slips

None. The manifest delta was produced by the allocated command.

### Questions

Does the launch grant accept exactly this automatic runner hash
and terminal LF delta? Recommend explicitly pinning the verified
stage above, then rechecking gates before the single launch,
without rebuilding or relinking.
