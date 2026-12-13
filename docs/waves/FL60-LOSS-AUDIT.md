# W-FL60-LOSS-AUDIT — Windows lift, 2026-12-13

Independent read-only review from `518be6a3`, recorded by the Windows lead.
Use `1f7c0358` for bench code, `b52dc016` for route evidence and `fd2a581f`
for FL60-RETIRE. Earlier runs used different builds. No device launch.
The new failure occurred with crossing retention `6bfc5cb8` in the binary.
That change alone did not prevent this class of failure.

## What recurs

Private paths relative to `D:\Projects\psxrs-fl60\build\play`, except
bench and city controls under `psxrs-fl60-save\build\play`. Lines refer
to `player.out.txt`. IDs are submissions, not necessarily queue IDs.
Times are last completed CSV endpoint / first capture control log time
in seconds since spawn, **not** GPU fault or capture initiation times.

| Run / lines | Bus | Presents | Last four IDs | Unknown GPU IP (hex) | Times |
|---|---|---:|---|---|---|
| 20261212-183605-fl60-hostsync:300–354 | 02 | 666 | 13908–13911 | 2010823c0 | 24.690 / 24.30 |
| 20261212-191400-fl60-loss-check:320–1334 | 02 | 559 | 7788–7791 | 20107a920 | 22.013 / 25.16 |
| 20261212-223551-watch-a1:324–380 | 04 | 718 | 16818–16821 | 201756520 | 24.781 / 24.55 |
| 20261213-061555-looks-b1-retry2:319–382 | 04 | 596 | 9907–9910 | 201795880 | 21.450 / 24.17 |
| 20261213-184344-city-bench-03:349–417 | 02 | 715 | 16713–16716 | 201ece9f0 | 24.524 / 24.39 |

Lead reproduced the last **42 printed binding rows** in all five logs.
After `device lost at fence wait`, trim lines, keep `lane key ` and
`draw pipeline 0x` prefixes, replace `pipeline 0x[0-9a-f]+` with
`pipeline` and `lane key [0-9a-f]+` with `lane key`. SHA256 of those
last 42 UTF-8 lines joined by LF without a trailing LF:
`153073613faf57cfd3e4d22361399ea098e92fd89d21ba6da2c9b9cbd8a4065b`.
This supersedes the narrower comparison in the ledger. Keeping lane keys
splits the last 38 rows into two families (bench and loss-check vs the
other three). `renderer/compute_codes.rs` assigns first-seen program
numbers used in the lane key. Neither key equality nor normalization
proves identical shader binaries, data, allocations or execution.

The sequence starts `a16fa93a` ×1, `4f62c46c` ×2, `929b8015` ×2,
`4f62c46c` ×2, then `929b8015` ×68 (19 compressed rows), `d7fe6238`
×4 `[2,1,1]`, then 13 and five draw binding rows. WATCH queue IDs lag
submission IDs by one. Hostsync's last submission lacked queue confirmation.

**Controls:** lead matched bench's last 40 completed `frames.csv` rows by
submits, modules, pipelines and all six `read_*_bytes` fields, ignoring
timings. Sliding one row at a time, eight windows in `181549-city-route-01`
(first ends at data row 805) and ten in `182558-city-route-warm-02`
(885) match. Both passed Continue, first capture logged at +24.42.
These are coarse counters, not the 42-row binding signature. No completed
row exists for the failed frame. Neither control qualifies for speed.

## Detection boundaries

`platform/resources/completion.rs` tests `outcome != Pending` for
`is_done`; failed waits count. Last observed successful loss-check wait
was 7779. Fence `0x42281b92dd0/81` failed at 7789; that does not locate
the fault among unobserved work. Bench reported the earlier failure
before the two V#7 refusals. The 568,320,000-byte guest range exceeds the
256 MiB copied-read limit in `renderer/stages.rs`; failed deferred landing
can remove section availability. No evidence that Vulkan was handed this
oversized range. Presentation retirement -4 occurred during cleanup.

Lead checked Windows Application 1001: duplicate 141 reports for each
of WATCHDOG timestamps 20261212-1836, -1914, -2236 and 20261213-0616,
-1844. Five distinct dump references, not ten incidents. Empty bucket
names, OS field `10_0_19045`, no shader mapping. System 153 and 4101
confirmed recovery on bench. Both GPUs healthy, tracked processes exited.

## Ranked explanations and discriminating checks

1. **Compute scratch ordering or stale kept input.** Loss-check 7788/7789
   share scratch `0x42281bc2950` across runs 1312/1313. But the four b5
   stores are disjoint and the eight kept b0/b2/b3/b4 reads have no
   demonstrated conflict. Reconstruct copies, generations, guest and
   scratch half-open spans including padding. Only eight of 68 producer
   snapshots survive. Missing history stays unknown.
2. **Shader descriptor indexing.** Check `929b8015` packed SNORM and
   `d7fe6238` UINT16 end loads against exact specialization, prefix,
   final halfword and descriptor lengths. `388ac33b` already corrected
   known cases; host range checks alone cannot prove dynamic indices.
   Require a reachable out-of-range access before changing translation.
3. **Draw resource reuse.** Two following batches share a vertex
   allocation, but 64 distinct descriptor sets and no demonstrated
   conflicting stream writes weaken simple reuse. Join 7768–7791 by
   allocation generation, fence, arena epoch, span and successful wait.
   Require a premature reset, write or drop, not a repeated handle.
4. **Capture/readback timing.** Similar timing across failures, but
   two CSV streams end well before the capture log entry, and controls
   pass. Establish actual request, submission and completion chronology
   using presenter records. A PNG alone cannot identify queue work.
5. **Driver/compiler timeout.** Both adapters report unknown IPs
   (precision `0x10`); 141 identifies a timeout, not its cause.
   Compare engine and module evidence if available. The specific shared
   workload argues against an unrelated reset. Do not interpret the
   reported IPs as guest addresses or infer driver blame from recovery.

Next: offline producer history first. Preserve raw evidence, original
assets and strict watchdog. No fix, speed credit or new launch granted.
