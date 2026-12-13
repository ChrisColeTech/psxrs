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

Pass 2 against review `23015eeb` (documentation-only descendant). All
production source and historical ledger line numbers remain at `aa71eb45`
unless qualified. **20 ranked sets × 4–5 = 85 entries** (19 unresolved
observations and V's four exposure cases). GF, X, TP and E are independent
qualification controls. Section/rank uses a dot (C.1); C1 is a run,
K before a line or file is a run, K.1 is a save hypothesis. **Index**:

|Priority|IDs|Decision at risk|
|---|---|---|
|First|S stall, Q pre-detach, QG post-detach, C capture, W control|Can play advance, be observed and end safely?|
|First|V restart, G black, GX exposure, GF glass, X shader controls, T traversal, TP physical input|Do we draw and reach the intended world?|
|Next|P CPU feed, D device, J builds, LD load, B warm tails|Where does active play miss ~16.7 ms?|
|Next|M working set, MT teardown, K cache save, A movie, AU audio, E evidence|Can the result survive a normal session and be verified?|
|Isolated|F framebuffer fetch|Is there a valid Mac copy-saving path?|

Revision response (old → new):

* S.1 → historical control; S.2–4 → S.2/4/5; new S.1/3 old-ticket vs
  submitted-fence waits. Q.1/3 → QG.1/3, Q.2 → Q.1–3 + queue invariants,
  Q.4 → Q.5 vs QG worker-return control. C.1–3 → C.1–4; C.4 → W.
* V.1–4 retained as exposure cases with non-indexed control. G.1 → G;
  G.2 → GX; G.3/4 → GF controls. X.1–5 → five independent controls.
  T.1–3 retained plus T.4; old T.4 → TP.
* P.1–4 retained, D.4 → P.5. D.1–3 now distinguish actual issue sites;
  D.4 tests pass fragmentation. J.1–3 retained plus J.4; old J.4 → J-F64
  and J-MASK controls; LD separates startup. B.1–4 → B.4/1/3/5 plus B.2.
* M.1/2 retained, M.3/4 → MT; K.1–4 re-evaluated against driver and ash.
  A.1/2 → A.1/4, A.3/4 → AU.1 and normal-sink gate. E.1–5 → facts/controls
  E1–5. F.4 → reachability control, new F.4 format conversion; CI cause below.

Decision order: (1) cheap CPU interleavings S/Q and return/abort controls
before any live retry (safety); (2) branch validation, V census and W/C
stage proof before trusting a picture; (3) T/G landmark and transition
checks, LD phase boundaries and B/P/D attribution on the same permitted
run (largest measured costs); (4) manual E/TP/AU and deferred F. Device
experiments cost more than offline record/fixture checks. No run authorized.

The numbered hypotheses rank investigation value **within** each question,
not probability estimates. Each gives source, observation, limitation or
contrary evidence, a prospective discriminator with predicted result, then
a conditional remedy. Each arrow is a required signature: **exclude that
mechanism for the tested occurrence if the measured signature is absent**
with complete coverage and working positive control. Unobserved stages
remain unknown. Entries marked control are not alternative diagnoses.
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
  `MV` = retained `psxrs-issref/build/moltenvk/src/MoltenVK/MoltenVK/GPUObjects/`
  under Projects; `MP` = `MV/MVKPipeline.mm`, `MS` = `MV/MVKShaderModule.mm`.
  These are source checks of the patched driver, not an assertion about
  system SDK internals or unlogged runtime flags. `Pipe` below is
  `crates/front/src/services/platform/pipe_macos.rs`.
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
|`macos`, `gameplay-60fps`, audit evidence base|`aa71eb45`; 49136994957 now green 4/4, 49105174709 green on gameplay|pass-1 ref snapshot, local audit since checkpointed `23015eeb`|
|`main`|`2153924d`|separate, no current CI inferred|
|descriptor-verify|`7d258992` green 49105350020|unmerged combined `f1d90738` + report; not independent fourth patch|
|descriptor-plan|`5d533f84` green 49103109003|includes `16bd82c1`; original qualification held|
|swizzle|`86346ac0` green 49104940307|includes `a47b1e89`; required before scratch qualification|
|flight-wip|`35c44b0c` green 49058066900|shelved, default off, not production|
|key-reuse|`b0ce657e` green 49077484617|`4404e1ea` probe; A failed, B never qualified|
|`issref-item6-wip`|`53bd15bf` red 49028357710|both workspace style tests failed; launchers passed; preserve unfinished branch|
|`wave-fl60-retire`|`fd2a581f` green 49105143455|Windows-only follow-up branch, not ancestor|
|close, kept-hit, stage-reads, recorder-map|`df8841e6`, `ce894d01`, `4f1afc80`, `215ac369`; green 49058443362, 49095612239, 49089028051, 49100505830|local merged refs, absent live remote|
|`issref`, `fps3`, `m7b-bisect-wip`, `r1`|`8543c987` merged; `d6c004bd`, `00bbc889`, `ee1cc529` not ancestors|local historical; FPS3 conflict/noise (14:1478–1488), old bisect/tracker not candidates; CI unknown|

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
  884–916,1027–1029 clears the observed SMRD blocker. LP:3847–3876 and
  FLMAC-SPECIALIZATION:605–624 show both T# shapes for six hashes (905
  recorded, 12 preload acquisitions, 893 local), not completion or every
  shape. R1:437,2468 still falls back on two **different** problems.
* `7d258992` FLMAC-DESCRIPTOR-PLAN:205–218,244–250,284–344 and
  FLMAC-SWIZZLE:54–57,144–167: VUID 04465 reproduced without scratch.
  Base `P/device.rs:101–122` lacks the subset feature node. At `7d258992`
  `P/device.rs:118–133`, `P/device_portability.rs:9–34`,
  `P/resources/view_key.rs:50–72` request **all queried subset bits**,
  including swizzle (not a single-bit override), and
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

### Ledger and side-finding crosswalk

Line references are to `git show aa71eb45:docs/14-MACOS-LEDGER.md`,
not the shifted checkpoint ledger. Older open rows can have later dispositions.

