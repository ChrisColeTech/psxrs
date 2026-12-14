# W-FL60-PRODUCERS — X9 Windows lift, offline audit

Report only, `wave-fl60-source-live` from `b52dc016`. The normalized
42-row suffix selects a workload, not a cause. Test whether surviving
loss-check producers contradict the reuse or ordering required by
7788–7789. Inventory all available records, separate guest from scratch
and logical from padded spans, require generation and ordering evidence,
and distinguish missing history from a match. Check historical and pinned
source, include negative controls and propose a bounded discriminator.
Read-only offline analysis; no launch, build or cache changes.

## Built

**No conflicting scratch reuse, stale kept input or missing ordering
edge is demonstrated.** The two runs use adjacent fresh storage, not
the same slots. All eight kept reads in 7789 trace to fresh copies in
7789. Of 43 in 7788, 20 trace to visible copies; 23 have no printed
producer. A conditional reconstruction below predicts those six missing
slots and four guest dependencies from 7788 to 7789. It is a consistency
test, not recovered data. No correction or X9 performance claim.

## Tests

Windows PowerShell in `D:\Projects\psxrs-fl60-save`, inline
`$env:PYTHONDONTWRITEBYTECODE='1'` then `@' ... '@ | py -B -`
(here-string delimiters on separate lines). Offline only. No behavior
change or product test. Raw evidence under
`D:\Projects\psxrs-fl60\build\play\20261212-191400-fl60-loss-check`.
Line numbers below are one-based in `player.out.txt`.

* Inventory 83792/84932/78232; full joins 81660, suffix and subsequence
  counts 86436, controls 83892, address checks 57576/82104, exit 0.
  Read bytes, SHA256 before decoding, `splitlines()`. Scan the **whole**
  file. Start a group at `  submission N, queue Q`, assert N=Q and
  consecutive 7768–7791. Expand each `lane key` by its terminal `xN`;
  compare program/key/groups to `lane program` in recording order.
  Assert each lane group's expanded count equals the header and the
  visible snapshots match its last `min(8,count)` tuples. Parse each
  `bN guest` row under the last snapshot, hexadecimal guest, decimal
  lengths and slots; require sequential b numbers and both counts equal
  the number parsed. Keep direct buffer+offset separate.
* Compare **every unordered pair** in printed order. Intersection for
  positive lengths is `max(a,b) < min(a+n,b+m)`; zero stores are empty.
  Compare guest reads, stores and scratch separately. For each kept
  row find all earlier **copy** rows in a different dispatch of the
  same submission/run with identical scratch handle, offset, slot
  size, guest, logical, effective read and fill; both stores zero.
  Assert at most one, and independently test every preceding visible
  store against that read, even before the candidate copy. This checks
  the printed projection, not equality of unlogged `Option` values.
* Positive controls: 877→884 joins; earlier direct and copied store
  conflicts below are detected. Reject reverse order, 705→785 and
  synthetic changes of run or read length (+4) at 884. Lines 882/885
  guest and 871/877 scratch touch but do not overlap; extending the
  first by one byte detects both. A synthetic byte at +247 of 877 hits
  884; +248 misses. Lines 789/790 overlap in guest only. No log edits.
* Guest model 76344/69628, scratch model 79464/86184/50384, exit 0.
  Initial 71172 assertion failed assigning the second pair to 48/49;
  49 is already group 13. Retained that rejected assignment as a
  negative control. Reproduction and independent limitations below.
  Final transcription check 82768, exit 0: rehashed four raw files
  and matched the 23 unresolved uses and eight b1/b5 ranges to the log.

## Verified

### Identity and scope

`FLWIN-BASE.md` 19:16 build/relink identifies **`a6d94668`**, not
`1f7c0358`, for this lift run. `run.json` reports `PSXRS_DIAG_FLIGHT=1`,
bus 02, host `8a7010cb32b47cbe3c72ee0b93b6edff25f78fa390c9cf465221bf412a198003`,
matching the historical report. `git show REV:crates/gpu/src/services/platform/FILE`
and `git diff a6d94668 1f7c0358 -- crates/gpu/src/services/platform`
for the comparison. Cross-checked `fd2a581f:docs/waves/FL60-RETIRE.md`
1548–1604, FLWIN-BASE, `b52dc016` FL60-ROUTE and the lead's
FL60-LOSS-AUDIT/ledger. The bench loss was before Continue input.

