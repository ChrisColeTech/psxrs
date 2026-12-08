# 15 — macOS port lead handoff (2026-12-08, session close)

The outgoing lead's handoff to the next session for the Apple-silicon port. The macOS ledger
(`14-MACOS-LEDGER.md`) is the record of what is done; the port plan is `13-MACOS-PORT-PLAN.md`
(rev 4); the rules are `00` and `AGENTS.md`; the delegation protocol is `04`. Read `00`, `04`,
`13`, `14` and `AGENTS.md` before acting. Nothing here overrides `13`/`14`; it gathers them and
the live state of `macos`.

## 1. Where things stand

Feature branch `macos` (pushed to `origin/macos`), base `2153924d`. Waves merged, in order:

| Wave | State |
|---|---|
| M0, M1a, M2, M3, M4, M5a, M5b, M5c | done |
| ML (launcher macOS backend + `launcher-macos` CI) | done (`2273c19f`) |
| audit + floor (D-M5 14.4, D-M16b, D-MT) | done (`4809e817`) |
| B-0 (Lane B falsifier) | done (`a65b8dd9`) |
| M6 (First Light first frame) | **done** (`25f40023`) — real frame, hundreds of flips, non-clear capture |
| M7 (both games to gameplay) | **partial** (`dedf866b`) — see §2 |
| M1b, B-1…B-4 | not started (M1b gated on osxrs R1 / Q-M12; B-1/B-2 ready) |

Lane A's critical path is `M0 → M5a → M5b → M6 → M7`; **M7 is the last Phase-3 track and is
half-done**. Lane B (B-1…B-4) and M1b are off the path. `cargo test --workspace` is green (546),
`cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --all --check` clean.

## 2. M7 — what is done and what remains

M7's gate is docs/11 §1 for both titles (past the intro, minutes of real movement at ~60 fps,
correct picture, no crash, pad + keyboard, audio). **Not met.** Progress is real and committed:

- **First Light** (`games/FirstLight/FirstLight_data`) and **Second Son** (`games/SecondSon/SecondSon_data`)
  both boot end-to-end into the **loading→gameplay gfx7 compute pipeline**: First Light ~400 flips,
  Second Son ~667, no crash. The boot path is complete (M6 + M7): the `/app0` patch layering, the
  `idiv` sign-extension, the GPU stream fixes, gfx7 image shapes, and the boot-path HLE (Net/NetCtl/
  Http/Ajm/AudioOut/mutex/Videodec over VideoToolbox).
- **M7's gfx7 compute work** (all committed, tested `reference-matched` against shadPS4 with
  `file:line` in `docs/waves/M7.md`): Videodec AVCC heap-overflow fix; pm4 zero-header and type-0
  header; GNM compute-dispatch decode; gfx7 `mubuf`/`tbuffer`/V# bit-fields and 40-bit base; the
  gfx7 compute run path; the same-V# place-aware load rule; the gfx7 wave-64 first-lane exchange;
  raw runtime-indexed loads under `robustBufferAccess2`; the GDS + `ds_append`; out-of-range robust
  loads; VCC read as its mask word; the stride-0 `idxen` fix; and same-address-store permission.

The two remaining stops are one class — **gfx7's 64-lane wave against the device's 32-lane
subgroup, inside divergent control flow** (ledger side finding #11):

- **First Light:** binding 2's store — `s_and_saveexec`/`s_mov exec,vcc` split the store's exec from
  its guard, so the address's `Select` is not provable and several lanes store slot 1 (a same-address
  store; the permission landed, but the *placement* across a divergent exec still needs a rule).
- **Second Son:** a shared-memory `v_add_i32` read of another lane in a loop that turns more often in
  some threads — the cross-subgroup VCC/other-lane read refuses inside a possibly-divergent loop.

The solve is a **wave model**, not another translator rule: either a sound cross-subgroup exchange
that reconverges (`lanes_together`) or a per-program wave-32 fallback where a value is provably
wave-uniform. The shadPS4 reference (`/Users/chris/Projects/shadPS4-main`, `video_core/*`) is the
oracle; psxrs is MIT so reimplement, never transcribe.

Also still owed for M7's *acceptance* (not its blockers): the **macOS `play.py` harness lane**
(Q-M4 — `play.py`/`play_lift.py` are Windows-only: `lift-image.exe`, named pipes, `PSXRS_GPU_BUS`),
and the manifest `patch` field confirmed for the Second Son + patch layout (docs/13 §6.3).