|Ledger / wave|Disposition and remaining control|
|---|---|
|14:68–118,120–159; docs/18 §§9–10|M1a/launcher gates, registry, marker, PM4 and initial wave stops resolved historically. #6 callee flags is generic ABI risk, no FL post-call flag use shown; compare live-out flags before attribution. Q-M4 harness now exercised (R1 r:5–15); self-hosting, fullscreen chord policy, shared ISA dependency, native B and packaging are port scope. TSC rate is a reference choice, not proof of drift.|
|14:160–188, M7 §§26–29, docs/15–17|#12 intro timeout contradicted as a continuing repro by D5 soaks; preserve safety stop, no old index bisect. S.5 is separate vertex-loop control. #14 spin mitigation `crates/build/src/lift/runner_macos_c/cpu.rs:30–45` is distinct from covered-window App Nap and QG cancellation. Display stand-in long-route p99 not measured on current host; record load, stalls and recovery events, never equate window response with guest progress.|
|14:169–173, docs/18:361–368|#13 came from Second Son but shared HLE still ignores flags/physical/alignment (`L/lift_run/single_process/import_args.rs:57–68`). E4b: census remaps, require two aliases see each other's writes vs independent ranges before claiming parity. Not observed in FL or evidence of Windows eviction.|
|14:1038–1250, docs/18:8–32; R18-STENCIL, R18-FL-LANE-ALIASES, R18-FL-TARGET-EXTENTS, R18-FL-COMPUTE-TEXELS, R18-FL-CPU-FP|Stencil, copied-alias fallback, logical extents/mip/layers, dirty reuse and packed FP have bounded evidence. GF, X and E4b: validate same consumer after alias write and scene change; report actual rebuild hash. docs/19 interrupted rebuild superseded.|
|14:1257–1282,1305–1308; S1:53–55,88–101, L1-GFX7:114–122,134–137|W1 stencil mechanism did not alone close face gate; GFX chain later. W3 stream reused in L1, not blanket no-wait. W3c variance → LD/J. Old 66/71 not current parity: `9c61aa85`, `acc84892`, `df95c20b` atomic records need slot/consumer relabeling, not stride-4 equality. L1 intentionally replaced one-block ordering with per-lane results. Check slot references, counts and downstream bytes, including divergent cross-half loops X2; old wave ordering is not a current oracle. D2 isolated agreement not a game verdict.|
|14:1306,1315–1352; docs/16 C1–3, GFX2-FL:214–254|F1 KosmicKrisp eight words and large wave compiler gap require separate driver replay, not current MoltenVK evidence. CI-MAC fmt fixed; translator manifest warning and Python socket ResourceWarnings (W-FL-MAC-BASE:646) are tooling follow-ups, not play faults. G/GX/GF and X cover scene remnants; integer exports require attachment oracle when supported; gfx10 interpolation/sampler paths outside this gfx7 title.|
|14:1354–1425,1465–1488; FAULT-FL:202–220|Combined GPU steps, two-vs-five submits and old 61/67 ms pier modes lacked isolated attribution. Later merge reported one level, not an explanation. P/B/D/M: compare equal landmarks, distinguish guest submits vs queue calls and capacity vs residency. `P/wave_queued.rs:45–69` label-ahead requires ordered device readback vs overlap/failed import, no fresh fixture found. Mutex and counter-pool fixes do not clear C/W, Q/QG or K. Windows F6 and abandoned plumbing excluded.|
|14:1440–1464,1490–1508,1532–1546; DEV6-FL:389–401,563–622|D/M: small dispatch bodies, not a proven count or guard win. DEV6 identified 14 legal pass joins plus walk variation; removed `PSXRS_DIAG_DRAW_BURST` (`4ff0769a`). Five render failures classified by capability/path, no older-base rerun. Lighting split has 3421 differing dwords in 2300 records, permutations, not proof of downstream invariance. Compare first consuming draw and output under both list orders.|
|14:1519–1530,1548–1608|MOV → A/AU; REC/BIND/WAIT/FEED → P, D, B, Q. No repeat of failed prefill/push combination, timeline-only proof, busy-loop FPS3 or delayed lane 8b. Historical 69 device failures aren't necessarily 69 unique active defects; compare identical bodies, enabled features, readbacks and skips by ICD.|
|14:1610–1653, ISSREF §§6–11|Patched prefill/concurrent lane, frame hooks, event labels and chain retained for supported scope; clock filler rejected. Item 6 F, 7 D.2, 8 B.5, 8b reverted, 9 fast math unaccepted (compare signed zero/NaN and picture before any change), 10 P.2, gaps 1–6 X3/X2/X1/X4/X5/S.5. Old CPU verification is not a device gate.|
|14:205–982, FLMAC-VERIFY:40–119 through FLMAC-RECORDER-MAP and `7d258992` ledger handoff|Old premature close and hook/host-stop findings → Q/QG and E3, host capture trace → C/W, selected variants → J, cache → LD/K, texture A/B and map → P/D/B/M, swizzle/scratch → branch gate and MT. No transfer of grants.|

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

### S — pre-quit loss of flip progress with responsive controls

K s:2188–2191: frame 9117, zero fps, status still served; K:3402–3408
quit and DONE, no detach. No stack at the stall. W2 is **not** the same
observation (see W). Historical control S-old: `b0ce657e` FLMAC-KEY-REUSE:
390–420 describes history → fence → confirmation; FLMAC-HISTORY:21–71
exercised the lock edge. `P/in_flight_history.rs:11–64` now publishes,
polls and drops outside the critical section where required. Hold proxy
pending and confirm concurrently: only old history should block confirmation.
Do not promote that fixed edge to a diagnosis of K.

1. **Completed ticket waits for a newer proxy.** `P/resources/completion.rs:82–90,114–122`
   locks state then resolves today's proxy before `P/resources/fence_state.rs:97–110`
   can accept yesterday's serial. K:3375 drains precede silence, no IDs.
   `U/executor/deferred.rs:90–101` can wait directly, unlike handoff-first
   `P/resources/command_submit.rs:57–66`. Gate completed n, rearm n+1
   Pending, wait n → old wait enters proxy despite completion. Record
   requested/sent/completed and proxy generation; if equal, exclude.
   Check failure then completion before proxy; revalidate generation
   across any unlock, retaining reset exclusion. A delay isn't a deadlock.
2. **Missing predecessor reservation.** `P/queue.rs:138–160`,
   `P/resources/command_joined.rs:73–127,145–178`; K s:2190 still
   running, not proof of an outstanding queue job. Match chain value,
   fence serial, handing thread and answer → later serial pending behind
   earlier unsent reservation, no driver entry. Ensure every reserved
   position terminates in ordered send or propagated failure.
3. **Submitted but uncompleted dependency.** `P/resources/command_handoff.rs:25–69`,
   `P/resources/completion.rs:121–135`; K:3391–3401 shows prolonged host
   contention, not a lost device. Require successful handoff and resolved
   proxy, then inspect timeline waits/signals → producer missing before
   first command starts, not a pending host answer. Repair ordering with
   lifetime owner; a completed chain excludes this. Never forge completion.
4. **Abandoned Building slot.** `U/single_flight.rs:89–126,161–190`,
   `R/pipeline_bank.rs:86–105`, `P/wave_bank.rs:167–185`; K f:9119 is
   the last finished row, no blocked key or panic record. Contrast returned
   Err (banks publish failure), parked builder (live stack), and injected
   unwind after start → only abandoned slot has no builder and no wake.
   Require that signature before adding unwind-safe failure publication.
5. **Nonterminating vertex shader, very weak.** K s:2188–2191 lacks
   last encoder entirely. `Z/loops.rs:125–149` stores carried next values
   then tests `repeated.again` to continue or merge. Require encoder
   actually started and mapped vertex module with a loop; compare guest
   carry/exit sequence to bounded offline lowering → guest exits, emitted
   predicate stays true. Fix that lowering; no loop or matching termination
   excludes this ISSREF:447–451 risk. No speculative cap or GPU retry.

### Q — quit accepted but no observed detach (K)

K:3402–3408, K g:2115–2117: reply, guest end and fatal deadline. No
worker-stage trace. `L/play/run/host.rs:20–47`, `L/play/closing.rs:13–54`
order panel → worker → runtime. Keep the safety deadline. Distinguish
stages below by paired entry/return events, never lock-taking diagnostics.

1. **Active job blocks join.** `L/lift_run/graphics.rs:73–80`,
   `U/command_thread.rs:165–180`; K s:2190 already stalled. Gate active
   frame + queued frame → outer waiters wake at stop, join waits for
   active return. If stuck inside a drain identify S ticket or nested
   wait; cancel only cancellable producers, never free lent pointers.
2. **New idle work selected after stop.** `U/command_thread.rs:69–84`,
   `L/lift_run/graphics/host_calls.rs:75–95`; K:3406 DONE doesn't
   prove command exit. Hold successful job until stop clears queue →
   `land_idle` selected after stop (not already running); gate selection
   on live queue, retain error reporting. No idle entry excludes.
3. **Discarded job destructor re-enters queue.** `U/command_thread/queue.rs:59–75`,
   `U/command_thread.rs:166–178`; K g:2117 lacks stop-return proof;
   no such captured destructor identified. Use `try_lock` drop sentinel
   on stop and failure → mutex held during drop. Require actual re-entry
   stack to blame K; move disposal outside mutex if exposed.
4. **Panel never yields to worker.** `L/play/run/host.rs:20–35`,
   `L/play/closing.rs:13–33`; K:3405 acknowledges only the command,
   unlike H:3705. Mark panel-stopped and worker-start → no worker
   because panel still active; make panel stop observable and interrupt
   its own pending work. A worker-start record rules this out.
