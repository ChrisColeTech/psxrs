# ML — the launcher on macOS: list, build through psxrs-build, the minimal `.app`

Wave doc (docs/13 §4.8, §5.1 ML, §8). Branch `ml`, base `95d6ba71`. The process backend
(`macos_process.rs` `proc_listpids`/`proc_pidpath`/`kill`, shared `unix_tree.rs`, the `mod.rs`
split) is already committed (`ae5ac6a2`, `c7146036`; 67 tests / 0 failures). This wave finishes the
integration and packaging:

1. list + build + start on the Mac (the ML gate): the launcher lists the two dumps, builds First
   Light through the real `psxrs-build` (M5a toolchain), starts the build — without writing into a
   dump;
2. the minimal ad-hoc-signed `.app` wrapping the player (D-M2, §8), which the launcher uses to
   launch/relaunch a running game;
3. the `launcher-macos` CI job (docs/13 §7, `docs/13:1369-1370`).

## Expected files

| File | Change |
|---|---|
| `launcher/src/constants/engine.rs` | fix `PSXRS_IMAGE` to the host-suffix name; add the `games/` root constant and `PSXRS_GAMES_DIR` |
| `launcher/src/constants/bundle.rs` | new: the `.app` directory names, `Info.plist` keys and values |
| `launcher/src/model/build_layout.rs` | macOS default build root = `games/`; drop the `psxrs/` level |
| `launcher/src/model/game.rs` | `app_bundle()` / `app_executable()` (macOS) |
| `launcher/src/services/app_bundle.rs` | new: `ensure()`, the bundle's `Info.plist` and symlinks |
| `launcher/src/services/mod.rs` | declare `app_bundle` (macOS) |
| `launcher/src/constants/mod.rs` | declare `bundle` (macOS) |
| `launcher/src/flows/play.rs` | launch through the `.app` on macOS |
| `launcher/src/bin/fake_engine.rs`, `launcher/src/bin/fake_engine/psxrs.rs` | write the host-suffix image name |
| `launcher/src/model/layout_tests.rs`, `src/services/sources_tests.rs`, `src/services/services_tests.rs`, `tests/common/mod.rs`, `tests/relink.rs`, `tests/engines.rs` | tests for the new layout and image name |
| `.github/workflows/ci.yml` | the `launcher-macos` job |

## The build-location fix (docs/13 §6, Q-M1)

