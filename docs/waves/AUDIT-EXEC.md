# AUDIT-EXEC — docs/12 F2 + F3 (push tracking, shared guest memory) and P6 (F8 / G42 ops)

Base main `745e8b1`, branch `wave-audit-exec`, worktree `D:\Projects\psxrs-audit-exec`. CPU only
unless the lead grants a GPU run. References (rps5e, KytyPS5: GPL-2) are read for behaviour only
(docs/02 §2.8); ISA facts come from the AMD Sea Islands / GCN3 ISA op descriptions.

**Owner decision (2026-12-04, via the lead):** F2 and F3 are approved outright ("we should plan
it then build it to help us reach our goals"). P1 is no longer a go/no-go gate; its numbers stay
below as sanity figures. Files transferred to this wave: the runner's guest memory
(`lift/runner_image_c.rs`, `lift/runner_transport_c/mappings.rs`) and `lift_protocol`'s
`write_watch*.rs`, `guest_access.rs`, `protect.rs`. Files in lane 2's area that this plan needs
are named in §F2/F3 "Files" for the lead to arbitrate.

## P1: Windows costs (sanity numbers, not a gate)

Opt-in `PSXRS_WRITE_TRACK_BENCH=1 cargo test --release -p cli --bin psxrs-build write_track --
--nocapture` (`crates/build/src/services/platform/tests/write_track*.rs`). Two processes as the
lift runs them: the test process is the player; it starts itself again as the runner, which maps
a shared bitmap section and keeps a region whose first write per page faults into a vectored
handler (mark the bit, make the page writable, continue). Two runs, same numbers within 5%.
Machine: Core Ultra 9 285K; other agents' builds running (load not controlled).

| Pages in the range | 1 | 4 | 16 | 64 | 256 | 1,024 |
|---|---|---|---|---|---|---|
| (a) cross-process `NtGetWriteWatch` look, clean, ns | 690 | 560 | 610 | 840 | 1,720 | 4,450 |
| (a) same, every 8th page written, ns | 1,100 | 1,150 | 1,250 | 2,100 | 4,100 | 13,400 |
| (b) runner `VirtualProtect`, in-process, ns per call | 320 | 385 | 680 | 1,800 | 6,270 | 24,500 |
| (b') player `VirtualProtectEx` re-arm, ns per call | 580 | 650 | 985 | 2,110 | 6,640 | 25,000 |
| (c) bitmap look from the player, idle (512 KiB bitmap), ns | 4.1 | 4.9 | 7.6 | 4.8 | 6.2 | 12.3 |
| (c) same, while the runner faults into those words, ns | 3.9 | 5.0 | 7.5 | 3.8 | 3.0 | 2.8 |

**(b) first-write fault** (trap, vectored handler, bit set, `VirtualProtect` of one page,
continue): **2.06 µs** per fault. Protection changes cost about 24 ns per page above ~64 pages.

**Per Neptunia frame** (3,087 looks, B2 in X9-PREPARE.md; look spans from BATCH.md S7c-1):
- Today: 5.36 ms measured in the title (1.74 µs a look). The bench's clean looks give 3.1–3.2 ms;
  the title pays more (its tracker lock, the 256 GiB reservation, concurrent load).
- Push: bitmap looks 0.013 ms, plus **2.6 µs per dirty watched page** (fault + one-page re-arm).
  30 pages 0.09 ms, 100 pages 0.28 ms, 300 pages 0.8 ms, 1,000 pages 2.7 ms. Break-even ≈ 2,000
  dirty watched pages a frame.
- Dirty pages per frame are not measured. Combat's texture watch-check (READS.md: 11,586 changed
  answers in 1,373,431 uses, about 550 s) is about 8 changed texture looks a frame. All looks
  changing at that 0.84% rate gives about 26 changed looks a frame. F2.1 adds the counter
  (harvested pages, re-arms, faults per frame), and the hot-page rule below caps the cost of
  ranges that are rewritten every frame.

## Guest-section facts (opt-in `PSXRS_SECTION_SPIKE=1`, same test binary)

| Fact | Measured |
|---|---|
| One pagefile section `SEC_RESERVE` 16 / 64 / 256 GiB, created | ~0 commit, ~0 pool |
| … mapped twice (runner + player views) | paged pool **+32 / +128 / +512 MiB**; commit +96…117 / +237…385 / **+1,540 MiB** |
| Commit inside a `SEC_RESERVE` view; seen through the other view | works; yes |
| `VirtualFree(MEM_DECOMMIT)` inside a view | **refused** (error 87): an `UNMAP` cannot decommit |
| 256 GiB placeholder (`VirtualAlloc2`, `MEM_RESERVE_PLACEHOLDER`) | 0 commit, 0 pool |
| 16 KiB pieces split at 16 KiB (not 64 KiB) boundaries, each replaced by a view of a 64 KiB section at section offset 0x4000 / 0x8000 | **works** (Windows 10 19045) |

So one section for the whole window is out (256 GiB costs 512 MiB paged pool, 1.5 GiB commit, and
no `UNMAP`); a placeholder window with **one section per committed range** charges exactly what is
mapped, as today's private commits do, and an `UNMAP` releases it.

## F2/F3 plan

### What stays the same

- The tracker's contract (docs/09 §6.2, READS.md (g)): a look answers "unchanged since stamp" per
  use, exactly; the epoch map in `write_watch.rs` (`Pages`), the layout counters (`changing`), the
  stamps, `watch_many`'s within-a-draw grouping and `PSXRS_WATCH_CHECK` stay as they are. Only the
  source of "which pages were written" changes: a harvest of a shared bitmap instead of
  `NtGetWriteWatch`.
- **gpu/ does not change.** Every read and look goes through `os::GuestAccess`
  (`os/src/graphics_host.rs:12`: `read`, `write`, `watch`, `watch_many`), implemented once by
  `lift_protocol/guest_access.rs::Access`. The look call sites stay byte-for-byte:
  `executor/deferred.rs:150`, `gfx10/checked.rs:53`, `renderer/kept_streams.rs:135`,
  `renderer/sources.rs:53`, `renderer/texture_watch.rs:26` (and `watch_many` through
  `deferred.rs`/`checked.rs`). The read call sites (24 files under `gpu/src/services`, e.g.
  `renderer/texture_reads.rs`, `renderer/word_path.rs`, `executor/memory.rs`, `programs.rs`,
  `submission.rs`) keep `GuestAccess::read`; it becomes a copy from a view in F3. Lane 1 needs
  nothing from this wave; a borrow API (no copy) is a later, separate proposal.

### F2 — push-model write tracking

**Shared tracking section.** The player creates a named pagefile section beside the slot
section (`PSXRS_LIFT_MEMORY=<name>` in the runner's environment, as `PSXRS_LIFT_SLOTS`). Layout
(constants in `constants/guest.rs`): header (version, page size, fault counter), **armed** bitmap
and **dirty** bitmap, 1 bit per 4 KiB guest page over the 256 GiB window (8 MiB each, zero-fill
on demand), and stripe lock words (one per 2 MiB of window). F3 adds the view log here.

**Page states.** armed=1: the runner's page is read-only for tracking, and it was clean when
armed. dirty=1: written (fault, host write, or layout change) since the last harvest. armed=0
and dirty=0: never armed or left hot. Only armed and dirty pages answer "not written".

**Runner (C, in the image).**
- `reserve_guest` opens the section and adds a vectored handler **first** in the chain. A write
  fault on a guest page with armed=1: take the page's stripe lock, clear armed, set dirty, count
  the fault, `VirtualProtect` the page back to read-write, unlock, continue. Anything else
  (armed=0, a read, outside the window) goes on down the chain to `report_exception` unchanged,
  so guest read-only pages still fault as today.
- `MAP`, `UNMAP`, `PROTECT` (`map_place`/`commit_guest`, `VirtualFree`, `protect_guest`): before
  changing the range, under the stripe locks, clear armed and set dirty for its pages. The
  host's layout counter already makes every look over a changed layout "changed"; this keeps
  the bits from claiming a protection that no longer holds.
- Runner-side writes by the kernel into guest memory would fail rather than fault on an armed
  page. The runner C has none (searched: no `ReadFile`/`recv` into `guest_base`; `fault_peek`
  only reads); F2.1's test pins that, and the rule goes into the C file's header.

**Player (Rust, `lift_protocol`).**
- A look's report (`Pages::report`'s query, in `watch` and `watch_many`) becomes a **harvest**
  of the look's page range: the pages with dirty=1 or armed=0 are "written". For those, in runs,
  under the stripe locks and in this order: (1) `VirtualProtectEx` read-only, but only pages
  the player's `Protections` table says are mapped read-write (others stay armed=0: always
  written); (2) set armed; (3) clear dirty. Then record them at the new epoch, as today. The
  harvest is destructive under the tracker mutex, exactly like today's reset.
