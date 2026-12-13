# First Light Mac Studio handoff — 2026-12-13

## Read first

**Last verified: Continue skips the long movie but repeats flashlight and walk.
Escape Docks reached Evade the Police without an autosave. Keep `d035597d`.**
Check the newest dated ledger entry and the
completion notes below before starting anything. This file is a handoff, not
a GPU grant. Never reuse a live run directory or treat a cache as a checkpoint.

Working root `/Users/chris/Projects`. Main checkout `psxrs` on `macos`
`a25993fd`; remote `gameplay-60fps` at `3dd183a1` at this snapshot. Save
implementation `psxrs-flmac-save` on `flmac-save-dialog` from `b2112135`,
code `ce592417`, Back evidence `34a7961b`. The Windows restore harness
`1a0adcc9` merged at `a25993fd` is **not** in this isolated checkout.
Do not fast-forward a worktree during a run. Use `git fetch origin` and
verify exact ancestry, current tip and CI before integrating. Leave `main` alone.

Mac lead owns the ledger and review. Implementer `ses_d8f89f2e4ffe69i3GOTVI4Ijq0`
owns the current save wave and only the run named in the ledger. Windows Two owns
Win32 UI, `scripts/play*.py`, restore tests and integration. Shared API frozen
at `2d6a1063`. Windows reports native tests on combined `125500e8` including
Win32 `f65a24f0`; not a Windows game verification. Coordinate shared changes
and pushes with `ccole-good1/windows-two`. See `AGENTS.md`, docs/00 §§4–5,
docs/04 and [Mac ledger](../14-MACOS-LEDGER.md).

## Evidence and disposition

* [Audit](FLMAC-AUDIT.md) and [review](FLMAC-AUDIT-REVIEW.md): first pass
  `23015eeb` returned; `fce1c039` accepted for investigation (20 sets, 85
  entries), merged `570c00a7`. The audit base `aa71eb45` predates the fixes.
* [Queue](FLMAC-QUEUE.md) `b40b3e52`: debug poison and release wrap reproduced.
  Keep the active frame counted, drop queued work unlocked, don't select new
  idle work after stop; finish previously selected work. [Fence](FLMAC-FENCE.md)
  `7e70bc95`: validate the requested generation before resolving the current
  proxy. Keep failure precedence and reset exclusion. Mac and Windows debug
  and release filters `command_thread` 14/14 and `fence` 24/24. Combined
  `b2112135`, CI 49145144318 green. Neither proves historical stall causation.
* Restart evidence: `git show f69a66a3:docs/waves/FLMAC-RESTART.md` (code
  `952df749`, isolated). In `psxrs-flmac-restart/build/play/20261213-133028-flmac-restart-warm`,
  all 14 triangle-strip keys actually issued, 13 ahead and one boot. 70,619
  nonindexed draws, count 4, reset off, token zero, no lost observations.
  Excludes unused-only and indexed-sentinel explanations on this route.
  Do not enable restart on a shared key or filter warnings. G40 passed;
  harness 1 on 14 warnings and recovered capture, separate `VK_INCOMPLETE`.
* Earlier performance evidence: [kept hit](FLMAC-KEPT-HIT.md) cut texture
  phase cost ~9–10% but burst tails worsened, no general speedup. The
  `35c44b0c` bypass stayed inside baseline variation; `b0ce657e` borrowed
  keys never got a B run. `53bd15bf` framebuffer fetch failed attachment
  validation and CI style. `7d258992` (separate branch) combines verified
  swizzle negotiation and empty scratch capacity reuse, not a metadata
  cache or proof of FPS. Check ancestry before taking any of these.
  [Recorder map](FLMAC-RECORDER-MAP.md): 18.501 ms/flip backlog overlap,
  not recoverable time. Active walking ~14 FPS, burst ~10, not sustained
  60. No timing inference from menu/chooser runs.

## Save investigation

All paths below relative to `/Users/chris/Projects/FLMAC-SAVE-local/`.
Preserve private `game/`, sibling `player.out.txt`, `steps.jsonl` and
supervisor logs outside Git. Never commit save data, icons or game assets.

