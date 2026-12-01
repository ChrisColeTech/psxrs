# W-READS - what a draw reads from guest memory (2026-12-01, branch `wave-reads`, base `aa6e883`)

In Neptunia's first battle, reads are 48.7% of submit time (from run 45's log, with other
builds running). This wave measures them first. It then makes them cheaper, without ever
drawing with data that the console couldn't have drawn with. It runs no title.

## Plan

1. **Measure** (host only, no relink, only with `PSXRS_LIFT_PROGRESS`): `services/measured/`,
   with hooks in `submission.rs`, `executor/`, `renderer/` and `render/textures.rs`.
2. **Compare the options** (a) to (f), with a synthetic guest process. The lead decides.
3. **Build** what is approved, one commit each.

The first step's files were started before this document. That is a slip.

## Step 1: what is measured

Only PS4 submits are measured, and a line has whole submits only. The existing lines keep
their names and meanings. Tracking done inside a phase is taken off that phase's time.

- **Times.** Timers and phases nest. Each has its own time, without what is inside it. A submit's
  time starts once it holds its locks. It is exactly the timers + the phases + the tracking +
  "not timed". Clock reads and a hook's own overhead aren't in "tracking".
- **Reads** are timed with their allocation. A place is a kind and an exact range, and a repeat
  is a later read of it in the same submit. The same range read as two kinds is two places.
- **Repeats** have two figures. Waits, fences (every end-of-pipe or end-of-shader packet), labels,
  interrupts and a submit's start end a run of repeats in both. Any executor write also ends
  it in the first, and only an overlapping one does in the second. Each kind of point is also
  counted alone. An interrupt is counted at its packet, but the host sends it after the submit.
- **Flips** can't come between two reads of one submit, because it holds the renderer. They are
  counted between a submit's first reads and the same places in the submit before it.
- **Texture compares** are the existing exact compare's results.
- **Not counted:** writes by the title's threads and by system calls, also while a submit runs.
- **Limits:** for each submit, 32,768 places (and as many textures) and 16,384 writes, and 1,024
  pixel programs in a line. A line says what was dropped. A dropped write counts as overlapping.
- **Pixel programs** are the ones loaded for draws. A draw may still be refused after that.
- **This only counts. It doesn't show that a read may be skipped.**

**What it costs** (`measured/tests/cost.rs`, release, **not clean:** the load was 17 to 30%, with
24 compiler processes open). Off: a timer took 0.43 ns and a read hook 0.42 ns, against 0.32 ns
for an empty call. On: tracking 6,550 reads of 1,500 places and 786 writes took 1.4 to 1.5 ms in
each of 5 synthetic submits. The whole submits took 2.2 to 2.3 ms, which also has the hooks' own
clock reads. A title's addresses and writes differ, so its lines give their own tracking time.
