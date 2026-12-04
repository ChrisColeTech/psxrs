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