| Evidence | Root | Outcome |
|---|---|---|
| [Trace](FLMAC-SAVE.md) `0f2686ab` / `37b62e25` | `e4b-0f2686ab-01/game` | 98 historical roots lacked saves. Seven searches, Open refused at `0x140227e25`, no mount. |
| [ABI](FLMAC-SAVE-DIALOG.md) `f05ebdba` / `2d6a1063` | `mode-f05ebdba-01/game` | LIST 1, SAVE 1, zero directory entries, new item with icon, default title, focus 4, style 0, Back enabled. Refusal retained. |
| [Chooser](FLMAC-SAVE-CHOICE.md) `ce592417` / `34a7961b` | `back-ce592417-01/game` | Verified 037 New Save / Back then 038 Options. 52 calls returned, zero faults/mounts/files. G40 true. |
| New `ce592417` | `new-ce592417-01/game` | Confirmed new item, successful Mount2, SaveIcon, SetParam and Umount. |
| Continue `ce592417` | `restore-ce592417-01/game` | Fresh process, Georgetown 0%, movement to Circle; payload unchanged. |

**New verification:** supervisor 37630 and player 37642 exited 0. Real presents
8677→8828; 69 traced calls, zero faults. G40 passed. See [inventory and
individual hashes](FLMAC-SAVE-CHOICE.md) and `new-ce592417-01/player.out.txt`
lines 2600–2611. After exit the source and copy matched independently.
Private master: `/Users/chris/Projects/FLMAC-SAVE-local/new-ce592417-01/snapshot`.
`savedata/10000000/CUSA00575/infamousssUser0/` contains `dis.dat` (131072 bytes),
`sce_sys/icon0.png` (25898), `sce_sys/param.sfo` (1596). Fingerprint including
`psxrs-test-run.txt`: `d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`
(sorted relative paths, UTF-8 name, NUL, binary SHA-256 per file). Never
launch the source or master. This proves storage, not the resume point.

### Windows handoff — verified transfer, 2026-12-13

The owner authorized the four-file transfer to the empty Windows directory
`D:\Projects\FL60-local\incoming-d035597d\` on `192.168.0.9`. Only the three
slot files and marker were copied, with the marker last. Readback matched
the full master fingerprint above. Windows Two independently verified both
the drop and its disposable copy. Treat the drop as a seed only. No logs,
caches, credentials, game images or fabricated harness metadata accompanied it.
Windows owns its own restore verification; track gameplay results separately.

`sceSaveDataDialogOpen` NID `4tPhsP6FpDI`. Request 152 bytes, common
base 48, items 96, new item 56, result 72. Only the observed fresh list
is supported. `RunHost` opts in before `window_ready` with a real surface
and absent `savedata` entry in `--test-run`. No auto-choice, existing-slot
overwrite, normal-profile support or simulated successful write. Status
1 → 2 → 3; explicit New returns common result 0, Back 1. Both use button
0 and empty directory. The title chooses the free index and owns all I/O.
Open clears pad history and neutralizes current guest reads. Wait for
opening Cross release, visible prompt and stable `choice_generation` /
`choice_ready 1`; a fresh edge answers once. Suppress held controls through
release. Quit invalidates the generation. Keep control pumping; an overlay
redraw is not a present. Back held the dialog for 9.844 s, actual accepted
presents 8822→8943. See linked waves for test PIDs and exact input times.

## Reproduction and restore gates

From `psxrs-flmac-save` with a **new**, private 0700 run parent, never an
existing probe. `ROOT` is its absolute `game` child. Verify no inherited
save/data overrides. One GPU/window grant, 720 s + 60 s cleanup, one control
issuer. Before launch confirm package, hashes and exclusive lock; use the
cache-only APFS clone/exchange in FLMAC-SAVE.md, restoring the original inode
and full digest after process exit even on failure. No manual cache deletion.

```sh
export PSXRS_SPIRV_VAL=/opt/homebrew/bin/spirv-val
cargo test --locked -p os --lib save_dialog
cargo test --locked -p os -p front -p cli
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo build --release --locked -p cli --bin psxrs-build
VK_DRIVER_FILES=/Users/chris/Projects/psxrs-issref/build/moltenvk/MoltenVK_icd.json \
  PSXRS_VULKAN=1 PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_WHERE=10 PSXRS_DIAG_SAVE=1 \
  PSXRS_DIAG_PAD_READS=1 PSXRS_DIAG_MAC_CAPTURE=1 \
  target/release/psxrs-build play \
  /Users/chris/Projects/psxrs-flmac-verify/target/FirstLightClock/FirstLightClock_data \
  --test-run "$ROOT"