- **Exactness.** A write before (1) is before the look, and the use reads after the look. A
  write after (1) faults and sets dirty after (3), so the next look sees it. The stripe lock
  makes the handler's "clear armed, set dirty, unprotect" atomic against (1)–(3), so no page can
  end armed=1 and writable. A failed `VirtualProtectEx` leaves armed=0: the page always reports
  written (conservative, never stale).
- **Host writes** (`Access::write`, HLE outputs, EOP labels, file reads into guest buffers): set
  dirty for the range first (premark, as rps5e does); where any page is armed, under its stripe
  lock `VirtualProtectEx` read-write and clear armed; then write. The premark is what keeps the
  look exact for writes the runner never faults on.
- **Hot pages.** A page harvested dirty at `HOT_HARVESTS` (4) looks in a row is not re-armed for
  `HOT_SKIP` (64) harvests: it answers written, which is what a page rewritten every frame
  answers today anyway. Exact by construction (unarmed = written); it only bounds the fault and
  re-arm cost. Both constants are set from the F2.1 counters on Neptunia.
- **Counters** (progress line, `PSXRS_LIFT_PROGRESS`): harvested pages, re-arm calls, runner
  faults (header counter), hot pages, per 10-s row and per frame.

**Steps and files.**

| Step | Change | Files |
|---|---|---|
| F2.1 | Section, bitmaps, stripe locks; runner handler; layout hooks; player harvest + premark, behind `PSXRS_LIFT_TRACK=push` (default stays the write watch) | new `services/platform/tracking.rs` (section, bit words, `VirtualProtectEx` runs; all `unsafe` here), `services/platform/mod.rs`; `constants/guest.rs`; new `lift_protocol/write_watch_push.rs` (harvest over a `Bits` + `Protect` trait, pure Rust); `lift_protocol/write_watch.rs`, `write_watch_many.rs` (query closure → backend), `guest_access.rs` (open, premark), `protect.rs` (unchanged API); new `lift/runner_c/track.rs` (handler, lock, mark C text); `lift/runner_image_c.rs` (`reserve_guest` opens + registers); `lift/runner_transport_c/mappings.rs` (`protect_guest` hook). **Lane 2's area:** `lift/runner_transport_c.rs` lines 73–74 (`MAP`/`UNMAP` call the hook), `lift/runner_c.rs` (concatenates the new C piece), `cli/lift_run/lift_protocol.rs` (creates the section beside `slot_workers::create`, line 50), `cli/lift_run/lift_protocol/image.rs` (sets the env var, lines 42–43) |
| F2.2 | After the A/B: push becomes the default; `MEM_WRITE_WATCH`, `NtGetWriteWatch`, `ProcessMemory::written` and the `off` fallback are removed | `services/platform/guest_process.rs`, `lift/runner_image_c.rs`, `lift_protocol/write_watch.rs`, `constants/guest.rs` (`WATCH_MERGE_GAP_PAGES` comment) |

**Tests (CPU, seconds).**
- `lift_protocol/tests/write_watch_push.rs`: over fake bits and a fake protector: armed+clean →
  unchanged; dirty → written and re-armed; armed=0 → written and armed; protect order (protect,
  arm, clear) asserted by the fake; a refused protect leaves armed=0; non-writable guest pages
  are never armed; hot rule (4 dirty harvests → skipped for 64, then armed again); premark sets
  dirty and disarms. The existing `tests/write_watch.rs` cases run against the push backend too.
- `lift/tests/runner_track.rs` (the `runner_protect.rs` pattern: a small runner built with the
  toolchain): a guest write to an armed page marks dirty, unprotects and continues; a write to a
  guest read-only page still reaches `report_exception`; `PROTECT`/`MAP`/`UNMAP` clear armed and
  set dirty; the host's write into an armed page lands and premarks; two threads faulting on one
  page both continue.
- The P1 bench stays as the cost probe.
- GPU (grant): device suite (300 scenes byte-equal), then Neptunia A/B push vs write watch,
  interleaved on bus 04, with `PSXRS_WATCH_CHECK` **0 disagreements** and the new counters.

### F3 — guest memory as shared sections

