# FLMAC-AUDIT — First Light, Mac lift

Plan (before investigation): freeze aa71eb45332e646d8158fdcb4dbf4a996c3816fd;
crosswalk host plans, ledgers and handoffs against ref ancestry and CI; inspect
retained run records and pictures, then trace each outstanding symptom into source.
Rank competing explanations by direct evidence, supply disproof and conditional
remedies, distinguish landed changes from qualification and Windows dependencies.
Only expected edit: this report. CPU-light read-only review; no execution gates.

## Built

2026-12-13 independent audit. **M7 remains open.** The strongest positive
evidence is a controllable escape into the city. The strongest negative
evidence is slow movement even without counted builds, a non-reproducible
route, and a failing strict harness even when the player exits normally.
No evidence here qualifies the exact integrated tip or the descriptor branch
for normal play. This is diagnosis, not a change to the implementation.

Index (16 open questions, 66 ranked hypotheses):

|Priority|IDs|Decision at risk|
|---|---|---|
|First|S stall, Q shutdown, C capture|Can play advance, be observed and end safely?|
|First|V restart, G scene, X shader semantics, T traversal|Do we draw and reach the intended world?|
|Next|P CPU feed, D device, J builds, B warm tails|Where does active play miss ~16.7 ms?|
|Next|M memory, K cache, A audio/movie, E evidence|Can the result survive a normal session and be verified?|
|Isolated|F framebuffer fetch|Is there a valid Mac copy-saving path?|

The numbered entries below rank investigation value **within** each question,
not probability estimates. Each gives source, observation, limitation or
contrary evidence, a prospective discriminator with predicted result, then
a conditional remedy. If the prediction fails, demote that explanation.
An absence of telemetry is not a negative measurement. Experiments are mapped
to their motivating question, not counted as defects merely for being unmerged.

### Scope, evidence key and provenance

* `AGENTS.md:47–61,86–135`, docs/04 §§1–7, 00 §§1–7, 01 X9, 02 §2.8,
  09 §§6–7, 11:13–30, 13 §§0.3/5.3 M6–7, 18:28–69,493–518:
  **minutes of actual movement, correct picture, about 60 fps, no crash**.
  Historic D1–8 numeric gates are superseded. Keep tails, physical controls,
  audio, G40 and faults visible. No new percentile contract. No pixel-reading
  scenario, forced progression, warning suppression or deadline extension.
* Read against docs/14 (especially :62,118–189,205 onward,1265–end),
  15 §§3/6, 16 §§2–5, 17 §§3–5, 19 §§3–7, 20 §§3–10/15 and later wave
  closeouts. docs/14:3–12 and docs/20 are **historical**: neither `a59e9a20`
  nor the 160 ms packed-image pier is the current baseline. Windows: docs/08
  predates FL; use docs/05:21–156,792 and FL60-WATCH/RETIRE, not its old title
  inventory. Wave names below denote `docs/waves/<name>.md`. No separate
  tracked file named wrap-up or Windows FL handoff found.
* All `.rs` references default to `aa71eb45`. `U` = `crates/gpu/src/services`,
  `P` = `U/platform`, `R` = `P/render`, `Y` = `U/renderer`, `S` =
  `crates/shader/src`, `Z` = `S/backend/spirv`, `O` = `crates/os/src`,
  `L` = `crates/build/src/cli`, `N` = `crates/front/src/services/platform/macos`.
  Explicit branch SHAs override the base. Source locations describe mechanisms,
  not proof the latest binary was used for an older run.
* Root `/Users/chris/Projects/`; default `psxrs-flmac-verify/build/play/`.
  Each following ID denotes a unique directory by timestamp and suffix.
  Bare `ID:line` = `player.out.txt`, `f` = `frames.csv` physical line
  (two headers), `r` = `report.md`, `s` = `steps.jsonl`, `g` = `game/run.log`,
  `#NNN` = numbered in-process capture on `sheet-ceil(NNN/12).png`.
  Times from different clocks require alignment. Counts and examples checked
  in files; XML joins, bench results, process supervision and device suites
  below are attributed to the waves, not independently rerun.

|ID|Run (all lift; `flmac-` after timestamp unless specified)|
|---|---|
|I|`psxrs-issref/build/play/20261212-161350-item6`|
|W1/WB/W2|`psxrs/build/play/20261212-{210544,211637,212738}-flmac-flight-{a1,b1,a2}` respectively|
|O1|`psxrs-flmac-close/build/play/20261212-214747-flmac-close`|
|L1/C1/C2|`20261212-223838` lifecycle-ramp / `225731` capture-v2-ramp / `231522` capture-v2-warm|
|LP/K/H|`20261213-004832` lane-proof-warm / `011500` key-reuse-a / `015016` history-verify|
|CC/CW/ST|`20261213-023930` clock-stop / `025555` clock-stop-warm / `032834` steady|
|A1/B1/A2/B2|`20261213-{040305,041757,043322,044435}` kept-{a1,b1,a2,b2} respectively|
|R1|`20261213-051923-flmac-recorder-map`, `a11d95f2`, host `bad71813…`, image `9d43da74…` (r:7)|

### Branches and acceptance