`build_dir_for` (`model/build_layout.rs`) built into `<Build location or source parent>/psxrs/<name>`
(§4.8), so a dump at `/Users/chris/games/inFAMOUS-First-Light/CUSA00575` built to
`/Users/chris/games/inFAMOUS-First-Light/psxrs/<name>` — outside the dump, but not under §6's
`games/`. §6.2 fixes this: on the Mac the default Build location becomes `games/`, and Q-M1's
sub-question — does the `psxrs/` level stay under `games/` — is answered here **drop it**: builds go
to **`games/<name>`** (§6.3's `games/FirstLight/` layout), matching `--outdir <dir> -o <name>` →
`<dir>/<name>_data` with no `psxrs` namespace.

- `games_root()`: `PSXRS_GAMES_DIR` (absolutised), else the `games` folder in the repository root
  (`CARGO_MANIFEST_DIR`'s parent = the root workspace that holds `launcher/`; §6.3 "default
  <repo>/games"). The root `.gitignore` already lists `/games`.
- On macOS `build_dir_for` returns `join(base, output_name)`; elsewhere the existing
  `join(join(base, "psxrs"), output_name)` is unchanged, so the Windows launcher keeps its layout
  (macOS is additive, §0 non-goals). The Windows `psxrs/` level (`BUILDS_FOLDER`) stays for
  `delete_build`'s empty-folder cleanup and the non-macOS path.

## `PSXRS_IMAGE` (docs/13 §4.8: "follows §4.6's naming")

The launcher's `engine.rs:16` hardcoded `PSXRS_IMAGE = "lift-image.exe"`, but the build crate names
the image `lift-image.dylib` off-Windows (`crates/build/src/constants/host.rs:14`). `has_build`
(`services/build_facts.rs:18`) checks that file, so a real Mac build would never register as
playable. It becomes the same host-suffix name (`lift-image.exe` on Windows, `lift-image.dylib`
elsewhere), and the fake engine and the test fixtures follow it so the build tests pass on both
hosts.

## The minimal `.app` (D-M2, §8)

Each built game's player is wrapped in a minimal `.app` in the build folder. The player is the bare
Mach-O copy `psxrs-build` writes (`crates/build/src/cli/build.rs:107`), linker-signed ad hoc by the
Apple linker — **no separate `codesign`** (D-M2/§4.5). The bundle holds no copy of the game data:

```text
<build_dir>/<name>.app/
  Contents/
    Info.plist                          # CFBundleExecutable <name>, com.psxrs.<name>, 14.4 min, Retina
    MacOS/
      <name>            -> ../../../<name>            # the player (symlink)
      <name>_data       -> ../../../<name>_data       # the lift package (symlink)
      <name>_data.host  -> ../../../<name>_data.host  # run.log / psxrs.ini, real place (symlink)
```

Why symlinks, not copies, and why the `_data` link is required — measured on this Mac (2026-12-07,
throwaway C in the session scratch folder, not the repo):

1. **`_NSGetExecutablePath` (Rust `current_exe`, what the player's `main.rs` uses) returns the
   *launch* path, not the resolved target.** A binary exec'd through a symlink inside
   `Contents/MacOS/` reports itself as `…/Contents/MacOS/<name>`, so the player's package discovery
   (`crates/build/src/main.rs:20-32`: `<current_exe().parent()>/<name>_data`) looks inside
   `Contents/MacOS/`. The `../../../<name>_data` symlink makes that resolve; the `_data.host`
   symlink (and pre-created target) keeps `run.log`/`psxrs.ini` in `games/<name>/<name>_data.host`
   (§6.3), not inside the bundle.
2. **`proc_pidpath` (the cross-process syscall `macos_process.rs` uses) *does* resolve the symlink**
   back to the bare player. So `find_running_games` and `request_close` — which match by the
   player's full path — keep matching `g.executable()` unchanged; the launcher's running-watch and
   Stop need no change.
3. **`open <name>.app` accepts an unsigned, symlinked-executable bundle** (verified: LaunchServices
   launches it; no `.app` seal is applied — local runs only, D-M2).

The launcher's `play` (`flows/play.rs`) calls `app_bundle::ensure(game)` and launches the bundle's
executable (`game.app_executable()`) instead of the bare player, keeping PID tracking via
`launch_detached`. `ensure` is idempotent: it writes the `Info.plist` atomically, recreates the
three relative symlinks (`../../../`), and pre-creates the real `<name>_data.host` folder.

## Values (no `reference-matched`; these are plan-defined)

The `.app` and `games/` layout are plan-defined (docs/13 §6, §8), not console behavior, so nothing
carries a console `reference-matched` tag. `LSMinimumSystemVersion` `14.4` is the plan's proposed
floor (Q-M5, still open); `com.psxrs.<name>` is this wave's chosen bundle identifier, from the
output name (lower-cased, non-alphanumeric → `-`).

## Deferred / unproven

- Actually running the game from the `.app` waits on the single-process runner (M5b) and M6/M7: the
  ML gate builds and starts the *build*, and the `.app` is proven structurally (unit tests) and from
  the launch mechanics above, not by a visible frame.
- The `.app`'s TCC identity for Screen Recording is not exercised (in-process capture needs no
  permission, docs/13 §4.4).
- Relocating a release (`dist/psxrs`) and its `games/` root is §8's release lane, not this wave;
  `PSXRS_GAMES_DIR` overrides the root.
