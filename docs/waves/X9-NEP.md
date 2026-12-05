# X9-NEP — Neptunia (CUSA29604) to the playable bar

Branch `wave-nep` from `gameplay-60fps` @ `7d74e32a`; bus 04. Baseline run
`build\play\20261204-162128-final-nep2` (package `neptunia-slots-new`).

## 1. The crash at 467 s (`scePthreadCreate` answered ERROR)

**Cause.** The runner never reused guest thread ids: `spawn_guest` took
`InterlockedIncrement64(&next_thread)` and refused once it reached `LX_THREADS` (256). Every
`scePthreadCreate`, and every host `INVOKE`/`FUNCTION` callback (each runs on a guest thread of its
own), used one id up for good, joined or not. After about 254 of them in the run, the next
`SPAWN` answered `ERROR`, and the import failed on the tutorial pop-up's thread creation.

**Fix.** Ids are a pool:
- `spawn_guest` takes the next free entry (no handle) round-robin from 2, so a just-freed id is
  the last to come back.
- An entry is freed by `JOIN` (as before), by a detached thread as it finishes, and by `DETACH`
  of a thread that has already finished (now under `thread_lock`).
- A reused id starts clean: `setup_tls` zeroes the thread's TLS block before the image's init
  data goes in (its `.tbss` part was left from the last thread).
- Import slots: the runner reopens the slot's events for the new thread (`slot_ready`); the
  host's door now reaps a slot's finished worker and starts a new one when the slot is in use
  again (it used to start one per slot for the whole run).
- Host records: a joined or exited thread leaves the created-threads set too.

Guard: `runner_slots.rs::slot_ids_are_reused_past_the_thread_limit` (probe) runs more calls than
`LX_THREADS` through spawned guest threads over the slots.

## 2. Combat frames at ~33 ms

**Cause (frame rows of the baseline, 330–467 s).** Every one of the 472 frames over 25 ms followed a
present-to-present interval of about 16 ms, and none sat between 20 and 28 ms: the frame after
a late one waited two vblanks. The flip pacer (`os/video_out_flip/pacing.rs`) let a flip complete
when one interval had passed since the last completion. A late frame completed at its present,
in mid-vblank; the next frame, done 16 ms later, was due neither at its present nor at the next
tick (16.4 ms after a mid-vblank completion is still under 16.683), so it took the tick after.

**Fix 1: count vblanks.** A flip may complete at its present once `rate + 1` vblanks have
ticked since the last completion (the interval since it still applies when nothing ticks). Each
completion takes a vblank of its own, so a title still never runs faster than the console.
Tests: `video_out_pacing.rs` (the late-frame case against the old rule, one vblank per
completion over 2,000 random frames at rates 0–2).

**Fix 2: the host fps limit (owner ini `fps_limit=60`).** With the 33 ms frames gone, frame
times sat on a half-millisecond grid around 17.0 ms. A new `limit` renderer phase timed the
limit's wait at 1.0–1.5 ms a frame, before the flip was handed back. Its waits were
condition-variable timeouts, granular to the system timer and up to 1.5 ms late; it now sleeps
in high-resolution slices (`gpu/services/pacing.rs`, test `waits_end_at_their_deadlines`). A
one-frame slack for the limit was tried as well and dropped: no measurable gain for Neptunia.

**Tetris regression found and fixed.** A first version recorded a completion that the interval
allowed just before a late vblank tick (the tick thread fires ~0.3 ms after each ideal time)
into the coming vblank; Tetris, presenting on the limit's 60.000 Hz grid, then skipped a
vblank every few frames (`20261204-175228-tetris-nep`: 56.5 fps, p95 25.0 ms). The count is
now recorded as it is (test `a_late_tick_costs_no_vblank`).

| Run (bus 04, combat rows 330–467 s) | median | mean fps | p95 | p99 | frames > 25 ms |
|---|---:|---:|---:|---:|---:|
| baseline `20261204-162128-final-nep2` | 16.998 | 55.8 | 31.2 | 33.3 | 472 |
| pacing (fix 1) `20261204-165530-nep-pace` | 17.000 | 58.4 | 18.9 | 20.6 | 17 |
| with slack (dropped) `20261204-173755-nep-final` | 16.759 | 59.2 | 18.5 | 20.6 | 20 |
| **final** `20261204-180853-nep-final2` | **16.763** | **59.3** | **17.7** | **19.5** | 15 |

Final run: rolling 60 s minimum 59.1 fps; whole route done (297 steps, exit 0), through the
"Ninja Art Trigger" pop-up (439 s, the one at which the baseline crashed) to the story scene
after the fight; the sheets show the fight and the pop-ups drawn correctly.

Tetris regression (`tetris-play`, package rebuilt with this runner, rows 170–480 s):
`20261204-180217-tetris-nep2` 59.93 fps, median 16.668, p95 17.40, p99 17.63, no crash (the
lead's `20261204-163029-final-tetris`: 59.35, 16.719, 18.00, 18.61).

**What is left: work.** Frame-limit waits are gone (flip 0.36 ms a frame) and the intervals no
longer cluster. The frame is serial: thread 1's own work (about 7 ms: lifted 27%, runner 9% of
its time in the profile run `20261204-164057-nep-fix1`), then the interpreter's submit (about
8.5 ms: reads 4.1, programs 1.2, batch waits 0.7), then the present (0.36 ms). Its sum sits at
16.5–17.5 ms, so about half the frames run just past a vblank. Reaching the gate (median ≤ 16.67,
p95 ≤ 17.5) needs about 1 ms off that sum: lift speed (LIFT-SPEED items 4–6) or the reads phase.