Snapshot via `git branch -avv`, `git branch -a --no-merged HEAD`,
`git ls-remote --heads origin`, `gh run list` and `gh run view`. Actual
remote had ten heads; local tracking refs for stage-reads and recorder-map
were stale. CI IDs below are Actions runs, not game runs.

|Ref (prefix `flmac-` for Mac waves)|SHA / CI|Disposition|
|---|---|---|
|`macos`, `gameplay-60fps`, local audit|`aa71eb45`; 49136994957 in progress (`macos` and both launchers green, `check` pending), 49105174709 green on gameplay|same tree; audit local only|
|`main`|`2153924d`|separate, no current CI inferred|
|descriptor-verify|`7d258992` green 49105350020|unmerged combined `f1d90738` + report; not independent fourth patch|
|descriptor-plan|`5d533f84` green 49103109003|includes `16bd82c1`; original qualification held|
|swizzle|`86346ac0` green 49104940307|includes `a47b1e89`; required before scratch qualification|
|flight-wip|`35c44b0c` green 49058066900|shelved, default off, not production|
|key-reuse|`b0ce657e` green 49077484617|`4404e1ea` probe; A failed, B never qualified|
|`issref-item6-wip`|`53bd15bf` red 49028357710|both workspace test steps failed; both launchers passed; no failure cause inferred from step names|
|`wave-fl60-retire`|`fd2a581f` green 49105143455|Windows-only follow-up branch, not ancestor|
|close, kept-hit, stage-reads, recorder-map|`df8841e6`, `ce894d01`, `4f1afc80`, `215ac369`; green 49058443362, 49095612239, 49089028051, 49100505830|local merged refs, absent live remote|
|`issref`, `fps3`, `m7b-bisect-wip`, `r1`|`8543c987` merged; `d6c004bd`, `00bbc889`, `ee1cc529` not ancestors|local historical; FPS3 conflict/noise (14:1487–1498), old bisect/tracker not candidates; CI unknown|

`.github/workflows/ci.yml:11–24,30–41,46–58,63–74` runs workspace and
launcher gates, no Mac gameplay matrix. `65329fe1` failure 49103314984
is not erased by subsequent green gameplay. **Windows owns `lent_memory_staged`
triage, GPU lifetime/reset, crossing imports and retirement.** docs/05:131–156:
bus 04 intro -4, cancelled pair, CPU evidence of possible premature turnover,
no observed eviction, bus 02 crossing diagnostic cancelled. No Mac attribution
from normalized bindings or Windows release costs. Reconcile shared resource
changes with that owner before comparing Mac results; no duplicate implementation
or reset experiment. Mac device loss remains a stop.

### Closed mechanisms versus open claims

* M7 §§26–29 mitigated the old lit-draw hang, import pressure and ring stop;
  not proof of all stalls gone. GFX-FL:38–181 and GFX2-FL:46–114,163–225
  supersede the speculative grade in docs/20: channel order, wash/halos,
  black shading, green patches and doubled bands have specific corrections.
  Dispatch degamma and compressed integer exports landed; actual forcing S#,
  integer attachment readback, glass and transient exposure remain unverified
  (GFX2-FL:243–254). No justification for a global recolor.
* FAULT-FL:82–167 distinguishes extra unlock after EDEADLK (R1:383, EPERM),
  stop reporting and timestamp pools from later real failures. W-FL-MAC-BASE:
  884–916,1027–29 clears the observed SMRD blocker. LP:3847–3876 and
  FLMAC-SPECIALIZATION:605–624 show both T# shapes for six hashes (905
  recorded, 12 preload acquisitions, 893 local), not completion or every
  shape. R1:437,2468 still falls back on two **different** problems.
* `7d258992` FLMAC-DESCRIPTOR-PLAN:205–218,244–250,284–344 and
  FLMAC-SWIZZLE:54–57, baseline control and matrix: VUID 04465 reproduced
  without scratch. `P/device.rs:118–133`, `P/device_portability.rs:1–38`,
  `P/resources/view_key.rs:50–72` at that SHA negotiate subset swizzle,
  guard unsupported remaps; enabled on both MoltenVKs, subset absent on
  KosmicKrisp. Combined 7 real tests × 3 ICDs, 96 comparisons, no validation
  errors reported. CPU filter 19 includes two guarded returns. No raw driver
  transcript located in play directories. This fixes the tested feature
  path **on branch**, not restart, game fidelity or all portability features.
  `R/descriptor_writes.rs:25–49,65` there recycles empty storage, rebuilds
  writes; no live set sharing. Full plan test-only. Review combined delta
  against base and requalify before integration; do not stack parent patches.
* GFX2-FL:115–162 lists inherited opt-in failures (loader, unsupported
  conservative/depth/geometry features, copies vs layout expectations,
  storage formats, memory timing, gfx10 Metal binding errors). Repeated
  binaries are not unique FL defects. Neither those old totals nor the
  narrow three-driver passes establish current full-suite status. D-M6
  `47a670fd` fallback compiler failure (14:30–32, M7 §12) is historical;
  no current full-game KosmicKrisp qualification.

## Tests

None executed per brief. No product changes, builds, tests, live profiling,
GPU use or dump access. The discriminators below are proposals for the lead;
prefer bounded CPU fixtures, then separately granted device or lift checks
with identical image, driver, seeded cache, diagnostics, load and landmarks.
For speed use interleaved pairs and retain failed arms. Require unchanged
output and error behavior; don't add overlapping spans as possible savings.

