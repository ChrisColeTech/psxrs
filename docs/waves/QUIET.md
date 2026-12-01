# W-QUIET: test runs that leave the owner alone

Branch `wave-quiet`, from main ad876ed. Run 37 was taken over by the owner's controller, and every
test window takes focus, shares `psxrs.ini` and overwrites `lift-run.log`.

**Plan:** silent audio first, as its own switch (the lead's order), then the window's test mode
(`play --test-run <folder>`), which turns silent audio on. Expected files: `os/src/audio_out/silent.rs`
and its registration, `build/src/cli/run_args.rs` and the lines that pass it on; then `front`,
`input`, `cli/play*` and `scripts/`.

## Test runs (`--test-run <folder>`)

`psxrs-build play <package> --test-run <folder>` (also `lift-run`, headless). Off by default, and
then nothing changes. **Start it with `CREATE_NO_WINDOW`.** psxrs-build and the guest are console
programs. A program started without a console that it can share gets a new console window, which
takes the focus. psxrs-build cannot stop its own, because Windows makes it before any of its code
runs. The guest's it can: with no console at all, a test run is refused by name before it starts
anything. Normal play is not changed.

- **Input.** The function that opens the pads is never called and there is no polling thread, so
  XInput and HID are not touched: no read, rumble, light bar, trigger, motion or touch pad. Keys
  and mouse presses are dropped before the code that acts on them. The close button, Alt+F4 and
  the pipe's `quit` work. The pipe works as before: buttons (L2 and R2 among them) and touch,
  and since W-PLAYER sticks and part-pressed triggers (PLAYER.md). (In a normal run Alt+F4 did
  nothing, because the window kept the key from Windows. Fixed apart, as nxrs does it: only
  Alt+F4 goes on to Windows. Alt alone or F10 would open the window menu and hold the keyboard.
  Every other key does what it did, keys pressed with Alt included.)
- **Window.** `WS_EX_NOACTIVATE` and `WS_EX_TOOLWINDOW`: no taskbar button, not in Alt+Tab, no
  minimise, maximise or sizing. It is first shown by `SetWindowPos` at the bottom without
  activation; `ShowWindow`'s first call can follow the process's start-up settings instead. Each
  change of place is sent to the bottom without activation. A click is answered `MA_NOACTIVATE`; a
  press on the caption (which Windows would activate for) does nothing. A minimise from outside is
  undone by the window's timer, without activation; the swapchain is not changed. It is never
  fullscreen. The pipe's `focus` is refused by name, and there is no fullscreen command. The front
  has no splash, dialog or taskbar flash, and help is F1 only. Windows' own error dialogs are
  turned off for the run and the guest. **Another program can still activate the window**; that is
  logged and counted as use.
- **Files.** The folder must be a full path, and new, empty or an earlier test run's
  (`psxrs-test-run.txt`, locked while in use). It may not be or hold the folder beside the
  package, and may not be, hold or be in the package, its source or `%LOCALAPPDATA%\psxrs`.
  Links are followed. `PSXRS_RUN_DIR`, `_METRICS`, `_SAVE_DIR` and `_DATA_DIR` are refused, and
  dump folders must be in the folder (`PSXRS_X6_FRAME_DUMP`, `PSXRS_X6_SUBMIT_DUMP`,
  `PSXRS_AGC_DUMP`). In it: `psxrs.ini` (loaded and saved), `run.log`, `lift-run.log`,
  `metrics-<pid>.csv`, `captures`, `savedata`, `data` and `temp` (`/temp` and `/temp0`). The
  pipe's `capture` refuses a path outside it. Not covered: links made inside these folders
  after the check, and the graphics driver's own shader cache.
- **Sound.** Silent, unless `--sound` is given.
- **Log and status.** `run.log` starts with these rules and each place (`lift-run` prints them on
  stderr). `status` ends with `test_run <folder>`, `test_run_used <n>` (presses, keys, window
  commands and focus), `test_run_audio silent|on` and `test_run_window <handle>`.

nxrs's `NXRS_NO_ACTIVATE` only shows its window with `SW_SHOWNOACTIVATE`. Nothing was ported, so
there is no `PROVENANCE.tsv` row. The stop text names the run's own `lift-run.log`. Since W-PLAYER
a stopped run's panel is shown over its last frame, and `status` has a `window_shows` line.

### What a run agent uses

**Wait for the window test below before playing a title this way.** The host must be built from
this branch or later, and the four `PSXRS_` folder variables above must not be set. From the
repository, in PowerShell:

```powershell
$env:PYTHONDONTWRITEBYTECODE = '1'
py scripts/quiet_play.py <full path>\psxrs-build.exe <full path>\<package> --folder <full path>\<new folder> --seconds 120 --every 10 --at 20 "press Cross~0.1"
```

The script starts the player with `CREATE_NO_WINDOW` at Below Normal, and goes on only if `status`
shows a silent, unused test run in that folder and the foreground window has not changed. If it
changes while the player starts, or anything else is wrong, the script stops. It looks at `status`
and the foreground every quarter of a second, and stops if the window was used or came to the
front. At the limit it sends `quit`. If that is ignored for 10 seconds it ends its own player
through the handle it started it with, and the player's job ends the game's process. If the
window was used, or that cannot be known, it leaves the player running and prints the command
that closes it: `py scripts/quiet_play.py --close <pid>`, which only asks, and only a test run.
**It has no way to stop the player if the script itself is ended.** It was run only against a
pretend player without a window (`py -m unittest test_quiet_play`, in `scripts`), and the
foreground window was faked there. It was not run with `psxrs-build`, because `play` opens a
window.

Headless, for titles that need no window. Start it with `CREATE_NO_WINDOW` too, and give it a time
limit of its own:
`psxrs-build.exe lift-run <package> --test-run <full path>\<new folder>` with
`PSXRS_X5_CONTINUE=1`.

### The window test

W-QUIET did not run it (run 37 was open through the wave). **W-PLAYER ran it once, and it passed**
(2026-12-01, 7.2 s, GPU 1 idle, no title or game; a debug build with W-PLAYER's changes, which add
the sticks and triggers to the test). The foreground window did not change. Run it with no title
or game running and GPU 1 idle (look at `nvidia-smi`). From the repository, in PowerShell:

```powershell
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'; $env:PSXRS_TEST_RUN_WINDOW = '1'; cargo test -j 4 -p cli --test test_run_window -- --nocapture; Remove-Item Env:PSXRS_TEST_RUN_WINDOW
```

It opens two windows at the
bottom of the window order, without activation: the test run's (1280x720 with changing grey
frames, GPU 1) and a plain one that covers it. They can be seen where nothing is in front of
them. It is skipped while a `lift-image.exe` runs, but **it does not look for other games or at
the GPU**. If the foreground window changes, even because the owner switched, it ends itself at
once with exit code 99. It only posts messages to its own window. It checks:

- `status`: unused, silent, no focus, not fullscreen and no pads; `focus` is refused, and XInput's
  library is never loaded;
- posted keys (Escape, F1, F3, F11, X), a click, a press on the caption, minimise and maximise
  commands: none reach the host, the window stays, and all nine count as use. The pipe's Cross
  does reach it;
- the pipe's sticks and triggers reach the host, and nothing else moves them;
- a click's activation is refused, and raising the window leaves it below the one covering it;
- covered: frames go on and the captures change, both with `PrintWindow` and with the last frame;
- a minimise is undone, and then frames go on and the last frame changes (not tried with
  `PrintWindow`), with the window still behind;
- the shared `psxrs.ini` stays byte for byte the same, and the run has its own.

The old code was not used for a failing run of the window test, because that would open a window
that takes the focus. The other new tests call functions that the old code does not have.

## Silent audio (`--silent-audio`)

`psxrs-build lift-run <package> --silent-audio` and `psxrs-build play <package> --silent-audio`.
Off by default. Before the game's process starts, stderr has
`audio is silent: --silent-audio was given, ...`. It is an argument because a psxrs-build that does
not know it, or a misspelt one, ends with exit code 2 instead of playing sound, which an
environment variable would not do. A built player or `psxrs-lift-run.exe` takes the same arguments
(`<name>.exe play <package> --silent-audio`); started with none, it plays as before.

| Path | How it reaches a device | In silent audio |
|---|---|---|
| AudioOut ports (main, music, voice, personal, **controller speaker**, the two special types) | `AudioHost::open` | `silent_audio()`; the device host is never made |
| Movies (AvPlayer) | it does not: Media Foundation's source reader decodes to PCM in the title's memory, and the title plays it on a port | as ports |
| Ngs2 | it does not: it renders into the title's memory | as ports |
| Voice chat, microphone, Audio3d, AudioOut2 | not implemented: no handler, so a title that calls one stops by name | nothing to silence |

`waveOutOpen` in `os/src/services/platform/audio.rs` is the only call in the workspace that can make
a sound, and a test reads the sources to keep it so. The native backend's developer program
(`native-run`) has no switch and still opens the device.

A player's `lift-run.log` begins with the same line, written before its window opens; the run's
end is added after it. Without the switch the file is written only at the end, as before.

**Timing.** A write returns when at most `depth(frames)` buffers wait, the device's own rule
(1c017c4), now shared. The clock's rules are in `silent.rs`. Not imitated: a device's opening time,
its first buffer's delay, and its reporting buffers a few at a time. So single writes return more
evenly than a device's. The progress line's "devices opened" counts the silent streams.

**Against a real device: not compared now**, because that needs a device. The recorded number
(1c017c4) is 1.99 s for 2.00 s of 256-frame buffers. These rules give 1.957 s: the 375 buffers less
the 8 that may wait. What makes up the 0.03 s was not looked into.