## 3. Wave NEP2: steady 60 in combat (branch `wave-nep2` from `gameplay-60fps` @ `e5423a62`)

Goal: combat rows of `neptunia-play` (bus 04) at median ≤ 16.7 ms and mean ≥ 59.8 fps, no crash,
picture correct; Tetris regression after.

**Profile first** (`build\play\20261204-183349-prof0`, `neptunia-profile`, this branch's host,
the package from main; combat rows 330–467 s: median 16.70, mean 59.4 fps, p95 17.6):
- Thread 1 in combat: own work about 35% of the frame (lifted 20–24%, runner 7–9%, outside
  2–6%), the rest in one `sceKernelWaitEqueue` at `0x1407498d1`.
- That wait follows `sceVideoOutSubmitFlip` (a CPU flip, call site `0x1407498b8`): the title
  submits its buffer, flips, and waits for the flip's event. The flip completes only after the
  command thread has run the buffer, presented, and passed the host fps limit, so the frame is
  guest work + interpreter + present + limit, end to end.
- The fps limit's wait is on that path: frames whose flip row took over 0.6 ms (the limit
  waited) ran 16.67 ms; the rest (21% of combat rows) ran 17.9 ms on average. The limit pads
  the fast frames; the slow ones are whole-path work over 16.7 ms.
- The title's draw command buffers rotate over three frame contexts (`0x8001e6150`,
  `0x800be6148`, `0x8015e6140`, diagnostic run `…-diag`, not kept), so it is built for a GPU a
  frame or two behind the CPU.

**Plan.** On the console a CPU flip is shown at a vblank whatever the GPU is doing; only
`sceGnmSubmitAndFlipCommandBuffers` waits for the work before it. So a CPU flip's completion
(status, label, event) need not wait for the command thread: it is queued at the call and
completes at its present-or-vblank time by the flip rate (`pacing.rs`), while its present is
still queued in order behind the submitted work (the picture is unchanged). The guest is still
held at a flip while more than one frame is ahead of the command thread (`queue::AHEAD`), which
the three contexts cover. The frame becomes max(guest work, interpreter), each well under 16.7 ms.
`PSXRS_CPU_FLIP_IN_ORDER=1` keeps the old order (AnyPS5 has the same switch: a title that relies
on its frame being done at the flip can ask for it). Files: `os/src/video_out_flip.rs`,
`video_out_constants.rs`, `os/tests/video_out_queued_flips.rs`.

**First run: the title does rely on the order for its memory** (`…-cpuflip`, not kept). At
about 175 s (a scene change) the interpreter, a frame behind, read a draw's index buffer at
`0x8b53bcec0` after the guest had already unmapped it ("has no view (not mapped)"), and the
graphics stopped. On the console that frame's GPU work was long done when the title let the
memory go. Fix: the lift protocol's `UNMAP` and `PROTECT` first wait for the command thread's
queued work (`Access::settle` → `Graphics::settled`, `lift_protocol/protect.rs`), so memory
leaves the guest only once no queued draw can read it. A thread that unmaps waits up to one
interpreter frame; the frame's own path does not.

**Results** (bus 04, `neptunia-play`, combat rows 330–467 s; load 8–11%):

| Run | median | mean fps | p95 | p99 | rolling 60 s min |
|---|---:|---:|---:|---:|---:|
| baseline `20261204-180853-nep-final2` (main's lead run) | 16.763 | 59.31 | 17.72 | 19.46 | 59.13 |
| profile `20261204-183349-prof0` (sampler on) | 16.696 | 59.39 | 17.62 | 20.15 | — |
| CPU flips + settle `20261204-185444-cpuflip2` | 16.646 | 59.80 | 17.30 | 17.62 | 59.78 |
| the same + a flip-rate log `20261204-190702-rate` | 16.645 | 59.82 | 17.25 | 17.61 | 59.77 |
| **final** `20261204-192759-nep2-final` (host at `ac97b35f`, clean) | **16.639** | **59.88** | **17.29** | **17.60** | 59.78 |

Tetris regression (`tetris-play`, bus 04, host `40f6efc3`: the same code before the settle
hook took its testable form; rows 170–480 s): `20261204-191828-tetris-nep2` 59.97 fps, median
16.692, p95 17.33, p99 17.59, worst 21.9 ms, no fault, all steps; play, game over and restart
drawn correctly. Tetris is a PS5 title: its flips take the PS5 path, unchanged.

All three runs: route complete (297 steps, exit 0, no runtime fault); the sheets show the title,
story, tutorials and the fight drawn correctly through the end. The frame rows are now the
presents: the guest completes a flip a vblank apart (59.94 Hz), the command thread runs about
a frame behind it, and the host fps limit paces the presents. **What is left of the mean**: the
ceiling is the console's 59.94 Hz; the rest is about 0.12 fps of game-side bursts (76, 35, 41,
55 ms in a row at ~429 s, and one at ~330 s, in every run including the baseline and the
profile). Their interpreter phases are ordinary and the flip rate never changes (`…-rate`
logged every `sceVideoOutSetFlipRate` change: none), so the guest itself takes about 200 ms
there; not diagnosed.