## Verified

Read-only evidence checks: enumerated 16 verify, 60 main, 20 ISSREF and one
close play directories. Surveyed verify frame maxima, private-memory maxima
and exit tails, selected sibling records, sample stacks and contact sheets.
R1 r:5–15,131–139,154–160: 492.6 s, 136/136 steps, 88 shots, 94 inputs,
load 6–42%, player 0, **harness 1** (14 restart warnings), G40 true.
20.884 whole-run FPS is not movement. R1 f:8315–8354 corresponds to
FLMAC-RECORDER-MAP:246–291's 40 moving intervals, 73.431 ms mean,
13.618 fps, no counted builds; f:8318 alone is 102.713 ms. Its :292–378
is the source of the following trace joins, not a new XML reduction.
R1 `recorder.map:342407–342422` independently shows attachments, P/E
and twelve intervening draws for 2997/6. R1 #037–048 shows shed, damage,
turn and healing warning; #073–088 reaches a storefront then an overlook,
not continued walking through the wall. W2 #049–060 and B2 #049–060 reach
Salmon Lake; A2 #049–051 instead shows warning, black, dock. Shot names
are commands, not proof of location.

### S — apparent hard stall during play (high consequence, attribution weak)

1. **History/fence lock cycle on old hosts.** K s:2188–2191 stays at
   9117 with responsive status; K:3402–3408 quit/DONE without detach.
   `P/in_flight_history.rs:11–64` now polls outside the mutex; old cycle
   reproduced synthetically (FLMAC-HISTORY:21–71), no K stacks. Gate a
   pending proxy and simultaneous confirmation on old/new code → only old
   confirmation blocks; retain landed split, require same-generation
   markers before calling this K's cause.
2. **Earlier reservation never handed off.** `P/queue.rs:138–160`,
   `P/resources/command_joined.rs:73–127`; K:3375 shows frequent drains
   before silence but no outstanding ticket ID. Trace reserve/send/answer
   sequence → stationary missing predecessor while later jobs queue;
   guarantee explicit completion or failure of every reservation.
3. **Orphaned pipeline builder.** `U/single_flight.rs:89–126,161–190`;
   K f:461 shows 142 creates and 12.052 s earlier; K f:9119 has no
   following interval, no panic proof. Fail a builder while another takes
   its key → stranded Building with idle workers; unwind-safe failure
   publication and wake if reproduced.
4. **Driver execution stops inside a vertex loop.** `Z/loops.rs:110–130`,
   `P/resources/completion.rs:114–136`; W2 s:2214–2220 stops reporting
   after 9510, unlike responsive K; neither proves a submitted hung job.
   Inspect last submitted shader and bounded offline loop replay → unchanged
   induction/exit mask only on failing input; correct lowering/bounds or
   refuse by name, never silently truncate. ISSREF:447–451 is reference risk.

### Q — shutdown after stop (separate worker and guest)

1. **Old image polls compiled away.** H `history.sample.txt:208–226`
   samples `lx_tsc` after H:3705–3707 detach/save, H g:2205 fatal.
   `crates/translator/src/{lower_misc.rs:54–60,c_header.rs:144–150}`,
   `crates/build/src/services/platform/lift_image.rs:74` make coverage
   image-dependent. R1:4131–4140 succeeds, no proof which poll fired.
   Compare old/new symbol and stop-only clock loop → old misses stop;
   deploy matching rebuilt image and host, record poll acknowledgement.
2. **Running command prevents join.** K:3402–3408, g:2117 has DONE but
   no close lines, contrary to H. `U/command_thread.rs:53–82,165–181`,
   `L/lift_run/graphics.rs:73–83`. Gate one running frame plus queued
   frame and stop → stop waits only for active job; instrument and unblock
   that job's cancellable waits, preserve real completion before destruction.
3. **Other guest wait never observes lifecycle stop.** `L/lift_run/graphics/close_stop.rs:68–89`,
   `O/registry.rs:64–74`; H r:159 timed out despite detach, but sample
   favors clock and K had returned. Stop in blocked import without clocks
   → registry stopped but waiter silent; connect that wait to cancellation
   and retain independent guest faults.
4. **Presenter drain/final save blocks worker.** `U/host.rs:112–127`,
   `P/pipeline_cache.rs:134–170`; O1:444–445 ends at detach, H completes
   save, so not universal. Time drain, detach, final get-data and rename
   separately under delayed reader → one missing return identifies stage;
   shorten critical section or move nonessential persistence after safe
   detach. Keep 20 s guard and stage attribution (`L/play/closing.rs:13–52`).

### C — capture and control availability

1. **Presenter held across slow work.** `U/host.rs:91–96,147–164`,
   `U/close_gate.rs:65–87`; C1:5685–5719 ID1917 spends 3000.261 ms
   inside host across two dispatch builds. K:3390–3401 repeats ~3 s
   without proof of compilation. Record holder and lock acquisition →
   patience expires before ownership; publish immutable completed frame
   independent of next present.
2. **Readback blocks after acquisition.** `P/present/from_target.rs:64–95`;
   C1:4649–4656 host 2229 ms then PNG, not proof of lock delay. Split
   acquisition from copy fence → long post-lock command wait; stage
   completed copies with frame identity, respecting resource ownership.
