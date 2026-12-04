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

(Filled in below as measured.)