| Raw file | SHA256 |
|---|---|
| player.out.txt (145374 bytes, 1334 lines) | `1b675f872ac7625c1abbefc39cb0a6ecd3556a95be8e59320bd2cc5a7fbe2086` |
| run.json | `85b49616cf86bce5f65fc7dad635bc194e11588aefd387c2f0c64919b795b02e` |
| report.json | `c231988a822319db4d65a9c46c1c38a1855179e598e74af757a6e9cd06367815` |
| game/lift-run.log | `0a065eab3c7b5ea9534d7b3e56c11e3a561781d83fff27d10cb70ef52e9fc653` |

Reproduced the lead's 42-line SHA256
`153073613faf57cfd3e4d22361399ea098e92fd89d21ba6da2c9b9cbd8a4065b`
on all five private player logs. After `device lost at fence wait:`,
strip each line, select `lane key ` or `draw pipeline 0x` prefixes,
replace `pipeline 0x[0-9a-f]+` by `pipeline` and `lane key [0-9a-f]+`
by `lane key`; hash the last 42 joined by LF, UTF-8, no trailing LF.
In lead order hostsync / loss-check / watch-a1 / looks-b1-retry2 /
bench-03 (last under this worktree), raw hash prefixes
`2cdefed3 / 1b675f87 / a643e0b1 / 379fef50 / 52843538`, selected row
counts 42/87/43/48/50, lane snapshots **0/28/0/0/0**. The common
suffix begins at 692 (7784), not the start of available history.
Neither the other four logs nor the passing CSV controls supply
placement evidence for this failure.

### All surviving lane records

`in_flight.rs::Recording::add` counts binds and compresses identical
neighbors (48 distinct rows retained). `in_flight_probe.rs::lane`
retains eight successful snapshot notes per command buffer; `note`
uses `try_lock`. Coverage prints at most 12 ranges each. Full inventory:

| Queue | Run | Snapshots/binds | Copy | Kept | Direct | Stores |
|---|---:|---:|---:|---:|---:|---:|
| 7773 | 1301 | 1/1 | 2 | 0 | 0 | 1 |
| 7774 | 1302 | 1/1 | 2 | 0 | 0 | 1 |
| 7780 | 1304 | 2/2 | 11 | 3 | 0 | 4 |
| 7781 | 1305 | 1/1 | 8 | 0 | 2 | 4 |
| 7782 | 1306 | 3/3 | 19 | 8 | 6 | 12 |
| 7783 | 1307 | 1/1 | 3 | 0 | 2 | 3 |
| 7784 | 1308 | 1/1 | 3 | 0 | 2 | 3 |
| 7785 | 1309 | 2/2 | 11 | 1 | 0 | 2 |
| 7786 | 1310 | 2/2 | 14 | 6 | 0 | 6 |
| 7787 | 1311 | 2/2 | 11 | 1 | 0 | 2 |
| 7788 | 1312 | 8/68 | 37 | 43 | 0 | 24 |
| 7789 | 1313 | 4/4 | 16 | 8 | 0 | 4 |
| Total | | 28/88 | 137 | 70 | 12 | 66 |

219 rows, no truncated binding lists. The 7780-onward subset matches
RETIRE's 215 rows, including 12 direct. No 1303 lane snapshot. No
earlier copy ledger in the pre-loss text. Five zero-bind submissions
(7769/72/75/77/79) are not proof of no work. Seven other submissions
have 77 draw snapshots; none of their `places` lines names lane scratch.
Draw `storage kept` is not a lane origin, and the draw records do not
give a complete guest write history.