3. **No surface or swallowed readback error.** `U/host.rs:93–95`
   collapses errors and absence; L1 g:560,690 says no retained frame,
   but C1's exact timeout favors contention. Inject missing vs failed
   surface → distinct causes with same old reply; propagate typed reason,
   retry only recoverable absence.
4. **Serial shell starved by prior request.** `N/message_loop.rs:39–91`,
   `N/capture.rs:25–66`, `scripts/play_capture_retry.py:43–84`.
   W2 r:8,37 loses status; C1:4697–4700 shows actual PNG/reply success
   and K quit works. Hold PNG writer, queue status → delayed dequeue,
   not host time; offload bounded encoding with request-specific result,
   preserve FIFO and no stale reply.

### V — 14 MoltenVK warnings and possible geometry discrepancy

Known trigger class: Metal cannot disable restart. Open question is **which
pipelines use it and does it change any draw?** R1:373–378,384–390,392,
r:20–33. G28 docs/05:836; do not filter `scripts/play_result.py:13–27`.

1. **Unused prewarmed strip pipelines.** `R/pipeline_bank.rs:150–180`,
   `R/pipeline.rs:67`; all warnings cluster around R1:381,391 preload,
   but that lacks key IDs. Join creation to first take → some warned keys
   never execute; restrict prewarm to valid topology variants.
2. **Executed strip with no sentinel.** `Y/formats.rs:100–110`,
   `Y/vertex_range.rs:91–109`; R1 r:135 no reported skipped draws, no
   index values either. Census warned draws by width/range → no all-ones
   indices; use proven-equivalent restart-enabled variant for those draws.
3. **Guest intended a restart.** `Y/vertex_range.rs:91–100` counts
   every index; R1:2628 shows substantial index reuse but not reset state.
   Replay reset-enabled strips with tokens → CPU range wrong even if Metal
   splits correctly; decode reset registers, normalize token and range.
4. **Legitimate maximum index cut by Metal.** `R/pipeline.rs:67`,
   `Y/vertex_range.rs:94–104`; R1:373 warning permits this, #074 detailed
   geometry does not establish it. Reset-off fixture with real max vertex
   → missing connecting triangles only there; widen or expand topology
   preserving winding, degenerates and provoking vertex.

### G — black transitions, brightness, glass and texture fidelity

1. **Guest damage/respawn fade.** A2 #049–051 and #056 show warning,
   black then dock; B2 #050 is city. `P/present/from_target.rs:27–64`
   can faithfully present a dark source, but no guest-state oracle.
   Compare final draw and HUD state at consecutive flips → intentional
   fade before relocation; correct route classification, not colors.
2. **Exposure/grade response to lighting.** `Y/stage_second.rs:48–71`,
   `Y/degamma.rs:9–31`; R1 #045–048 swings bright with warning, not
   evidence of a forcing sampler. Trace exposure input and actual S#/T#
   through turn → mismatch only under forced decode; fix conversion at
   first divergent sample, otherwise retain guest adaptation.
3. **Replaced target loses underlying glass/scene.** `R/stored_larger.rs:45–85`,
   `R/sets.rs:136–163`; R1:2637 reports 1128 replacements, no glass
   identity. GFX2-FL fixed the known bands. Track `29c851e0` and
   `8fd9d0000` generation before/after partial writes → untouched pixels
   differ from prior lit image; preserve covered subresources on replacement.
4. **Wrong kept image on streaming change.** `R/textures.rs:95–165`,
   `R/kept_texture.rs:34–52`; R1:2625–2631 has changes but zero patched
   byte comparisons on that line; B2 #054–060 shows real detail. Compare
   forced fresh vs kept bytes at equal stamps during transition → mismatch
   confined to alias/dirty range; invalidate by generation and overlapping
   writes, not blanket reload.

### X — shader/resource hazards beyond photographed scenes

Reference-derived risks from ISSREF:421–451,837–855; **not observed bugs**
without the specified positive test. R1 is the exposure lead, not an oracle.

1. **Incorrect buffer length on Metal.** `Z/draw_lengths.rs:33–45`,
   `Z/draw.rs:154`, `R/sets.rs:54–68`; R1:2629 shows heavy buffer use;
   DEV5 digests agreed, no range truth table. Exercise subranges, offsets
   and last valid word → shader length differs from descriptor; pass
   checked byte counts on affected driver only.
2. **Cross-half exchange races.** `Z/shared_updates.rs:93–106`;
   R1 #041,078 neon particles, no temporal proof of flicker. Replay
   uniform producer/consumer loops across halves with and without proper
   buffer visibility → unstable reads converge only with synchronization;
   add proven uniform-flow barriers for those hazards, coordinate Windows.
3. **Targetless effects lost.** `Y/request_draw.rs:42–57,77`,
   `Y/targets.rs:110–116`; R1 r:135 zero survey skips does not count
   all early returns. Census rejected draws with stores/queries → nonempty
   side effects; execute attachmentless path for those, retain true no-ops.
4. **Depth clear reaches a sampled plane.** `Y/targets.rs:69–105`,
   `R/sets.rs:141–160`; R1 `recorder.map:342408` confirms depth
   attachment, not clear. Compare depth before/after color-only scissored
   pass → untouched region changes; constrain clear to guest write scope.
