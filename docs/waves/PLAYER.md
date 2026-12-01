# W-PLAYER: the stop panel, sticks through the control pipe, and missing functions

Branch `wave-player`, from main b821eb6.

## Plan (written before the code)

1. **The stop panel after frames.** First a real-window test on the unchanged code, then the
   panel presented through the swapchain by a thread of its own, if the swapchain is the cause.
2. **Sticks and triggers** through the control pipe, tested as far as `scePadRead`.
3. **Functions.** A new static import diff of each source. Then batches: G14's items,
   Neptunia's small functions, those that most titles need, and X8's gaps.

## 1. The stop panel

**Cause (proven on a real window, with the player's code unchanged).** The same quiet window
showed its painted panel before its first frame, its frames while they went on, and **the last
frame after the stop**. `run.log` shows that the window had been given the reason by then. So a
window that has had a swapchain shows the swapchain's picture, and not what GDI paints.

**Fix.**

- The window's painter draws into memory (`front`, `canvas.rs` and `paint.rs`). The picture is
  copied to the window, as before. Once the run has stopped and its swapchain covers the window
  (a blank flip is enough), each paint also hands it to the host.
- `gpu::Host::show_panel` presents it through the swapchain from an image of its own, at the
  window's size. From then on, frames and blank flips are not shown or counted, so a late one
  cannot cover the panel. A late frame still becomes the last frame that captures give.
- A thread presents it (`cli/play/panel.rs`), so **the window's thread never waits for the
  device**. It shows the newest picture, and tries again every 250 ms while the window cannot
  show it (it is minimised, or its size has just changed). It waits a second at most for a back
  buffer. The first error (a lost device, for example) ends the thread, and is printed on
  stderr. `status` and `run.log` then say so. The panel is still painted with GDI, and is likely
  hidden, so the reason is in the logs.
- A resize, fullscreen or a change of DPI repaints the window, and so shows a new picture.
- **Text.** It is as large as the screen's scale asks (20 pixels at 96 DPI), and made smaller, down
  to 14 pixels, so that all of it fits. The icon gives up space first, down to a quarter of the
  window or its own height, and is hidden if there is still no room. If the text does not fit at
  14 pixels, its middle is cut, and its last 400 characters are kept (the log's path is there).
  This also changes the panel's look before the first frame. The F1 help's text was not changed.
- **The reason is whole, with the log's full path.** A missing function's details were left out
  before, and a normal run's log was only "beside the game". If the run's thread panics, the
  panel now says so; before, it went on saying that the game was running.
- **`status` has a new line, `window_shows`,** before the `test_run` lines: `panel`, `frames`,
  `last_frame (...)` or `panel (the run has stopped; captures give its last frame)`. Changes are
  also logged. Captures still give the last game frame once there is one, and not the panel.

The player's host has no code for one console only, so PS4 and PS5 runs, and every kind of end
(the guest's exit or crash, or a refusal), take the same path: the run's thread ends. **No title
was run.**

### The window test

`crates/build/tests/stop_panel_window.rs`, opt-in, each scenario in its own process. Use it only
when no title, game or device test is running. It does not look for games other than
`lift-image.exe`, or at the GPU. Like `test_run_window`, it ends itself (exit code 99) if the
foreground window changes. From the repository, in PowerShell:

```powershell
(Get-Process -Id $PID).PriorityClass = 'BelowNormal'; $env:PSXRS_STOP_PANEL_WINDOW = 'frames'; cargo test -j 4 -p cli --test stop_panel_window a_run_that_stops_after -- --nocapture; Remove-Item Env:PSXRS_STOP_PANEL_WINDOW
```

For the other scenario, use `no-frames` and `a_run_that_stops_before`. Each ran once (GPU 1,
1280 x 720 window, 288 DPI), and the captures of the stop and both resizes were looked at:

| Capture (`PrintWindow`) | Unchanged player code | Now |
|---|---|---|
| before the first frame | 390 text texels | 10,497 (larger text) |
| while frames go on | 0 | 0 |
| **after the stop** | **0: the last grey frame** | **48,380: the panel** |
| after a late frame and a blank flip | - | 48,380 |
| after 50 repaints and a DPI message | - | 48,380 |
| made smaller (864 x 397), then larger (1664 x 847) | - | 10,815, then 48,380 |
| the last game frame (as the player captures) | - | 320 x 180, grey |
| a stop with no frame | - | 10,497 running, then 48,380 |

The "unchanged" column is an earlier version of this test, with no panel code, run in this
worktree before any product file was changed. The run's end in the test is made up: a refused
flip, then the stop. **Not tried:** a real fullscreen switch, a real move to a screen with
another scale, a minimised window, a device that is really lost (the thread's handling of the
error is tested without one), and the player's own `RunHost`, which the test's host copies.