```

SHA-256 at Back, CUSA00575 + patch, lift:

* Host `c70827fea0c32c4d81e1dcf565ad461d5ccd52967d4cc8585848529166b808ab`
* Image `9d43da74752a1c867e1446fcbd389c69d6f562700eda6a69723f5d904e1720d0`
* Manifest `f91cd39a95acb825dfdac092413a9fe50e90616cb7b6b688234dcb759f428d45`
* Patched dylib `4b720b6dd7509069a1494112b9d83262a1ff789c9aea4f7f579a70c4bffc71ea`
* Cache tree `638a9299d650a78920bec40725930bb247f1b8b1126841765c625d50f7ebb536`
* Pipeline wrapper `cfacb28a2885301054765d0f1653dbfa2f326b4cfd050f5b53532d41af532628`

Follow `flmac-ramp` steps 1–62 through 034, neutral 11 s, verify Circle
light-speed instruction, Options ~0.20 s. Only from visibly highlighted Save
Game, Cross ~0.18 s once. Inspect prompt via socket capture. After release
and checks above, Circle ~0.18 for Back **or**, on a separate fresh grant,
Cross ~0.18 for New. Stop on unexpected prompt, refusal, overwrite risk,
hang, loss or freeze. Preserve logs, release inputs, socket quit, check G40,
worker end and PIDs. Never retry by overwriting a root.

**Restore is a separate test.** Require title-generated nonempty payload
beyond `sce_sys`, complete mount/write/unmount evidence, successful close
and verified snapshot of marker and entire `savedata/10000000/CUSA00575/`
tree. Reject links; hash relative names, sizes and bytes before and after.
Only test a second disposable copy, never the original. `a25993fd` supports
`scripts/play.py <scenario> --save-seed <run-name>` only for eligible
successful lift runs in that checkout's `build/play`, not arbitrary outside
paths, failed reports or an empty folder. Never invent success metadata.
Coordinate a dedicated direct-copy probe if required. A nonempty root does
not enable the current New chooser. Check actual Continue/Load, objective,
fresh controllable movement, intro and walk skipped, time to control, and
unchanged original. If another dialog is required, trace its shape first.

### Verified disposable copy procedure

Use the same launch block above, replacing only `ROOT`. For New the actual
`ROOT` was `/Users/chris/Projects/FLMAC-SAVE-local/new-ce592417-01/game`.
For the first restore, after validating the master tree and reserving a
previously absent private directory, use the following in a fail-fast shell.
Do not proceed if the destination exists, file types or link counts differ,
or either digest differs. `cp -c` requests a macOS clone, not hard links.

```sh
set -eu
umask 077
BASE=/Users/chris/Projects/FLMAC-SAVE-local
MASTER="$BASE/new-ce592417-01/snapshot"
RUN="$BASE/restore-ce592417-01"
mkdir -m 700 "$RUN"
ROOT="$RUN/game"
cp -cRp "$MASTER" "$ROOT"
```

Recheck both inventories, distinct inodes, marker, sizes, mtimes and SHA-256s
before launching. With cache isolation and supervisor in place, run the
`VK_DRIVER_FILES=…` command above from the same worktree; no build or
`--save-seed`. Stop on an unexpected selection, refusal or overwrite prompt.
Keep the disposable output separate and verify the master again after exit.

### Continue findings and next boundary

See [full restore evidence](FLMAC-SAVE-CHOICE.md) and the restore root's
`steps.jsonl`, `player.out.txt`, `game/run.log` and `game/captures/`.
Lead checked 007, 009, 018, 021 and original 034. Sony and Sucker Punch
logos repeated. Continue was highlighted by +17.68 s. After manual checks,
Cross ~0.18 at +54.02 → Georgetown 0% at +62.25. No separate Load or
extended opening movie observed. Flashlight still required: RLeft 0.20,
RUp 0.20, RLeft 0.24, RUp 0.16 with neutral releases and visual checks.
Camera response by +83.45; left-stick prompt, LUp 12 s at +119.85,
movement past the officer by +124.86. First confirmed light-speed prompt
at +135.021 (020) vs +361.639 on New (034): **226.618 s earlier**.
These include different observation delays; not a controlled FPS comparison.
One mount/unmount before input, no direct file-read trace. Supervisor 38205
and player 38227 exit 0, G40 true. First supervisor 38174 failed a wrong
inode assertion before any lock or player; the second invocation exceeded
the one-supervisor limit. Exactly one player ran. Validate the actual new
inode against the master, not a previous run's inode.

Lead recomputed the four-file fingerprint on original, snapshot and restore
after exit: identical. Windows independently reports the same partial shortcut
(`08473137`). Keep this as the common walking seed.

### Escape Docks boundary (`f93d58d3`, same executable)

`escape-ce592417-01/game` was another disposable copy. See the [full route,
commands and capture hashes](FLMAC-SAVE-CHOICE.md#visual-route-and-first-obstacle).
Continue → Georgetown +39.79 s, Circle +102.86, Escape Docks +112.27.
The first approach suffered in-game setbacks. From 026 back at the light,
`Circle+L-0.09/1~3.4` then `Circle+LUp~5` 3.83 s later cleared the rooftop
and canoe rack. `Circle+L-0.33/1~2`, `RLeft~0.45`, neutral through aerial
transition; camera correction not proven necessary. Lead verified 035 and
037: Evade the Police at +260.81 s in brick courtyard under searchlight.
Only startup mount/unmount; no automatic write through quit +285.77 s.
Same four-file fingerprint, G40 passed. No later snapshot. Short exploratory
walk/dash 13.66/12.54 FPS, not a controlled comparison.

### City menu boundary

`city-ce592417-01/game`: fresh profile, not a restore. After a setback,
`Circle+L-0.09/1~3.4` followed 3.87 s later by `Circle+LUp~5` led over
the roof and right of the canoe rack into the aerial transition. 051 at
+489.60 s showed Evade the Police. Lead verified 052 at +500.45 s:
**MAP**, Georgetown 0%, Two Years Earlier / Evade the Police. Cross here
places a waypoint, not a save. Supervisor stopped deliberately. No dialog,
mount, autosave or save file. Player 0 and G40 true.

`city-options-ce592417-01/game`: reached Evade the Police +459.64 s. Lead
verified `048-map.png` (+471.36 s) actually shows **Options directly**, Save
Game highlighted and L2 Challenges. The supervisor wrongly required Map
first and stopped without selecting Save Game. Eight calls, no faults, no
dialog, mount or files. Player exit 0, supervisor 1, G40 true. No city
snapshot. This was a supervision error, not a title refusal.

No retry allocated. Keep the original common walking seed. Any future
city probe must accept direct Options or Map with **L2 Options** followed
by one L2 tap and release. Never press Cross on Map or L2 on Options.
Require highlighted enabled Save Game and all prior fresh-New gates.
Verify any candidate by independent fresh-copy Continue. Next priority:
measure exposed recorder work separately from Windows' source observer.

## CI at city menu checkpoint

`37b62e25`, `f05ebdba`, `2d6a1063`, `f69a66a3`, `a25993fd` and `3dd183a1`
green. `ce592417` 49156630586, `34a7961b` 49158017273 and `1513c631` 49158500668
green. `cf323c6e`, `cd895627`, `f93d58d3` and `b209dd7a` green; `bf3d033f`
queued at inspection. Check current exact SHA with `gh run list --repo ChrisColeTech/psxrs
--branch flmac-save-dialog --limit 6`. No promotion based on this snapshot.