7788 lines 764–782 expand to 68 `929b8015` binds, key `f7ca7bb316573059`.
Lines 784–871 match the last three group-13 and five group-11 binds.
But 326 reports 122 cumulative misses, not assigned to dispatches.
Using groups alone there are **1,445** ordered subsequences matching
those eight: initialize `ways=[1]+[0]*8`; for each expanded group,
descending `j=7..0`, add `ways[j]` to `ways[j+1]` on pattern match.
Thus 60 dispatches lack snapshots; 61–68 are **conditional** ordinals.
7789 lines 876–903 cover all four `d7fe6238` binds, key
`de3413406e9c6c8e`, groups [2,1,1].

### Half-open intervals and provenance

`wave_lane_coverage.rs::describe/check`, `wave_lane_places.rs::slot_bytes`,
`wave_lane_record.rs` and `wave_lane_parts.rs`: logical guest
`[g,g+bytes)`, tracked read length `max(bytes,padded.unwrap_or(0))`,
store length logical or zero. Copied slot size rounds at least four
bytes up to dwords; fill precedes logical copies if enlarged. Scratch
descriptor uses filled size or logical bytes. Allocation advances by
slot size rounded to `max(4,minStorageBufferOffsetAlignment)`.
Here **all** logical, read and reported sizes agree; all 137 copies
have one span, all 207 scratch rows `filled false`, all direct prefixes
zero. No evidence of extra readable padding. `None` versus an equal
or smaller explicit padding is not printed. Use 16-byte reservation
rounding as an observed fit, not guest extent or a queried device limit.

* Scratch `0x42281bc2950`: 137 fresh slots in increasing order.
  With 16-byte rounding, 135 of 136 transitions exactly abut. Only
  gap `[14272720,22201520)` (761→791), 7,928,800 bytes. Six unmatched
  kept slots fall wholly inside; their reserved total is 61,536 bytes.
  No visible reset or wrap. Highest reserved end 23,062,064, below
  even the smaller 128 MiB source capacity.
* 7788 visible fresh `[22201520,22437648)`, 235,804 actual bytes,
  236,128 reserved; 7789 `[22437648,23062064)`, 624,328 actual,
  624,416 reserved. Last actual end 23062060. No cross-run scratch
  intersection. Pairwise, both actual and rounded tests yield **124**
  overlapping pairs: 47 copy→kept, 77 kept→kept, all exact same
  run/range/slot, read-only. No fresh→fresh or store alias.
* All guest pairs: 230 read-only intersections (14 within dispatch)
  and 19 store→later read pairs, each also store→store. One 7773→74,
  four 7780→81/82, 14 direct through 7784 (including 634→685 same
  crossing buffer). None later. Of the 104 target rows, 135 read-only
  pairs, **none across 7788/89**. Eight within-dispatch b4/b5 pairs
  overlap by 6,644 or 5,396 bytes (start +4), in distinct scratch slots.
  Only earlier→target intersections: 16 read-only 7785 b0→7788 b0.
  No visible prior store reaches any kept input.

**All 70 kept uses, 34 distinct slots.** Exact visible origins for
47 uses / 28 slots. Below `a..b +k` means each source line maps to
its own line number plus k, not a Cartesian product.

| Queue | Copy lines → kept lines |
|---|---|
| 7780 | 608,609,614 → +8 |
| 7782 | 646,647,652,655 → +12 and +24 |
| 7785 | 705 → 712 |
| 7786 | 723..728 → +11 |
| 7787 | 749 → 756 |
| 7788 | 819..823 → +11,+22,+33,+44 (b1–5) |
| 7789 | 877,879,880,881 → +7; 891,893,894,895 → +7 (b0/2/3/4) |

Remaining 7788 uses: first line below, repeat every 11 lines. Guest
hex, slots decimal. Earlier 705 matches b0 guest and length but uses
slot 14165488 in **1309**, not an origin. Likewise 723 cannot explain
756 across generations; 749 is the fresh copy.