5. **Presenter drain.** `U/host.rs:112–121`, `U/close_gate.rs:86–98`;
   K:3391–3401 contention supports a busy holder but absence of a
   presentation-stop line weighs against reaching this stage. Require
   joined queue and gate closed with named live user → finish that
   user's work before detach; without gate entry investigate Q1–4.

**Independent counter defect, not a sixth stall theory.** `b0ce657e`
FLMAC-KEY-REUSE:424–441; `U/command_thread/queue.rs:59–63` zeroes
`frames` while a dequeued frame still owes the decrement at
`U/command_thread.rs:82`; :178 discards join error. Deterministic
control: running frame, second queued, stop, release success; check
1 → 0, no underflow/wrap, actual join outcome and no new idle.
Contrast running non-frame and failure. Account only dropped queued
frames and surface join panic. No K underflow trace; cannot cause the
earlier pre-quit freeze.

### QG — deadline after observed detach (H)

H:3705–3707 confirms detach and successful cache save; H g:2203–2205
still fatal. H `history.sample.txt:198–226` is a short sample, not all
20 seconds. Worker-return control: `U/host.rs:118–126` saves **after**
detach. Time `P/pipeline_cache.rs:134–163` snapshot vs rename and
`L/play/closing.rs:38–54` worker join. A pending save would leave a
detach line without save return; H contradicts it. O1:444–445 alone
cannot prove blockage (FLMAC-CLOSE:112–121 shell closed). Keep save
outside presenter critical path if measured, not a reason to skip detach.

1. **Older image lacks clock cancellation.** H sample :216–220 in
   `lx_tsc`/nanosleep. `crates/translator/src/lower_misc.rs:54–60`,
   `crates/translator/src/c_header.rs:144–150` can emit a zero poll.
   Lifecycle v2 is not the optional `lx_request_stop_v2` export
   (`crates/build/src/services/platform/lift_image.rs:72–74,92–99`).
   Compare clock-only old/new fixtures and linked branch → only old
   keeps polling after stop. Require matching rebuilt image; R1:4131
   success doesn't identify the exit site.
2. **Stop never reaches installed image.** `L/lift_run/single_process.rs:84–108`,
   `L/lift_run/single_process/hooks.rs:12–24`; H:3706 proves detach,
   not signal. Lower given live run holds registry. With export present,
   latch stop before vs after installation → missing registry or signal
   edge despite live run; repair installation/ownership. Observed signal
   plus flag read excludes it.
3. **Blocked HLE synchronization.** `O/registry.rs:64–69` invokes
   `O/startup_sync.rs:54–66,76–83`; :149–167 checks stopped before
   condvar sleep. H sample :208–220 contradicts this for sampled main.
   Gate a real mutex waiter through Mac callback → asleep after stop
   despite registration only if wake coverage broken; fix registration
   or stop predicate at the missing waiter, retain independent errors.
4. **Hook stuck in nested work before cancellation recheck.**
   `L/lift_run/single_process/hooks.rs:35–45,53–60`,
   `L/lift_run/frames_ahead/particles.rs:50–73`; H g:2205 has no
   hook state and sample favors clock. Hold nested settle vs label poll
   → poll sees cancellation but nested call never returns; propagate
   cancellation at that boundary without resuming patched code. Exclude
   with no outstanding hook.

### C — host capture availability after dispatch

1. **Presenter held across slow work.** `U/host.rs:91–96,147–164`,
   `U/close_gate.rs:65–83`; C1:5685–5719 ID1917 spends 3000.261 ms
   inside host overlapping two dispatch builds. K:3390–3401 repeats ~3 s
   without proof of compilation. Record holder and lock acquisition →
   patience expires before ownership; publish immutable completed frame
   independent of next present.
2. **Readback blocks after acquisition.** `P/present/from_target.rs:64–95`;
   C1:4649–4656 host 2229 ms then PNG, not proof of lock delay. Split
   acquisition from copy fence → long post-lock command wait; stage
   completed copies with frame identity, respecting resource ownership.
3. **No retained source.** `P/present/from_target.rs:64–70`;
   L1 g:560,690 gives no-frame but C1:5685–5719's three seconds
   favor C.1 above. Request before first hold vs after a successful
   present → acquired lock then `Ok(None)` only before hold; publish
   explicit availability and retry only recoverable absence.
4. **Swallowed device error.** `U/host.rs:93–95` erases `Err` from
   `P/present/from_target.rs:75–100`; K g:2039,2043 same wire message
   but no named failure. Inject failed staging allocation vs missing
   upload → only former has source and `Err`; preserve typed failure
   and underlying operation, never classify loss as a slow capture.

### W — shell stops answering during capture (W2, not K)

W2 g:2125–2137 logs **receipt** at 480.27, status and quit at 490.28,
more releases/quit; :2138–2148 broken pipes. W2 s:2217,2220 records
timeout then unanswered status. No contemporary IDs or proof of PNG
entry. Current `Pipe:78–87,105–123,142–166` creates per-client workers,
logs before posting, waits 10 s, returns same text on timeout/disconnect.
`N/message_loop.rs:100–112` drains posted requests serially; receipt
order need not equal FIFO insertion order. Compare ordered request IDs,
last tick, worker outcome and socket writes under bounded stand-ins:

1. **In-flight capture blocks FIFO in host.** W2 g:2126–2128; `N/capture.rs:56–66`,
   `P/present/from_target.rs:78–100`. Gate readback after lock →
   capture dequeued at host while head status not dequeued; bound access
   to completed frames. C.1 lock patience alone is shorter than 10 s.
2. **Encoding or publication blocks FIFO.** W2 g:2126–2127 has no
   screenshot success; `N/capture.rs:41–52,60–66`. Delay output after
   host → PNG/publish stage stationary, unlike C1:4656–4700 subsecond
   write. Move bounded encoding out of pump with per-request replies.
3. **Pump blocked before dispatch.** W2 s:2214–2217 status worked
   immediately before; `N/message_loop.rs:65–86,100–109`. Hold AppKit
   event return vs pad-output call → stale tick or tick without dequeue
   for even the capture. Bound blocking work outside FIFO; any capture
   stage excludes this for that request.
4. **Shell closed or reply path abandoned.** `Pipe:114–123,157–165`,
   `N/request_trace.rs:151–165`; W2 g:2138–2148 worker writes failed,
   but clients can abandon after an earlier timeout. Inject disconnected
   receiver vs delayed client → dispatch return before deadline with
   disconnected/write_failed, not stalled pump. Distinguish outcomes on
   wire, never treat a late reply as a later command's success.

### V — 14 MoltenVK warnings and possible geometry discrepancy

Known trigger: `MP:886–895` warns for (disabled **or** dynamic restart)
**and** (line strip, triangle strip, triangle fan **or** dynamic topology).
`R/pipeline.rs:67,140–141` leaves restart disabled and makes only scissor
and blend constants dynamic on this path. This is a creation warning,
not a count of corrupt draws. Control `R/record_draw.rs:154–161`: execute
non-indexed strip with same assembly; warning can remain with no index
token consumed. Compare lists too. No automatic enablement; require
equivalent output and ranges for each reachable case. Open question is **which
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

### G — fully black captured transition

A2 s:1778–1779,1788–1790,1805–1807: successful captures with prior
status 8693 → 8739 → 8807; **not** failed requests or exact copied IDs.

1. **Guest damage/respawn fade.** A2 #049–051 warning, black, dock;
   B2 #050 city. `R/record_draw.rs:154–161` and `P/present/from_target.rs:27–60`
   can show the guest's own fullscreen draw. Trace final draws/HUD
   across relocation → explicit opaque fade over intact scene; classify
   interrupted route. No guest-state oracle today.