**Runner window.** `reserve_guest` reserves the 256 GiB window as one placeholder (measured: no
commit, no pool). `commit_guest(a, n, protection)` (every commit: modules, `LX_DATA`, TLS,
stacks, `MAP`) maps, for each part of `[a, a+n)` not already mapped, a **new pagefile section**
of that size over the split placeholder (`MapViewOfFile3`, `MEM_REPLACE_PLACEHOLDER`). A shared
**mapped** bitmap (1 bit per 4 KiB) says which pages have a view; a log in the tracking section
records each view (guest address, size, section offset, the runner's section handle, a sequence
number). Map and unmap run under one SRW lock in the runner (`MAP` comes from protocol threads,
stacks from thread starts).

**UNMAP.** Unmap the view keeping the placeholder (`UnmapViewOfFile2`,
`MEM_PRESERVE_PLACEHOLDER`), log it, close the runner's handle. A partial `UNMAP` re-maps the
remaining parts as views of the same section at their offsets (measured: works at 16 KiB
offsets); that section's unmapped pages stay charged until its last part goes. A later `MAP` of
the range gets a new section, so "decommitted memory comes back zero" holds.

**PROTECT** is `VirtualProtect` on the runner's views, unchanged (`protect_guest` works on views),
and F2's bits work on views the same way (protection is per view).

**Player mirror** (`services/platform/guest_view.rs`, new; all `unsafe` here). The player
reserves its own 256 GiB placeholder. A read or write of `[a, a+n)`: check the mapped bitmap
(never touch an unmapped page: no fault in the player), find the views in its mirror table;
for log entries it has not seen, `DuplicateHandle` the section from the runner and map it at the
same window offset in its placeholder, then close the duplicate (the view keeps the section
alive). The copy is a bounds-checked volatile copy, never a Rust slice over guest memory
(docs/09 §3.4). A write copies into the player's view and premarks dirty (F2); the player's view
is always read-write (the backing alias), so host writes never fault.

**Exact parity with today's refusals.** `ReadProcessMemory` refuses a guest page the guest made
no-access; the mirror reads it. `Access::read` keeps the refusal by checking the player's
`Protections` table (already kept for `MAP`/`PROTECT`) before copying. HLE argument reads
keep their errors.

**Threads and lifetime.** Player readers (GPU thread, HLE workers, vblank) hold a read lock on
the mirror table for the copy; the player's `UNMAP` path (`protect.rs::unmap`) takes the write
lock and unmaps the mirror view after the runner answers. A read racing a guest `UNMAP` gets the
old bytes or a refusal, never a fault. The runner is in the player's job object, so the
sections die with either process.

**PS5's 13.5 GiB.** No up-front reservation of memory. The runner reserves address space only
(the 256 GiB placeholder); each `MAP` charges what it maps, as today. rps5e's shape (one 13.5 GiB
section, charged at start on Windows) would cost, at the measured rates, about 27 MiB paged
pool and 40–80 MiB commit for the two views before any use, plus the full charge if committed,
and could not decommit. Direct-memory aliasing (two guest maps of one physical range) fits
this design (a second view of the same section) and belongs to F10 (W-MEM5/W-AMPR), not here.

**Steps and files.**

| Step | Change | Files |
|---|---|---|
| F3.1 | Runner placeholder window, section per commit, mapped bitmap, view log, partial `UNMAP` | `lift/runner_image_c.rs` (`reserve_guest`, `commit_guest`, `map_range`), new `lift/runner_c/views.rs`; `lift/runner_transport_c/mappings.rs`; **lane 2's area:** `lift/runner_transport_c.rs` line 74 (`UNMAP` → `lx_unview`), `lift/runner.rs` line 67 (stack commit, API unchanged; only if the stack commit needs its own path) |
| F3.2 | Player mirror; `Access::read`/`write` copy from views; `ReadProcessMemory`/`NtWriteVirtualMemory` kept only for an image without the section | new `services/platform/guest_view.rs`, `services/platform/mod.rs`, `lift_protocol/guest_access.rs`, `lift_protocol/protect.rs` (unmap hook) |
| F3.3 | After the A/B: the old path is removed; `fault_peek` keeps `ReadProcessMemory` on itself | `services/platform/guest_process.rs`, `lift_protocol/guest_access.rs` |

**Tests (CPU).**
- Spike extended to 4 KiB pieces and to a view replaced next to an existing one (the module
  loader commits page-rounded, adjacent ranges).
- `lift/tests/runner_views.rs`: commit, write, read through a second mapping of the logged
  section; overlapping commits map only the gap; `UNMAP` then `MAP` reads zero; partial `UNMAP`
  keeps the rest readable and writable; protection on a view still faults the guest.
- `services/platform/tests/guest_view.rs` (two processes, as the P1 bench): the player reads what
  the runner wrote and the runner reads what the player wrote; a read of an unmapped range is
  refused, not faulted; reads racing `UNMAP` on another thread never fault.
- GPU (grant): device suite; Neptunia and Tetris A/B (interleaved, bus 04); `PSXRS_WATCH_CHECK`
  0 disagreements.

### Order

F2.1 → (GPU: device suite, Neptunia A/B) → F2.2 → F3.1 → F3.2 → (GPU: device suite, both
titles A/B) → F3.3. Each step lands as its own commit with fmt, clippy and the crate's tests.

## P6 — G42 shader ops (docs/12 F8)

gfx7 rules, each with translator tests:
- `s_brev_b32`: bit reverse of the 32-bit source.
- `v_mad_u64_u32`: 64-bit `a*b + c`, carry-out to the SGPR pair; clamp saturates.
- `v_cvt_flr_i32_f32`: floor, then saturating convert; NaN by sign.
- untyped `buffer_load_format_*`: the format from the V# (as gfx10's `buffer_shapes`).

Then the opt-in census on Neptunia (docs/waves/X7.md "R1"), refused count before and after.
Device op tests wait for a grant.

## Results

### F2.1 (`b4ce878`, CPU done; GPU pending)

Built as planned, opt-in `PSXRS_LIFT_TRACK=push`; the default stays the write watch. Two changes
from the plan, both simplifications:
- **No dirty bitmap.** Host writes disarm their pages before writing (the kernel cannot write
  a read-only page), so "written since the last look" is exactly "not armed": two bitmaps
  (armed, plain) suffice. The fault count lives in the block's header.
- **The runner keeps "plain"** (committed read-write by the guest): `commit_guest`,
  `decommit_guest` (new, `UNMAP`) and `protect_guest` reset it under the stripe locks, so the
  host never arms a page the guest made read-only or no-access. A page the system refuses to
  protect loses "plain" until the runner commits or protects it again.