| First | Binding | Guest | Bytes | Slot | Uses |
|---|---|---|---:|---:|---:|
| 785 | b0 | 848841fe0 | 31584 | 19941696 | 8 |
| 786 | b1 | 8d8f262e0 | 6648 | 22111600 | 3 |
| 787 | b2 | 8d8f44e40 | 3324 | 22118256 | 3 |
| 788 | b3 | 8d8f2fee0 | 6648 | 22121584 | 3 |
| 789 | b4 | 8d8f2cae0 | 6648 | 22128240 | 3 |
| 790 | b5 | 8d8f2cae4 | 6648 | 22134896 | 3 |

### Testing a possible missing producer chain

**Observed:** ten stores 7785–87 tile `[868f20000,868f21db8)`.
The 24 visible 7788 b6–8 stores tile `[869482fc8,8694b68f8)`,
211,248 bytes. The intervening guest gap is 5,640,720 bytes. All four
7789 b1 reads and b5 read/stores sit in it. In each row `b5.start =
b1.start + 3*b1.length`, **not** the end of the b1 read. b5 ends in
rows 1 and 3 exactly meet the next b1 start. The broad post-loss V#7
refusal covers all 38 stores from 7785 onward; it does not prove a
submitted draw accessed them.

| 7789 b1 guest [start,end) | b1 slot | b5 guest [start,end) | b5 slot | Hypothetical 7788 b6 dispatch / slot |
|---|---:|---|---:|---|
| 8691a7b20..8691cccc0 | 22437904 | 869217000..8692171ec | 22600656 | 24 / 18561760 |
| 8692171ec..86923c38c | 22601152 | 8692866cc..8692868b8 | 22753120 | 25 / 19017696 |
| 869352030..869376318 | 22753872 | 8693be8e8..8693bead4 | 22912864 | 47 / 20862544 |
| 8693bead4..8693e2dbc | 22913360 | 86942b38c..86942b578 | 23061568 | 48 / 21307200 |

**Conditional CPU model, reproducible without a trace generator.**
Assume the snapshots are the suffix, a single advancing scratch cursor,
and repeated shapes/identities as specified here. These are hypotheses
chosen using this log, not independent measurements or a unique inverse.

1. Expand the 19 rows into tags. `B = [198,9a,9b,9c,8,193,13a,13b,13c,11]`.
   Use `[2,2] + B + B`, then B again repeating each tag consecutively
   three times for 198/193, five otherwise. Strip letters and assert
   exact equality to the 68 logged group counts. Letters distinguish
   assumed different input sets, not logged identifiers.
2. Start guest cursor at `0x868f21db8`. Per dispatch allocate consecutive
   b6/7/8 of `12*v` each. Use v=67/12664/12350/831/675 for groups
   2/198/193/13/11 respectively (lengths from 729, 878, 892, 791,
   824 divided by 12). For groups 9/8 try x=513..576, y=449..512
   inclusive, assuming `ceil(v/64)=groups`. Reserve 492 bytes after
   each triple at 24,25,47,48 for later 7789 b5. Require b6 start/size
   equal the four observed b1s, triple ends equal b5 starts and last
   eight triples equal every visible store. **21 fits**, `3x+y=2160`,
   x=550..570. Omitting reservations ends 1,968 bytes early; increasing
   y by one ends 252 late. Moving the second pair to 48/49 misses its
   first start by 444,600 even though the final endpoint still fits.
3. Separately start scratch at 14272720, empty FIFO, process b0..9.
   Assume b0 size/key 31584 for 193/13/11, 28656 otherwise. b1–5 sizes
   `[536,268,1340,1340,1340]` for group 2 as at 724–728; otherwise
   `v*[8,4,8,8,8]` elementwise. Use `(binding,tag)` as their key.
   b6–8 always fresh stores, b9 unique read of 32. All copied on miss,
   no invalidations assumed. Advance by `16*((size+15)//16)` per miss.
   Keep read-only misses, evict oldest insertion at 64, no promotion
   on hits. Compare (binding, logical, read, store, copy/kept, slot:size)
   to **all 80** rows 785–871 excluding dispatch headers; require final
   cursor 22437648. Do not substitute size equality for identity when
   auditing actual records.
