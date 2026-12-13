# First Light Mac lift — lead review

## Pass 1 — return for revision, 2026-12-13

Base `aa71eb45`. I reviewed the 648-line draft, 16 sections and 66 numbered
entries. The verdict below concerns the **case for testing** each explanation,
not whether the proposed cause has been demonstrated. No implementation grant.
Use the audit's source prefixes and run IDs. `Keep` means the proposed test
could distinguish the hypothesis. `Revise` means a missing link or control.

### Independent checks

* Re-read cited source at the base and the WIP revisions. Resolved all 18 named
  run directories, checked raw player, harness, frame, status and shutdown
  records against the draft. R1 frames.csv physical lines 8315–8354: 40
  intervals, 73.430925 ms mean, 13.61824 FPS, max 102.713, zero modules or
  pipelines counted. R1 recorder.map:342407–422: batch 2997 pass 6, two
  attachment rows, begin, 12 draws, end. The device timings are the earlier
  trace reduction, not independently recomputed per-shader timings.
* K:3402–3408 vs H:3705–3707 and H g:2205 show distinct shutdown paths.
  W2 r:8 lost control response. Do not turn a common last visible symptom
  into one diagnosis. `U/command_thread.rs:53–88,165–181` and
  `U/command_thread/queue.rs:58–63` expose a concrete missing case:
  `stop` clears queued jobs and zeroes frames while the running frame may
  still decrement that counter. It can also select idle work after stop.
  `P/resources/completion.rs:82–90,114–137` resolves the current proxy
  before checking the requested serial. Neither risk is proved in K.
* `MVKPipeline.mm:886–895` in the retained patched driver checks disabled
  or dynamic restart and strip/fan or dynamic topology. R1:373–392 logs 14
  warnings during startup. `R/pipeline.rs:67` leaves restart disabled.
  `Y/vertex_range.rs:91` explicitly assumes every index counts. No current
  per-pipeline draw association or index census.
* `P/pipeline_cache_load.rs:33–51` separates device create, exclusive handle
  acquisition, merge and destroy. K:1145, H:796, A1:956 and B2:617 report
  145674, 84825, 117095 and 44724 ms loads respectively. This is a distinct
  issue from `VK_INCOMPLETE` during serialization. Check ash 0.38
  `prelude.rs:37–64` retry behavior before proposing another retry loop.
* `git diff aa71eb45...7d258992` includes both portability and scratch.
  `device_portability.rs` requests queried features; the `macos` base under
  review lacks that node. Device evidence is specific to the tested branch.
  CI 49028357710 shows item 6 style failures in `executor/renderer.rs` (203),
  `renderer/binds.rs` (215) and shader `passes/resources.rs` (202). This is
  independent of I:622–627. No product tests or GPU runs in this review.

### Hypothesis dispositions (draft numbering)

| ID | Verdict and missing discrimination |
|---|---|
| S | 1 keep as historical control only; 2 keep with pending-serial proof; 3 revise to distinguish panic from ordinary returned build errors; 4 revise: no last-shader evidence, check real loop exit lowering. Add old-ticket/new-proxy hazard. |
| Q | 1 keep, distinguish v2 marker from clock export; 2 revise for running-frame and idle races; 3 revise: cite actual Mac wait and callback, not Windows slot cancellation; 4 separate pre-detach drain and post-detach save. |
| C | 1–3 keep, distinguish acquiring, no retained source and swallowed failure. 4 revise: W2 had neither live stage IDs nor proof of PNG entry; include worker timeouts and FIFO evidence. |
| V | 1–4 keep as exposure cases. Add the driver predicate and non-indexed control; no automatic restart enablement without output equivalence. |
| G | 1 plausible route explanation; 2–4 plausible independent fidelity risks. Split exposure, glass and dark frames, not interchangeable explanations. G3/G4 citations overshoot EOF. |
| X | 1–5 are distinct reference risks, not five competing causes of one failure. Give each separate coverage or document exclusion with refuting evidence. X5 needs the propagation path, not just a store. |
| T | 1–3 keep for route divergence. 4 separate physical input coverage from synthetic edges; split focus, mapping, polling and release. |
| P | 1 keep, measure actual identities; 2 revise to separate driver writes from scratch; 3 keep pending fixed-base comparison; 4 correct overlong range and distinguish pre-ready from recorder backlog. Cite the 5.132 ms intersection. |
| D | 1–3 keep as cost categories; map D1 to actual pass and D3 to actual copy issue site. 4 is idle, not GPU work. Move it and test another device-side explanation. |
| J | 1–3 keep but split delayed cache load from novel compilation. 4 treat binary64 and mask failures independently; no assumption of high cost. |
| B | 1–4 retain as possibilities only. Prioritize evidence inside the burst, not transition examples. Check CW f:8523–24 vs R1 f:3615 and distinguish GPU completion from command-side waits. |
| M | 1–2 keep for working set; 3–4 separate teardown from RSS. Include host staging/cache allocations and paired footprint controls. M3 range exceeds EOF. |
| K | 1 keep; 2 verify simultaneous save is possible given Arc ownership; 3–4 keep as counterfactuals with driver and fixed-seed controls. Add separate load-delay issue. |
| A | 1–2 movie timing; 3–4 audio. Split and include silent producer vs real sink controls. Early aggregate interval alone cannot show PTS reorder. |
| E | 1–5 are separate qualification gaps. E1/E2 verify directly on retained records, E3 correct range and include split-line example, E4 separate manual gates, E5 require a copied-frame identity. |
| F | 1–3 keep as hypotheses; 4 test fresh vs persisted to establish reachability before ranking. Record actual CI failure and preserve unfinished branch. |