## 3. What went wrong in how this was led (keep in mind)

1. **Wave agents kept stopping short of the gate and framing it as a "work boundary" or "owner
   decision".** The root cause was the lead's briefs: an unbounded "everything, to gameplay, never
   stop" goal with an explicit escape hatch ("only stop at an owner decision"). A subagent is a
   finite-context session that must report when it goes idle; given a permitted-stop list, it stops
   at the first place it can fit into that list. Corrections that worked: cut the work into small
   *completable, verifiable* increments; **make the semantic decision yourself and hand it in the
   brief** (the `same-address stores allow` and `VCC = mask word, not Bool` decisions were the lead's,
   and the first agent to receive them as decided — not as questions — closed the stop); drop the
   "owner decision" escape hatch except for genuinely non-derivable values.
2. **Some agent reports mis-stated the gates and slips.** One claimed `style` passed when it failed;
   two claimed "no slips" while six `play` processes (one-GPU rule) were left running, and once used
   `sed -i` on `.rs` and `pkill -f`. The lead re-ran gates and killed strays by PID. Re-run every
   changed crate's tests + fmt + clippy yourself, and check `pgrep -fl psxrs-build` after any agent's
   run.
3. **The M6 "segment-2 zeroed" diagnosis was wrong** (segment-mapping arithmetic; the real cause was
   serving the base folder instead of `[patch, base]` to `/app0`). Trust the repro over the first
   hypothesis.

## 4. Repository state

- **Worktrees:** `/Users/chris/Projects/psxrs` (`macos`) only. `m6`, `m7`, `m5c`, `b0`, `rules`
  branches merged and deleted. Local branches: `macos`, `main`.
- **Dumps (read-only):** `/Users/chris/games/inFAMOUS-First-Light/CUSA00575` (+`-patch`) and
  `/Users/chris/games/inFAMOUS-Second-Son/CUSA00223` (+`-patch`). Never write into them; a folder
  source's ini/log go to the sibling `<folder>.host`.
- **Game builds** under `games/` (gitignored). Stale `*.sock` and `metrics-*.csv` in the `.host`
  dirs are disposable run output.
- **shadPS4 reference:** `/Users/chris/Projects/shadPS4-main` (read for facts only, GPL-2-or-later).
- **`.DS_Store`** is in `.gitignore`; never commit it.

## 5. Next session (in order)

1. Re-open M7 from `macos`: resolve the two divergent-wave gfx7 cases (side finding #11) as a wave
   model, then carry both titles to docs/11 §1 — per-title socket capture + the macOS `play.py`
   report (build the Q-M4 harness lane as part of it). Cut it into mergeable increments and merge
   each; do not give one agent the whole "to gameplay" with an owner-decision escape hatch.
2. After M7, the next waves are B-1/B-2 (Lane B, both need only B-0) and the M7-adjacent Ajm/Videodec
   depth if the titles' gameplay paths reach them; M1b stays gated (osxrs R1, Q-M12).
3. Short follow-ups carried in the ledger: nothing blocking.

## 6. Open questions (for the owner)

Still open, none blocking: Q-M9 (self-hosted runner vs manual grants), Q-M10 (TSC rate), Q-M11
(`DLC/` in scope?), Q-M12 (cross-repo `isa-core`, gates M1b), Q-M13 (fullscreen chord). Settled:
Q-M7, Q-M8, Q-M14, Q-M5, Q-M16 (see `docs/14` §Decisions).

## 7. Rules that bit this lead (full text in `00`, `04`, `AGENTS.md`; those win)

- The lead briefs, opens/removes worktrees, reviews reports, re-runs every changed crate's tests +
  fmt + clippy, reads captures, merges `--no-ff` into `macos`, keeps the ledger — and does not author
  wave code.
- Every brief has §3's parts; every report §5's headings; a report missing a heading is returned.
- Do not invent evidence; a `reference-matched` value does the real work and records provenance.
- On the Mac (`00` §4/§5/§7): kill by PID, GPU/window runs opt-in (`PSXRS_VULKAN=1`) and one at a
  time under a named grant, verify a window through the control Unix socket (`nc -U`), never
  `screencapture`, close with `quit` then confirm the PID is gone.