4. **Five fits** x=551,555,559,563,567. All predict the table's b6
   slots and point to dispatch **46 b0** and **59 b1–5** for the six
   missing origins. Example x=551: 381 fresh, 299 kept (model only).
   After b5 at 22134896, the rounded end 22141552 leaves exactly
   `2*(3*9984+32)` before 22201520. LRU promotion or no practical
   eviction (cap 999) fits none, ending 536,016 or 1,152,848 bytes
   early at x=551. Alignments 4/8/32 fit none. FIFO caps 63 and 65
   also fit the same five: **the log cannot identify the cap**.

This gives a concrete explanation to test: a missing 7788 output
could feed 7789 through guest copy-back then **fresh** copy-in, not
through a kept slot. The reserved b5 holes are layout assumptions,
not 7788 writes or evidence of who initialized the b5 reads.

### Ordering and revisions

* Both revisions: `wave_lane_kept.rs::find/keep` uses opened run and
  `(address,bytes,padded)`, no hit promotion. Stored aliases are not
  kept; `Writes::touch` rejects tracked stores, unknown writes and
  queued labels/copies over effective reads. `wave_flight::before_host`
  checks tracked host hazards. `wave_lane.rs::free_parts` resets only
  at idle; `wave_lane_parts::reset` clears kept and cursor. Oldest
  reclaim is not a full reset. Failed waits do not prove retirement.
* **Historical exposure:** `a6d94668` `open_run` releases the flight
  lock, `copied_place` locks separately per lookup and `record` takes
  it again to obtain the command. A host retirement could clear write
  history between selection and recording, or move recording into
  another run after selection. `describe` prints `stream.opened` at
  recording, not the generation used by `find`. No observed mismatch
  or intervening host write. At `1f7c0358`, `fb15232e`'s `recording`
  holds the same guard across rollover, begin, placement, dispatch
  and tracking. See `tests/lane_kept.rs` retirement witness (source
  inspection only). Import crossing retention `6bfc5cb8` is distinct
  from slot reuse. Do not backport either guarantee into this log.
* `wave_lane_copies.rs`: shader/transfer writes → transfer reads/writes,
  fill before copy if needed, transfer writes → compute reads/writes;
  shader writes → transfer reads before logical copy-back, transfer
  writes → compute/transfer afterward. Windows is not the MoltenVK
  range path (`driver_settings`, `wave_order`); `between` follows each
  lane. `wave_stream::command/send` and `wave_batch::stream_barrier`
  bracket runs with ALL_COMMANDS memory write → read/write. Thus even
  the proposed b6→b1 edges have a source dependency path. This does
  not verify actual bytes, dynamic shader accesses or execution.
* Timeline `0x42282370490` 7787→7788→7789, driver-chain and early
  false, attempt failure None. Last observed successful wait 7779.
  7780–88 unobserved, including `0x42281b93050/81`; 7789
  `0x42281b92dd0/81` wait failed. Different fences, not a common
  generation from `/81`. 7790/91 unobserved. Queue order is not
  completion. Fence loss at 320, unknown IP `0x20107a920`, cannot
  identify the failing dispatch.

## Unproven

First falsifier, only under a future diagnostic grant: number dispatches
before the lossy probe. For the 68+4 pattern, compare **one** predicted
edge first: does dispatch 24 b6 store exactly `[8691a7b20,8691cccc0)`
before the first b1 copy? To cover the rest, retain a bounded binary
summary. For each 7789 b1 and unresolved kept
key carry the last intersecting writer and copy origin (run, ordinal,
binding, guest logical/padded key, scratch allocation/reset epoch,
slot/size). Compare planned and recorded run, write/retire epoch
and any intervening host, queued or device write; mark overflow or
missing observations unknown. No extra wait. A different writer than
24/25/47/48 b6 or origin than 46/59 rejects the model, **not** proof
of a bug. A kept hit after a conflicting write, generation change or
slot overwrite without refresh would be a concrete counterexample.
Even a clean match would not establish shader bounds or explain the
timeout. No reason here to change barriers or disable reuse.

## Slips

None.

## Questions

None.