5. **Nonfinite values spread through post.** `R/sets.rs:89–99`,
   `Z/image_stores.rs:61–90`; A2 #050 black but full fade, not the reference's
   black squares. Instrument first nonfinite HDR store and blur footprint
   → spatial propagation independent of damage; correct originating
   arithmetic or format conversion only with reference evidence.

### T — traversal beyond booth, reproducibility and actual controls

1. **Timed holds cover different simulation distances.** `scripts/scenarios.toml:535–544`;
   A2 #049 vs B2 #049 and FLMAC-KEPT-HIT:552–562 diverge despite similar
   initial read durations. Combat already differs. Count guest reads and
   flips between input edges for matched starting heading → blocked arms
   have fewer movement updates before steering; design a less marginal
   timed path and verify manually at landmarks.
2. **Camera-relative collision.** `scripts/scenarios.toml:540–549`;
   R1 #043–045 faces water, #083–088 a parapet, despite R1:3965–4101
   forward then neutral. Not proof of collision state. Change only yaw
   before forward → lateral displacement and clearance; correct heading,
   exclude stationary intervals from speed evidence.
3. **Guest damage interrupts escape.** `scripts/scenarios.toml:536–543`
   pauses between bursts; A2 #049–056 warning/reset, R1 #047 warning
   yet later city. Compare matched cover vs exposed dwell and subsequent
   HUD/location → resets track health rather than camera; shorten exposed
   dwell and classify interrupted legs separately.
4. **Input delivery/release differs outside automation.** `O/pad/port.rs:82–110`,
   `crates/input/src/services/platform/macos.rs:123–145`,
   `L/play/run/host.rs:8–19,79–83`; R1:3352–3381,3913–3916 confirms
   synthetic button release; K s:2190 says pads none. Pair actual device
   and keyboard transitions with guest reads in focused normal play →
   source-specific missing edge; repair mapping/focus or release handling
   only if absent. No physical controller conclusion from socket reads.

### P — CPU feed, continued draws and exposed gaps

R1:2354,2422 shows 3.77/3.87 s idle before full batches per reporting
group. FLMAC-RECORDER-MAP:335–378 finds 18.501 ms/flip gaps with queued
work, 10.223 before commands on continued draws. These overlap. Do not
equate late **last** draw with starvation of the whole queue.

1. **Repeated texture/view/sampler work.** `R/sets.rs:78–107,121–134`,
   `R/textures.rs:95–165`; R1:2620 has 1,574,203 texture uses in a
   nearby group; mapped `6353e48b` largely under objects. Already cached
   images and A1/B1, A2/B2 texture savings (FLMAC-KEPT-HIT:610–625,
   984→887, 934→848 ns/use) did not remove gaps. Count repeated exact
   image-generation/view and sampler keys against exposed samples → a
   short reuse distance with repeated ownership work; share immutable
   lookups per safe batch, preserving stamps, errors and lifetimes.
2. **Descriptor updates dominate after lookup.** `R/sets.rs:38–118`,
   `R/descriptor_writes.rs:12–52`; R1 `recorder.map:342409–342422`
   illustrates many draws per pass but no write counts. Only 19 descriptor
   samples in selected subset and scratch extrapolates ~0.062 ms/flip
   (`7d258992` FLMAC-DESCRIPTOR-PLAN:244–250). Split update call from
   allocation → driver updates dominate only if time remains after scratch;
   specialize checked layouts then. ISSREF 10 push templates unqualified;
   REC-FL's combined push experiment hung, not a safe shortcut.
3. **Cloning already-adopted keys.** `R/pipeline_bank.rs:67–84`,
   `b0ce657e` same :68 and `U/single_flight.rs` borrowed admission;
   R1:4136 14,597,834 asks vs 1,439 worker builds. K s:2191 failed
   on A, not candidate; recorder samples don't time command-side clone.
   Compare ask-side cycles and first-ready gaps on current base →
   fewer clones but only prioritize if readiness moves; use borrowed
   admission without changing failed-slot retry.
4. **Guest read/watch serialization upstream.** `Y/stage_second.rs:25–47`,
   `P/wave_flight.rs:119–150`; R1 f:8354 12.273 ms looks; WB:6516–6518
   has hits but also locked negatives. `35c44b0c` `P/wave_flight_reads.rs:70–110`
   bypassed ~47% yet W1/WB/W2 booth 14.320/14.219/14.008 and burst
   10.298/10.295/9.980 (branch W-FL-MAC-BASE, ledger `7d258992`
   “Shelved”); W2 disabled, no B2. Compare lock occupancy **only before
   first-ready** → meaningful uncovered waits or reject bypass; optimize
   validated ranges only. `4f1afc80` fixed storage, not folded reads:
   FLMAC-STAGE-READS:70–98 synthetic mixed 365→328 ns, no gameplay proof.

### D — GPU work itself exceeds budget

R1 f:8315–8354, `gpu.xml` Metal frame 55 buffer/encoder
74724304463/74724304473, FLMAC-RECORDER-MAP:292–334: 24.854 ms
depth-zero vs 29.849 all-depth player union. Neither is the 73.431 ms
wall, and perfect CPU feed alone is insufficient on this cut.

