# W-HOST - the game's FPS in the title, and a host-only relink

Base `831296a`, branch `wave-host` (psxrs) and `PSXRELINK` (the nxrs launcher). The contract is docs/03 section 8.

## 1. FPS in the window title (`ecefa5c`)

`<game> - psxrs  |  14.2 FPS`, once a second, as nxrs shows it.

- The presenter counts a frame when the swapchain accepted it. `Host::flips` could not be used: it is raised before
  the flip is checked, so a refused flip counts, and a present on a minimised window or an out-of-date swapchain
  returns without showing anything. A blank flip (no buffer) is not a frame. A minimised window reads 0.0.
- The count is an atomic outside the presenter's lock, so reading it never waits for a present.
- The window's timer samples it and posts a message, whose handler sets the title. `status` and metrics use the same
  numbers. The first rate appears a second after the first frame; the rate goes when the run's thread ends.
- Checked on a real window with synthetic frames on GPU 1 (`crates/build/tests/title_fps.rs`, `PSXRS_VULKAN=1`): at
  20 presents a second, `PrintWindow` showed `20.0 FPS`; then 0.0 stalled, and none once stopped. Fullscreen and a
  game were not run.

## 2. `psxrs-build relink`

- **Host code:** the player and `psxrs-lift-run.exe` are copies of psxrs-build; the runner is in `lift-image.exe`. A
  native build has none.
- **Are the kept objects right?** Each object's name is its cache key, and the package keeps its sources, so every
  key can be worked out again without a record. The dispatch table's fixed part is compared without its rows for each
  function (and `{0x` rows, which W-LIFT7 adds), so a table with data from the translation can still be checked.
- **Older builds:** `manifest.json` did not hold the entry point or the import addends. They are read from `runner.c`.
- **A running game:** Windows renames a running program's file without an error, so the files are opened without
  sharing anything but delete, and held while they are moved.
- **Timings** (small real builds, debug psxrs-build, other agents running): host only 49 and 67 ms; runner compiled
  and linked 0.9 and 1.3 s for one image, 0.9 and 1.7 s for two DLLs. No title was relinked.

**Which existing builds can be relinked** (read-only check, `PSXRS_RELINK_CHECK`, on the 16 packages in the
worktrees' `target` folders): **none with main's tool.** Each needs one full build. The ones that get as far as the
header check fail it: the three Neptunia packages below and `tetris-lift-2` predate W-LIFT6's `LX_TAIL` (`0deb2e3`);
the others' differences were not looked at. The rest have a `runner.c` without addends, or none. In a scratch copy
with the translator and the runner from before W-LIFT6, Neptunia `-28`, `-34` and `-35` pass every check (190
objects each, 9 to 13 s in a debug build); that run did not link them. W-LIFT7 changes `Cpu`, so every build from
before its merge will need a full build too.

## 3. The launcher (`b70ef92` on `PSXRELINK`)

Relink host in the card menu, and `--select-title "<title>" --relink`, run the chosen psxrs-build's `relink` for a
psxrs game. It can run when that psxrs-build's `contract` lists the verb; whether the objects can be used, psxrs-build
says when it runs. The real launcher, headless on scratch data: with this psxrs-build it printed and logged the
refusal of a made-up build, with item 1's it said that there is no relink, and neither changed the build. A relink
that succeeds was run only with the fake engine, and the window was not looked at.

## Notes

**For the merges:**
- W-LIFT7 adds an argument to `function_table`: update `lift/relink/kept.rs` and `lift/tests/relink_package.rs`. It
  also edits `CORE_SYMBOLS` in `split_link.rs`, next to a change here. `MESSAGES` in
  `lift/tests/relink_protocol.rs` must change, and `PROTOCOL` rise, if a runner message changes.
- A5's `services/host.rs` is over 200 lines in its worktree.

**Files in other areas (small additions):** `crates/gpu/src/services/{host,mod,shown}.rs`,
`platform/present/{mod,swapchain}.rs`; `crates/build/src/cli/lift_run.rs` (the protocol check) and
`lift_run/graphics.rs`; `lift/{mod,model,cache,toolchain}.rs` and `toolchain/split_link.rs` (the record, the cache
key, shared link flags, and the executable's link as its own function); `lift/relink/` and its tests are new.