Files: `constants/track.rs`; `services/platform/tracking.rs` (block, locks, `VirtualProtectEx`);
`lift_protocol/write_watch_harvest.rs` (policy over a `Block` trait), `write_watch_push.rs`
(backend, counters: a `lift track:` line every 200,000 looks), `guest_track.rs` (switch, name);
`write_watch.rs`/`write_watch_many.rs` (the report's query); `guest_access.rs` (open with the
block; writes go through `disarmed`); `lift/runner_c/track.rs` (handler, locks, marks) included
by `runner_image_c.rs`; `mappings.rs` (`protect_guest` wrapper). Lane 2 hooks, one line each:
`requests.rs` (`UNMAP` → `decommit_guest`), `lift_protocol.rs` (make the block, pass it),
`image.rs` (`PSXRS_LIFT_MEMORY`).

Tests (all pass; fmt, clippy, style clean):
- `write_watch_harvest` (8, seconds, fake block that asserts every bit and protection change
  happens under its stripe lock): untracked pages written then armed by one protection *before*
  the armed bits; armed pages not written; a disarmed page written again; non-plain pages never
  protected; a refused run armed page by page and the refused page stops being plain (and is not
  retried each look); hot rule (written at 4 looks in a row → unarmed for 64 looks, then armed
  again); a stuck lock reports the stripe written and arms nothing; looks across stripes; a host
  write runs with its pages writable and disarmed (protection before the bit) and the locks held.
- `lift::runner::tests::track` (real runner built with clang, `PSXRS_LIFT_PROBE`): the layouts
  agree (always on); the runner maps the block before its first call; `MAP` makes pages plain,
  `PROTECT` read-only clears it; the kernel refuses a host write into an armed page and accepts
  it once disarmed; the guest's write into an armed page faults once, is disarmed and lands; a
  write into the guest's read-only page still ends in the host-exception report (`c0000005`).
- The probe suite's round trips (`round_trip`, 7, real `lift_run::execute` with the image)
  pass with and without `PSXRS_LIFT_TRACK=push` run serially. Run in parallel with the whole
  probe suite, `yields` and `mutexes` failed once (without the switch); they pass alone. Not
  checked on main.

### F2 correctness run and the default (2026-12-04)