1. **Fragment-heavy family.** `R/record.rs:106–148`, `Z/draw_lengths.rs:33–45`;
   R1 `recorder.map:342407–342422`, 40 long passes averaging 4.942 ms,
   4.636 fragment; shader `d4b68fad` twice, `dd80372e` ten times.
   Not per-draw attribution or proved sea. Replay matched draws isolating
   sample vs guarded loads → one family dominates with unchanged digests;
   eliminate redundant address/guard work, not required shading.
2. **Compute synchronization/occupancy.** `Y/compute_lane_run.rs:148–183`,
   `Z/shared_updates.rs:93–106`; R1:2354 wave gaps, same cut 7.279 ms
   all-depth dispatch but only 2.075 depth zero; no hash join. Compare
   per-program occupancy and differential outputs on actual groups →
   long producer/consumer barrier, not many tiny groups; narrow proven
   scope only. ISSREF 7 open; DEV4-FL disproved indiscriminate removal.
3. **Feedback copies across many passes.** `R/parts.rs:83–127`,
   `R/sets.rs:136–160`; R1 `recorder.map` C rows batches 2978–4389,
   4.110 ms all-depth copies vs just 0.022 after the long pass. Group
   by unchanged generation/subresource → repeated copies without writes;
   reuse exact compatible read-only versions. F is not a prerequisite.
4. **Post-encode queue bubbles.** `P/resources/command_joined.rs:73–126`,
   `P/queue.rs:150–160`; R1:2422,2623 persistent full gaps, mapped
   5.797 ms after encoding, not necessarily waiting for submit. Join
   commit to first GPU start → held reservations account for delay if
   commit late; bound holding by actual waiter state. If already committed,
   investigate dependencies, not batch size. R1:2624 state 7.3/15 is
   correlation; ISSREF clock filler and late-dispatch 8b lost, both out.

### J — cold and residual warm compilation stalls

1. **Graphics preload race.** `R/pipeline_bank.rs:86–119,150–180`;
   K f:461 12,051.553 ms / 142 creates, B1 f:467 10,207.543 ms,
   A2 f:469 1,043.893 ms also 142. Counts don't measure duration.
   Join requested key, worker start/end and foreground take → slow arms
   consume before ready; prioritize observed first-use keys, preserve
   foreground error handling.
2. **Novel dispatch variants.** `P/wave_bank.rs:88–117,143–180`,
   `Y/compute_lane_trace.rs:146–190`; CC:8923–8924 376 dispatch creates,
   CW:3901–3902 still 23. C1:5685–5719 expensive shape fallback now
   countered by LP:3847–3876. Diff full key/digest at first use → misses
   outside those six; seed validated variants without assuming one shape.
3. **Translation outside common counters.** `Y/compute_lane.rs:81–126`,
   `Y/modules_compile.rs:33–83`; R1:4134–4137 561 translations / 307 ms,
   R1 f:3615 zero counted but 106 ms programs. Not enough aggregate
   measured translation to assign the tail. Time lane compile separately
   by variant → hidden cold translation inside zero-count intervals;
   cache checked specializations if material.
4. **Compiler fallback path remains expensive.** `S/translate/vector_wide.rs:70–85`,
   `S/translate/masks.rs:88–100`; R1:437 `a8b68717` binary64,
   :2468 `c73c37c1` integer SGPR16 as mask. Wave execution is supported,
   no measured dominant cost. Replay each against wave results with
   build/execute split → expensive wave-only variant; implement exact
   conversion or verified mask semantics, never assume hardware f64.

### B — burst tails even with no counted creates

CW f:8521–8528, FLMAC-CLOCK-STOP:423–470: booth 14.563 vs burst
10.031 fps; burst median 87.563, p95 202.267 ms, zero counted creates;
cold burst p95 556.191. FLMAC-KEPT-HIT:567–625 reports p95 up twice
despite faster texture phase, differing load and poses. No general FPS win.

1. **Streaming uploads serialize.** `R/texture_uploads.rs:59–79`
   explicitly waits off Windows. R1 f:3615 reads 216,230,656 texture
   bytes, 859.940 ms; different scene from CW burst and bytes ≠ upload
   time. Tag upload and first consumer → late first use after long wait;
   retain staging to proven completion and overlap independent work.
2. **Binding drain behind effect dispatch.** `Y/compute_lane_run.rs:149–182`,
   `U/command_thread.rs:142–160`; K:3375 shows dispatch and label
   drains, CW f:8523 heavy reads/programs but f:8524 less. Join effect
   gates to preceding draw counts → backlog spike before dispatch;
   overlap only independent preparation, not the regressing 8b reorder.
3. **Group completion latency.** `R/flight.rs:151–190`,
   `P/wave_stream_retire.rs:69–120`; R1:2622 full batches waited
   1076 ms in group, CW f:8524 longest has little batch wait. Compare
   needed ticket vs last group fence → material excess only on subset;
   bound independent grouping, retain query completion guarantees.
   FEED-FL timeline-only variants already failed to improve the pier.
4. **Synchronous non-target stores.** `Y/compute_lane_run.rs:172–190`,
   `R/stored_read.rs:18–55`; R1:2620 six read-backs / 11 ms, could
   include captures, ISSREF:759–765 found no pier case. Tag destination,
   first overlapping guest read and wait during burst → only nonempty
   written lists with late reads offer overlap; defer write-back with
   ownership and full access coverage only then. No wait deletion.

