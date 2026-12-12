# FLWIN-HOOK — First Light's frames-ahead hooks on Windows (two frames in flight)

## Scope

- Base `c2b48b50` (issref, ISSREF.md item 3) with `origin/gameplay-60fps` merged (`09c940d1`);
  branch `wave-flhook`; worktree `D:\Projects\psxrs-flhook`.
- Owned: `crates/build` (`cli/lift_run` `frames_ahead*`, `lift_protocol` slot workers and the
  new hook route, `lift/runner_c.rs`, `lift/runner_transport_c`, `lift/title_hooks*`,
  `services/platform/slots*`, `constants/slots.rs`), the translator's hook emit if needed, their
  tests, this document. Not owned: `crates/gpu` (wave-flfix).
- GPU: bus 02 for correctness and picture runs; bus 04 timing A/Bs only on a slot from the lead.
  Build `games\FirstLightHook` (a copy of `games\FirstLight`); `games\FirstLight` untouched.

## What exists

The Mac branch emits `lx_hook(c, id)` at five sites of CUSA00575 01.04 (`lift/title_hooks*`,
`translator/src/emit_hook.rs`: registers spilled to `Cpu`, the call, registers filled back,
`if(c->halted)return;`, a jump to the resume address on 1). The hooks themselves
(`cli/lift_run/frames_ahead*`) reach the guest through three things: `os::GuestAccess` memory,
a guest function called on the hooking thread (the third ring slots from the game's pools, the
held frees), and the wait for the GPU work queued so far. On the Mac the single-process image
calls them in-process (`runner_macos_c/transport.rs`, `services/platform/lift_image/serve.rs`).
On Windows `lx_hook` answers 0 (`lift/runner_c.rs`) and `frames_ahead` is not compiled.

## Plan

1. **The message: a hook over the thread's import slot.** The slots (protocol 2) already carry a
   guest thread's import and, while it waits, the host's calls of guest functions on that same
   thread (`words::CALL` / `words::RESULT`, `slot_callbacks.rs`). A hook is one more kind of
   post: `index = words::HOOK` (`u32::MAX - 1`), `integers[0]` the hook id, the sixteen general
   registers in the slot's sixteen vector words (`xmm`, 128 bytes; the layout does not change).
   The host answers `INTEGER` with the hook's answer (0 or 1) and writes the registers back into
   the same words first; `ERROR` ends the thread as a failed import does (`lx_ending`). While it
   waits the thread serves `CALL`s exactly as an import does, so the hook's guest calls run on
   the hooking thread with its stack, fs and TLS. MXCSR is not sent: no hook reads or writes
   floating-point state, and the runner's MXCSR stays in its own process.
2. **Runner side** (`lift/runner_transport_c`): `lx_hook` moves from the header (where it
   answered 0) to a `hooks!()` part after `slots!()`. Without slots (a test's own host over the
   pipe) it still answers 0, so the guest runs its own code. A callback that halts leaves
   `c->halted` set, and the emitted `if(c->halted)return;` honours it.
3. **Host side**: `frames_ahead` compiles on both platforms; its default comes from the patch's
   platform setting (`windows: false`); `PSXRS_FRAMES_AHEAD=1` turns it on, `=0` off, and the
   mode switches (`PSXRS_FRAMES_PARTICLE_WAIT`, `PSXRS_PARTICLE_JOIN`, `PSXRS_FRAMES_COPY`,
   `PSXRS_FRAMES_FREE_RING`) are the same. The Windows run builds `frames_ahead::Guest` from the
   run's `Access` (the host's guest-memory access, already `os::GuestAccess`), the graphics
   device's `settled`, and a guest call that goes to the hooking thread's slot (the slot worker
   that serves the hook names its slot's callbacks for the hook's duration). The slot worker
   sends a `HOOK` post to the hook and answers it; no hook installed answers 0.
4. **Tests** (default run, seconds): the slot message round-trip through `Slots` with a fake
   runner thread (registers out and back, the answer, an `ERROR` without a hook, a guest call
   in the middle whose halted result is honoured); a frames-ahead hook served through a fake
   runner (the wait site moves rbx to N-2). Opt-in `PSXRS_LIFT_PROBE`: the real C runner's
   `lx_hook` against the Rust slots.
5. **Build**: copy `games\FirstLight` to `games\FirstLightHook`, lift/relink there with this
   worktree's release `psxrs-build`; the lift log must name "frames ahead for CUSA00575: 5 hooks"
   and only the chunks holding the five sites recompile.
6. **Runs** (bus 02): `firstlight-play` with `PSXRS_FRAMES_AHEAD=1` and `=0`, 340 s, sheets
   compared (smoke and particles at the boat and the pier), the run log's "frames ahead: two
   frames in flight" and "third slots ready". A 10-minute walk if the 340 s runs are clean.
7. **Timing**: interleaved A/B on bus 04 on the lead's slot; until then fps only as seen.

What would disprove it: the hook's guest call deadlocking against the thread's own import slot
(the call is served by the same worker, as callbacks are now); a hook from a thread that has no
slot yet (the post opens it as an import does); the particle settle waiting for work the guest
thread itself must submit first (the Mac runs the same wait).