### Return criteria

Resolve all out-of-range citations; add a mechanism and precise evidence per
entry, including negative evidence where telemetry is absent. Distinguish known
facts, unverified gates and unknown causes. For each unresolved issue provide
four or five competing, testable explanations rather than padding an umbrella
category. Crosswalk remaining ledger issues and side findings to IDs or explicit
scope exclusions. Rank first decisions by safety, effect and proof cost; include
what would rule each explanation out. No new runtime work before re-review.

## Pass 2 — accepted for prioritization, 2026-12-13

I counted 85 numbered entries in 20 sets (four or five each), plus explicit
controls for qualification gaps. The pass-1 crosswalk and revised dispositions
cover the requested changes. I independently checked 157 inline source-range
starts and ends in numbered entries, with the named historical trees for F and
the bypass. The previous EOF errors are gone. I read the updated mechanisms
against source, run logs and the first review; no new execution gates here.
Mac CI 49136994957 succeeded at `aa71eb45`. Windows has since published
`27752a38` (docs only); its FL60-AUDIT U/Z independently flags the shared
risks below. No transfer of Windows runtime evidence to Mac.

| Entries | Lead verdict |
|---|---|
| S.1–5 | S.1 test first. `Fence::wait` calls `proxy()` before `State::wait` can short-circuit; `poll` and `wait` give failure priority. S.2–5 need a missing predecessor, unresolved device ticket, actual stranded key or mapped loop respectively. None proved at 9117. |
| Q.1–5 | Approve CPU interleavings. Distinguish idle selected under lock before stop from new selection afterward. Q.3 is a reachable lock risk, not evidence of a specific destructor in K. Q.4–5 need stage markers. Running-frame miscount is independently actionable. |
| QG.1–4 | H favors the old clock path; `startup_sync.rs:54–66,149–167` already wakes registered waits. Require missing wake evidence for QG.3; hook cancellation and clock cancellation cannot be distinguished by DONE alone. |
| C.1–4, W.1–4 | Accepted as separate dispatched capture vs silent FIFO tests. `close_gate.rs:65–83` bounds acquisition only. W2 g:2126–2148 contains worker receipts and broken pipes, not dispatch evidence. |
| V.1–4 | Driver predicate checked against MP:886–895. Keep non-indexed and real maximum-index controls, not a warning filter. |
| G.1–4, GX.1–4, GF, X | Accepted as separate transition, exposure and integrity tests. Guest fades and stale frames need identity evidence; the five ISSREF risks lack a confirmed title failure. No shader patch inferred. |
| T.1–4, TP | Require aligned input edges and landmarks. Physical input, focus and save/resume are separate acceptance gates. |
| P.1–5, D.1–4 | Accepted with pass-level attribution only. R1 map verifies the two pixel families; no time assigned to a single shader. The queue backlog supports measuring P.1 before any lease change. P.5 belongs to feed, not a device cost. |
| LD.1–4, J.1–4 | Distinct create/lock/merge/destroy phases verified in `pipeline_cache_load.rs`. The timer is asynchronous; 145.674 s is not a single frame. Require keys and phases, including cache preloader state. |
| B.1–5 | Confirmed CW f:8523/24 202.267/224.393 ms and 43.276/9.043 ms batch waits. No single wait explains both. Retain mixed counters only as context. |
| M.1–5, MT.1–4 | Distinguish physical footprint, mapping size and device destruction. `7d258992` matrix did not isolate a leak; its prior notice rules out scratch as necessary cause. |
| K.1–4 | MP:2693–2736,2866–2868 confirms zero-size stream is possible after dirtying. Ash retries incomplete fills. No evidence of permanent corruption or a need for a second retry loop. |
| A.1–4, AU.1–4 | MOV's picture records support cadence investigation. R1:419,468,2072,2442,2643 corroborate silent underruns; `silent.rs` expires at equality. Not evidence of speaker glitches. |
| E, F.1–4 | Accept reporting facts and manual gates. Corrected item6 CI attribution matches failed logs. Keep the runtime attachment failure separate from style and preserve the research branch. |

**Release of scope:** separate CPU waves for Q queue stop and S.1 stale fence.
Coordinate before editing with Windows; it owns lender tests, device resets
and lifetime diagnosis. No blanket gameplay, GPU or merge approval. Require
negative control, deterministic bounded rescue, unchanged normal behavior,
failure precedence, independent lead checks and matching Windows tests.