Lead's grant, bus 04, 05:23–05:28 (the owner dropped the speed A/B): `py scripts/play.py
neptunia-observe --source …\target\packages\neptunia-slots --exe …\psxrs-build.exe
--image-sha256 6266fc41… --seconds 420 --label f2-check --bus 04 --env PSXRS_LIFT_TRACK=push
--env PSXRS_WATCH_CHECK=1 --env PSXRS_LIFT_PROGRESS=1` (run `build\play\20261204-052312-f2-check`;
two earlier launches started nothing: a path and the image hash were wrong).
- Route through the menus and parts 1–3 into the first battle; the scenario stopped itself at
  268 s ("controlled evidence inconclusive: tutorial disappearance not verified"), player exit
  0, no host exception. The battle ran at 3–6 fps with every use compared (checking mode).
- **Watch check, last rows: 0 disagreements and 0 unknown in every kind**: textures 269,676
  uses (254,093 unchanged, all same bytes), streams 1,125,841 (724,929 unchanged, all same;
  8,061 of the changed ones really had different bytes, so the tracker caught real writes),
  programs 185,386, indices 154,356.
- `lift track: 1800000 looks, 175342 pages reported written, 175082 armed in 66076 protection
  calls, 260 hot pages left unarmed, 75514 runner faults`. Over the whole run: about 0.1 page
  reported written per look, 0.04 runner faults per look.

Push tracking is now the default (`194c984`); `PSXRS_LIFT_TRACK=watch` keeps the write watch.

### F3 (`194c984`, CPU done; opt-in `PSXRS_LIFT_VIEWS` until its run)

As planned, with these details:
- Runner (`lift/runner_c/views.rs`): `reserve_guest` maps the block, then reserves the window as
  one placeholder (`VirtualAlloc2`, found at run time in kernelbase). `commit_guest` maps a new
  section per placeholder piece where there is no view and changes the protection where there
  is one (as a commit over committed memory does). `decommit_guest` unmaps (`UnmapViewOfFile2`,
  keeping the placeholder) and maps the remaining parts of a partly unmapped view again from the
  same section, with the protections they had. Block additions: mapped bitmap, a log of 65,536
  entries (address, size, offset, handle, died-at, serial), generation and host-seen words, and
  a flag word. A dead view's handle is closed once the host's seen generation passes its death;
  its entry is then reused.
- Host (`services/platform/guest_view.rs`, `guest_view_map.rs`, `tracking_log.rs`): its own
  placeholder window; follows the log when the generation moves (unmaps dead or replaced views,
  then maps new ones with `DuplicateHandle` + `MapViewOfFile3`); a read or write is a copy after
  checking the range is wholly mirrored. `Access::read`/`write` use it when the image says it
  keeps sections, and keep `ReadProcessMemory`'s refusals by the guest's protections
  (`guest_track::allowed`). Host writes still disarm their pages (F2).
- Spike extended: 4 KiB pieces at 4 KiB section offsets map too.
- Test `lift::runner::tests::track::views` (real runner, `PSXRS_LIFT_PROBE`): a new mapping
  reads zero through the mirror; the runner reads the host's write (`READ`); the host reads the
  guest's store; a commit over committed memory keeps its bytes; an `UNMAP` in the middle of a
  view keeps both sides and the hole is refused (and `QUERY` says unmapped); mapped again it
  reads zero; every view is logged.

### F3 correctness run and the default (2026-12-04)

Lead's grant, bus 02, 06:29–06:35: the f2-check command with `--env PSXRS_LIFT_VIEWS=1` in place
of the switch, label `f3-check`, host `22ecfa63…`, image `0ea7851c…` (run
`build\play\20261204-062908-f3-check`). Menus, parts 1–3, into the first battle; the scenario
stopped itself at 343 s (tutorial checkpoint not established), player exit 0, no host exception.
- **0 disagreements and 0 unknown in every kind**: textures 236,518 uses, streams 1,272,944
  (6,892 really changed and were caught), programs 152,509, indices 145,544.
- `lift track: 1800000 looks, 158502 pages reported written, … 109951 runner faults`.
- **Reads phase, both runs in checking mode** (every use read and compared, so not the clean
  figure): f2-check (private memory, `ReadProcessMemory`) 109.7 s over 357,871 draws =
  **307 µs a draw**; f3-check (mirrored sections, copies) 93.4 s over 477,922 draws =
  **195 µs a draw**. Phase by phase: menus about 271 → 188 µs a draw, battle about 749 → 490 µs.
  A clean run (no checking) gives the real figure.

Shared memory is now the default (`PSXRS_LIFT_VIEWS=off` keeps private memory). The host prints
`lift memory: guest memory is shared (mirrored sections)` once per run when it uses the mirror.

### f3-clean (bus 02, 06:39–06:45) and the look fix

Host `f070caf1…` (main with F1 merged: submits now show 0 ms on the game's thread), image
`93f5d5ea…`, progress only (`build\play\20261204-063915-f3-clean`). Route complete, exit 0,
`lift memory: guest memory is shared (mirrored sections)`. Lane 1's player (PID 38304) was
still on bus 02 for the first seconds. The harness line says "GPU 1 (bus 04)" while nvidia-smi
showed this run's PID on bus 02: the harness's label is wrong, not the bus.

| Run | Mode | Reads µs a draw: menus / battle / all | Watch look µs | Battle frame median |
|---|---|---|---|---|
| B2 (X9-PREPARE, write watch) | clean | — / ≈ 12.8 ms a frame / — | 1.74 | ≈ 51 ms |
| f2-check (push, private) | checking | 271 / 749 / 307 | 2.65 | not comparable |
| f3-check (push, shared) | checking | 188 / 490 / 195 | 3.64 | not comparable |
| f3-clean (push, shared) | clean | 31 / 30 / 32 | 2.32 | 33–35 ms |

Battle in f3-clean: about 8.8 ms of reads a frame (2.5 s per 10 s at ≈ 290 frames), 4.9 ms of
them watch looks (2,760 looks a frame). F1 is in the same build, so the frame median is not F3's
alone.

**The look was not the bitmap check the plan expected.** At 2.3 µs it cost as much as the old
cross-process call. The harvest touched every armed page: a `HashMap` remove to end the page's
hot streak, about 9 ns a page, so 1,024 pages cost 9.5 µs. Fixed in `3ae16de8`: armed pages
are skipped a 64-page word at a time, and a streak ends by age (`HOT_WINDOW` looks) instead of
on every armed page. Opt-in bench `PSXRS_HARVEST_BENCH`, every page armed: 1 page 45 → 44 ns,
64 pages 606 → 66 ns, 1,024 pages 9.5 → 0.46 µs, 4,096 pages 38 → 1.8 µs. Tests: a whole-word
look reports only the written pages and protects them in runs; writes further apart than the
window never make a page hot.

### f3-clean2 (bus 04, 06:53–06:59, watch check on) and the hot rule

Host `723e46b0…` (`3ae16de8`), image `6fc45bf1…`, `PSXRS_WATCH_CHECK=1`
(`build\play\20261204-065309-f3-clean2`). Route complete, exit 0, shared memory on.
- **0 disagreements and 0 unknown in every kind**: textures 552,497, streams 1,744,227 (11,828
  really changed, caught), programs 358,380, indices 249,005.
- Look cost 1.79 µs over 2.94 M looks, in checking mode (f3-check, same mode: 3.64 µs).
- **But** `lift track: 3200000 looks, 608562 pages reported written, 124001 armed …, 483222 hot
  pages left unarmed`. The age rule (`HOT_WINDOW`) took any page written about once a second or
  more often as hot. Unarmed pages answer "written", so more uses re-read (texture "changed"
  26,052, against 78 in f3-check), and reads rose to 317 µs a draw in checking mode (f3-check:
  195).
- Fixed in `85f1c776`: a streak ends when a look finds the page armed, as before, but through a
  bit per page that has an entry, checked a 64-page word at a time (no per-page work for armed
  pages without an entry). Bench, every page armed: 64 pages 66 ns, 1,024 pages 0.84 µs (9.5 µs
  before `3ae16de8`, 0.46 µs with the age rule). Test: a page found armed between writes never
  becomes hot.

### Plan: page-granular re-reads of kept textures and streams (G47, lead 2026-12-04)

**Why.** Lane 3's f3-reads run (HARNESS-LANE.md, `a2d3252`): 150 reads-dominated long frames,
attack-triggered. Each re-reads about 160 MB of textures (23 ms) and 100 MB of streams (19 ms);
an ordinary frame reads 0.7 MB and 0.1 MB. The reads run near copy speed, so the cost is how much
is read. Today one written page sends the whole kept texture or stream back through a full read
and compare (`texture_reads.rs::texture_bytes`, `kept_streams.rs::watched_range`). The tracker
already knows which pages were written, and when (`write_watch.rs::Pages::last`, page → epoch of
the report that last listed it).

**Exactness argument.** A kept copy was read after the look stamped `since`, so it is memory as
of that look. A page that no report after `since` lists was not written since; it still holds
those bytes at the new look. A page that one did list is read again after the new look. So "kept
bytes, with the listed pages read again after this look" equals a full read after this look, page
for page. This is the same per-use contract the watch already uses (docs/09 §6.2, READS.md (g)).
It does not hold, and the answer is "read whole", when: the layout moved since `since` (MAP,
UNMAP, PROTECT); `since` is older than the tracker's floor (`WATCH_REMEMBERED` start-over); or
memory can't say (no watch, an old image).

**Step 0: measure first** (CPU, then a run under any grant). Add a counter to the `lift track:`
line: for "changed" texture and stream looks, the written pages over the range's pages, as a
histogram (≤1%, ≤10%, ≤50%, more). If attack frames rewrite whole textures (render targets
sampled later, streamed animation), page granularity cannot help them, and this tells us before
anything is built.

**The API (narrow).**
- `os::GuestAccess` gets one default method (`os/src/graphics_host.rs`, type in
  `graphics_host/watch.rs`):
  `fn written_since(&self, address: u64, length: u64, since: Stamp) -> Option<Vec<(u64, u64)>>`.
  It returns the guest byte ranges (page-aligned, clipped to the range, merged) that were
  written since `since`, as of the last look made on the range. `None` means read whole. The
  default is `None`, so every other memory (the PS5 path, tests, bring-up) is unchanged.
- build: `Tracker::written_since` (`lift_protocol/write_watch.rs`: `Pages::last.range(pages)`
  where `epoch > since.epoch`, with the layout and floor checks), and `Access` forwards it
  (`guest_access.rs`).
- gpu wrappers that implement `GuestAccess` forward it: `executor/deferred.rs` (`Ordered`),
  `gfx10/checked.rs` (`Checked`), `renderer/sources.rs` (`Noting`). Forwarding is one line each.
  A wrapper that does not forward answers `None`, which is safe.

**Streams (step A).** `renderer/kept_streams.rs::watched_range`: when the look says changed and
bytes are kept for exactly this range, ask `written_since`; with `Some(ranges)`, copy the kept
bytes and read only those ranges into the copy (`bindings::read` per range). The kept `Arc` is
never changed in place (draws may hold it). Keep the result with the new stamp. `None` reads
whole as today. The stream's derived words (`kept_derived.rs`) go with the old bytes, as today.

**Textures (step B, the read).** `renderer/texture_watch.rs::after_look` and
`texture_reads.rs`: when changed and the kept texture has this length, ask `written_since`;
with `Some(ranges)`, build the bytes from `kept.source` plus the ranges read now. The result is a
new `TextureBytes::Patched { bytes, changed }` (`renderer/request.rs`), where `changed` is byte
ranges in the source. `platform/render/textures.rs::image` treats `Patched` as `New` (whole
upload from the patched bytes). This step removes the 160 MB read; the upload stays whole.

**Textures (step C, the upload).** In `platform/render/textures.rs`, `Patched` with a held image
of the same key does copy-on-write: a new image, a device copy of the held image's levels
(`vkCmdCopyImage`), then a buffer-to-image copy of only the affected regions. Draws in flight
keep the old image. Regions:
- linear: the rows the changed ranges cover, per level (`model/tiling/layout.rs` gives each
  level's offset and pitch);
- tiled: the tiles whose bytes intersect a changed range, detiled alone. This needs a
  per-tile entry point beside `Layout::read_level` (`model/tiling/layout.rs:164`). Modes it
  can't place exactly fall back to the whole upload.
- More than half the texture changed: whole upload, as now.

**Exact by construction, checked in runs.** `services/watch_check.rs` gets a `patched` outcome.
In checking mode every patched result is compared with a full fresh read: equal counts "same",
any difference is a **disagreement**. Pass bar: 0 disagreements, 0 unknown. For step C the check
is the device suite (300 scenes byte-equal) plus a capture compare on Neptunia's attack.

**Tests (CPU).**
- Tracker: pages written after `since` only; merged ranges clipped to the range; `None` for a
  moved layout, a stamp below the floor, and no watch.
- Streams: a kept stream with two written pages reads exactly those two (fake `GuestAccess`
  counting reads) and equals a full read; `None` reads whole; the shared `Arc` is untouched.
- Textures: patched bytes equal a full read; `Patched` uploads whole in step B; in step C the
  region list for linear rows and for tiles matches a whole detile of the patched bytes.

**Files and owners.**

| Step | Files | Owner |
|---|---|---|
| 0, A (tracker) | `crates/build/src/cli/lift_run/lift_protocol/{write_watch,write_watch_push,guest_access}.rs` | this wave |
| API | `crates/os/src/graphics_host.rs`, `crates/os/src/graphics_host/watch.rs` | this wave (one default method) |
| A, B (gpu) | `gpu/src/services/renderer/{kept_streams,texture_watch,texture_reads,request}.rs`, `gpu/src/services/watch_check.rs`, forwarders `executor/deferred.rs`, `gfx10/checked.rs`, `renderer/sources.rs` | lane 1's renderer: proposed for this wave under lane 1's review, as small edits behind the API |
| C | `gpu/src/services/platform/render/textures.rs`, `gpu/src/model/tiling/layout.rs` | lane 1 (or this wave if the lead assigns it) |

**Order and GPU.** 0 + A + B are CPU work; then one check run (watch check on), then one clean
run against f3-reads's attack frames. C follows, with the device suite and a check run.

### Page-granular re-reads: steps 0, A, B (CPU) and f3-clean3c

- `1c7b2fee` step 0 + API: `GuestAccess::written_since` (default `None`), the tracker's
  answer from `Pages::last` (`write_watch_since.rs`), forwarded by `Access`, `Ordered`,
  `Checked`; `lift watch share:` counts changed looks by the share of pages written.
- `539a14d8` step A: streams and index bytes patch the kept copy (`renderer/kept_patch.rs`);
  checking compares the patch with a full read (`watch_patched.rs`, new progress line).
- `0ac9e4f4` step B: textures patch likewise (`renderer/texture_patch.rs`); pages written with
  the same bytes keep the kept image; other patches are new bytes (whole upload).

**f3-clean3c** (bus 04, 07:17–07:22, host `a112fb94…`, watch check on): route complete, exit 0.
0 disagreements and 0 unknown in every kind (textures 569,764, streams 1,824,941, programs
373,286, indices 263,556); **patched streams: 370,597 checked, 0 different**; hot pages 0 (the
`85f1c776` rule holds); look cost 1.73 µs (checking mode); reads 297 µs a draw (checking).
**No texture was patched, and no share line printed:** every `MAP`, `UNMAP` or `PROTECT` moved
every look's layout, so a texture kept across one read whole and `written_since` answered
`None`. Streams are kept for a frame or so, and their stamps were mostly newer than the last
change.

`36a3dafa`: a change now records its own range (`write_watch_moved.rs`): a look over pages it
touched is changed and `written_since` says read whole; a look elsewhere is not affected. A
change whose range isn't known still moves every layout. `protect.rs` passes the range (`MAP`:
the answered address, rounded to the runner's 16 KiB granule). Tests: a change elsewhere leaves
a range unchanged, one over its last page doesn't; no range moves all; a look during a change
is never unchanged; too many kept changes raise the floor.

### f3-clean4, f3-clean5, f3-clean6 (bus 04)

| Run | Host | Mode | Result | Battle frame median | Look | Reads µs a draw (battle) |
|---|---|---|---|---|---|---|
| f3-clean4 | `a112fb94` (`0ac9e4f4`) | clean | route complete, 0 host exceptions | 28.6–30.6 ms | 1.10 µs | ≈ 42 |
| f3-clean5 | `411e0a83` (`36a3dafa`) | checking | **0 disagreements, 0 unknown, every kind; patched textures 233 checked, 0 different; patched streams 408,432, 0 different** | — | — | — |
| f3-clean6 | `411e0a83` | clean | route complete, 0 host exceptions | 29.9–32.0 ms | 2.84 µs | ≈ 41 |

- f3-clean5's share lines: `400000 changed looks …: <=1% 0, <=10% 0, <=50% 0, more 400000;
  489905 of 489905 pages written`. **On this route every changed look had all its pages
  written**, with about 1.2 pages a look: stream ranges of one page or so, rewritten whole. Page
  granularity can't shrink those. Texture changes fell from 26,886 to 12,784 with ranged layout
  changes. Only 233 were patched; the rest read whole (the next counter says why).
- The look cost rose in f3-clean6 (2.84 against 1.10 µs): every look scanned all kept layout
  changes. `04d463a4` scans only those after the look's stamp. The share line now also counts
  changed looks that had to read whole.
- **These runs are `neptunia-observe`, which has no attacks.** The G47 attack frames (lane 3's
  f3-reads) need the `neptunia-play` scenario (move, camera and attacks for about 4.5 min).
  Step C waits for a check run and a clean run of that.

### f3-play-check and f3-play (`neptunia-play`, bus 04, host `f6570f50…` with `04d463a4`)

**f3-play-check** (07:50–08:00, watch check on): completed, exit 0, no host exception.
0 disagreements and 0 unknown in every kind (textures 1,977,748, streams 4,678,611, programs
1,243,380, indices 722,240); patched textures 241 checked, streams 500,455 checked, 0 different.
Share: `500000 changed looks …: <=1% 0, <=10% 0, <=50% 4, more 499996; 635884 of 635888 pages
written; 329 more read whole`. A changed look is a range of about 1.3 pages, rewritten whole.
Texture changes: 12,867 of 1,977,748 uses.

**f3-play** (08:00–08:10, clean): completed, exit 0, no host exception.

| | lane 3 f3-reads (host `572715f`: main with F1, F3, F6) | f3-play (this branch: + F4, `85f1c776`, steps 0–B, ranged layout, `04d463a4`) |
|---|---|---|
| fps over the run | about 24 | 46.5 |
| frame median / p95 / p99 | — | 18.0 / 29.2 / 31.8 ms |
| frames over 100 ms | 150 reads-dominated (+ 50 capture, 30 outside submit, …) | 31: 19 outside submit, 10 capture, **2 reads** |
| a reads frame | ≈ 160 MB textures (23 ms) + 100 MB streams (19 ms) | 2 frames, median 108.5 ms (393 MB textures, 64 MB streams over both) |
| reads phase per draw | — | 25.1 µs over 3,973,127 draws |
| watch look | — | 1.06 µs over 35.2 M looks |

The attack frames' re-reads are gone. Lane 3 wasn't rerun on this host, so the split between
the changes isn't measured. The likely main cause [I] is the ranged layout (`36a3dafa`):
before it, any `MAP`, `UNMAP` or `PROTECT` made every kept texture "changed", so the next use of
each read it whole, which matches about 160 MB of textures at once. The page-granular read itself
does little on this title: changed ranges are about one page and written whole.

**Step C decision: not built.** The texture upload no longer shows in long frames (2 reads
frames in 542 s), and patched textures that differ are rare (241 in the check run). The
copy-on-write upload needs layout transitions inside lane 1's batch order; it isn't worth that
risk now. Reopen it if a title shows patched texture uploads dominating long frames. Open
question: about 12,600 of the 12,867 changed texture uses in the check run had no kept stamp to
patch from; why they had none is not yet known.

### In-flight changes by range (`5f4332d5`) and f3-inflight-check

Cause of the 12,600 stamp-less changed texture uses (read from source and f3-play-check): any
`MAP`, `UNMAP` or `PROTECT` in flight anywhere made every look's stamp "moving" (global
started/finished), and a moving stamp never matches later, so each such look's next use read
whole and `written_since` refused. The title made at least 9,178 `sceKernelMapDirectMemory`
(1,615 ms) and as many `sceKernelReleaseDirectMemory` calls in the run's listed rows, so a change
was in flight about 0.5% of the time or more; one draw's batched look spoils all its textures.

Fix: `UNMAP` and `PROTECT` are in flight over their own range only, under the tracker lock; a
look over it is changed, a look elsewhere is not. `MAP` places memory where no kept copy can be,
so nothing is in flight; its answered range is recorded when done. An unknown change still moves
every layout. Tests: in flight over a range spoils only looks over it, and leaves other stamps
valid; `MAP` puts nothing in flight and records its range; no answer moves all.

**f3-inflight-check** (`neptunia-play`, bus 02, 08:38–08:48, host `b4b4c2bd…`, watch check on):
completed, exit 0, no host exception. **0 disagreements and 0 unknown in every kind**; patched
streams 461,270 checked, 0 different.

| Changed uses | f3-play-check | f3-inflight-check |
|---|---|---|
| textures | 12,867 of 1,977,748 | **4** of 1,747,543 |
| programs | 9,972 of 1,243,380 | **4** of 1,101,208 |
| indices | 9,778 of 722,240 | **0** of 645,222 |
| streams | 556,034 of 4,678,611 | 461,610 of 4,183,495 (real writes: 38,035 different) |

Nearly every texture, program and index re-read was this global in-flight effect. What is left
is streams, which the title rewrites.

### F8 / G42: four of the five gfx7 rules (CPU done)

- `s_brev_b32`: the source's bits reversed (`UnaryOp::BitReverse`); SCC unchanged.
- `v_cvt_flr_i32_f32`: floor, then the saturating convert; NaN gives `0x7fffffff` with a
  positive sign and `0x80000000` with a negative one (the gfx10 rule's `floor_to_signed`,
  shared).
- `v_mad_u64_u32`: `S0.u32 * S1.u32 + S2.u64` into a VGPR pair, the carry out of bit 63 per lane
  into the SGPR-pair destination (`translate/vector_wide.rs`). On Sea Islands it is a VOP3b
  instruction: the decoder now reads its carry destination (bits 8–14) instead of taking them
  as the absolute-value and clamp bits. The VOP3b encoding has no clamp bit on gfx7, so the
  RDNA clamp rule does not arise. A 64-bit inline-integer addend is sign-extended; any other
  constant is refused by name.
- Tests (`crates/shader/tests/g42_ops.rs`, folded constants, every module through
  `spirv-val`): bit reverse of five words; floor of -1.5, 2.75, -0.0, ±3e9, ±inf, ±NaN; the
  64-bit multiply-add with and without a carry out (2^64 exactly), a carry between the halves,
  and an inline -1 addend.
- **Neptunia census** (`coverage_dumps`, a root holding only a junction to the Neptunia dump):
  main `89adc29` 570 of 591 compile and pass `spirv-val`, 21 refused (fingerprint
  `5be60a4f525502b8`, as R1); this branch **575, 16 refused** (`6b4d7a4bd1db4844`). The five
  gone are exactly `s_brev_b32` ×3, `v_cvt_flr_i32_f32`, `v_mad_u64_u32`; no other program
  changed status.
- **Not done: untyped `buffer_load_format_*`** (9 graphics programs, 7 of Neptunia's 16). The
  gfx10 rule compiles a module per draw from the V#'s shape (`BufferShape`, `formatted.rs`,
  fed by `gpu/src/services/renderer/gfx10/fetch.rs`); gfx7 has no such feed. The rule needs a
  gfx7 `BufferShape::of` (separate data and number formats in the V#) and the PS4 draw path in
  lane 1's renderer to pass the shapes and bind the fetched buffers. Proposed as its own item.

### Proposed item: gfx7 untyped `buffer_load_format_*` (G42's last 9 graphics programs)

For lane 1 after F1 (lead, 2026-12-04). Neptunia: 6 of 64 `skyvs.cat` and 3 of 39 `vshader.cat`
vertex programs (`xyz` ×7, `xyzw` ×2; list in docs/waves/X7.md "R1") and one compute program.

**What is missing.** An untyped MUBUF format load (`buffer_load_format_x…xyzw`) takes its
element format from its V#, which only the draw knows. The gfx7 translator refuses it by name
(`shader/src/translate/typed.rs`, "a load whose format comes from the V# is not translated").
The buffer itself is already bound on gfx7: it is an ordinary `resources.buffers` entry whose
descriptor the draw finds through user data (`buffer_resource`, `descriptors.rs:92`). The
element is read with `BufferWord` exactly as the typed (`tbuffer_load_format_*`) path does. So
the draw only has to supply the **format**, not a new binding. That is unlike gfx10, whose
loads are fetched into buffers of their own (`gfx10/fetch.rs::plan`/`bind`).

**Facts (Sea Islands V#, word 3).** `DST_SEL_X..W` bits 0–11 (3 bits each: 0 zero, 1 one,
4–7 x–w); `NUM_FORMAT` bits 12–14; `DATA_FORMAT` bits 15–18; `ADD_TID_ENABLE` bit 23; `TYPE`
bits 30–31 (0 = buffer). Untyped loads use the V#'s stride (word 1 bits 16–29), as typed ones
already do. A V# whose `DATA_FORMAT` is 0 (invalid) reads raw dwords (rps5e behaviour, docs/12
F8).

**Shader side** (shader crate):
1. `ShaderRegisters` gets the per-load shapes the draw supplies, in program order. The gfx10
   field `buffer_shapes` can serve, with a gfx7 constructor `BufferShape::of_gfx7(word3)`
   that maps (`DATA_FORMAT`, `NUM_FORMAT`, `DST_SEL`) onto the existing shape. Refuse by name:
   `TYPE` ≠ 0, `ADD_TID_ENABLE`, and formats without a rule. The first rules are the 32-bit
   component formats `typed.rs` already reads; packed formats come later, as on the typed path.
2. `typed_load` for `Class::Mubuf` takes load *n*'s shape. Without one it refuses as today, so
   the census and any caller that supplies nothing keep the named refusal.
3. `ResourcePlan` says, per format load, which `buffers[i]` it reads, so the draw knows which
   V# to look at.
4. A planning mode (as `shader::fetch_plan` does for gfx10: `BufferShape::PLANNING`) lets the
   first compile succeed so the draw can learn the resource plan.

**gpu side** (lane 1, PS4 draw path; the pattern already used for image descriptors):
- `gpu/src/services/renderer/stages.rs::stage()`: after `modules.module(&key, …)`, when the
  module has format loads, read each load's V# word 3 through the existing descriptor reads
  (`module.reads` / `modules.read_scratch`, as the image tables do with `module.image_reads`).
  Build the shapes, then `module = modules.module(&key.with_shapes(shapes), hash)`.
- `gpu/src/services/renderer/module_key.rs`: `Key` gets the shapes, in its identity and in
  `Key::binary()` (which sets `registers.buffer_shapes`), like `with_tables` (`:63`, `:77`).
  A module is compiled from its key alone (`modules.rs`), so a draw with another format gets
  another module.
- A V# without a rule stops the draw by name, as gfx10's `BufferShape::of` does.

**Tests.** Shader: folded loads for each supported format and `DST_SEL`, the refusals, and the
planning compile. gpu: a CPU stage test with a fake V# in user data that checks the key carries
the shape. Census: a "compiles with a draw's shape" column for these programs. **GPU:** device
op tests (one sky program's draw) on a grant.

**Effort.** M: about half shader, half `stages.rs`/`module_key.rs`.

Package for the A/B: `target\packages\neptunia-slots` copied from main's and relinked here with
the host from `scripts/build/host.ps1` at `b4ce878`: host `7dbf725e…`, `lift-image.exe`
`6266fc41…` (the runner with the tracking code; without `PSXRS_LIFT_MEMORY` it does not map the
block and behaves as before). A and B are the same binaries; only the switch differs.

### "Unchanged" a 64-page block at a time (lead 2026-12-04; `write_watch_blocks.rs`)

Lane 1b's figures (X9-PRESENT ranking): batched looks 1.54 ms a combat frame, 284 calls, about
440 report pages a call at about 12 ns a page, gaps not the cost. The per-page cost was
`Pages::unchanged` walking `last` (a `BTreeMap` of every page ever reported, up to a million)
over each look's pages: most of a texture's or stream's pages were written once, long ago, so
each look walked every one of them to find no number after its stamp.

**Change:** `Pages` also keeps, for each 64-page block (`WATCH_BLOCK_PAGES`), the newest report
that listed any page of it (`blocks`, 8 B a block, 8 MB for the whole window at most). A block
whose number is not after the look's stamp is passed with one compare; only blocks written since
are searched page by page. `written_since` (`listed_after`) uses the same walk. The answer is
the same as before by construction: a page listed after the stamp makes its block's number
after the stamp. Cleared with `last` at a start-over. Tests: random records and looks against the
page-by-page answer (20,000 looks), a write at either end of a block, the start-over, and the
timing: a clean 440-page look among a million remembered pages, **9 ns against 2.5 µs** (release).

**Exactness** (bus 02, `build\play\20261204-114316-blocks-check`, `PSXRS_WATCH_CHECK=1`, package
`neptunia-fixed`, host before main's cut 1 merge): route passed into combat, exit 0, no anomaly;
**0 disagreements and 0 unknown in every kind** (textures 2.06 M uses, streams 4.83 M, programs
1.29 M, indices 0.75 M; patched streams 518 k checked, 0 different).

**Speed** (bus 02, `build\play\20261204-121608-blocks-nep4`, main `b0447783` merged, item 2's
package, `PSXRS_LIFT_PROGRESS=1 PSXRS_LIFT_SAMPLE=1` as rank2): rows 230–400 s against
`20261204-101429-rank2-nep`'s same rows (the run stopped at 409 s: "GPU 1 busy", another lane's
work on the other card; the route had passed):

| Timer (ms a frame) | rank2 | blocks |
|---|---:|---:|
| batched looks | 1.54 (5.41 µs a call) | **0.73 (2.55 µs)** |
| program looks | 0.33 | 0.28 |
| first passes (own) | 1.44 | 1.04 |
| bindings (own) | 1.02 | 1.02 |

The rest of a call (2.55 µs) is the harvest itself (a word of armed bits per 64 pages, the stripe
locks), the per-look `moved` scan and the report's bookkeeping.