2. **Unexpected zero scene target before composition.** `R/stored_larger.rs:23–55`,
   `R/record.rs:120–130`; A2 #050 alone lacks HUD too, weakening a scene-only
   failure. Track image generation and last writer across transition →
   first black source is replaced/cleared without full producer before
   read; preserve required regions or fix producer order only if shown.
3. **Wrong display source.** `P/present/from_target.rs:27–38,43–60`;
   A2 s:1790 says success, not what address was presented. Compare
   nonzero final color, requested flip address/extent and retained copy →
   first mismatch on display resolution or copy, not scene; correct
   address/extent association. Adjacent valid captures argue against
   persistent format error.
4. **Stale retained-frame read.** `P/present/from_target.rs:64–100`,
   `scripts/play_lift_run.py:143–144`; A2 s:1790 null identity, ~21 ms
   reply vs ~436 ms at s:1779. Black PNG may simply compress faster.
   Match retained generation and independently read same submitted image
   → only returned bytes/ID differ; pin exact completed surface for readback.

### GX — brief dark/bright turns with scene still visible

Not G. GFX2-FL:83–114 (t2 #016–020, t3/t4 scale records) favors normal
adaptation but **didn't** record scale on the dim frame. R1 #045–048
is a different bright/damage event; test both with aligned controls.

1. **Guest exposure lag.** `R/sets.rs:54–68` supplies constant buffers.
   t4 glare 16.11 vs t3 ceiling 84.45, t2 #018 HUD bright. Join
   `46335d73` second buffer word 0 at source and bound draw → identical
   low scale followed by recovery over stable frame count; keep guest
   response, address slow wall recovery via P/D. No same-frame proof yet.
2. **Damage overlay.** `R/key_parts.rs:26–50`, `R/blend_states.rs:35–47`;
   R1 #046–048 brightens around healing text, unlike t2's ordinary turn.
   Compare before/after final blended draw with same scene and low vs
   normal health → change only after guest overlay; separate states in
   comparison or repair blend factors if divergent from reference.
3. **Stale constant binding.** `R/draw_memory.rs:140–163`,
   `R/sets.rs:54–68`; t2 luma 71→11.5→23 (GFX2-FL:97–101)
   permits a lag but smooth recovery weighs against random corruption.
   Compare guest, staged offset and actual shader read for same draw →
   bound previous value despite updated producer; correct slot lifetime.
4. **Decode mismatch.** `Y/stage_second.rs:48–71`, `Z/image_degamma.rs:36–69`;
   R1 #045–046 brightness alone doesn't prove forcing. GFX2-FL:175–183
   devices passed. Record S#/T#, view and sample on first divergent pass
   → zero or double decode only on one pairing; fix specialization at
   that pairing, reject if reference samples match.

### GF — glass and kept-texture qualification controls, not observed loss

* GF1 `29c851e0` / `8fd9d0000`: GFX2-FL:243–254 lacks a glass comparison.
  `R/stored_larger.rs:23–55`, `R/sets.rs:136–163`; R1:2637 counts
  replacements but doesn't identify the draw. Compare lit input, resized
  mip/layer and pre/post-glass contents with identical blend state; require
  untouched areas preserved and covered pixels reference-blended.
* GF2 `R/textures.rs:95–165`, `R/kept_texture.rs:34–49`; R1:2625–2631
  reports changes but no patched texture byte comparisons there. B2
  #054–060 detail isn't a truth image. Compare fresh and kept samples
  on same key, generation, overlapping alias write, same bytes/new stamp
  and eviction. Require equal data plus valid invalidation, not equal addresses.

### X — independent reference controls, not a shared failure

ISSREF:421–451,837–855 identifies risks, **no FL failure demonstrated**
for any of X1–5. Each has its own positive and negative control; no
assumption that a similar symptom in another implementation transfers.

* **X1 Buffer length on Metal.** `Z/draw_lengths.rs:33–45`,
   `Z/draw.rs:154`, `R/sets.rs:54–68`; R1:2629 shows heavy buffer use;
   DEV5 digests agreed, no range truth table. Exercise subranges, offsets
   and last valid word → shader length differs from descriptor; pass
   checked byte counts on affected driver only.
* **X2 Cross-half exchange.** `Z/shared_updates.rs:93–106`;
   R1 #041,078 neon particles, no temporal proof of flicker. Replay
   uniform producer/consumer loops across halves with and without proper
   buffer visibility → unstable reads converge only with synchronization;
   add proven uniform-flow barriers for those hazards, coordinate Windows.
* **X3 Targetless effects.** `Y/request_draw.rs:42–57,77`,
   `Y/targets.rs:110–116`; R1 r:135 zero survey skips does not count
   all early returns. Census rejected draws with stores/queries → nonempty
   side effects; execute attachmentless path for those, retain true no-ops.
* **X4 Depth clear vs sampled plane.** `Y/targets.rs:69–105`,
   `R/sets.rs:141–160`; R1 `recorder.map:342408` confirms depth
   attachment, not clear. Compare depth before/after color-only scissored
   pass → untouched region changes; constrain clear to guest write scope.
* **X5 Nonfinite spread.** `Z/image_stores.rs:61–90` producer,
  `R/sets.rs:78–99` rebinding, `Z/images.rs:109–136` neighboring samples,
  `Z/arithmetic.rs:36–47,65–78` weighted multiply/add, then next output.
  A2 #050 wholly black is not the reference's localized squares. Compare
  one nonfinite texel vs finite twin through actual sampled offsets;
  require first bad writer and expanding footprint across subsequent
  passes before correcting source arithmetic. No such FL shader chain
  identified; no global clamp.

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
4. **Scripted release changes overlap with the next hold.**
   `Pipe:149–156`, `N/presses.rs:35–43`; scheduled followups still
   enter the same FIFO. R1:3352–3381,3913–3916 confirms some neutral
   reads, not the A2/B2 shed sequence. Time requested expiry, dequeue,
   host axes and next guest sample for each competing axis → stale axis
   persists through next hold on divergent arm; bind release to specific
   hold lifetime. Equal guest edge sequence with no overlap excludes.

### TP — normal input qualification, no observed hardware failure

K s:2190 pads none, R1 r:15 silent test, R1:3352–3381 synthetic reads
cannot close any of the following. Use normal focused player and known
device; require timestamps, device IDs, guest read and actual motion.

* TP1 focus: `N/message_loop.rs:65–86`, `L/play/run/host.rs:5–13`;
  compare focused key press, focus loss while held, return and fresh press.
  Check no stuck state or unintended input while inactive.
* TP2 mapping: `N/presses.rs:10–29,80–93`,
  `crates/input/src/formats/keyboard.rs:32–49`; compare physical AppKit W,
  control key and real stick sign/range separately; verify guest direction.
* TP3 polling: `crates/input/src/services/platform/macos.rs:123–145`,
  `O/pad/port.rs:82–110`; distinguish device discovery, source polls,
  `scePadRead` batch and `scePadReadState` latest, including short taps.
* TP4 release: `L/play/run/host.rs:8–19,79–83`, `N/presses.rs:10–43`;
  release one of two sources then disconnect last; require surviving
  input preserved and neutral read after final release. No claim about
  physical Sony vs GameController parity from the control source.

### P — CPU feed, continued draws and exposed gaps

R1:2354,2422 shows 3.77/3.87 s idle before full batches per reporting
group. FLMAC-RECORDER-MAP:335–378 finds 18.501 ms/flip gaps with queued
work, 10.223 before commands on continued draws. `6353e48b` example
R1 `recorder.map:344381–344383`, batch 3016 pass 11. Its family has
5.746 ms/flip in backlog × matched gaps, **5.132 ms/flip** when also
requiring the executing draw's own incoming gap. These overlap. Do not
equate late **last** draw with starvation of the whole queue.

1. **Repeated texture/view/sampler work.** `R/sets.rs:78–107,121–134`,
   `R/textures.rs:95–165`; R1:2620 has 1,574,203 texture uses in a
   nearby group; mapped `6353e48b` largely under objects. Already cached
   images and A1/B1, A2/B2 texture savings (FLMAC-KEPT-HIT:610–625,
   984→887, 934→848 ns/use) did not remove gaps. Count repeated exact
   image-generation/view and sampler keys against exposed samples → a
   short reuse distance with repeated ownership work (record image owner,
   subresource, format, mapping, sampler state and lease, not hash alone);
   share immutable lookups per safe batch, preserving stamps, errors and lifetimes.
2. **Descriptor updates dominate after lookup.** `R/sets.rs:38–118`,
   `R/descriptor_writes.rs:12–52`; R1 `recorder.map:344381–344383`
   shows the repeated family but no write counts. Only 19 descriptor
   samples in selected subset and scratch extrapolates ~0.062 ms/flip
   (`7d258992` FLMAC-DESCRIPTOR-PLAN:244–250). Split `R/sets.rs:110–117`
   driver call from info filling, pointer construction and allocation on
   same actual stage shapes → exposed driver interval itself large and
   unchanged by empty scratch; remaining time elsewhere refutes driver cost;
   specialize checked layouts then. ISSREF 10 push templates unqualified;
   REC-FL's combined push experiment hung, not a safe shortcut.
3. **Cloning already-adopted keys.** `R/pipeline_bank.rs:67–84`,
   `b0ce657e` same :68 and `U/single_flight.rs:95–106` borrowed admission;
   R1:4136 14,597,834 asks vs 1,439 worker builds. K s:2191 failed
   on A, not candidate; recorder samples don't time command-side clone.
   Compare only the borrowed probe against identical `aa71eb45` with
   the same history/clock fixes, cache and diagnostics, ask-side cycles
   and first-ready gaps →
   fewer clones but only prioritize if readiness moves; use borrowed
   admission without changing failed-slot retry.
4. **Guest read/watch serialization upstream.** `Y/stage_second.rs:25–47`,
   `P/wave_flight.rs:119–146`; R1 f:8354 12.273 ms looks; WB:6516–6518
   has hits but also locked negatives. `35c44b0c` `P/wave_flight_reads.rs:70–110`
   bypassed ~47% yet W1/WB/W2 booth 14.320/14.219/14.008 and burst
   10.298/10.295/9.980 (branch W-FL-MAC-BASE, ledger `7d258992`
   “Shelved”); W2 disabled, no B2. Compare lock occupancy **only before
   first-ready** → meaningful uncovered waits or reject bypass; optimize
   validated ranges only. `4f1afc80` fixed storage, not folded reads:
   FLMAC-STAGE-READS:70–98 synthetic mixed 365→328 ns, no gameplay proof.
5. **Post-encode queue bubbles.** `P/resources/command_joined.rs:73–126`,
   `P/queue.rs:150–160`; R1:2422,2623 persistent full gaps, mapped
   5.797 ms after encoding (FLMAC-RECORDER-MAP:335–344), not necessarily
   waiting for submit. Join reserve, encode end, commit and first GPU
   start → held reservations account for delay only if commit late;
   bound holding by waiter state. Already committed excludes host hold.
   R1:2355,2423 state 7.7/7.9 of 15 is correlation; ISSREF filler and 8b lost.

### D — GPU work itself exceeds budget

R1 f:8315–8354, `gpu.xml` Metal frame 55 buffer/encoder
74724304463/74724304473, FLMAC-RECORDER-MAP:292–334: 24.854 ms
depth-zero vs 29.849 all-depth player union. Neither is the 73.431 ms
wall, and perfect CPU feed alone is insufficient on this cut.

1. **Fragment-heavy family.** `R/record.rs:171–189`,
   `R/record_draw.rs:154–161`, `Z/draw_lengths.rs:33–45`;
   R1 `recorder.map:342407–342422` batch 2997 pass 6 is one example:
   1920×1088 format 97 color generation 57395, format 130 depth 57392;
   D rows :342410–342411 `d4b68fad`, :342412–342421 `dd80372e`
   (two draws with one linked variant, eight with another).
   FLMAC-RECORDER-MAP:310–333 reports 40 long passes averaging
   4.942 ms, 4.636 fragment.
   Not per-draw attribution or proved sea. Replay matched draws isolating
   sample vs guarded loads → one family dominates with unchanged digests;
   eliminate redundant address/guard work, not required shading.
2. **Compute synchronization/occupancy.** `Y/compute_lane_run.rs:148–183`,
   `Z/shared_updates.rs:93–106`; R1:2354 wave gaps, same cut 7.279 ms
   all-depth dispatch but only 2.075 depth zero; no hash join. Compare
   per-program occupancy and differential outputs on actual groups →
   long producer/consumer barrier, not many tiny groups; narrow proven
   scope only. ISSREF 7 open; DEV4-FL disproved indiscriminate removal.
3. **Feedback copies across many passes.** `R/record_draw.rs:33–54` →
   `R/parts.rs:103–133` issues `cmd_copy_image` then logs C.
   R1 `recorder.map:342407,342425` source 38614663168 generation
   57395 write count 2→14, 1920×1080 copy into pass 7. Batches 2978–4389:
   4.110 ms all-depth copies vs just 0.022 after the long pass. Group
   by unchanged generation/subresource → repeated copies without writes;
   reuse exact compatible read-only versions. F is not a prerequisite.
4. **Attachment reload/store cost from pass fragmentation.** `R/pass.rs:93–131`,
   `R/record.rs:116–130`; R1 `recorder.map:342422–342427` shows
   unchanged depth but changed color and a real copy, so **not** a free
   merge there. Of 6608 mapped passes isolate same attachments, no
   intervening consumer/write, different closure reason. Compare tile
   traffic and GPU union with byte-identical legal continuations →
   costly stores/reloads disappear. If no eligible breaks or no union
   delta, preserve boundaries. Old 17 vs ~9 estimate (14:1504–1508)
   was reconciled as 14 named joins plus walk variation (DEV6-FL:575–604);
   no inference that another 17 are available now.

### LD — long asynchronous pipeline-cache load (not serialization or one flip)

`P/context_memory.rs:36–65` validates/reads before timer; worker load
precedes clearing `loading`. `Y/device.rs:104–127` waits on **preloader**,
not necessarily command thread. K:368,1145–1146 and H:368,796–797
86,253,859 B, 145674/84825 ms. A1:956–958, B1:681–682, A2:628–629,
B2:617–618 and R1:381,391 all 70,920,416 B, respectively 117095,
63956, 46702, 44724 and **136** ms. Equal size alone is not equal cache
state. K load already returned well before frame 9117. Hold ICD binary,
exact seed digest, worker count and library environment fixed, log Metal
warmth separately; bracket **each** of these mutually exclusive phases:

1. **Eager library compile inside create.** `P/pipeline_cache_load.rs:33–37`,
   `MP:2823–2845`, `MS:216–239,420–425` decompress/compile unless
   lazy path active. A1:956 vs R1:381 same size huge variance; flag and
   Metal hits not established. Compare isolated eager/lazy fresh processes
   → create dominates with compiler stacks only eager; defer only if total
   through first use improves. Fast create excludes this.
2. **Writer waits behind builders.** `P/pipeline_cache_load.rs:38–41`,
   `R/pipeline.rs:179–182`, `P/compute_objects.rs:138–145`; K f:461
   shows 142 creations during K:368–1145, no read-lock intervals. Log
   last reader exit and writer acquisition → elapsed concentrated before
   writer grant, scales with overlapping builds; stage publication at
   quiescent boundary, not an unsafe handle swap.
3. **Merge scales with entries made meanwhile.** `P/pipeline_cache_load.rs:39–45`,
   `MP:2870–2902`, `MS:429–441` scans for matching library configurations.
   H:796–797 late despite same payload as K; no source occupancy count.
   Fix loaded cache, vary pre-merge source cardinality → time after grant
   grows with comparisons; index equal configurations preserving semantics.
4. **Destruction of displaced cache.** `P/pipeline_cache_load.rs:42–49`,
   `MP:3153–3156`; B2:617–618 brackets returned load, no separate
   destruction times. Hold merge result fixed, measure displaced library
   count and destruction → last call dominates before log; schedule safe
   disposal outside critical path after readers finish, only if shown.

### J — in-frame compilation stalls, conditioned on LD phase

1. **Graphics worker not ready at take.** `R/pipeline_bank.rs:86–119,150–180`;
   K f:461 12,051.553 ms / 142 creates, B1 f:467 10,207.543 ms,
   A2 f:469 1,043.893 ms also 142. Counts don't measure duration.
   Separate pre-LD demands from genuinely prequeued keys. Join requested
   key, worker start/end and foreground take → slow arms
   consume before ready; prioritize observed first-use keys, preserve
   foreground error handling.
2. **Novel dispatch variants.** `P/wave_bank.rs:88–117,143–180`,
   `Y/compute_lane_trace.rs:146–190`; CC:8923–8924 376 dispatch creates,
   CW:3901–3902 still 23. C1:5685–5719 expensive shape fallback now
   countered by LP:3847–3876. Diff full key/digest at first use → misses
   outside those six; seed validated variants without assuming one shape.
3. **Translation outside common counters.** `Y/compute_lane.rs:81–93,124–139`,
   `Y/modules_compile.rs:33–83`; R1:4134–4137 561 translations / 307 ms.
   R1 f:3615 has zero counted builds, not proof that its draw program
   timer includes lane work. Time lane compile separately by variant
   and intersect the critical path → hidden compilation in slow intervals;
   cache checked specializations if material.
4. **Distinct shaders serialized by driver cache.** `R/pipeline.rs:179–182`,
   `MP:2590–2622` default lock covers conversion; concurrent mode still
   serializes same module. CC:8923–8924 workers and foreground builds,
   no driver-lock evidence. Fixed independent vs identical modules,
   matched LD-complete trials → independent workers spend most wall
   waiting on cache lock, distinct-key concurrency shortens critical
   span. If conversion itself dominates reject contention; consider only
   validated driver concurrency with matching output and save integrity.

**Known fallback controls, no assigned cost.** J-F64 R1:437
`a8b68717` at 0xa8, `S/translate/vector_wide.rs:70–85`: no hardware
binary64. Compare signed extrema, negatives, zero and rounding against
wave bit patterns before exact software lowering. J-MASK R1:2468
`c73c37c1` at 0x88, `S/translate/masks.rs:88–100`: integer SGPR16 as
mask. Compare live producer, both mask halves and EXEC with wave results
before any reinterpretation. For **each** count dispatches and separate
compile from execution; neither one-time refusal line proves a hot path.

### B — burst tails even with no counted creates

CW f:8521–8528, FLMAC-CLOCK-STOP:423–470: booth 14.563 vs burst
10.031 fps; burst median 87.563, p95 202.267 ms, zero counted creates;
cold burst p95 556.191. FLMAC-KEPT-HIT:567–625 reports p95 up twice
despite faster texture phase, differing load and poses. No general FPS win.

CW f:8523 vs 8524 physical lines (flips 8521/8522) are 202.267 vs
224.393 ms. Reads/programs/batch waits 60.643/88.807/43.276 vs
30.922/27.422/9.043 ms; timer sums are **not** wall reconstruction.
CW:2522–2559 covers a broader 105 flips. R1 f:3615 (859.940 ms,
216,230,656 texture bytes) is a transition counterexample, not burst data.

1. **Command-side drain behind effect dispatch.** `Y/execution.rs:136–143`,
   `Y/recorder_sent.rs:17–40`; CW:2559 209 dispatch drains / 252 ms,
   316 label drains / 601.6 ms in group, no flip association. Join
   queued/started/ended draws to dispatch gate → backlog before GPU
   handoff even on f:8524, not a late device fence;
   overlap only independent preparation, not the regressing 8b reorder.
2. **Program/descriptor re-evaluation.** `Y/stage_second.rs:25–47,83–112`,
   `P/wave_flight.rs:119–146`; CW f:8523 descriptor/looks 68.919/89.625
   vs f:8524 10.266/17.816 ms. Compare stage counts, watch hits and
   exclusive lock residency against nearby f:8525 → repeated work on
   slow first effect only; cache safe decoded shape metadata, not mutable
   guest values. Low exclusive time rules out this explanation.
3. **Group completion latency.** `R/flight.rs:173–184`,
   `P/resources/command_submit.rs:57–67`; CW:2523 1115 ms batch waits
   but f:8524 longest has little. Separate handoff receipt, proxy
   resolution and actual GPU completion. Compare needed ticket vs last
   group fence → material **post-submit** excess only on subset;
   bound independent grouping, retain query completion guarantees.
   FEED-FL timeline-only variants already failed to improve the pier.
4. **Streaming uploads serialize.** `R/texture_uploads.rs:59–79`
   waits off Windows. CW f:8521,8523 each 14,921,216 texture bytes
   vs f:8524 1,107,456; bytes ≠ uploads. Tag send, wait and first
   consumer → long upload waits on first two but not third; retain
   staging to proven completion and overlap independent work.
5. **Synchronous non-target stores.** `Y/compute_lane_run.rs:172–190`,
   `R/stored_read.rs:18–55`; CW:2523 five read-backs / 9 ms, could
   include captures, ISSREF:759–765 found no pier case. Very weak:
   cannot explain whole tail from recorded read-back time. Tag destination,
   first overlapping guest read and wait during burst → only nonempty
   written lists with late reads offer overlap; defer write-back with
   ownership and full access coverage only then. No wait deletion.

### M — increasing gameplay working set

`crates/front/src/services/platform/process_macos.rs:18–46` reports
`ri_phys_footprint` in MiB, **not RSS**, virtual imports or Metal allocations.
R1 `game/metrics-6915.csv:352,365,479,485` 10344.9 → 10539.0 →
12319.1 → 12299.4; `20261213-002051-flmac-specialization-ramp`
`game/metrics-85961.csv:485` 13464.0 on another path. Matched early
controls (`game/metrics-<pid>.csv:352,365`, ~353–355 and 366–368 s):
A1 3469 9857.4→9868.5, B1 3918 9686.9→9816.3, A2 4181
9965.9→10082.0, B2 4374 9747.7→9871.0. Similar landmarks, unequal
poses/load; A1 truncated. Compare equal seeds, same verified path and
returns to same scene after retirement, before/after idle, paired by
flip and action. Separate current/peak footprint, RSS, unique mappings,
host heap and device pools; no repeat-growth proof here.

1. **Mapped working set.** `P/guest_imports.rs:66–102,137–181`;
   R1:2371,2640 59 live / 9344.9 MB vs A1:3436 82 / 7424.9 MB.
   Mapped size is not incremental resident memory. Match unique resident
   pages to guest sections on return to scene → plateau with stable map;
   reduce redundant coverage only with Windows lifetime owner's proof.
2. **Retained per-flight and split-dispatch storage.** `R/draw_memory.rs:81–115,140–170`,
   `R/flight.rs:151–190`; R1:371–372 adds 56.2 MB slots, :2638 no
   draw buffers made/freed that interval. Census capacity by peak and
   post-idle generations → unused capacity persists but no new owners;
   trim only spare retired slots on pressure. Include `Y/compute_lane.rs:151–158`
   → `P/group_memory.rs:15–25`: 577 MB rounds to 1 GiB and superseded
   smaller buffers survive until compute drop (DEV6-FL:389–395). Log
   capacities and first-touch residency; constant capacity after first
   use cannot explain continued allocation growth.
3. **Host staging and transient copies.** `R/texture_uploads.rs:68–78`,
   `P/present/from_target.rs:71–100`; R1 f:3615 large reads and 88
   captures (r:10), not measured allocations. Off-Windows wait releases
   kept staging promptly. Compare live buffer bytes, heap high-water and
   no-shot control → transient spikes with free but retained allocator
   pages; reuse bounded staging if material, reject on growing live owners.
4. **Persistent shader/pipeline caches.** `P/wave_bank.rs:69–81,94–103`,
   `R/pipeline_bank.rs:44–62`, `MS:294–305`; R1:391,4134–4140 new
   keys and larger saved blob, not proof of multi-GiB retention. Track
   distinct resident modules, compressed MSL and pipeline leases on
   repeated vs novel route → growth follows novel keys, plateaus on
   replay; evict only proven idle entries if needed.
5. **Recycled targets.** `P/resources/image_pool.rs:16–18,82–96`,
   `P/resources/memory_pool.rs:36–52`; R1:2637 replacement churn,
   no pool bytes. Compare whole-image and freed-image allocation pools
   across new sizes → stepwise retained sizes up to caps without more
   live targets; tune independent pool budgets only with reuse evidence.

### MT — patched-driver 256 MB destruction notice

Evidence for **each** MT row is the reported last-test line,
FLMAC-KEPT-HIT:135–158 and `7d258992` FLMAC-DESCRIPTOR-PLAN:331–336,
not a gameplay log. Raw allocation IDs absent. `MV/MVKDevice.mm:3458–3459,3733–3740`
samples Metal `currentAllocatedSize` **before** releasing MTLDevice and
divides by MEBI. This is neither an app allocation ledger nor a post-exit
leak count. Same CPU harness, validation, fixture order and process
boundaries on patched and SDK needed; never infer a guest import by size.

1. **Asynchronous Metal release.** `P/context.rs:170–192` waits idle
   and destroys resources, but the message precedes Metal device release.
   Compare balanced Vulkan frees and Metal bytes before/after completion
   callbacks and autorelease drain → residual vanishes without a new
   fixture; move final accounting after release or drain at safe boundary.
2. **Separate context still alive.** `R/tests/kept_texture_device.rs:53–89`
   holds old/new image Arcs, `P/resources/image_allocation.rs:157–188`
   hands them back to their own context. Serial tests weaken overlap,
   not proof all owners dropped. Tag device/context create/drop across
   isolated vs sequenced tests → earlier context still owns bytes at
   later destruction; release that owner after completion.
3. **Unbalanced app image allocation.** `P/resources/image_allocation.rs:167–188`,
   `P/context.rs:175–187` explicitly drain both pools, no validation
   error. Match each device memory handle across pool transfer/free
   on success and refusal → unmatched handle for destroyed context;
   fix missing terminal path only with ledger proof and Windows review.
4. **Patched backend baseline allocation.** `P/context.rs:96–119`,
   `MV/MVKDevice.mm:3728,3737–3740`; pre-scratch notice excludes scratch
   necessity but not device-internal resources. Compare empty context,
   pipeline-only and texture fixture across driver builds → fixed increment
   already on empty patched context after drains, independent of image
   count. Isolate driver initialization in reproducer; if only texture
   cases grow, reject baseline.

### K — pipeline-cache `VK_INCOMPLETE` and persistent data (run K is unrelated)

`P/pipeline_cache.rs:134–161` calls ash 0.38 `src/device.rs:2253–2259`
→ `src/prelude.rs:45–64`, already re-queries size on fill `INCOMPLETE`.
No second retry loop. `MP:2693–2736` internally locks **each call**,
not the pair. Insufficient supplied capacity at :2719–2721 returns silently;
the actual “Error writing … Failed to write 4 bytes” is the cereal
exception :2734–2736. Track handles, data-size resets, generations, byte
offset and attempts; require verified wrapper, payload and next load.

1. **Dirty between sizing and fill.** `MP:2627–2631,2641–2644,2866–2868`
   zeros `_dataSize` on insertion. :2713–2717 then permits a positive
   caller capacity but constructs a **zero-length stream**; :2756 first
   header is four bytes. A1:3478 fits exactly; :3515 later saved
   73,946,261 bytes. Interpose one insertion between calls vs none →
   generation changed, failed offset zero only with insertion. Recompute
   dirty size under driver lock before fill or isolate snapshot from builders.
2. **Slow concurrent save widens the mutation window.** `Y/device.rs:132–158`
   upgrades a Weak while `U/host.rs:118–126` can save via a live presenter;
   both take shared handle reads. `P/context.rs:171–173` final Drop cannot
   overlap those same-context Arc owners. L1:3056–3064 spans DONE but
   ST:3079 predates final save; **two readers alone don't mutate size**.
   With identical builder schedule compare periodic alone vs periodic +
   close → second serializer holds `MP:2697` lock across first caller's
   gap and insertion wins before its fill only in paired case. Serialize
   app saves if causal; exclude for runs with just one caller. Temp-file
   collision after get-data cannot generate this warning.
3. **Fixed count/write mismatch.** `MP:2724–2730,2745–2781` counts
   then writes same archive. C1:5039 four-byte failure could be EOF;
   final success weighs against it. Compare frozen cache on SDK and
   patched driver → stable nonzero `_dataSize`, actual archive runs out
   at same offset on every attempt. Fix count stream if so; extra caller
   space cannot enlarge the internal stream. Use bounded isolated probes,
   not an unbounded ash call on a deterministic failure.
4. **Imported entry serialization differs after merge.** `MP:2679–2685,2842–2845`,
   `MS:390–403,420–440` compacts imported bindings and shares configurations.
   ST:3079 then :3707 valid save; A1/B1 same seed but only A1 warned
   (FLMAC-KEPT-HIT:391), very weak. Compare frozen fresh vs round-tripped
   equivalent keys on both ICDs, no second saver → mismatch localized
   to imported entry despite correct fresh archive. Correct codec/merge
   identity only then. **Not** concurrent initial merge: save checks
   loading, merge owns write guard. Preserve last good file and raw errors.

### A — residual movie repeat/catch-up cadence

MOV-FL:171–205 is the available picture-step record, **not** R1
aggregate flips. Boot `mov-after2` 0 repeats/0 catch-ups vs `mov-after3`
18/19, both 365 forward, 0 backward, 1 jump. Earlier decode-order
inversions and failed flush corrected; final unsubmitted picture separate.
No retained per-PTS trace located in the named play roots. Rank for
**variable pacing** with the same film, guest timestamps and decoder:

1. **Flip phase jitter.** `O/video_out_flip/pacing.rs:31–56`;
   `O/video_out_flip.rs:143–171`, MOV-FL:210–219 pending clears
   at present or tick. No repeat-to-tick join. Correlate
   PTS, vblank and completion → repeats after early completion then
   catch-up; align movie pacing only if confirmed, guard shared titles.
2. **Late vblank service.** `O/video_out_vblank.rs:57–80` uses scheduled
   tick time; MOV-FL:187–193 p95 varies, no wake timing. Compare ideal
   vs actual wake on tick-completed flips → clustered late wake before
   catch-up despite stable present phase; correct scheduling or backlog
   service without changing the guest rate.
3. **Backpressure before presentation.** `O/video_out_flip.rs:119–138`,
   `U/host.rs:141–168`; R1:412 submit longest 18.48 ms but acquire
   short; not linked to film PTS. Compare ready-picture timestamp to
   actual submit and callback → delayed handoff despite on-time ticks;
   reduce blocking in that handoff, not decoder reorder depth.
4. **Picture availability at reorder boundary.** `O/videodec/reorder.rs:128–167`;
   MOV-FL:187–205 fixed order/flush and ~3 ms median decode weigh against.
   Track input POC, readiness, output PTS through sequence changes and
   flush → repeat follows empty ready queue despite regular flips and
   expected output; correct release rule only for reproduced boundary.

### AU — reported device-2 underruns in silent play

R1 r:15 silent, :419,468,2072,2442 cumulative 5→6→14→15,
drift ~−5 to −10 ms, :2641–2643 device 1 zero. The `silent` buffer
counter alone isn't the sink selector (`O/audio_out/usage.rs:81–92`).
No evidence of audible glitches. Compare timestamped writes to identical
synthetic replay, then a separate matched normal-sink control.

1. **Late guest production.** `O/audio_out/port_use.rs:54–74`,
   `O/audio_out/silent.rs:88–91`; R1:2072 five new underruns, no
   thread timing. Timestamp guest entry vs queue depletion → entry
   already late with blocked producer and no prior sleep overshoot;
   remove causal producer wait, not modeled silence.
2. **Sleep overshoot.** `O/audio_out/silent.rs:55–66,78–82`;
   R1:419 shallow queue, no wake times. Compare requested room deadline
   vs actual resume → excess sleep consumes remaining headroom before
   guest can submit; correct sink timer pacing, reject if wakes punctual.
3. **Boundary-count artifact.** `O/audio_out/silent.rs:47–59`,
   `O/audio_out/port_use.rs:59–72` counts zero waiting even at exact
   equality. R1:468 adds one without visible drift change (rounded).
   Replay exact-end vs one sample late → count rises with zero missing
   samples only at boundary; report empty queue and actual gap separately.
4. **Port-specific buffering budget.** `O/audio_out.rs:12–23`,
   `O/audio_out/silent.rs:60–66`; R1:2642–2643 max depths 2 vs 1
   but no buffer sizes. Replay matched arrival jitter across actual port
   frame counts with same average rate → only smaller time cushion
   depletes; fit headroom to device semantics if verified. If equal
   margins, look at producer rather than increasing queue latency.

AU-live control: `O/services/platform/audio_macos/sink.rs:40–62,142–188`
uses callbacks and cancellable waits; it **cannot cause** silent-sink
counts. Verify actual device opened, listen for rate and continuity,
compare guest arrivals, callback completion and drift across intro,
burst, pause/resume and exit. Do not project modeled underruns to speakers.

### E — established reporting facts and separate qualification gates

* **E1 mode mismatch verified.** `scripts/play_acceptance.py:20,92–112`
  hardcodes text. R1:380 logs IMMEDIATE 1234×658 vs r:132 “not logged”,
  1920×1080. Report swapchain epochs independently of game-shot dimensions;
  size difference is not a rendering fault.
* **E2 arithmetic verified.** R1 f:3–10236 = 10234 rows, :3 empty
  interval, 10233 usable. `scripts/play_frames.py:23–42,77–92,107–122`
  excludes the empty interval and separately subtracts metrics counters.
  R1 `game/metrics-6915.csv:3,485` 0→10234; matches r:134 exactly.
  No missing present inferred. Label intervals vs accepted presents;
  require per-frame identity before diagnosing duplicates.
* **E3 interleaving verified.** `N/request_report.rs:66–85`,
  `crates/build/src/lift/runner_macos_c/entry.rs:93`; C1:6220 has
  `tick_us=507290403DONE 1 ...`, :6222 `tick_us=507290403boundary:main-after-runtime-init:...`.
  R1:4131–4133 records start on separate lines. Preserve per-stream
  framing and parse complete fields, not just `^DONE`; no inference
  that another missing DONE necessarily occurred.
* **E4a manual movement** `scripts/scenarios.toml:520–549`, R1 r:6–15
  and #085–088 stationary. Require focused normal-play TP controls,
  continuous human-confirmed new landmarks and active-window timings
  excluding reset, movie and stasis. **E4b progression** separately
  verify a new scene, motion objective, save, quit and resumed state,
  fresh refusal/alias inventory and matching title/base+patch. **E4c
  delivery** AU-live, repeated launch/close with G40 and all PIDs gone,
  functional F-keys, window resize/fullscreen, exact host and image hashes,
  driver and clean strict report. No current evidence for the full set,
  exact-tip gameplay, crash-soak or matched console oracle.
* **E5 capture identity unknown.** `scripts/play_lift_run.py:143–144`,
   `scripts/play_capture_retry.py:43–84`; R1 s:2283 records null captured
   frame ID, C1:5685–5719 has successful replacement but no identity.
   FLMAC-CAPTURE:290–299 places flip 9145 before failed request. Join
   retained generation, present sequence, copy completion and response
   under the same surface ownership (`P/present/from_target.rs:64–100`);
   return actual copied ID and timestamp, never substitute status-before.

### F — ISSREF item 6 pipeline refusal (unmerged only)

Repository source in this subsection `53bd15bf`; MP is the retained
driver source, not guaranteed to be the exact loaded revision for I.
I:622–627 three
`MTLPixelFormatInvalid` compile errors; I:861 command buffer 17 word
1476, result −3. Not a base crash. No failing MSL/attachment tuple
identified here. 29% own-pixel eligibility in ISSREF is not a saving.

CI fact (independent of Metal): read `gh run view 49028357710 --log-failed`.
`every_source_file_is_within_its_line_limit`, `crates/build/tests/style.rs:113:5`,
Windows check 2026-12-12T21:44:35.7638814Z–.7643002Z and macos
21:36:50.6770700Z–.6773350Z: `U/executor/renderer.rs` 203,
`Y/binds.rs` 215, `S/passes/resources.rs` 202 vs 200. Split by concern
if resumed; never exempt. No shader failure inferred from CI.

Old F4 **reachability control before ranking**: I:368–371 loaded
33,077,018 B driver cache but **0 modules, 0 graphics and 0 wave
pipelines queued**. Not evidence of a stale persisted draw module.
`Y/modules_compile.rs:33–56,108–127` can fetch on demand; record
actual per-key hit/source and compare cold no-store, warm module-only
and driver-only seeds against identical descriptor words. Require
decoration difference exclusively on persisted hit before reopening
codec suspicion. No such trace; rank the reachable fresh path below.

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
   `Z/resources.rs:85–102`, `R/pipeline.rs:126–147,174–182`; `MP:1693–1696`
   maps input index to Metal color, while `MP:1952–1966` writes formats
   by color location, skipping unused locations. I:627
   compiler reports invalid pixel format, no translated Metal index.
   Compare dense slot zero vs sparse nonzero with correct formats →
   failure only sparse despite matching SPIR-V; negotiate explicit local
   mapping if supported, otherwise keep copy.
4. **Valid Vulkan format maps to invalid Metal format.**
   `R/blend_states.rs:35–47`, `MP:1962–1966`; I:623 explicitly says
   invalid Metal format, not which Vulkan format. Weak because
   `Y/stage_fetched.rs:45–50` requires matching views and the ordinary
   copy renderer already uses color attachments. Hold valid slot zero
   and shader constant; compare failing tuple's format against a known
   supported one → Vulkan format defined, location correct, translation
   yields invalid only on first. Gate fetch on actual support or correct
   mapping; valid Metal translation excludes. Preserve copy path until
   validation and bytes agree. `Y/stages.rs:139–154` already keys fetched
   pairs; a stale descriptor at `Y/bound.rs:145–164` alone would not
   explain a compile-time missing attachment.

## Unproven

Order for lead review: close attribution gaps S/Q/QG/C/W with stage identities;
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
Specifically no K proxy generations, running-frame stop interleaving,
W2 FIFO trace, H full-deadline trace, LD phase timestamps, K.1 size
generations, CW command-to-device join or item6 emitted MSL/format tuple.
Fixture designs distinguish reachability from historical causality.

## Slips

None.

## Questions

None requiring an owner decision. Lead review requested against docs/04 §7.
