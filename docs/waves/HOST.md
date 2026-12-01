# W-HOST - the game's FPS in the title, and a host-only relink

Base `831296a`, branch `wave-host` (psxrs) and `PSXRELINK` (the nxrs launcher).

## Plan

1. **FPS in the window title**, as nxrs shows it: `<game> - psxrs  |  14.2 FPS`, once a second.
   - `gpu`: the presenter counts a frame when the swapchain accepted it. `Host::flips` cannot be used: it is
     raised before the flip is checked, so a refused flip counts, and a present on a minimised window or an
     out-of-date swapchain returns without showing anything. A blank flip (no buffer) is not a game frame.
     The count is an atomic outside the presenter's lock, so reading it never waits for a present.
   - `front`: `FrontHost::frames` (the count, and whether the run is still going), `model/frame_rate.rs` (the
     rate), the title text, and a message posted to the window, whose handler sets the title.
   - The control pipe's `status` and the metrics rows take the same two numbers; the columns do not change.
2. **`psxrs-build relink`**: replace the host parts of a finished build without translating or compiling a
   chunk, all or nothing; refuse, with the reason, when the kept objects are not valid for this tool.
3. **The nxrs launcher's Relink host** for psxrs games.
4. docs/03 and the launcher's help text.

Files in other waves' areas (additive only): `crates/gpu/src/services/host.rs`, `services/mod.rs`,
`platform/present/mod.rs` and `swapchain.rs` (A5's crate); `crates/build/src/cli/lift_run/graphics.rs`.