### M — memory pressure and teardown notice

Footprint and teardown are not interchangeable. R1 `game/metrics-6915.csv:479`
12,319.1 private_mb; specialization `20261213-002051-flmac-specialization-ramp`
`game/metrics-*.csv:485` 13,464.0. No repeated identical traversal or
allocation ledger proves a leak. The 256 MB message is wave-only evidence
(`7d258992` FLMAC-DESCRIPTOR-PLAN:331–336); no allocation ID or raw stack.

1. **Mapped working set.** `P/guest_imports.rs:66–102,137–181`;
   R1:2371,2640 59 live / 9344.9 MB vs A1:3436 82 / 7424.9 MB.
   Mapped size is not incremental resident memory. Match unique resident
   pages to guest sections on return to scene → plateau with stable map;
   reduce redundant coverage only with Windows lifetime owner's proof.
2. **Retained per-flight pools.** `R/draw_memory.rs:81–115,140–170`,
   `R/flight.rs:151–190`; R1:371–372 adds 56.2 MB slots, :2638 no
   draw buffers made/freed that interval. Census capacity by peak and
   post-idle generations → unused capacity persists but no new owners;
   trim only spare retired slots on pressure.
3. **Image/view owner delays context teardown.** `R/objects.rs:176–195`,
   `P/resources/image_allocation.rs:123–188`; branch notice above also
   predates scratch; R1:4133 zero guest leaks cannot exclude GPU objects.
   Compare empty device, one draw and repeated destroys with allocation
   IDs on patched vs SDK → application object still live or patched-only
   constant pool. Order final releases if ours; otherwise isolate driver
   report. Do not infer a 256 MiB guest cell from rounded size.
4. **Deferred driver reclamation across fixture devices.** `P/context.rs:170–194`
   drains both image pools and waits idle before destroying device;
   FLMAC-KEPT-HIT:154–158 reports a physical-device line during the last
   test, no validation error. Doesn't identify the allocating device.
   Compare isolated test processes vs sequential devices with per-context
   alloc/free balances → only same-process patched driver reports residual
   despite balanced frees; isolate driver release timing and file a minimal
   reproducer instead of subtracting 256 MB from process totals.

### K — pipeline-cache `VK_INCOMPLETE` and persistent data (run K is unrelated)

1. **Concurrent cache growth during sizing.** `P/pipeline_cache.rs:128–161`,
   `P/pipeline_cache_load.rs:33–67`; A1:3478 `VK_INCOMPLETE`, :3515
   73,946,261 bytes saved; C1:5039 similar. Later valid payload argues
   against permanent corruption, not proof every save succeeded. Compare
   size/fill while builders active vs quiescent → mismatch only in active
   window; serialize snapshot or bounded retry, validate digest/next load,
   retain prior good file.
2. **Overlapping save callers.** `Y/device.rs:132–158` periodic saver,
   `U/host.rs:118–126` and `P/context.rs:172` close paths. L1:3056–3064
   spans DONE, but ST:3079 occurs well before :3707. Stamp save reason,
   entry/exit and handle → overlapping snapshots on same handle near
   quit; single-flight saves and unique staging if confirmed. A temp-file
   race alone cannot emit the driver's serialization warning.
3. **Driver misestimates fixed snapshot size.** `P/pipeline_cache.rs:146–151`;
   A1:3478 and C1:5039 each fail a four-byte write, final saves succeed.
   Repeat read-only size/fill on an immutable cache with bounded excess
   capacity on both MoltenVKs → reproducible short count with no builders;
   correct driver sizing or use documented bounded allocation and validate.
4. **Serialization pressure from a particular seeded payload.**
   `P/pipeline_cache.rs:49–93`, `P/pipeline_cache_load.rs:19–49`;
   ST:3079 then :3707 saved 70,920,416 bytes, R1:381 accepted that
   size without proving driver hits. A1/B1 shared seed but only A1 warned
   (FLMAC-KEPT-HIT:391), weakens deterministic corruption. Compare
   fresh vs validated seed with identical creation order and no simultaneous
   save → failure only after merge; quarantine incompatible payload by
   maker/schema and fix merge path. Preserve raw failures and last good
   cache; `VK_INCOMPLETE` alone proves neither data loss nor success.

### A — intro pacing and audio quality (secondary, silent runs)

1. **Flip phase jitter.** `O/video_out_flip/pacing.rs:31–56`;
   R1:402,412 first group median 33.2 ms, p95 36.5, acquire short;
   MOV-FL:205–219 reports residual repeat/skip after reorder. Correlate
   PTS, vblank and completion → repeats after early completion then
   catch-up; align movie pacing only if confirmed, guard shared titles.
2. **Reorder edge at sequence change.** `O/videodec/reorder.rs:112–170`;
   R1:444 long early interval, no per-picture IDs; MOV-FL found correct
   sampled scenes. Trace reordered POC through flush → missing boundary
   picture even with regular flips; drain pending pictures by stream rules.
3. **Guest producer starvation.** `O/audio_out/port_use.rs:55–74`;
   R1:419,2072,2442 device 2 reaches 15 underruns, drift ~−10 ms;
   :2642 device 1 zero. Align buffer arrival gaps with guest scheduling
   and stalls → late submissions before depletion; separate scheduling
   from blocking graphics where ordering allows.
4. **Silent timing model differs from actual sink.** `O/services/platform/audio_macos/sink.rs:40–62,142–188`;
   R1 r:15 silent, :2641–2643 shallow second queue. No audible evidence.
   Compare guest timeline with real callback consumption in normal play →
   divergence only at sink; correct buffer pacing or metric accounting
   according to measured callback timing, not an arbitrary drift threshold.

### E — evidence can overstate or understate success

1. **Static report metadata hides actual mode.** `scripts/play_acceptance.py:20,92–112`
   vs R1:380 IMMEDIATE 1234×658 and r:132 “not logged”, 1920×1080.
   Different render vs window sizes are legitimate. Parse swapchain epochs
   → logged mode available, potentially changing; report both dimensions
   and observed modes independently.
2. **Intervals mistaken for lost presents.** `scripts/play_frames.py:23–45,77–119`;
   R1 f:3 empty first interval, r:134 10233 vs 10234. No per-present
   identity proof. Reconcile first/last boundaries and accepted IDs →
   one offset disappears with origin; label counts separately, investigate
   only residual drops.
3. **Interleaved output hides lifecycle records.** `N/request_report.rs:66–89`,
   `crates/build/src/lift/runner_macos_c/entry.rs:93`; C1:6220–6223 glues DONE
   and boundary to quit records, R1:4131–4133 clean. Compare framed
   separate sinks vs anchored parsing → missing records recovered for
   C1, not necessarily H; retain structured per-stream exit evidence.
4. **Automated completion mistaken for normal play.** `scripts/scenarios.toml:520–549`,
   `scripts/play_acceptance.py:92–115`; R1 r:6–15 steps complete yet
   #085–088 stationary. B2 #059 shows actual progress but no continuity
   proof. Compare manually verified active windows, focused pad/keyboard,
   transition and save/reload under normal host → shorter qualified
   duration than wall or a later named blocker; report those boundaries.
   No current save/reload, sustained free play, audible output, crash-soak,
   matched console oracle or exact-tip run located.
5. **Capture identity can lag a status advance.** `scripts/play_lift_run.py:143–144`,
   `scripts/play_capture_retry.py:43–84`; R1 s:2283 records null captured
   frame ID, C1:5685–5719 has successful replacement but no identity.
   FLMAC-CAPTURE:290–299 places flip 9145 before failed request. Join
   retained surface generation to control response → some advances
   predate actual capture; return the exact copied frame ID and timestamp,
   retain uncertainty for legacy replies.

### F — ISSREF item 6 pipeline refusal (unmerged only)

All source in this subsection `53bd15bf`. I:622–627 three
`MTLPixelFormatInvalid` compile errors; I:861 command buffer 17 word
1476, result −3. Not a base crash. No failing MSL/attachment tuple
identified here. 29% own-pixel eligibility in ISSREF is not a saving.

1. **Selected attachment absent from final colors.** `Y/stage_fetched.rs:33–53`,
   `R/blend_states.rs:23–47`; I:623 fits undefined hole, but selection
   checks target format. Compare selected export vs finalized format vector
   for word 1476 → omitted/masked slot; validate against final pipeline
   attachments, use copy path when absent.
2. **Binding maps to multiple aliases.** `Y/stage_fetched.rs:40–51`,
   `Z/fetched.rs:13–25`; I:625 no binding dump; loop can append more
   than once, layers restricted. Fixture with duplicate address at two
   outputs → selected index depends on order; require unique exact
   subresource mapping or decline fetch.
3. **Input attachment numbering differs under dynamic rendering.**
   `Z/resources.rs:85–102`, `R/pipeline.rs:126–147,174–182`; I:627
   compiler reports invalid pixel format, no translated Metal index.
   Compare dense slot zero vs sparse nonzero with correct formats →
   failure only sparse despite matching SPIR-V; negotiate explicit local
   mapping if supported, otherwise keep copy.
4. **Specialization lost across key reconstruction.** `Y/module_key.rs:50–51,95,130–132,166`,
   `R/key_parts.rs:96–108`; I:622–627 repeated failures, but fetched
   vector explicitly keyed. Round-trip two layouts sharing shader words
   through store/preload → wrong decoration only after reuse; include
   missing layout identity and version records if shown. If fresh also
   fails, prioritize 1–3. No merge on red CI or missing byte comparison.

## Unproven

Order for lead review: close attribution gaps S/Q/C with stage identities;
review swizzle control and V independently; require T/G landmark evidence
on the same host before comparing P/D and J/B. Record cache, memory and
close tails on those checks. Keep F, borrowed keys and flight bypass
isolated. No recommendation to rerun a hang or change shared lifetime
policy. Failure to find a cause is not proof of safety.

Scope excludes Second Son, DLC, native lane, unrelated launcher/backlog
and Windows implementation. Historical checks above are not requalification.
Inspected selected records and pictures, not every frame, all trace rows,
every old worktree artifact or CI failure log. Missing: contemporaneous
K/W2 stacks, raw teardown attribution, per-draw restart state, compiler
hit telemetry, shader/console truth for later scenes and normal-play results.

## Slips

None.

## Questions

None requiring an owner decision. Lead review requested against docs/04 §7.
