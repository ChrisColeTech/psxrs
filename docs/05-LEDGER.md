# 05 - Ledger

One row per slice or wave, and one per defect (docs/04 §7). Status: `not started`, `briefed`,
`in progress`, `report`, `merged`, `blocked`. Verification lines come from docs/01-PLAN.md §2–3.

## HLE provenance

Every HLE behavior carries one of three tags, recorded beside it in the wave doc:

- `console-sourced`: measured on real console hardware, or taken from a console-measured oracle.
- `reference-matched`: taken from a reference implementation's behavior (a value, validation order or
  output layout) because no console measurement exists; upgraded when a measurement lands.
- `refused`: no defensible behavior exists; the import fails by library, NID, and name.

A reference-matched value is a fact taken from a reference and reimplemented in our own Rust; it is not
transcription (docs/02 §2.8). Forbidden regardless of tag: writing no output while returning success,
inventing a value from nothing, or claiming verification that did not happen (docs/00 §2).

## Slices and steps

### W-FL60 - Dec 14 Windows lift worktree closeout and Studio handoff

`ab22af47` pushed the reviewed typed reach/dispatch port and three audits.
Individual CI passed; integration CI 49424903068 queued at review. No speed
claim or default change. Removed clean dialog-check (93437d8c), cost-port
(633787a9) and groups-audit (ddf7eca8) after checking remote gameplay
ancestry. Detached restart-check (952df749) is **not** merged here:
retained in origin/flmac-restart at f69a66a3 and keep-flmac-restart-952df749.
Removed only its disposable checkout. Retired 15 local and 16 remote
merged FL60 refs with ancestry checks and expected remote tips.
Six reach logs hash-checked under D:\Projects\FL60-local\reach-port-633787a9.

`scripts/build/prune.ps1 -BudgetGB 0 -KeepDays 0 -Root <checkout>`
selected eight Cargo trees each in the two remaining clean side checkouts.
D: free 638827421696 -> 959031762944 bytes (+298.21 GiB net). Then
consolidated both side checkouts into the primary workspace and removed
them with `git worktree remove`. Only `D:\Projects\psxrs` remains.

- `psxrs-fl60` 4.89 GiB, pushed fd2a581f, isolated crossing lifetime
  research, packaged build and device-loss evidence.
- `psxrs-fl60-save` 25.67 GiB, pushed c4d0aad8, 13 package directories,
  route evidence and recorder-14 preflight. Host and pre.json pins checked
  after prune; no recorder-14 play directory. Both histories contain
  unmatched patches; retain pushed branches, do not bulk merge.

Path map: 14 builds under `target/packages` (retire's `fl60` renamed
`fl60-retire`), 61 play entries under `build/play`, route `target/city-*`
unchanged relative to the new root. Other files grouped by purpose under
`build/fl60-retire-fd2a581f` and `build/fl60-route-c4d0aad8`. Verified 418
same-volume move identities and recorder-14 pre.json, manifest and both
host SHA-256 pins. Historical absolute paths are stale; recheck inventory
and harness compatibility from the primary root before any launch.

Follow-up cleanup removed 2,144 capture files across 44 reported runs,
57 old log/CSV files, 3,108 stale Cargo outputs and nine PDBs. Historical
reports may reference removed files. Retained all six device-loss cohorts,
clock-08 through NVMe-13 and recorder preflight. Primary `scripts/build/prune.ps1
-BudgetGB 5 -KeepDays 14` selected seven caches, then zero on repeat
`-WhatIf`. D: free 967033344000 -> 1050342039552 bytes (+77.59 GiB);
14 FL60 package directories still present.

Studio offline on Giga-link; disk review unconfirmed. Reviewed published
69cd6d7e DRIVER-SPLIT identities, exclusions and example ordering; recomputed
R1/O partitions to 186622831/177321803 ns (zero residual). Scheduled follows
first Active in 334/366 matched holes. No eligibility or savings inference.
Next Studio CPU scope: other families' 5.003 ms/flip strict setup overlap.
No new device grant. Sync only after integration CI passes.

### W-FL60-ROUTE - Dec 13 Windows lift

`c4d0aad8` recorder-14 preflight stopped before launch. Lead checked
`322f2c18` relink/mod.rs:124, both binaries and inverted manifest
bytes, compared all 9846 inventory records. Accept exactly the new
host pair plus automatic hashes.runner replacement and removal of
one terminal LF. Pin `fl60-recorder` stage `cf943109`, pre.json
`cd261a59`, manifest `2420961f`, host `b6548772` (full hashes in
`c4d0aad8`). No rebuild, relink or edits. Resume unused single bus
02 Windows lift `city-recorder-14` under `6fc974dd` from clean route
`c4d0aad8` after fresh pins, unused run path and immediate health,
ownership and desktop checks. All prior limits apply, press seven
last, no retry.

Studio `4f02ed02` reviewed: explicit Instruments `CmdBufferCommitted`
event, not Vulkan return or independent latency evidence. Lead
recomputed both examples and exact splits, 4×40 rounded series
within 4.803 µs aggregate error each. Matched first holes R1/O
1023/1054, committed 186622831/177321803 ns (80.49/77.97% of
matched post-encode). Other/unassigned Active overlaps just
0.118968/0.021593 ms/flip there; no global idle inference.
1121/1247 other holes remain outside attribution. Studio assigned
offline DRIVER-SPLIT only with verified identities, no proximity
joins. Stop at missing evidence; no live or queue changes. Origin
macos FF green `5ff84733`.

Reviewed `ddf7eca8`, conditional go for one Windows X9 lift
diagnostic. Pre-publication poison could retain a guard across
drain in both versions; no known normal trigger. Separate bounded
CPU investigation needed before claiming poison robustness.
Require explained = drain − unmatched − unknown, over drain and
parent; never infer later-job cost from ordinal gaps alone.

W-FL60-RECORDER-ROUTE: retained agent `psxrs-fl60-save` from
`2c5cbf0a`, `wave-fl60-recorder-route`. Plan first. Re-pin NVMe-13
post.json `c54b025c`, stage `39e3a3ed`, save and P: tree. Independent
copy to absent `target/packages/fl60-recorder`, switch clean to
`322f2c18`, `cargo build --release -p cli --locked --target-dir
target/source-pinned-host` (1200 s), `target/source-pinned-host/release/psxrs-build.exe
relink --outdir target/packages/fl60-recorder -o FirstLight --machine`
(900 s). Only host pair may change. Return to pinned route harness;
verify exact switches, layer probe as NVMe-13, full log headroom
and harness tests, 1200 s each. If clean, one bus 02 lift launch
exactly as `2c5cbf0a` city-nvme-13, both paths `fl60-recorder`,
label `city-recorder-14`, add `--env PSXRS_DIAG_RECORDER_COST=1`.
Same 900/990 s, ownership limited to own harness/player/observers,
scoped awake, desktop and owner exclusion, early PrintWindow,
Bridge/wall, first missed status or 4 s gap stops, GPU/storage checks.
Follow verified cues through press seven only; separate `end` after
guest neutral, advancing status, clear queue and correct PID by
+870 s, earlier on divergence. No eighth press, retry, E:, score or
bus 04. Preserve evidence; reconcile per `ddf7eca8` §§2–3.

Preliminary Studio POST-ENCODE handoff, report pending. Original
cuts have 1412 R1 and 1496 O uniquely matched buffers respectively
(1023/1054 selected holes). Studio reports Instruments commit-time
matching submission start + duration and Active start − latency.
Recomputed R1 1.131138 + 4.665571 = 5.796709 ms/flip (80.49%
post-commit); O 1.252874 + 4.433045 = 5.685919 (77.97% post).
Same-event derivations may share the source. Commit does not prove
eligibility, scheduling or a recoverable wait; pre-commit is not
necessarily a CPU stall. No queue change.

Windows `ce0b4c21`/`322f2c18` recorder-cost pushed from isolated
`560c9116`. Lead reviewed queue lock/snapshot, observed drain,
send publication and caller slices. Matched both stdout hashes,
summed 7913 passed / 45 ignored; repeated `cargo test --locked -p
gpu --lib recorder_cost --quiet` PID 85948 (1200 s), 15/15.
Both diagnostic switches require 1. Queue progress alone cannot
certify publication. Joined drains can include unknown ns; report
both unmatched and unknown before estimating any exposure.

Independent W-FL60-RECORDER-COST-AUDIT Windows X9 lift read-only
in `psxrs-fl60-groups-audit` `wave-fl60-recorder-cost-audit`
from `f14056ee`. Check semantics, timing and live-readiness limits
before any allocation. No player, build or device grant.

Studio `ea27d2b3` reviewed. Movement text first readable 023
Reject/Witness/Lazy and 019 Observed; all show it at 030 before
first sampled LUp by 419–433 ms from the upper capture bracket.
Unreadable intervening shots cannot date unlock. Lazy shares the
negative histories' text landmark despite 118 twelves. Close route
proxies and dedicated acquisition retries; preserve exact gates.

W-FLMAC-POST-ENCODE: independent offline audit and Studio lead
rescan, original R1/O moving cuts only. R1 1023 matched holes
26.281 = 0.325 before + 20.159 during + 5.797 after encoding
ms/flip; O 1054 matched 25.987, same-buffer backlog overlap 13.578
not additive. Require actual buffer/commit evidence and clock bounds
before separating host-held vs committed intervals; unknown otherwise.
No queue changes, capture or speed claim. Origin macos FF green
`0ea2de70`. Reach-port CI still queued.

Studio `24125db3` protocol → `4be254a9` pulse review **indeterminate**.
Lead recomputed 24 reported fits: max sampled competitor gap 1.3603%
vs required >10%; best A/B errors ≥16.099/8.379, above twice even
the largest neutral errors. All 12 sampled neutral writes precede
the host brackets by ≥0.512 s at displayed precision; this does not
identify simulation ticks. No pulse adjustment. Retire edge fits.
Last offline check: bracket explicit tutorial transitions through
030; if inconclusive close route analysis and reassess cost of
exact-pass acquisition vs measured alternatives. No live grant.

Studio `d8aef497` neutral review: 008 cinematic, 009–012 flashlight
prompt. R/O rail (0,0), W/L (−4,−1) vs R009; each pair includes
one twelve-positive and one negative history. Lead checked Host→Png
capture ordering and recomputed 009→012 CSV lower-end differences
R/W/L/O 1499/1548/1555/1570. Retained frame ID unknown; no matched
simulation tick. G28 landmarks precede first sampled right-stick
write by 526/1294/1142/291 ms. The earlier program split predates
these pulses. Studio assigned offline 013–015 relative to own 012,
two rigid patches, baseline jitter and ambiguity limits before
measurement. No live gating, schedule change or launch.

Studio `728f06ea` closes the `f45dc674` digest check. All eight
reconstructed digests match 12 Mac groups; lead rehashed eight
Windows groups and verified full inverse 249/263/B digests against
`FLMAC-CONTROL-OFFLINE.md`. From published channel ticks and S
offsets, first reported post-arm loaded CONTROL was 10.071941 s
(Reject) / 9.954843 s (Witness) beyond cutoff at the low endpoint,
before binding and recording. First D ready follows by 6.019792 /
5.957375 ms at equal offset, not a request join. Missing `pre=`
is not an explicit zero. Defer sidecar. `6a98409e..80decc18`
adds a pre-arm clock read on initialized shells; impact unknown.
Studio to compare retained neutral 008–012 at equivalent tutorial
progression before stick inputs. No schedule change or new run.

Cross-host follow-up to `f987d2d9`: compared actual Windows sets,
not just counts. Court13=Cost10=NVMe13 (249), Cost11=NVMe15 (263),
Court16=Cost13=NVMe17 (B, 268). First measured CONTROL groups
Court15 and Cost12 are B plus P=`322671a6 aa2f8338` minus
`0669f820 9e1699a4`; NVMe16 is B plus P. Hashes as below.

Reconstructed Studio Lazy/Reject/Witness (L/R/W) from reported
deltas, pending full Mac digest check. Relative to Windows 249,
R/W33 add `2dae8f8f 96f2b35d a6ec015e ce6c19ae f3652fd4` and
remove `947b9a11 961c93ba a6d23116 abc3c768 b1a2ceec`; L33 retains
`b1a2ceec`. All 34 match NVMe14 minus `93efbd54` plus `0669f820`,
including P. Relative to Windows 263, R/W35 add `0669f820 b1a2ceec`
and remove `93efbd54`; L35 additionally has CONTROL. Reconstructed
SHA prefixes R/W33 `65725192b97cc383`, L33 `60368c0fb026fde7`,
34 `5f52c8322fdfcde9`, R/W35 `a40cb1aee1b318c2`, L35 `a9fa3f2e1f46448a`.
P presence at 34 does not distinguish them. Earlier windows remain
exploratory; set equality does not imply equivalent game state.

Studio confirms local/origin macos `59bbb2fc`. Exploratory
pre-link pixel sets: lead rescanned Windows lift Court-09 / Cost-10 /
NVMe-13 `player.out.txt` (`4586f784` / `f7962e02` / `d704c356`),
`py -B -` in memory. 37/24/21 complete groups, sequential IDs,
sorted unique counts matched and zero dropped programs. SHA-256
prefix over lowercase 16-hex IDs joined by one ASCII space, no LF:

| Groups respectively | Count | Prefix |
|---|---:|---|
| 13/10/13 |249| `2f212d78868ecfe2` |
| —/—/14 |250| `f9912f7baf2bb24f` |
| —/11/15 |263| `7f05e22940547b90` |
| 15/12/— |268| `a62eae1840c2b0b4` |
| 16/13/17 |268| `4e97ebdde3bbf63d` |

All three see `322671a6` and `aa2f8338` before first measured
`d4b68fad` (groups 15/12/16). NVMe-13 G16→17 removes exactly
that pair while CONTROL and `dd80372e` persist. Equal counts can
hide different sets. These are completed-submit sets, not order,
multiplicity, linked passes or matching Mac progression. Different
Continue routes and storage; no pooling. Requested Studio set hashes;
this exploratory observation does not change the frozen forecast.

Studio `83682afc` compile-only pass reviewed. Native arm64
`387a7f29` (verified parent of report-only `633787a9`), check,
test --no-run and Clippy exited 0. Dep-info and nm confirm Mac
device consumer inclusion. No Mac execution. Port CI queued,
run 49220138258. Origin macos FF green `924d41e9`→`59bbb2fc`.

W-FL60-RECORDER-COST X9 Windows lift, retained implementer in
`psxrs-fl60-save` `wave-fl60-recorder-cost` from `560c9116`
(NVMe-13 instrumentation ancestry, separate from reach). CPU only.
Implement opt-in recorder wait attribution per `d5787273`, preserve
queue/failure semantics. Serial 1200 s each cargo test --locked
-p gpu --lib recorder_cost, dispatch_cost, command_thread, recorder,
full GPU CPU suite, fmt, GPU all-target Clippy -D warnings and CLI
style. No live grant. Report coverage and unobservable intervals.

Windows lift `wave-fl60-reach-port` code `387a7f29`, report
`633787a9` pushed. Lead reviewed typed selector, entry-owned plan,
current binding caps, both variant checks and Mac-only consumer.
Matched all three log hashes and summed 8551 passed / 45 ignored.
Repeated `cargo test --locked -p gpu --lib fresh_switch_processes
-- --nocapture` (1200 s, wrapper 85796, VulkanSDK 1.3.268.0 spirv-val).
72336/62948/80172 unset/0/invalid scanned 4; 91120 exact 1 used
4 plans. All standalone scan, fingerprint `1f3f9a845a4f8a95`,
32 selections / 57 visits. CPU only, no live parity or FPS result.

Studio CPU-only cross-check assigned at detached
`387a7f299a98bef044e1a9936699ad5cc3a81a8d`: serial 1200 s each
GPU crate all-target check, `cargo test --locked -p gpu --lib
--no-run` and all-target Clippy with warnings denied. Require
Mac-only device fixture compilation. Await Studio and CI before merge.

Studio design `3eaef000` reviewed against executor operation, shell,
stages and draw_record_live/observe. The declared u64 pixel hash
first exists after successful program resolution. Target/scissor
and indirect zero skips have unknown identity. `loaded` observes
CONTROL after both links, before handoff; pre/post is selected at
observation by watcher state, not external arm or stage start.
Before adding a sidecar, check retained Reject/Witness sample
completeness and error paths, then Lazy→Reject code/config drift.
No exact flip join or guest omission inferred. Design only.

Studio `19e7be1b` four-run audit reviewed. Witness 202 intact
plus 47 fragmented tens account for all 498 S and 1992 L draws;
Reject 223+18 account for 482 S/1928 L. Both have ten late C,
none in the nominal window. Observed/Lazy 117/118 twelves all
have the 5/6 neighboring signature; no causal pose inference.
Fragmentation alone cannot explain missing CONTROL. Requested
CPU-only source review of identity before shell rejection through
recorder D, including unknowns and indirect paths. No live changes.

Checked `pipe_macos`, AppKit `message_loop`, `request_trace` and
`play_steps.release_inputs`: receipt precedes serial dispatch,
042 synchronous capture overlaps bare release in Lazy/Witness
(~320/340 ms vs 250 ms client limit). Witness capture 1523 wrote;
1524 Other failed 19 µs later, exact command unproven. Sampled
neutral and advancing presents precede cancel; publication failure
initiated cleanup. Retain strict failure and existing deadlines.

Reviewed Studio `18344960` report and docs/14. From published ns
markers the arm+2.4 s cutoff wins by 224.801209 ms over 033−150 ms;
watcher +6.886166…6.903250 ms, 204 timestamp +1.413458…1.430542 ms
past cutoff. Verified CONTROL identity, coverage bounds, 233959 ns
first absence→sweep and 149343333 ns remaining. 14 restart warnings
separate from Circle release. 13 private hashes listed, not rehashed
on Windows. Four-run offline audit pending. No live grant.

Reviewed `77885249` reach audit: real lookup includes direct T# types,
Mac device test destructures module tuple, old shrink fixture starts
unassumed and counts opcode-like words. Retained Windows agent X9
lift `wave-fl60-reach-port` from `09a3b0a7`, `psxrs-fl60-cost-port`.
CPU only; opt-in port into current lookup and real descriptor path.
Serial 1200 s each `cargo test --locked -p gpu --lib compute_lane`
debug/release and switch subprocesses, dispatch_cost and lane proof,
`cargo test --locked -p gpu`, fmt, GPU all-target Clippy -D warnings,
CLI style. Validate SPIR-V where available. Require separate Studio
CPU compile before integration. No live work.

Dec 14 Studio witness-01 grant closed, **strict failure**. Studio
reports 73/136, Circle release error and 14 warnings. Player 91454
exit 0 G40, harness 91453 exit 1, tracker 91477 NOTE_EXIT and two
absence probes, both workers finished. Automatic restoration/unlock
and independent postcheck 91487 preceded frozen assessment 91528.
Evidence commit and private hashes pending lead review.

Per `9bd6d99f`, both covered, absent→absent (zero definite and edge
passes each side), one prospective negative agreement. No exact
twelve anywhere reported. First nominal CONTROL line 1245937
(10798/3) started +12.364402541 s, at least 9.964402541 s beyond
the latest permitted cutoff even before padding. Claim 204 Expired;
writer verified 170301981 B then 707 Proof, errno 0. No certified
capture or speed result. Retain quarantine. Studio offline audit:
compare missing CONTROL vs split passes at matched guest progression,
and order Circle release, warnings and cancellation. No retry.

Dec 14: `da41e7af` and `560c9116` CI green. Lead ported just cost
accounting to `09a3b0a7` from `015d7376`; three conflicts resolved,
current direct T# keys and proof retained. Full GPU CPU suite, style,
fmt, Clippy and 14 focused passed; see FL60-COST-PORT. Await port CI.
`8e449a61` pushed separately: immutable per-module reach experiment,
128-load fixture 363.79→37.17 ns, +16 B inline even off. No gameplay
claim. Independent CPU read-only audit `wave-fl60-reach-audit` from
`015d7376` in `psxrs-fl60-groups-audit` before acceptance; examine
specialization, dynamic ranges, memory and timing, lead-port risks.

Studio `4097cf8c` reviewed: fixture-only terminal logging, one
predeclared 91233 matrix 185/185, 16/16 unsynchronized, 20 tracker
retirements, 85/85 disappearance checks. Non-EIO failure 90921
unexplained; recurrence stops. Verified unchanged Rust/Cargo and
frozen witness blobs. Conditioned on docs/14 and fresh preflight,
one isolated `psxrs-flmac-pass` M2 Ultra lift:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/flmac_pass.py
--granted-m2-ultra-lift --granted-witness-01 --host-sha256
83ec43c821911da6ba5ce0c5874ca81243df57b6c427f523e6e47e7623421231`.
Exclusive logs and retained parent, verified disposable clone,
player-only lazy, unchanged gates and 720/20/210 s ceilings. Only
after independent absence, restoration, unlock and re-pin run frozen
offline witness once per `9bd6d99f`. No retry, replay or promotion.

`d5787273` reviewed. Lead repeated nvme-13 A/B sends 5706/3501
and device 13964.9254/6877.3507 ms. First drain savings can move
to image acquisition; exact label proof savings can move to the
following LiveRead. Need enqueue target, drain snapshot, job start,
publication, end and wake evidence before changing waits. Earlier
scout decision: 056 ~+22 s after seven; 057 already too late for
court request +26.161 s. Cost-10 +26.277 still diverged. No guarantee.
Studio `553709c0` tracker identity and post-reap checks reviewed;
retain failed 90921 and single predeclared terminal-evidence matrix.
Studio confirmed `924d41e9`. No live allocation.

Studio tracker 31/31 focused, but independent combined PID 90921
183/184 (harness 90962, player 90963, non-EIO argv refusal).
Other 184/184 does not clear it. Errno unknown: `failed()` attaches
it but formatted exceptions and diagnostic dedup can lose detail.
Requested bounded CPU reproduction retaining redacted terminal fields;
no wider retry or live grant. Origin macos FF green `924d41e9`.

`1e0454f4` merged green `4176e0f2`. `2c5cbf0a` nvme-13 closed exit
0, no storage interruption. Lead reviewed rack montage (058 already
hit before press eight), verified `d704c356`, `0751aaec`, all 21
detail sums. 7857645 entered −41788 no-target = 7815857 accepted;
zero scissor skips; renderer +1112 across independent cuts.
918737 direct: 62.475 s own, 20.866 s inside before→device, all
3798 label sent proofs 6.988 s under cfe61c5c. Neither proves pure
blocking. known_dwords region 2.550 s, 0.946 s in 18–21 including
0.195 s overflow, includes setup. No matched hold or score.

CPU only Windows lift X9. Independent `wave-fl60-recorder-audit`
in `psxrs-fl60-groups-audit` from `1e0454f4` for recorder delay,
label drain and route alternatives. `wave-fl60-lane-reach` retained
`psxrs-fl60-save` agent from `560c9116`: opt-in module-local reuse
of constant reach, dynamic length checks retained. Serial 1200 s
gates `cargo test --locked -p gpu --lib lane_reach`, same `--release`
focused CPU comparison, `cargo test --locked -p gpu`, `cargo fmt
-p gpu --check`, `cargo clippy --locked -p gpu --all-targets -- -D
warnings`, `cargo test --locked -p cli --test style`. No live grant.

Studio `5a08c4d2`: lead matched all three preregistered blob
hashes and confirmed no Rust/Cargo changes from `80decc18`.
`interval()` may report present before checking full coverage.
For the proposed unseen witness-01 require both covered=true and
determinate states; otherwise inconclusive. Preserve raw states.
External markers only, no modeled fallback. No live grant yet.

`145c817b` nvme-12 closed prelaunch. Lead checked `74642b78`
manifest inversion, `52b42d34` log, app0::root and folder_layers.
Source probe correctly returned CUSA00575 and [patch,base].
Extra standalone patch probe rejected absent icon0.png, expected
for this overlay: only base is probed standalone by lift. No repair.
W-FL60-SOURCE new one-shot Windows lift bus 02 `city-nvme-13`,
retained `psxrs-fl60-save` `wave-fl60-resolve-route` at `145c817b`.
Re-pin unchanged `fl60-nvme` inventory `39e3a3ed`, manifest, P: tree
and save. Source-only `package::probe(manifest.source)` and
`layers(manifest.source)==[patch,base]` read-only 1200 s preflight.
Then exact `9f32c03d` launch changing only label to `city-nvme-13`,
900/990 s outer, same owned PID scope, watchdog, route, end and
accounting gates. No build of player, relink, edits to package,
retry, bus 04 or score.

Reviewed `340a237f` tracker fixtures and `c3e53096` offline witness.
Windows lead ran exact Git blobs via `py -B -` in memory, 7/7
`test_flmac_witness` passed. Studio retrospective pre/post counts
3/32, 0/0, 7/31 (modeled); 10/33, 0/0 (external). R1 earlier edge
controls ambiguous, observed nominal first −4.917 ms ready slack.
Keep rule frozen, no new independent test yet. Await tracker gates.

`467b3f05` verified P: disk 0 partition 3. Lead rehashed all
934 files, 16918219874 B, combined `99a9ed00`, patch `39fb3e03`,
base-only `2cac69c5db573d82d4c80977a360b6769293443e2e845e11bfa1bd3a0ea33d25`.
`app0::root` probes manifest source then sibling layers patch first.
W-FL60-SOURCE Windows lift retained `psxrs-fl60-save` route agent
from `467b3f05`. Verify post-11 pins, independently copy fl60-resolve
to absent target/packages/fl60-nvme. Editor only, change copied
manifest.json source/patch E:→P: only, verify inverse (allow final LF),
host/image/cache/nonmanifest identity, P: pins and actual layer order.
CPU gate `cargo test --locked -p cli layered_folders_serve_the_upper_first_and_show_the_lower`
and read-only package probe, 1200 s each. No relink. If clean, one
bus 02 `city-nvme-12` using exact resolve-11 launch at `866c7342`
with both package paths now `fl60-nvme` and new label. Same 900 s /
990 s outer, scoped awake, owner and desktop exclusion, early
PrintWindow, wall, PID/health, watchdog, rack/press-nine/court vetoes,
single hold, strict stop/end deadlines and all accounting as
`bc8ae04a`. Owned harness/player and observers only. Stop on storage
failure. No retry or score. New storage baseline; never pool with E:.

Studio `7513961a` four evidence docs reviewed. Map `40e7313b`,
1,371,572 rows, no lost/X, 0/48/192 C/S/L inside cutoff. First
tracker tuple comparison failed 173958 ns after harness reap; missing
second BSD read with unchanged first tuple alone passed in rehearsals.
Exact changed field unknown. Requested separately pushed fixtures
(absent from this tree). CPU-only bound tracker exit observation
approved, ≤150 ms within existing deadlines, no signals, require
two fresh absence probes and family clearance. Any identity mismatch
including parent remains sticky. No automatic recovery claim.

`866c7342` resolve-11 failed before input, grant closed. Lead
verified `9f4183bc`/`9ba61327`, `sceKernelPread` OS 21, only 643
accepted shells and zero direct in group 1. Do not infer failed
file. Both manifest roots on E: disk 5. Partition/Diagnostic 1006
records 492–515: disks 5–8 same USB parent showed zero capacity
20:17:23, 23:17:01 and **after player exit** 23:19:55, returning
~10 s later each time. Physical cause unknown. Pause E: launches.

W-FL60-SOURCE Windows lift retained route agent, `psxrs-fl60-save`
`wave-fl60-resolve-route` from `866c7342`. One local storage-only
gate, 1800 s: base and patch CUSA00575{,-patch} from read-only
`E:\Games\PS4\DUMPS\inFAMOUS-First-Light` to new exclusive staging
outside repo on P: internal NVMe, verify all bytes via per-file
SHA-256 and independent re-read of both trees, publish by same-volume
rename only if clean into absent `P:\Games\PS4\DUMPS\inFAMOUS-First-Light`.
Expected 667+267 files, 12680000076+4238219798 bytes. No DLC, links,
overwrite, automatic retry, launch or change to existing packages.
Abort on source instability or mismatch. Record provenance, hashes,
events and propose isolated manifest relocation. No GPU allocation.

Predeclare Studio offline discriminator before any later run: ≥1
whole exact P/CCSSLLLLLLLL/E strictly within (external arm−1 s, arm)
using full clock bounds padded 25 ms each end predicts recurrence
of that shape in the subsequent admission window, not ticket success.
Separate ambiguous edges, inadequate coverage and loss from negatives.
First subsequent CONTROL counts even if too early. Historical fitting
only: reported proxy R1/counts/observed 3/0/7, actual lazy/reject
10/0. Observed ready +20.083 ms already fails 25 ms margin. Counts
absence limited to its window. Offline fixtures approved, no runtime
change, new gate, delayed arm, retry or device allocation.

Studio corrected stale status: clean local `18feea6e` → `78ac6072`,
matches origin. Reject-01 leftovers reconcile: 223 intact tens plus
10×(S|SL8) and 8×(S|S|L8) = 482 short, 1928 long; ten standalone
controls. Reported complete twelve counts R1/counts/observed/lazy/
reject 118/0/117/118/0. Shot 032 green-patch x 161/123/152/161/143
retrospective only (five runs, no independent validation). Earlier
cues overlap. No image check or arm delay; retain 200 ms freshness.

Studio reject-01 preliminary map: **zero** exact 2+2+8 anywhere,
24 ten-only 2+8 in the armed P window vs 33 lazy-01 twelve proxies.
Reported 223 intact tens leave 36 short and 144 long subject rows
plus 10 controls to classify. Neighbor multiplicities 4+5 vs 5+6
and 031–033 perspectives differ. Third right-stick pulse sampled
twice vs once is not proof of lost input. Requested historical
cross-check and prospective visual veto; retain schedule and exact
twelve. Origin macos FF green `78ac6072`, asked Studio to verify
local SHA due to conflicting earlier reports.

`560c9116` reviewed including shell gate order, nested sent and
early-return scopes; lead repeated 14/14. W-FL60-RESOLVE-COST Windows
lift retained `psxrs-fl60-save` agent. One unscored bus 02 diagnostic
`city-resolve-11`, same serial build (1800 s), relink (900 s), scripts
(1200 s), exact command, environment, PID scope and 900/990 s limits
as city-cost-10 below with these substitutions:
host `560c9116`, source for independent stage copy **post-cost-10**
`fl60-cost` (full `2e14ab3a` pins `04ac79de`, `446ccf0c`, `4357c338`);
absent `target/packages/fl60-resolve` as relink destination and both
launch paths. Harness `wave-fl60-resolve-route` from `2e14ab3a`.
Keep both prior stages. Require active desktop, owner exclusion,
scoped awake, PID/health, early PrintWindow, wall and strict status
guards. Apply `4176e0f2` rack and pre-nine veto before appending;
end early on mismatch. Only if visually matched proceed to court-09
093 for one clean hold under same deadlines. No retries. Validate
all three cost partitions and shell census on complete groups;
separate early and later workloads. No speed comparison.

Studio reject-01 closed failed, preliminary handoff. First complete
claim 204 Expired, zero tickets. First observed post-arm CONTROL
begin 362531864292 minus seen 350594026333 = 11.937837959 s vs
≤2.4 s admission. `loaded` classifies at stage completion even when
inactive. Writer verified 166839594 B then Proof 707, errno 0.
Different run from lazy-01; no retroactive attribution. Player 89814
exit 0 G40, harness 89813 exit 1, reports finished after 34.5 s.
Tracker 89827 BSDMissing then lifetime latch; supervisor 89782
exit 1, parent 89781. Recovery 89881 and postcheck 89913 reported
restored/unlocked. CPU-only independent coverage and tracker audits
requested; preserve quarantine and schedule. Grant spent.

Studio confirms `macos` FF `18feea6e`. Reviewed `abd28958` pins,
label/timestamp vs `play_lift`, negative tests, reported 153/153.
Release `80decc18` PID 89530, old hosts preserved. After docs/14
allocation and preflight one M2 Ultra lift from `psxrs-flmac-pass`:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/flmac_pass.py
--granted-m2-ultra-lift --granted-reject-01 --host-sha256
83ec43c821911da6ba5ce0c5874ca81243df57b6c427f523e6e47e7623421231`.
Exclusive `flmac-pass-reject-01` logs, observed_run retained handle,
disposable clone, player-only lazy and all prior gates. 720/20/210 s
ceilings per FLMAC-REPORT. Capture first claim and writer milestones
separately. Require independent absence, restoration and re-pin.
No retry, replay or promotion.

Integrated green `3ed513da` at `468e2b3c`. Reviewed `4176e0f2`;
lead reproduced N−R 30515 in groups 3–21, rack left-edge R−G
46/65/86 vs 3/13/1 during press eight and named 11.7339109 of
23.7749323 s resolve. Reject the rack mismatch before press nine.
No-target and empty-scissor are successful exits, shares unknown.
`9f2571a6` green on isolated host only. `da41e7af` callback split
reviewed, lead repeated 10 focused tests. Origin macos green `18feea6e`.

W-FL60-RESOLVE-COST X9 Windows lift, retained agent `psxrs-fl60-save`
`wave-fl60-resolve-cost` from `da41e7af`. Same five serial 1200 s
CPU gates as dispatch-cost. Bound resolve child attribution to
descriptor/setup work and deferred labels including sent() separately.
Count successful no-target/empty-scissor exits in completed submits.
Existing switch, no execution changes. No device grant.

Studio `80decc18` reviewed. First claimant invalidates capture;
incomplete payload unavailable, not chronological proof. Separate
watcher, ticket, E job/completion and writer milestones. Original
lazy-01 failure unknown. Merge-tree vs `a86bb6b4` docs/14 only.
Authorized Studio clean isolated `cargo build --release --locked
-p cli --bin psxrs-build` (600 s) after pinning and preserving
`d0c3174a` separately. CPU-only `flmac-pass-reject-01` proposal:
fresh paths, new binary pins including outer observer, distinct
grant, stale label/hash refusal and full supervisor rerun. No
activation, seed exchange or live authorization.

`2e14ab3a` city-cost-10 closed; owned exit 0, GPUs healthy. Lead
checked `f7962e02` raw player log: 24 complete groups, all opcode,
detail and ns equations passed, 1043726 direct, residual 442114600
of 66721210600 ns. Renderer 9516944 vs 9549842 non-skip packets.
Resolve 23.775 s, before 19.284 s; these are mixed startup through
dock, not savings. Verified 065 already shows healing warning before
press nine unlike court-09 067. No matched courtyard, hold or score.
Retain unchanged `fl60-clock` and advanced `fl60-cost` separately.

CPU-only follow-up X9 lift. Independent `wave-fl60-cost-audit` from
`7993442b` in `psxrs-fl60-groups-audit`, archived evidence only:
renderer eligibility, dock divergence and next resolve discriminator.
Retained Windows `psxrs-fl60-save` `wave-fl60-before-cost` from
`9f2571a6`: split measured before callback by unsent check, send and
recorder access under existing switch. Same five serial 1200 s CPU
gates as dispatch-cost below. No build of player or device grant.

W-FL60-DISPATCH-COST Windows lift: reviewed and pushed `9f2571a6`,
lead repeated 6/6. Retained `psxrs-fl60-save` agent, one diagnostic
bus 02 allocation `city-cost-10`. From clean `9f2571a6` run `cargo
build --release -p cli --locked --target-dir target/source-pinned-host`
(1800 s). Verify full court-09 post pins `d42f711f` (inventory
`1ace0d40`, cache `a3679c48`, pipeline `3b6e9907`); independently copy
`fl60-clock` to absent `target/packages/fl60-cost`, verify, then
`target/source-pinned-host/release/psxrs-build.exe relink --outdir
target/packages/fl60-cost -o FirstLight --machine` (900 s). Only host
pair and manifest may change. Switch clean to `wave-fl60-dispatch-route`
`d42f711f`, `py -B -m unittest discover -s scripts` (1200 s).
`PYTHONDONTWRITEBYTECODE=1` throughout; `PSXRS_FL60_SUPERVISE=1` for:

```powershell
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-cost/FirstLight_data `
  --exe target/packages/fl60-cost/FirstLight.exe --bus 02 --seconds 900 --label city-cost-10 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 --env PSXRS_DIAG_GROUP_CLOCK=1 `
  --env PSXRS_DIAG_DISPATCH_COST=1 --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

990 s outer, only owned harness/player and observer descendants logged
by PID. Same court-09 precautions and deadlines below, match 093,
one `clean-hold Circle+LUp~28` then end. No retry. Validate DONE,
all opcode and cost identities, residuals, overflow and independent
renderer differences. No score. Preserve original stage for control.
Studio `e0f8f418` reviewed, 149/149 twice reported, post-ESRCH
report allowance only; awaiting first-rejection evidence. No Mac run.

Studio `7b858aab` reviewed: map `3cce4a1b` 175180223 B, 118 matching
spans / 33 clipped proxies, zero certified. First recorder CONTROL
535859 ready arm+33.315 ms leaves just 8.315 ms after 25 ms padding;
producer creation and watcher visibility unknown. A linked-cache hit
still passes `live::routing` before lookup. TERM followed SIGINT by
5.010 s, just 4.287 s after player absence: exception cleanup used
5/2/2 rather than normal report budget. No evidence of report hang.
CPU-only first-reject/writer diagnostics and separately bounded
post-ESRCH reporting tests approved. Strict failure remains latched.

Studio `0436cad4` lazy-01 closed strict failure. Reported mapped
driver and lazy_env=true, Create 24.137458 ms, queue 1046 ms, 001
passed. One observed run, not causal speed or rendering equivalence.
031–033 markers present, 1437829 map rows lost 0, no pending/complete
or certified tickets. `draw_record_writer::publish` writes the map
before `clocks()` and pending creation. Missing publication cannot
identify the first rejection. 73/136, 42 PNGs. 80979/80980/81012
exit 1, player 81013 exit 0 G40 true. TERM tracker/sheets, sheets −15,
Circle release error, 14 warnings. Automatic restore/unlock and
independent postcheck 81057 reported. Quarantine. CPU-only offline
publication and stop audits requested, no retry. Origin macos green
`8bdf337f`.

Reviewed `3ed513da` audit, confirmed two indirect draw paths outside
the packet timer. Lead recomputed court-09 35/36 R−D +36620/+40462;
do not backfill. Dispatch 6270.8 + settle 3419.6 of 19567.5 ms
exclusive measured submit = 49.52%, not a saving. Keep legacy packet
pair but require indirect mix and flip provenance before comparison.
W-FL60-DISPATCH-COST X9 Windows lift CPU only, retained agent
`psxrs-fl60-save` `wave-fl60-dispatch-cost` from `7022ad87e`. Opt-in
completed-submit opcode census and dispatch cost attribution, no
change to execution/overlap. Serial 1200 s gates: `cargo test --locked
-p gpu --lib dispatch_cost`, `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets
-- -D warnings`, `cargo test --locked -p cli --test style`. No live grant.

Studio `0436cad4` exit review complete, 142/142 twice. One isolated
`flmac-pass-lazy-01` M2 Ultra lift from `psxrs-flmac-pass`:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/flmac_pass.py
--granted-m2-ultra-lift --granted-lazy-01 --host-sha256
d0c3174acf647b55b0b74a574e622a5f1a73984aa7f7d4f28fcce3502299b52f`.
Require player-only switch, actual header, mapping and prior-poll
terminal plus existing gates. Exclusive logs, observed_run, retained
Popen, 720/20/210 s limits, strict quarantine, independent absence
and postcheck. Stop first blocker. No retry or promotion.

Cross-host handoff: Studio confirms both `macos` refs at CI-green
`8a591c6c`. `flmac-pass` `87fe166b` / `d233f9e5` reviewed: outer
parent retains supervisor handle, records original identities, PID,
signed exit or exception and independent postcheck in separate fsynced
records. A wait exception is not exit. Require PID/group clearance,
lock absence and verified original seed before accepting restoration.
If retained, recheck immutable pins only, reconcile independently and
repeat postcheck after restoration. Never relaunch to fill evidence.
No Studio live grant until combined exit review and full suite.

`d42f711f` court-09 closed success, exit 0 +376.375, no timer or
cleanup errors. Lead verified `4586f784`, 093–095 and QPC bridge,
37 groups, only 35/36 interior: 60/68 counted flips, 224797/224647
draw packets, 48763/42117 direct dispatches, 261417/265109 renderer
draws. One 28 s timed input, no internal screenshots, 103 active
statuses, 29 active guest samples. Wall sampler startup gap 26.221 s
before input. Endpoint brick ledge; no continuous travel proof or
score. Three interior builds. Stage advanced to 9815 `1ace0d40`,
9568 cache `a3679c48`, pipeline `3b6e9907`. No live grant.

Independent `wave-fl60-groups-audit` from `2ccf6c59` in
`psxrs-fl60-groups-audit`: offline findings only, reconcile packet
and renderer counts, flip provenance and exposed costs. Studio
`289019d3` mapping and lazy wiring reviewed, awaiting combined exit
and full tests. Origin macos advanced to green `7e46c6b0`.

`00060628` integrated reviewed CI-green `3d11aebd` including clock
and hold; staged crates/scripts matched tested tip. No performance
admission. Studio `f8558828` evidence confirms lower bounds 22.243421542
and 25.251192834 s (`lo_ns` minus Create). `314f8210` lazy proposal:
all four GPU stage sites omit specialization info; nonempty driver
variant map copy ownership unresolved. CPU-only supervisor wiring
and owned benign child mapping rehearsal approved. Require player-only
intent, actual environment header, mapped executable identity and
first-use costs. No activation or live grant yet.

Studio `536afcaf` preload-01 closed **failed** 001, 1/136, no
tickets. Studio reports 70,920,416 B, lazy_env=false, Create 119375 ns
with no Created through 23 supervisor samples (~22.24 s pending),
26 raw including shutdown. Pending phase includes scheduling; no
evidence of reaching writer/merge or identifying internal driver cost.
Wrapper/supervisor 79873/79874 and harness 79905 exit 1, player 79906
exit 0 G40 true. BSD query errno 3 without independent absence proof,
sticky after 12.85 ms; tracker/worker order rejected. Recovery 79948
and recheck 79981 report ESRCH, groups clear, original 33322475 /
`638a9299` / `cfacb28a` restored and lock gone. CPU-only exit-window
fixtures and isolated lazy-cache proposal requested. No live grant,
driver change or global override. First-use cost remains unmeasured.

`ae7a8f66` clock-08 closed 384.4 s exit 0, no deadline or cleanup
errors. Lead independently checked `c6cccdc1`, 38 groups, 1254 ordered
controls, QPC offset width 404 ns. Compared `ascent.jpg`/`match.jpg`:
roof-07 183 and clock-08 090 both courtyard facing high beside fire
escape; eight seconds produced 54 vs 70 interval ends after rounded
ack, vent roof vs rail fence. No causal attribution. Hold withheld.

W-FL60-CLEAN-HOLD retained Windows agent, `psxrs-fl60-save` on
`wave-fl60-clock-route` `ae7a8f66`. One **new** unscored courtyard
route, exact clock-08 command in `ae7a8f66:docs/waves/FL60-ROUTE.md`
except `--label city-court-09`, bus 02 only, 900 s / 990 s outer.
No relink. Require inventory `bbe67651`, host `b1c73746`, pipeline
`0f5936f0`, save `d035597d`. Match 090/183 courtyard and heading,
not the rooftop. Replace the 8 s ascent with a single
`clean-hold Circle+LUp~28` there. No other ascent, no continuation.
Same scoped awake, desktop/owner, PID, early PrintWindow, health,
wall sampling, strict status and four-second watchdog. Target ack
5.5–6.5 s from reset, issue before +810; no other queued input.
Only after complete, fresh advancing neutral, verified PID and clear
queue issue separate `end` by +870 or earlier. If unmatched, end early.
Never append after stop. Preserve all evidence. No retries, saves,
04, builds or scoring. Two endpoint images cannot prove continuous
movement; this tests clock, command and group containment only.

Studio `536afcaf` reviewed; scripts/docs only since `6a98409e`
release PID 79695. One M2 Ultra lift `flmac-pass-preload-01` after
docs/14 allocation, from `psxrs-flmac-pass`:
`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 scripts/flmac_pass.py
--granted-m2-ultra-lift --host-sha256
d0c3174acf647b55b0b74a574e622a5f1a73984aa7f7d4f28fcce3502299b52f`.
Exclusive logs, observer on, lazy override absent. Prior-poll successful
terminal phase plus normal preload, queue and progress required at 001.
720 s ceiling / 20 s close / ≤210 s post-player only. Same ownership,
movement, veto, publication, quarantine, lock and restoration gates.
Stop first blocker. No retries, timing or replay.

Studio `6a98409e`: reviewed new-child EIO recovery, pinned BSD
identity before argv, parent revalidation and final classification
within shared 40 ms. Studio reports two 88/88 CPU gates, eight
unsynchronized families; observed recoveries 79446/79508. Historical
cleanup cause unknown. Release build only granted after preserving
`b8936318`: `cargo build --release --locked -p cli --bin psxrs-build`
(600 s). Require separate CPU validation of `flmac-pass-preload-01`
paths, `PSXRS_DIAG_PRELOAD=1`, payload/PID and phase evidence before
considering a device run. No Mac live grant or seed exchange.

Lead repeated 31 clean-hold fixtures at `3d11aebd`. W-FL60-CLEAN-HOLD
retained Windows agent, `psxrs-fl60-save`, isolated lift verification:
`wave-fl60-clock-host` `7022ad87e` = roof-07 host `a279ae55` plus
clock. `PYTHONDONTWRITEBYTECODE=1` throughout. Serial gates
`cargo test --locked -p cli graphics_rate` (1200 s), `cargo build
--release -p cli --locked --target-dir target/source-pinned-host`
(1800 s). Verify roof-07 post pins below, independent copy of
`fl60-delivery` to absent `target/packages/fl60-clock`. Relink
`target/source-pinned-host/release/psxrs-build.exe relink --outdir
target/packages/fl60-clock -o FirstLight --machine` (900 s), verify
only host pair and manifest change. Clean switch `wave-fl60-clock-route`
`ce93e4142` = roof-07 scripts plus clock and hold. Require
`py -B -m unittest discover -s scripts` (1200 s) before one unscored
02 run, 900 s / 990 s outer, exact roof-07 command below replacing
both `fl60-delivery` with `fl60-clock`, label `city-clock-08`,
adding `--env PSXRS_DIAG_GROUP_CLOCK=1`. Same save, strict guards,
PID tracking, awake, desktop/owner exclusion, early PrintWindow and
health checks. Match vented roof 193–195 from roof-07 visually.
Only there issue `clean-hold Circle+LUp~28` once, target ack offset
below. Submit before +810; no queued lines during hold. Require
complete, neutral, advancing status, verified PID and clear queue
before separate `end` by +870 or earlier. No hold starts after +830,
no appends after stop. Report QPC joins, guest edges, endpoint,
captures, packet counts and rejected groups. No retry, saves or 04.

Studio `36b074ad` / `eded4e25` reviewed. `PSXRS_DIAG_PRELOAD=1`
observer (off) logs scalar phases from detached reader; neither a
pending sample nor silence proves completion. Lead checked writer
ownership, terminal paths and lazy environment parsing. Studio reports
8556 GPU CPU passes / 43 ignored, 62 supervisor tests passed. Known
child pending 57.155 ms then ESRCH and reporting exercised; installed
Python supports kqueue, 50 ms polling is fallback. Two earlier bare
launch fixtures rejected new-child argv EIO. Test-only readiness
barrier does not prove normal launch. Require CPU-only unsynchronized
exec-race rehearsal with birth/UID/parent pinned before EIO, no
provisional ownership or signals. No live or release grant.

Studio `0dc0b8c4` independent audit reviewed against loader and
MoltenVK lazy patch. All four ready introductions loaded in 135–250
ms with one pre-shot dispatch build; three unready had 21/21/23.
Only Counts measured 112268 ms; both PASS loads incomplete. Separate
CPU-only, opt-in phase instrumentation approved on `flmac-pass`;
observe pending create vs writer, merge and destruction before 001.
No lazy switch, release build, schedule change or device grant.

`6ea9a709` reviewed, lead repeated real QPC parent/child fixture
and seven Python checks; pushed isolated for CI. Benign PID 31540
100k adjacent precise-wall/QPC reads had a 200 ns common offset
interval, not long-run proof. Require independent clock checks.

W-FL60-CLEAN-HOLD X9 lift CPU-only retained Windows agent on
`psxrs-fl60-save`, branch `wave-fl60-clean-hold` from `6ea9a709`.
Opt-in supervised watch single hold with no screenshots inside,
same status, watchdog, ownership and cleanup gates. No new game,
stage, GPU, score or live grant. `PYTHONDONTWRITEBYTECODE=1`,
`py -B -m unittest discover -s scripts` (1200 s).

Lead offline scheduling check (lift, no grant): `city-sidewalk-05`
and `city-roof-07` raw `lift progress graphics:` durations, 81/73
complete lines. Sum every consecutive triple of printed integer ms;
max 31019/31719 ms respectively (each triple truncated by <3 ms).
For a future single 28 s vent-to-curb hold target **ack 5.5–6.5 s
after a known rate reset**, not after log delivery. With ≥10 s periods
the next reset comes ≥3.5 s after ack; if three periods total <31.722 s
the third follows <26.222 s after ack. This leaves room for two
complete groups inside ack+2 to actual release−1. Historical planning
only: require full observed counter-swap envelopes inside both margins,
actual input, movement and guest-flip evidence. Reject late snapshots,
captures or early release. `play_watch.py` currently takes three after
shots plus periodic shots; it cannot score this block as written.
No hold extension, chaining, watchdog suspension or speed authorization.

Studio recovery evidence `efa051f0` reviewed: `6f377d5c` supervisor,
`48641236` result, `bab542ef` player. No first caught census error
retained. Test delayed reap before serial reporting; pending is not
exit. Historical cause unresolved.

Studio `90e61e1a` ownership-01 closed **failed** at 001 +24.33,
1/136, no tickets. Studio reports wrapper/supervisor 75874/75875
exit 1, harness 75906 launcher transition and player 75907 PGID
migration observed. Load began; no completion or queue proof, 23
dispatch builds, 459 CSV rows. Harness SIGINT, socket quit player 0,
G40 true; harness exit and worker identities unverified. Lock retained
until recovery 75938; recheck 75971, original 33322475 / `638a9299`
and wrapper `cfacb28a` restored. Preserve both failures. CPU-only
stop diagnostics and independent preload audit requested. No live grant.
`pipeline_cache_load.rs::load` includes driver creation, exclusive
handle acquisition, merge and destruction; no single phase identified.

Studio `90e61e1a`: reviewed family/identity and 001 preload admission,
49 CPU passes including benign process-group migration. One new isolated
`flmac-pass-ownership-01` granted with the `108a69d8` command and limits
below, unique exclusive logs, both groups and seed restoration required.
Preserve earlier failed clone. No retry. Both macos refs at green `e6efedd6`.

`792869b1` reviewed, five lead group fixtures passed. Use measured draw
packets and DISPATCH_DIRECT together as workload proxies from one DONE
snapshot. Keep recorded draws separate. Neither proves guest flip IDs
or per-flip execution. Retain 5% group and pooled checks and two
consecutive fully interior groups. Local Python `monotonic` and `time`
report 15.625 ms resolution vs QPC `perf_counter` 100 ns. Nanosecond
wall-offset intersections alone are unsuitable for a live grant.
W-FL60-GROUP-CLOCK follow-up on same branch/tree, CPU only: bound
Windows QPC alignment directly, retain wall diagnostics separately.
Same three CLI gates plus `py -B -m unittest discover -s scripts`
with `PYTHONDONTWRITEBYTECODE=1` (1200 s each). No live grant.

`47c10dda` roof-07 closed 2/2, 742.7 s, exit 0, no deadline
attempts or cleanup errors. Lead checked geometry 188–205, raw
`c55ff421`, replies +690.765–716.422, independently counted 171
completed CSV rows, one build, maximum 373.482 ms. Vented roof to
Science Center curb via `Circle+LUp~28`, NOT the pipe/plaza route.
No frame IDs, captures inside, no score. Preserve `fl60-delivery`
host `b3e9164d`, stage 9801 `cb670f96`, cache 9554 `efe9fb57`,
pipeline `0f5936f0`. No live grants. Studio recovery `8940a37e`:
harness exit code and transient workers unknown. Require pre-001
load and queue proof before reconsidering launch.

W-FL60-GROUP-CLOCK: retained Windows agent `psxrs-fl60-save`,
`wave-fl60-group-clock` from `747da775`, X9 lift CPU only. Opt-in
rate reset, flip and renderer snapshot bounds for workload admission.
One heavy gate at a time, 1200 s each: `cargo test --locked -p cli`,
`cargo fmt -p cli --check`, `cargo clippy --locked -p cli --all-targets
-- -D warnings`. No package, device, game or speed grant.

Studio baseline `108a69d8` spent at startup (supervisor 75308 exit 1,
harness 75339 interrupted, player 75340 exit 0, G40 true, 1/136,
zero tickets). Studio reports all known PIDs absent, both groups empty,
original APFS inode/tree/wrapper restored and lock released manually.
Lead confirmed `job.rs` calls `setpgid(0,0)`; harness-group membership
alone cannot establish player ownership or exit. CPU-only supervisor
rehearsal required for framework argv transition, child discovery,
both groups and interrupted cleanup. No repeat grant. Windows deadline
fix `67b46e9b` passed CI, separate from this Mac supervisor issue.

Studio coordination: `flmac-pass` supervisor `108a69d8` reviewed, no
crate/Cargo delta from `bbeadad7` release. One M2 Ultra lift translation
baseline authorized after docs/14 allocation, not a speed or replay run.
From `psxrs-flmac-pass`, `PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3
scripts/flmac_pass.py --granted-m2-ultra-lift --host-sha256
b8936318fdb30e68fcc2ad2d2d14893a85abf2b224a9ae68de1e66a56af9a5e0`.
720 s ceiling, 20 s close, 210 s reporting only after player exit.
Require post-032 arm, actual 033 veto, successful ticket and job checks,
bounded publication, strict verdict, restored seed, owned PID exits and
lock release. Quarantine restart-only failure. No retry.

`a279ae55` emergency report reviewed; lead repeated ten CPU fixtures.
No cause or device recovery inference from CPU tests. Roof-06 PIDs
gone, driver recovered. W-FL60-LOSS-DELIVERY retained agent in
`psxrs-fl60-save`: `cargo build --release -p cli --locked --target-dir
target/source-pinned-host` (1800 s) on `a279ae55`. Independent copy
verified `fl60-producers` (`9b4d5a9b`, 9377 cache `c3106eff`, pipeline
`c7796643`) to absent `target/packages/fl60-delivery`. Relink with
`target/source-pinned-host/release/psxrs-build.exe relink --outdir
target/packages/fl60-delivery -o FirstLight --machine` (900 s).
Check host pair, manifest, unchanged image, runner and warmed cache.
Clean switch to `wave-fl60-sidewalk` `48898be8` for one unscored lift
route attempt on bus 02 only, 900 s / 990 s outer:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-delivery/FirstLight_data `
  --exe target/packages/fl60-delivery/FirstLight.exe --bus 02 --seconds 900 --label city-roof-07 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Same roof-06 strict supervision, owner exclusion, desktop, health,
awake, PID tracking and cleanup. Early PID-owned PrintWindow. Require
stable progress through title before operator input, fresh visual and
queue/neutral checks, match pipe hang for one `Circle+LUp~30`. Last
hold by +830 and explicit end by +870 or earlier, never after a stop.
No retries, saves or 04. On loss preserve emergency and ordinary reports
separately, verify recovery, stop. No attempt to induce a reset.

`48898be8` roof-06 closed before any input or PNG, 566 CSV rows.
Lead verified raw `b22a78ef`, system 11887/11886, driver recovery,
35008/58216 gone, both adapters OK. No forced attempt. No final queue
or producer text; cannot assign this loss to the five 42-row matches.
Last ten workload rows unmatched in bench-03, title-01, bench-04 or
sidewalk-05. `context::vk_error` launches detached loss reporting;
`resources/uncertain.rs` exits immediately on pending failure.
W-FL60-LOSS-DELIVERY: retained agent `psxrs-fl60-save`, isolated
`wave-fl60-loss-delivery` from `1e705a7d`. CPU only. Reproduce missing
delivery and test a bounded lock-safe opt-in snapshot before exit,
preserving immediate fatal ownership and ordinary diagnostics. Gates:
`cargo test --locked -p gpu --lib loss_delivery -- --nocapture`,
`cargo test --locked -p gpu`, `cargo fmt -p gpu --check`,
`cargo clippy --locked -p gpu --all-targets -- -D warnings`,
`cargo test --locked -p cli --test style` (1200 s each). No live grant.

`d60e9b7a` sidewalk-05 closed, explicit end +822.59, exit 0,
no deadline callback or cleanup errors. Lead checked 195–210 sheet,
raw `f02d4038`, 144 rows / 87 builds / five >500 ms intervals between
202–209. Wall → rooftop → plaza, 26.813 s capture-reply bracket only.
Requested ~80 clamped to 30; never request more than 30. Not scored.
Retained Windows agent `psxrs-fl60-save` `wave-fl60-sidewalk` granted
one unscored repeat on 02, same `city-bench-04` command below except
`--label city-roof-06`, 900 s / 990 s outer. Require sidewalk-05 post
pins 9624 staging `9b4d5a9b`, 9377 cache `c3106eff`, pipeline `c7796643`.
Match pipe hang and tower heading before `Circle+LUp~30`, verify
displacement, endpoint, builds, pad edges and gaps; no joining holds.
Same desktop/owner exclusion, scoped awake, PID log, PrintWindow, health,
first missed status / 4 s guard, fresh progress and queue/neutral checks.
Last hold by +830, explicit `end` by +870 or earlier, never after a stop.
Preserve evidence. No retries, builds, saves, script edits, 04 or scoring.

`67b46e9b` CPU cleanup: lead repeated 172 tests and 189 after applying
`45c2c8f7` on `17f6251a` → `e43c4743` isolated `wave-fl60-sidewalk`.
Any kill attempt still fails. Bench-04 interleaving remains unknown.
One bus 02 lift scout for retained agent `psxrs-fl60-save` on this
isolated branch. Same exact `city-bench-04` command below, replace label
only with `city-sidewalk-05`. 900 s / 990 s outer, no retry. Require
bench-04 verified post pins (8051 staging `c21c0e53`, 7804 cache
`ffec4d72`, pipeline `330379f3`), all prior evidence intact. Same strict
guard, desktop, health, awake, owner exclusion, PrintWindow and tracked
PID controls. Visually align at alley exit 139; turn along sidewalk
before police reset. Stop starting holds by +830 s. Confirm neutral,
clear queue, live PID and advancing status, submit watch `end` by +870 s
or earlier when done; never send after stop. Verify deadline diagnostics.
Unscored, no save actions, script edits, build or 04.

`17f6251a` city-bench-04 grant closed. Lead verified SHA `0b909398`,
zero dispatch creates +496.61–747.19, 718.029 ms max interval, then
six builds totaling 1542.6 ms in a 1768.456 ms gap. Different route;
no matched timing. Grounded courtyard, alley exit 139 and sidewalk 207;
police reset and wall obstruction. No qualified leg. Harness 1 despite
quit acknowledgement, DestroyWindow true and player 0. Preserve failure.
W-FL60-WATCH-CLOSE: retained agent `psxrs-fl60-save` switched to
`wave-fl60-watch-close` from `8bdf337f`, CPU-only. Reproduce deadline
race and clarify kill attempt vs observed exit, preserve forced failure
and hard deadlines. `py -B -m unittest discover -s scripts -p
'test_play_*.py'` with PYTHONDONTWRITEBYTECODE=1, 180 s. No live grant.

Studio `7784d7ee` typed CPU fixtures: real wrapper checks are separate
from synthetic translation regeneration. Windows verified modules.rs
auto-merges; docs/14 only conflict. Additional CPU-only scope reserved:
renderer/{draw_trace,module_key}.rs, platform/render/{recorder_map,
tests/recorder_map}.rs for ticket initialization, pre-clone limits,
successful in-window job completion and lossless seal. Require combined
staging cap including transient allocations and writer verification.
No live grant. `macos` fast-forwarded to CI-green `518be6a3`.

`8d95b2d5` producer-title-01 closed normally, 85300/6348 gone. Lead
verified SHA `77a5937e`, 704 bindings, 307 unique prior-copy joins,
208 adjacent stores and exact run 181 b6 writers 24/25/47/48 for
run 182 b1 reads. First recorded pair stale at close, not a loss trace.
No cause established. Retained agent `psxrs-fl60-save` at `8d95b2d5`
owns one **unscored** warm bus 02 city scout, 900 s / 990 s outer:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-producers/FirstLight_data `
  --exe target/packages/fl60-producers/FirstLight.exe --bus 02 --seconds 900 --label city-bench-04 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Require producer-title-01 post pins `343299a0` and `240f06df`, previous
assets and evidence intact. Same desktop, owner exclusion, GPU health,
awake, strict first missed status / 4 s presentation guard, tracked
supervisor/harness/player/lift, PrintWindow and cleanup. Require fresh
advancing status, correct live PID, no pending/late commands and visual
confirmation before each timed input. Compare actual warm-02 landmarks
and builds. Scout beyond bench only under confirmed control. No save
menu, retry, build, relink or 04. Preserve latest trace on failure.

Studio `0b96a5cf` from `76f134b6`: 118/117 ordered pass matches on
retained maps. Per-draw capture breaks grouping. CPU-only translation
capture scope: `renderer/modules.rs` module/link only (keep Windows
Kind, source_traces, configured Draw/Fetch), request_draw.rs, request.rs
StageTrace, platform/render/recorder_map_events.rs and draw_record
siblings, constants and fixtures. Require typed final binary round trip
and unique tickets through E and successful job. No live grant. Translation
alone cannot verify output parity. Integration candidate `93437d8c`
keeps `PSXRS_DIAG_DRAW_REPLAY` for .drec and uses `PSXRS_DIAG_DRAW_SHADOW`
for cache checks. `macos` advanced to green `94c79906`.

W-FL60-PRODUCER-TRACE `1e705a7d` pinned CPU gates passed; lead repeated
seven fixtures and checked count-before-observe and pre-send sealing.
Single supervised Windows lift title check, **45 s total** / 135 s outer,
bus 02 only. Retained agent `psxrs-fl60-save`, clean `1e705a7d`:
`cargo build --release -p cli --locked --target-dir target/source-pinned-host`
(1800 s). Verify `868e52f1` replay after pins (7938 files `62850a82`,
7691 bins `240f06df`, pipeline `969f537f`). Independent copy only to
absent `target/packages/fl60-producers`. `target/source-pinned-host/release/psxrs-build.exe
relink --outdir target/packages/fl60-producers -o FirstLight --machine`
(900 s). Require identical lift image, generated files, runner and
cache pins, new host pair verified. Clean switch to `wave-fl60-source-live`
`868e52f1` for existing harness only.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-producers/FirstLight_data `
  --exe target/packages/fl60-producers/FirstLight.exe --bus 02 --seconds 45 --label producer-title-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_PRODUCERS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Same bench-03 desktop, owner exclusion, awake, first missed status /
4 s presentation guard, owned supervisor/harness/player/lift PID log,
PrintWindow, cleanup, GPU health and post-event checks. No operator
input or retries. Preserve all earlier evidence. Check 68+4 identity,
complete output, ordered placements and uncertainties; no timing claim.

`868e52f1` offline producers closed. Lead recomputed 207 scratch rows,
47 copy-to-kept and 77 kept-to-kept intersections, all exact read-only;
23 kept reads without visible origins, all run 1312. Do not assume the
missing 60 dispatches were safe. W-FL60-PRODUCER-TRACE in `psxrs-fl60-save`
on isolated `wave-fl60-producer-trace` from `1f7c0358`. Retained agent
owns CPU-only bounded diagnostic and fixtures for complete 68+4
placement evidence, opt-in only. First predicted edge: ordinal 24 b6
to first consumer b1. No waits, policy or default changes. Gates:
`cargo test --locked -p gpu --lib producer_trace`, `cargo test --locked
-p gpu`, `cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu
--all-targets -- -D warnings`, `cargo test --locked -p cli --test style`
(1200 s each). No game, GPU, relink or cache access.

Independent audit returned read-only. Lead reproduced the normalized
42-row suffix across five losses, 8+10 matching **CSV** control windows
and five distinct Windows 141 dump references (two WER events each).
See `docs/waves/FL60-LOSS-AUDIT.md`. W-FL60-PRODUCERS: retained
Windows agent on `wave-fl60-source-live` at `b52dc016` owns offline
producer graph report only. Read preserved loss-check evidence, compare
with pinned code, enumerate gaps and first differentiating test. No
launch, relink, GPU work, cache mutation or system changes.

`b52dc016`: bench-03 grant spent, **no city test**. At Continue before
operator input, fence wait reported device loss after 715 presents.
Retirement returned -4. Lead confirmed System 153/4101 recovery,
both adapters OK (code 0), tracked player 50488 and lift 85632 gone.
No reboot. Preserve private `20261213-184344-city-bench-03`, all pins
and prior failures. Lead matched raw player SHA `52843538` and found
38 consecutive matching pipeline records with `191400-fl60-loss-check`
after stripping pipeline handles; the other three historical fence
losses share the last 18 records. A shared workload is not fault proof.
Pinned `1f7c0358` already includes `6bfc5cb8`. No current GPU grant.
Independent W-FL60-LOSS-AUDIT, `psxrs-loss-audit` from `518be6a3`,
offline findings only. Check competing explanations before another run.

Combined close observer `47d21495` passed CI and local native filters
5+5+7. Studio trace `76f134b6` rejected resource lease sharing; paced
contention differential `89c024ed` did not justify a lock policy change.
Studio reviewing three linked fragment variants offline; 4.942 ms pass
coverage (2.675 exclusive) is not a savings estimate.

Studio CPU scope reserved after `40db9cf3`: shader `backend/spirv/`
`values.rs`, `guarded.rs`, `guarded_group.rs` and focused tests only.
`215ac369` / `76f134b6`: recurring 12-draw pass, two `dd80372e`
variants with 45 candidate outer joins each (static, not measured savings).
Group only adjacent independent gfx7 pixel BufferWord reads under one
identical SSA lane within a single effect-free range. Preserve per-word
bounds, order, inactive zeros, dominance and loop-carried state. Require
negative fixtures and SPIR-V validation before separate replay review;
exact color/depth parity before timing. No Windows shader edits assigned.

`6fffa87c`: warm-02 closed. Reached grounded Evade the Police; ramp
522.881 ms max. Lead verified two city gaps 4316.547 / 6277.091 ms,
21 / 33 dispatch completions (3650.7 / 5855.9 ms). Guard stopped at
bench. Last command received LRight~3; late file append not delivered.
Player 82064 and lift 81208 gone, harness 1. New **single** warmed
02 bench scout as below, `--seconds 900 --label city-bench-03` (990 s
outer), pinned replay `62850a82`, 7691 bins `240f06df`, pipeline
`969f537f`. Preserve both earlier runs. Same watch/health/guard rules.
Require fresh advancing status, no stop or stale queue and verified live
player before each operator submission. Do not enqueue into a freeze.
Compare actual landmarks, warm builds and any new stalls. No retries.

`876dcd14`: city-route-01 closed, player 62852/lift 86424 exit 0,
harness 1, guard at aerial ramp. Lead verified 2182.9 and 2025.6 ms
dispatch builds around 4470.219 ms gap, not proof of sole cause.
One warm bus 02 renewal only: same exact command below replacing
`city-route-01` with `city-route-warm-02`, same 720/810 s bounds,
preflight, PID, cleanup and strict guard. Verify `876dcd14` post-run
pins first (replay `9022ae2e`, 6375 bins `1547565d`, pipeline `7c722fd8`).
Preserve failed run. Inspect alignment before paired angled/forward
commands; verify actual ramp crossing, dispatch builds and first city
landmark. No scoring, new builds/relink, save actions or automatic retry.

Replay grant closed `22960834`. Lead repeated 179 tests, verified raw
SHA256 and sequential 129/68/53 rows, single valid terminal aggregate:
17,154,328 lookups, 209,372 ordered victims, zero mismatches, 268,552,768
shared Draw loader bytes. No speed inference. Next: retained agent,
`psxrs-fl60-save` `wave-fl60-source-live`, one 02 **unscored** route
scout on verified `fl60-replay` pair, scan default, no shadow or source
diagnostics. 720 s harness + 90 s outer margin:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-probe --source target/packages/fl60-replay/FirstLight_data `
  --exe target/packages/fl60-replay/FirstLight.exe --bus 02 --seconds 720 --label city-route-01 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Existing operator watch only, timed controls and inspected captures,
no save actions. Follow Studio's 036–047 landmarks at `62f1e6ce` if
matched. Scout open walking/neon routes after transition; shots allowed
throughout. Stop on first unsafe condition; same active desktop, no
owner game, strict first missed status/4 s guard, awake, PID, cache,
snapshot, bus and health checks. No retries, relink, 04 or FPS credit.

### W-FL60-DRAW-LRU — Dec 13, X9 Windows lift

**Replay live grant** `3f33b84f`: lead repeated 6 release fixtures,
229,472 lookups, 66,128 victims identical, scan 596/598 vs indexed
271/270 ns per lookup on synthetic mix. Combined `47d21495` Mac close
verification separately passed Windows 5 GPU, 5 CLI and 7 source-close.
Lead pinned `05939146` on `425a63a5` → `1f7c0358`. Retained agent in
`psxrs-fl60-save` only, `cargo test --locked -p gpu --lib source`
(600 s), `cargo build --release -p cli --locked --target-dir
target/source-pinned-host` (1800 s). Copy original `target/packages/fl60`
to absent `target/packages/fl60-replay`, `target/source-pinned-host/release/psxrs-build.exe
relink --outdir target/packages/fl60-replay -o FirstLight --machine`
(900 s). Verify existing image/header/runtime/runner/cache pins and new
pair. Switch clean to `wave-fl60-source-live` `c31b5a8a`. Allow exclusive
replay flag in source probe, negative tests and Python suite (180 s).
One supervised scan-primary 02 correctness run only, 450 s outer:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-replay/FirstLight_data `
  --exe target/packages/fl60-replay/FirstLight.exe --bus 02 --seconds 360 --label draw-replay-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 --env PSXRS_DIAG_DRAW_REPLAY=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Same active desktop, owner exclusion, health, awake, strict guard,
bounded visual correction, PID tracking and cleanup as scan-02. No
retry, no speed claim. Require complete coverage and nonzero churn.

**Both renewal grants closed** `c31b5a8a`, 21/21 each. Lead independently
repeated 179 Python tests and recomputed 151/152 walking flips with
79,528,912/71,296 bytes and 60,356/66 Draw evictions. Reject as a matched
pair. Exploratory Circle hold +6–8 seconds (14 flips each), touching
rows: 20,034/19,734 evictions, inclusive insertion 8.051/0.734 µs per
eviction; this is service evidence only. No 04 or default change.

W-FL60-DRAW-REPLAY: retained Windows agent now on `wave-fl60-draw-replay`
at `c9315768`. CPU-only bounded identical-stream validation on Draw,
no guest payload logging. Gate `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets
-- -D warnings`, `cargo test --locked -p cli --test style`, `cargo test
--release --locked -p gpu --lib draw_replay -- --nocapture --test-threads=1`,
1200 s each. No live grant or package access.

**Renewal after `bf8b94aa`:** scan-01 stopped 14/21, 008/009 reticle
below and right of flashlight, no move prompt. Player and lift 0,
harness 1; original grants closed, indexed never launched. Lead inspected
009 vs source-close-01. Retained agent owns only scoped source-probe
camera intervention, tests and report on `wave-fl60-source-live`.
Allow up to four fresh operator-confirmed timed right-stick cardinal
pulses of 0.08 or 0.12 s at move only, one per image; require neutral,
settle and new prompt proof. No other gate or route changes. Repeat
Python suite below (180 s). Renew the two exact serial 02 grants below
with labels `draw-scan-02` then `draw-index-02` only; same 360 s each,
450 s outer per run, same binaries, cache, snapshot, diagnostics, health,
strict guard, PIDs and cleanup. No build, relink, retry or 04. Fail closed
on missing proof. Compare matched walking only after correcting aim;
record every correction and exclude tutorial from diagnostic cuts.

**Diagnostic qualification** `c9315768`: lead repeated seven release
tests. Mixed 241.52/138.31 and 243.74/139.35 ns per operation, no FPS
inference. Lead transplanted code to `425a63a5` on `wave-fl60-draw-pinned`.
Same agent and worktree: `cargo test --locked -p gpu --lib source`
(600 s), `cargo build --release -p cli --locked --target-dir
target/source-pinned-host` (1800 s), copy original `target/packages/fl60`
to absent `target/packages/fl60-draw`, `target/source-pinned-host/release/psxrs-build.exe
relink --outdir target/packages/fl60-draw -o FirstLight --machine` (900 s).
Require retained image, header/runtime, runner, fresh host pair, manifest
and 6327 cache pins. Switch clean to existing `wave-fl60-source-live`
`487fdd82`, allow only the exact optional indexed flag in source probe
with negative controls. `py -B -m unittest discover -s scripts -p
'test_play_*.py'` (180 s). Two **02 correctness** grants serial only:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-draw/FirstLight_data `
  --exe target/packages/fl60-draw/FirstLight.exe --bus 02 --seconds 360 --label draw-scan-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Second identical except `--label draw-index-01` and add `--env
PSXRS_DRAW_LRU=1` after source-miss flag. Each 450 s outer. Only after
first clean exit, full coverage, verified motion and healthy preflight.
Bus, active desktop, owner exclusion, strict four-second supervision,
awake, PID tree, cleanup and integrity gates as source-close-01 for each.
Stop on first failure; no retry, no bus 04 or speed qualification. Compare
loads, eviction counts and total insertion costs normalized by workload.

After session refresh recovered completed source-close-01 `487fdd82`
on `wave-fl60-source-live`. **Grant spent**. 21/21, exits 0; player
82592, lift 77996 and helpers gone. Verified raw intact rows: 150 walk
intervals, CSV and source totals both 56,358,752 bytes, Draw 43,052
evictions, 42,976 recent address returns, 318.155 ms search (2.121
ms/flip). No evidence that evicted bytes remain identical. Interleaved
stderr outside the cut documented. No frame gain claimed.

Retained agent `D:\Projects\psxrs-fl60-save` `wave-fl60-draw-lru`
from `9478a6fd`: prototype opt-in exact Draw-only least-recently-used
selection without repeated full scans. Preserve validation and capacity.
CPU only: `cargo test --locked -p gpu`, `cargo fmt -p gpu --check`,
`cargo clippy --locked -p gpu --all-targets -- -D warnings`,
`cargo test --locked -p cli --test style` and `cargo test --release
--locked -p gpu --lib draw_lru -- --nocapture --test-threads=1`,
1200 s each. No package, game, device or relink grant.

### W-FL60-SOURCE — X9 lift CPU diagnostic

**Close verification grant:** `9478a6fd`, lead repeated 7 close and 4
miss tests. `5e036da5` transplanted onto pinned branch as `d6d47e6f`.
Retained agent only, CPU `cargo test --locked -p gpu --lib source`
(600 s), `cargo build --release -p cli --locked --target-dir
target/source-pinned-host` (1800 s). Copy original `target/packages/fl60`
to absent `target/packages/fl60-close`, relink via
`target/source-pinned-host/release/psxrs-build.exe relink --outdir
target/packages/fl60-close -o FirstLight --machine` (900 s). Verify all
previous image/runtime/cache pins and new host pair. Switch clean to
`wave-fl60-source-live` `835c0758` and repeat Python gate (180 s).
One 02 probe from save worktree, 450 s outer; prior active desktop,
GPU, strict watchdog, PID ownership, awake and cleanup conditions apply.
No retry. Reject incomplete, duplicate or missing maps.

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-close/FirstLight_data `
  --exe target/packages/fl60-close/FirstLight.exe --bus 02 --seconds 360 --label source-close-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

**Closed** `835c0758`: verified retained image `f3bb72d8`, run
`20261213-163031-source-pinned-01`, player 69484, lift 81908, Python
64260 and helpers gone; 21/21, clean exits. Lead reproduced 65,870,464
program bytes over 55 flips, 28.693 ms Programs, no builds. Zero
`source-miss` records: `Host::close_window` reports kept statistics but
the process can exit without renderer drop. No attribution or speed claim.
Send back on `wave-fl60-source` at `159a246a` for explicit once-only
close reporting, retained-owner and repeated-close CPU tests. Same GPU
crate CPU gates below, 1200 s each. No device, relink or game grant.

**Superseding grant:** `7d76f36d` stopped before launch: Apple-only
header/runtime changes rebuilt 117 objects, image `bd3ede3e`. Preserve
that copy. Lead staged `wave-fl60-source-pinned` `4f5ee1aa` in same
worktree: `fd2a581f` plus only `159a246a` diagnostic. Agent sole CPU
`cargo test --locked -p gpu --lib sources::` (600 s), `cargo build
--release -p cli --locked --target-dir target/source-pinned-host` (1800 s).
Copy untouched `target/packages/fl60` to absent `target/packages/fl60-pinned`,
`target/source-pinned-host/release/psxrs-build.exe relink --outdir
target/packages/fl60-pinned -o FirstLight --machine` (900 s).
Require identical retained `f3bb72d8` full SHA256, runner, generated
header/runtime and cache, verified matched diagnostic host pair. Return
clean worktree to existing `wave-fl60-source-live` `7d76f36d` for harness,
repeat Python gate. One bus 02 grant below with **both** `fl60-source/`
paths replaced by `fl60-pinned/`, label `source-pinned-01` (360 s,
450 s outer), same conditions and cleanup. No other launch.

`159a246a`: lead repeated four source-miss tests and 82 source-filter
passes (1 ignored), reviewed read order and victim observer. Isolated
`wave-fl60-source-live` `06171990` combines it with `b9445139` and
`fd2a581f`; not for direct integration. Retained agent sole CPU gate:
`py -B -m unittest discover -s scripts -p 'test_play_*.py'` 180 s,
`cargo test --locked -p gpu -p cli -p os` 1800 s, then `cargo build
--release -p cli --locked --target-dir target/source-host` 1800 s.
Stage separate verified copy of `target/packages/fl60` at
`target/packages/fl60-source`; `target/source-host/release/psxrs-build.exe
relink --outdir target/packages/fl60-source -o FirstLight --machine`
900 s. Preserve original package and 6327 bins. After tests and pins
one supervised bus 02 lift source diagnostic (450 s outer):

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-source-probe --source target/packages/fl60-source/FirstLight_data `
  --exe target/packages/fl60-source/FirstLight.exe --bus 02 --seconds 360 --label source-01 `
  --env PSXRS_DIAG_PAD_READS=1 --env PSXRS_DIAG_SOURCE_MISS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

Scout gates through Circle, then 9 s timed neon only. No in-hold captures.
Active desktop, no owner game, scoped awake, healthy controllers and bus
agreement, first-missed-status/4 s guard and owned shell/Python/player/
lift/helper PID logging and exit verification as before. Stop on first
fault, mismatch or teardown failure. No retry, 04, timing or speed claim.

Retained Windows implementer in `D:\Projects\psxrs-fl60-save`, now
`wave-fl60-source` from `5ba472ec`. Prior report `b9445139` remains
on `wave-fl60-save-verify`. Lead reproduced 1,440 vs 1,189,929 program
bytes/flip in whole intervals 160.17–164.17 and 164.17–169.17 of scout,
no builds. `Kept::add` scans the map above capacity; frequency and cost
unproven. Own GPU renderer source-miss classification and Kept observer
only, no cache policy change. CPU only: `cargo test --locked -p gpu`,
`cargo fmt -p gpu --check`, `cargo clippy --locked -p gpu --all-targets
-- -D warnings`, `cargo test --locked -p cli --test style`, 1200 s each.
No device, dump, package, relink or game grant.

### W-FL60-SAVE-VERIFY — Windows lift movement scout, Dec 13

**Closed** `58e18bfa`, `20261213-155303-restore-scout-01`. Python
78672, player 49556, lift 74032 and helpers exited cleanly. 21/21 steps,
lead repeated 162 harness tests. Verified 014/016 stationary at water gap
despite maintained input, 018 healing warning. No 04 authorization.
Lead `play.py frames` diagnostic cuts 160.17–169.17 (149 intervals,
16.714 guest FPS) and 191.28–193.45 (17 intervals, 8.516) exclude captures
and precede obstruction. No modules or pipelines built. Mean reads/programs
28.39/23.40 and 38.91/28.46 ms per flip respectively, potentially
overlapping worker totals, not recoverable time. No benchmark credit.
Next: offline attribution of warm reads and program work; no launch grant.

`97d09e56`: timed input clamps at 30 s; 12 s booth walk cannot contain
two 10 s groups. Studio reports no autosave through Evade the Police;
Studio owns later manual New and reload. Windows owns harness gates and
one **unscored** 02 scout. Sole CPU gate `py -B -m unittest discover
-s scripts -p 'test_play_*.py'` (180 s). After passing, from
`D:\Projects\psxrs-fl60-save`, active desktop, no owner game, healthy
cards, unchanged `ffc2bd0d` pair and image, supervised and awake:

```powershell
$env:PYTHONDONTWRITEBYTECODE='1'
$env:PSXRS_FL60_SUPERVISE='1'
py -B scripts/play.py fl60-restore-scout --source target/packages/fl60/FirstLight_data `
  --exe target/packages/fl60/FirstLight.exe --bus 02 --seconds 360 --label restore-scout-01 `
  --env PSXRS_DIAG_PAD_READS=1 `
  --save-snapshot D:\Projects\FL60-local\windows-restore-01\game `
  --snapshot-sha256 d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2
```

450 s outer. Log owned shell, Python, player, lift and helper PIDs and
exits. Visible Continue, pier, move and Circle gates. Intermediate
captures explicitly permitted to locate route obstructions during
36 s untimed Circle+LUp with bounded explicit release. Strict four-second
guard, stop on fault or lost status, cleanup and health checks as before.
No retry, relink, timing qualification or 04 grant.

### Lead handoff — 2026-12-13, 15:13 EST — First Light CUSA00575

**Resume here. Both platforms verified Continue from the same snapshot.**
Windows lift `08473137` bus 02 run `20261213-153724-studio-restore`
opened `/savedata0/dis.dat` at +1.334 s. Cross +44.95, Georgetown +55.47,
walking +155.41, Circle +171.16. Lead checked captures and logs, repeated
154 harness tests and verified both source fingerprints. Player 77984,
lift-image 63500 and harness 84864 exited; grant closed. See wave
`FL60-SAVE-VERIFY.md` for full PID list and hashes. Observed Circle
215.06 s earlier on Windows and 226.618 s earlier on Mac (`f93d58d3`,
034 at 361.639 vs 020 at 135.021); routes and operator dwell differ.
Studio reports a fresh
process with Continue highlighted at +17.68 s. Confirmed Cross at +54.02 s
reached Georgetown 0% pier at +62.25 s. Sony and Sucker Punch repeat; the
opening movie is skipped but flashlight and booth walk remain. Movement at
+124.86 s, Circle at +135.02 s include manual checks, not a speed benchmark.
One Mount2/Umount before title, no direct payload read trace, zero faults,
G40 passed, player exit 0, copied and original saves unchanged. Studio owns
the later checkpoint search beyond Escape Docks on a disposable profile.
Require a fresh launch and movement to credit any later resume point.
Integrated `125500e8` (CI 49156741584, four jobs green); Windows and
Mac restore evidence after that revision remains on the active waves.
SMB snapshot received in `D:\Projects\FL60-local\incoming-d035597d`.
Local `import_studio.py` verified the fingerprint below, copied the four files
to `windows-restore-01\game` with `play_save.restore` and verified again.
Keep both untouched. W-FL60-SAVE-VERIFY agent owns CPU harness adaptation
and one bus 02 Windows lift restore grant from `D:\Projects\psxrs-fl60-save`:
`PSXRS_FL60_SUPERVISE=1`, `py -B scripts/play.py fl60-restore-probe
--source target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 600 --label studio-restore --save-snapshot
D:\Projects\FL60-local\windows-restore-01\game --snapshot-sha256
d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
690 s outer. Existing crossing-corrected `ffc2bd0d` host only for read/load,
not new dialog support. Fresh copy only; no blind menu choices. Log owned
Python, player and descendants by PID; strict four-second guard, active
desktop, no owner game, health and cleanup checks. No retry or relink.
Studio reports the isolated New attempt below succeeded at the Circle
prompt on `ce592417`. Fresh Cross, 69 calls without faults, Mount2,
SaveIcon, SetParam and Umount returned 0. Both exits 0, G40 true,
8677→8828 accepted presents. In `savedata/10000000/CUSA00575/infamousssUser0/`:
`dis.dat` 131072 bytes, `sce_sys/icon0.png` 25898, `sce_sys/param.sfo`
1596. Private Mac root `FLMAC-SAVE-local/new-ce592417-01/snapshot`
under the Studio projects directory, reported hash including marker
`d035597d9535ba88841567397d4a378cfb133fb86a9c3867cd0f39b7820cd5c2`.
Direct run, not a harness seed. Preserve original; verify disposable
copy in a fresh process. See `flmac-save-dialog:docs/waves/FLMAC-LEAD-HANDOFF.md`
for Studio updates (initial `1513c631` predates New). No Windows title proof.

The short-term
goal is a real, reusable checkpoint at the Circle prompt after the first
walk. Success means a new process restores a disposable copy and accepts
movement without replaying the opening. Record skipped sequences, landmark,
input and elapsed time to control. A dialog result, title screen, or save
icon alone is insufficient. No FPS claim from these runs.

| Owner | Last verified state | Next action |
|---|---|---|
| Windows lead | `gameplay-60fps` `3dd183a1`, `macos` `a25993fd` share the restore harness. Isolated `wave-fl60-save-verify` `125500e8` combines `f65a24f0` and `ce592417`, CI 49156741584 passed 4/4. | Review Studio follow-ups. Reconcile Mac ledger, rerun affected gates, then integrate and fast-forward only after green CI. |
| Studio lead | `flmac-save-dialog` `34a7961b` documents live **Back**, code `ce592417`. New succeeded as reported above. | Check latest `docs/14-MACOS-LEDGER.md` for disposable restore and movement evidence. Do not launch a competing run. |
| Windows save agent | Native popup and simulated host complete. No title launched. Warm package in `D:\Projects\psxrs-fl60-save` is **not** the combined build. | Recheck available VRAM and get a new ledger grant before live tests. Retain the worktree and package. |

**Evidence and boundaries.** Read `AGENTS.md`, docs/04 and the wave docs
at their issuing revisions. Use `git show <sha>:docs/waves/<file>.md` for
work not yet on this branch. Fetch the named remote branches first.

* [FL60-SAVE](waves/FL60-SAVE.md): 37 Windows roots had no candidate.
  Mac lead reported zero in 98 roots. A test run takes precedence over
  `PSXRS_SAVE_DIR`. `37b62e25:FLMAC-SAVE` documents the original Open
  refusal at `0x140227e25`. `2d6a1063:FLMAC-SAVE-DIALOG` confirms
  LIST/SAVE, zero slots, New with icon, focus 4, Back allowed.
* `f65a24f0:FL60-SAVE-VERIFY`: Windows class recreation fix, held-edge
  handling, popup and capture evidence. Full-content PrintWindow was
  uniform; client-only matched eight frames. No Vulkan scanout proof.
  `125500e8` Windows native: `cargo test --locked -p os --lib save_dialog`
  13/13; `cargo test --locked -p cli --bin psxrs-build save_choice` 1/1.
  `cargo test --locked -p <crate>` front 69, os 584, cli 346 (focused
  tests included); package fmt and workspace all-target Clippy clean.
* `34a7961b:FLMAC-SAVE-CHOICE`: exact Mac commands, roots and hashes.
  Options → SAVE DATA → Save Game → release Cross → visible 037 New/Back.
  Fresh Circle returned to 038 Options. 9.844 s wait, 8822→8943 real
  accepted presents, 52 calls returned without fault, zero mounts/files,
  G40 and both exits clean. Overlay repaint never renews the watchdog.
* **Creation and load are different paths.** New requires an isolated
  `--test-run` with no `game/savedata` entry. Never pre-create it or
  reuse a profile. Confirm a visible, armed generation and a fresh edge.
  Check actual mount, writes, unmount, clean quit and a nonempty title
  payload beyond `sce_sys`. Keep the original private and unchanged;
  record relative paths, sizes, SHA256 and run verdict, never commit data.
  `--save-seed RUN` requires a successful local lift harness run under
  `build/play`, matching marker, title and `savedata/10000000/CUSA00575`.
  A standalone Mac root or failed harness is not automatically eligible.
  Do not manufacture a success marker. Verify original hashes after
  restore. Existing-slot dialogs remain unsupported; inspect actual
  Continue/load behavior before adding any selection support.
* Windows: old staged `ffc2bd0d` is from `fd2a581f`, **predates dialogs**.
  Build and relink a reviewed compatible candidate on a separate copy;
  verify the crossing-owner correction is present before launch. Original
  `D:\Projects\psxrs-fl60` warm package, A/B hosts, evidence and 6311
  cache bins must survive. Bus 02 last free ~3 GiB vs measured +6177 MiB
  to prompt; do not interrupt unrelated workloads. Check desktop, GPU,
  owned PIDs, scoped sleep prevention and strict four-second supervision.
  The `fl60-save-probe` command below only inspects the menu. It does
  not select New. A separate controlled action and restore grant are needed.
* Performance follow-up: [FL60-AUDIT](waves/FL60-AUDIT.md), lead verdicts
  below, [FL60-LEND](waves/FL60-LEND.md), `fd2a581f:FL60-RETIRE`,
  [Mac audit review](waves/FLMAC-AUDIT-REVIEW.md). Queue/fence corrections
  integrated `b2112135`; no causal link to historical device loss or
  measured speedup. `f69a66a3:FLMAC-RESTART` found 14/14 strip keys,
  70,619 nonindexed commands, reset disabled; no blanket policy change.
  Resume matched walking/neon timings only after endpoint equivalence;
  a post-walk restore cannot replace the original walking benchmark.

### W-FL60-SAVE — post-walk checkpoint, owner request

`wave-fl60-save` at `b2112135`, `D:\Projects\psxrs-fl60-save`.
Find or create an isolated First Light post-walk save, restore a copy
and prove controllable movement. Phase 1: existing evidence read-only,
`scripts/play*` save handling and focused tests plus `docs/waves/FL60-SAVE.md`.
No real profile, dump, package mutation or device permission. Subsequent
bus 02 runs individually granted after preflight and exact command review.

Lead staging: copied retained package to the save worktree's ignored
`target/packages/fl60` (6558 files); no changes to original. Sole heavy
gate for lead: build corrected `fd2a581f` CLI from `psxrs-fl60` via
`cargo build --release -p cli --locked --target-dir ../psxrs-fl60-save/target/save-host`
(1800 s). Relink only the staged copy using that CLI with
`relink --outdir target/packages/fl60 -o FirstLight --machine` (900 s)
after hash checks. No speed comparison or game launch under this gate.

Build/relink passed. Host pair `ffc2bd0d`, manifest `ebe83ad2`, retained
image `f3bb72d8`, runner source `34217976` and 6311 cache bins `b916ba51`.
Conditional single save probe for SAVE agent only, if prior evidence
yields no usable save: Windows lift CUSA00575 bus 02, isolated copy above,
`PSXRS_FL60_SUPERVISE=1`, `py -B scripts/play.py fl60-save-probe
--source target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --label post-walk-save`, 810 s outer.
Use fl60-watch exact route through walk/prompt, pause with Options and
capture menu, resume safely if possible. No unrelated menu selections.
Active desktop, scoped awake, no owner game, verify GPU health, memory
headroom and previous process exit first. Log supervisor/py/Python,
player, lift and helper PIDs on arrival; only owned handles for cleanup.
Stop on first missed status, 4 s inactivity, fault, loss or bad close.
No automatic retry. Verify both GPUs, driver events, exit and save files.

Preflight closed without launch: 02 free ~3 GiB vs ~6177 MiB additional
used on the prior route. No owned game processes. Agent and lead each
passed 147 harness tests on `1a0adcc9`; no savedata in 37 Windows roots.
Studio's isolated E4b `0f2686ab` reached Options → SAVE DATA → Save Game
at the Circle prompt. Initialize succeeded; Open `4tPhsP6FpDI` refused
at `startup_dialogs.rs:175–180` before mount. Shared refusal independently
confirmed in source, not reproduced live on Windows. Studio owns dialog
implementation; Windows retains harness. Defer Windows launch until
dialog support, memory headroom and a new grant. No usable seed yet.

Accepted harness phase `1a0adcc9` after CI 49149036411 passed 4/4.
`--save-seed RUN` copies a validated successful local lift run's title
tree into a fresh marked test root. Verified with fixtures only. Keep
the staged warm package for the separate post-dialog verification wave.

W-FL60-SAVE-VERIFY: `D:\Projects\psxrs-fl60-save` now on
`wave-fl60-save-verify` from `a25993fd`. Windows lead repeated 7/7
save-dialog probe tests and full OS suite (exit 0) on isolated `f05ebdba`.
Studio owns shared FrontHost contract, CLI and OS. Windows agent plans
Windows-only visible choice, capture and input paths in FL60-SAVE-VERIFY.md
pending observed game request and shared API. No launch or device grant.

Confirmed `2d6a1063` LIST/SAVE, zero slots, New present, Back default.
Isolated `e30c5cac` includes the exact Studio API. Windows owns Win32
choice surface, input, capture and focused tests under `crates/front`
only, excluding shared host contract and Mac sources. Sole CPU gate:
`cargo test --locked -p front`, package fmt, all-target front Clippy and
CLI style (600 s each). No window, GPU, game, relink or dump grant.

Lead return `479b5166`: `Popup::create` registers the class unconditionally
and treats an existing class as failure; successive consumers in one
process can lose the chooser. Verify matching class identity and repeat
creation. One Windows-only opt-in fixture grant on display 02, no Vulkan:
`$env:PSXRS_CHOICE_WINDOW_TEST='1'; cargo test --locked -p front --lib
choice_popup_window -- --test-threads=1 --nocapture` (120 s outer).
Only owned cargo/rustc/test descendants, log PIDs. Use inactive owned
test windows only, PID-checked popup capture, no injected desktop input.
Check active desktop, controller health and no owner game first, verify
cleanup, clear opt-in. No actual game or title package grant.

`ee29749a`: first run 75160/79472/75692 exited (101), class recreation
and visibility passed but popup PrintWindow was uniform. One renewed
fixture grant with above exact command, 120 s, display 02 and same PID
and cleanup rules. Client-only capture with callback diagnostics must
still be nonuniform and byte-equal in BGR; no automatic retry.

Renewal passed `f65a24f0`: 76000/77468/73912 exited, eight 440x192
client-only captures matched BGR in two visible cycles on RDP. Lead
repeated 69 front and 2 style tests, per-package fmt and workspace
Clippy. Await shared RunHost, pad and OS lifecycle before game validation.
No title save, Vulkan or restoration proof from this fixture.

### W-FL60-AUDIT — fresh Windows review, 2026-12-13

Owner requests an evidence-based review before further fixes. Base `aa71eb45`
on `gameplay-60fps`, `D:\Projects\psxrs-fl60-audit`, `wave-fl60-audit`.
Audit only: `docs/waves/FL60-AUDIT.md`. Include the separate Windows
`fd2a581f` and Mac `7d258992` checkpoints, prior handoffs and outstanding CI.
No builds, GPU, game, dump or package grants. Lead must check each hypothesis
and issue coverage against code and evidence before dispatching fixes.

Lead pre-review: `65329fe1` CI 49103314984 failed on Mac at
`lent_memory_staged.rs:125` with the injected "no looks" error. The only
change through `aa71eb45` was this ledger, and CI 49105174709 passed 4/4.
Both remote development branches advanced to that green base; confirmed
merged recorder-map and stage-reads refs retired. Check the worker publishing
failure between `push_frame` and `wait_ahead` before blaming stage descriptors.
Treat the green rerun as evidence of variability, not a correction.

**Lead return 1, `8eb04b5c`** (20 tracks, 82 hypotheses). Recheck remote
state, separate I's sibling hazards from causes of line 125, verify observer
coverage for transfers, runnable filters and a workload acceptance method.
Add Studio's two shared findings below. No implementation grant yet.

Lead review by rank in `FL60-AUDIT.md` (source and evidence aliases there).
These are mechanism verdicts, not runtime attribution. Independently ran
`play_fl60_legs.measure` over 225753, 003443, 005157, 060019, 060813 and
recomputed the two loss hashes from raw logs. No new title runs.

| Track / source | Lead checks in rank order; outstanding discriminator |
|---|---|
| D, losses | Both 38-row sequences hash to `dfe0f17b…4322` after removing pipeline handles. 1 possible via X; 2 missing producer history; 3 range reach does not prove index safety; 4 no proven premature generation reuse; 5 IP/event evidence cannot isolate a driver. Need full 68+4 history and both draw groups. |
| X, code | 1 insert and 2 clear release owners on base; `install` on RETIRE retains both. 3 copies before imports can invalidate planning, reversed on RETIRE. 4 `used`/`sent` cannot alone certify final drop. `wave_stream_owners::drain` waits before clearing; require real exposure and failed-wait coverage. |
| H, supervision | 1 pre-shot status gap possible; 2 contention historical only; 3 slow condition warnings also in success; 4 long intro can consume most of 4 s; 5 suspension specific to that run. `capture_poll` must not renew deadline itself. |
| Q, shutdown | 1 translated stop and 2 both particle loops have cancellation paths; 3 `close_ready` checks detach and worker; 4 loss followed by pipe failure cannot establish an ordinary shutdown cycle. Force stop inside each wait. |
| V, captures | 1 previous generation defect real but no draw link; 2 skipped checks are not equality evidence; 3 `request_reads` exposes target and kept paths, newer changes postdate wedge; 4 unmatched shot leaves effect plausible. Need same-frame byte and window comparison. |
| Wk, walking | 1 look costs overlap; 2 `descriptor` still rereads, slow-frame correlation only; 3 confirmed 506/749.8 ms dispatch/label drains in adjacent group; 4 `Recorder::queue` allows backlog. Measure queue age before choosing worker. |
| N, neon | 1 `wave_run` records unbounded reads, not proof of dominant key; 2 higher dispatch density supported; 3 361108/91 vs 651673/182 draws cannot alone explain period ratio; 4 measured 7.76 vs 2.09 submits/flip, not queue submissions. Trace producer-to-wait. |
| T, tails | 1 all five neon maxima 236–276 ms; 2 later upload cannot directly precede peak by CSV order; 3 guest delay plausible, no scheduler join; 4 aggregate waits insufficient. Align event sequence and completion timestamps. |
| Lk, watch | 1 base hot/count mutexes real, speed synthetic; 2 sampling can bias contention; 3 `answered` requires compatible stamps; 4 cumulative faults do not date churn. Need contemporaneous exposed service. |
| C, release | 1 checked publication needs completion; 2 `reads_any` conservative by construction; 3 another release does not remove initial wait; 4 failed proof must remain sticky. `operation` orders drains before publication. No evidence for async overlap. |
| G, queue | 1 waited timestamps and submitted counts have different boundaries; 2 recorder backlog and 3 starvation both possible; 4 submit/wait totals overlap. No Windows occupancy claim without joined spans. |
| Pp, pipelines | 1 synchronous create explains cold cost only; 2 variants require complete kinds; 3 `take` consumes a preloaded object; 4 persistent growth argues against wholesale loss. Track exact key through preload and use. |
| S, loading | 1 imports possible without creates; 2 historical uploads need current timing; 3 earlier burst not evidence of current kernel; 4 coincidence with capture cannot establish starvation. Align by shot. |
| A, comparison | 1 aim and 2 tutorial mismatch invalidate controls; 3 different devices and 4 censored B1 prevent speed inference. Confirmed nine-second cuts and no rolling 60 s. 060813 shown 20.000/9.014; 060019 17.917/7.887. |
| K, depth | 1 `frames_ahead::wait` depends on ready slots; 2 9632/9754 ms service supports saturation risk; 3 particle joins may serialize; 4 input timing confound remains. Require actual N−2 occupancy and matched play. |
| I, CI | 1 `serve` can record before `wait_until` checks `answer`; 2 next drain is not exclusive, `queued` increments before wait; 3 second stage cannot produce this injected first error; 4 unwind is a separate safety question. Three refusing unwrap sites need deterministic tests. |
| J, integration | 1 history changes alter timing; 2 six keys do not match loss tail; 3 descriptor fast path preserves live reads but Windows timing unknown; 4 portability/scratch unmerged. No retroactive attribution to later commits. |
| M, fixture | 1 Vec address incompatible with Windows section HANDLE; 2 placement and 3 serial reuse only testable with real section, object comparison guards reuse; 4 refusal precedes GDS copy. No title inference. |
| F, shader | 1 equality at 64/128 misses 80; 2 positive alignment still selects sticky via `!near`; 3 rounding needs independent aligned inputs; 4 f32 flush cannot explain f64 FMA. No active software key established. |
| O, movie | 1 silent sink cannot prove audio sync; 2 late decode may be buffered; 3 bounded tag retention and 4 flush/reset differ in `videodec_windows`. Require real sink and reordered timestamp tests. |
| Stop, Studio/code | `command_thread.rs:72–82,166–178` vs `queue.rs:58–63`: stop can clear active frame count before decrement; empty queue permits idle selection after stop. Separate already-selected callbacks. |
| Proxy, Studio/code | `completion.rs:114–137` resolves proxy before `fence_state.rs:97ff` tests failure, completed and serial. Old ticket can wait for current proxy naming. Preserve failure precedence. |

Studio reserved for shared stop and proxy work after review; Windows for
lender tests and cross-host CPU validation. Neither finding yet explains
device loss. Windows `cargo fmt --all --check` hit OS error 206; use the
workspace package-by-package equivalent. All 13 packages passed separately;
`cargo clippy --workspace --locked --all-targets -- -D warnings` passed.
Studio confirmed ownership and will provide isolated CPU test commits.

**Accepted return `0b4de924`**, 22 tracks / 90 hypotheses, docs only.
X: six import observation sites (lane, queued word/copy and GDS); scratch
copies are not covered by that counter. A: longer continuous holds needed
for two full groups, per-flip counts supplemental. I: three legitimate
early-refusal schedules and a separate timing-sensitive overlap check.
U1–4: active count can be erased, losing error delivery in checked builds;
`host_calls` idle can land events after stop, and already-selected work can
delay join. Distinguish the two schedules before changing idle policy.
Z1–4: proxy lookup precedes serial validation; `deferred::through` can hold
entries while waiting; polls need state too. Assignment does not require
state and `due` expedites waiting, so no permanent cycle established.
`driver_settings::joins_submissions` restricts this to MoltenVK in normal
use. Studio owns U/Z after review. No title or device-loss attribution.

### W-FL60-LEND — Windows CI refusal and overlap tests

After the audit merge, branch `wave-fl60-lend` in `D:\Projects\psxrs-fl60-lend`
from this committed brief. Only `platform/tests/lent_memory{,_staged}.rs`
under GPU services and `docs/waves/FL60-LEND.md`. Sole CPU gate:
`cargo test --locked -p gpu --lib -- lent_memory command_thread` and
`cargo test --locked -p gpu --lib -- lent_memory command_thread --test-threads=1`,
600 s each, plus focused repetitions and formatting. No game, GPU, dump,
package or production edits. Require both schedules and sticky first error;
stop and return if a production seam is needed.

Accepted `e2822f55`: test-only change. Lead reran 17/17 parallel and
17/17 serial, full `cargo test --locked -p gpu` exited 0 (library 836
passed, 3 ignored), 13 package fmt checks and workspace all-target
Clippy with warnings denied passed. Three refusing handoffs now check
exact cause if early and at repeated drains. Channel rendezvous verifies
overlap. The separate 100 ms negative probe cannot alone prove entry
into drain; read counters and completed joins check the resulting order.
No local reproduction of the original Mac scheduling window. Cross-host
CI passed 4/4 at `007e2dbd` (49141426734); no production changes or
gameplay measurements.

### Studio audit and Windows verification

Integrated the reviewed Mac audit `fce1c039` (20 sets, 85 entries;
49140940080 passed 4/4). On Windows, isolated `b40b3e52` passed
`cargo test --locked -p gpu --lib command_thread -- --test-threads=1`
both debug and `--release` (14/14 each, five stop cases), 8022 GPU
crate tests, package fmt and workspace Clippy. Queue CI 49142121326
passed 4/4. Merged with both independent Mac ledger entries retained.
Isolated `7e70bc95` passed the same CPU gates with filter `fence`
(24/24 debug and release, eight outer fence controls, 8354 crate tests).
Fence CI 49143237784 passed 4/4. Lazy proxy selection changes the
measured wait boundary. Queue plus lender tests passed 21/21 at `aa9ffd3e`.
No device or title opt-ins.

### W-FL60-RETIRE — Windows lift, base `02515a0d`

WATCH merged. Reuse `D:\Projects\psxrs-fl60` on `wave-fl60-retire` with
retained package. Exclusive CPU build/test slot, one diagnostic on bus 02,
810 s outer. Same WATCH @base, supervision, PID checks and recovery. Record
only own shell, py, Python, player, image and helper tree; verify all exited.
No other GPU allocation. Measure cause and wait scope, no speed comparison.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-causes`

`0707d275` 231644-retire-causes: 58/58, exits 0. Lead verified movement,
host dd1dfc66 / image f3bb72d8, 9037 paired F6, zero unpaired. Checkpoint
accepted: 7536 GPU crate tests, fmt, Clippy and all four CI jobs passed.
Neon ReleaseMem 111 calls, 1683.993 ms wait / 73 flips. Walking wait 0.653 ms/flip.
No speed claim. Follow-up same wave: after lead checks, one bus 02 classification
run, same 810 s bounds, owned PID rules and retained package. No policy change.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-release`

`17b22b6d` 234040-retire-release closed, 58/58, player/harness 0. 100/100
neon release retirements select 1 interrupt 3; 24.075 ms/flip wait. Every
predicted next blocker another release within 1 ms. Lead reviewed movement.
W-FL60-RETIRE exclusive CPU slot: opt-in ordered release prototype. One bus 02
device fixture after CPU checks; owned cargo/test tree only, 600 s outer:

`PSXRS_VULKAN=1 PSXRS_GPU_BUS=02 PSXRS_QUEUE_RELEASE=1 cargo test --locked -p gpu --lib ordered_release_device -- --nocapture --test-threads=1`

Only after verified readback, ordering and poll completion, clear fixture flags,
build/relink and run one strict bus 02 lift diagnostic, 810 s outer, same WATCH
@base, PID and health rules:

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --env PSXRS_QUEUE_RELEASE=1 --label retire-queued`

`f5d342ea`: both queued-release grants above cancelled unused. Readable imports
can reject guest writes. CPU watch forwarding medians 319→53 / 433→58 ns
for 12/20 allowed looks, not frame results. W-FL60-RETIRE exclusive CPU slot:
default-deny GuestAccess and Windows lift authorization/lifetime proof. Mac
confirmed no overlap. No GPU or game launches under this grant.

`e9fb6b84` CPU polling and revoke tests passed. W-FL60-RETIRE follow-up:
after lead gate, exclusive CPU slot, then one bus 02 lift diagnostic for
exact control words and nonmutating permission coverage. Ordinary publication,
no checked or queued release flag. Same WATCH @base, strict supervision, PID
and health rules, 810 s outer.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-coverage`

Lead accepted through `f5d342ea` (4/4 CI). Diagnostic `234040` lift host
ff0610f6 / image f3bb72d8, F6 7510 paired, zero unpaired; shown 16.62 walking
and 7.61 neon FPS before forwarding changes. Independent checks at `e9fb6b84`:
8469 GPU/OS/CLI tests, package formatting and workspace Clippy passed. Hold
checked publication for review of failure propagation during oldest-run reuse.

`8f599853` 003443-retire-coverage closed, 58/58, exit 0, host 910206f1 /
image f3bb72d8, F6 8876 paired, zero unpaired. Lead verified booth, prompt,
canoe rack and ESCAPE DOCKS. Neon 91/91 permission eligible, 22.86 ms/flip,
no demonstrated overlap. Keep checked releases off. Read looks 18.15/24.03
ms per walking/neon flip. Follow-up W-FL60-RETIRE after lead checks: exclusive
CPU and one bus 02 lift diagnostic, WATCH @base supervision, owned PID tree,
health and exit checks as above, 810 s outer. No comparison arms.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --env PSXRS_DIAG_LOOKS=1 --label retire-looks`

Lead reviewed `a1b44b4f` fault retention and publication recheck. At `8f599853`
8472 GPU/OS/CLI tests passed, plus per-package formatting and workspace Clippy.
CPU slot handed back for read-look attribution. Checked release remains opt-in.

`494c29e5`: 005157-retire-looks, host d5293fbf image f3bb72d8, 58/58 exit 0,
8901 paired F6, zero unpaired. Lead verified movement. Batch 10.63 / 14.98
ms/flip, clean synthetic push 27–30% faster. After lead CPU gate, grant
W-FL60-RETIRE exclusive retained lift relinks, diagnostics off. One B bus 02
qualification; only if clean, sequential bus 04 A/B/A/B. A d5293fbf B 1312f833.
Each 810 s outer, same WATCH supervision, owned shell/py/Python/player/image/
helper PID tree, verify exits and health before next. Stop on fault, mismatch
or lost device; preserve evidence, verify recovery. Record concurrent load.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label looks-qual-b`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label looks-a1`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label looks-b1`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label looks-a2`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label looks-b2`

`4ecb363b`: 010916-looks-qual-b interrupted before movement, Kernel-Power 42
System Idle. No 04 launches. Previous grants closed, processes gone, controller
codes 0. Independent 494c29e5 gate 8505 tests, fmt, Clippy and 4/4 CI passed.
Fresh W-FL60-RETIRE grant: repeat the five commands above in order with
`-retry1` appended to each label, same conditional gates, retained hashes,
owned trees and 810 s bound per arm. Use a temporary Windows system-required
request scoped to each supervising process during relink/play through cleanup,
verify acquisition and release in finally. No display or power plan changes.
Stop on interruption, failed qualification, fault or mismatch. Check active
session and capture viability after resume before using either GPU.

`71384fd5` disconnected preflight then `51f3312d` retry1 after reconnect:
055256 B 02 interrupted at intro, 1/58. Guest interval 3754 ms, last status
488, final metrics 520 presents. Guard stopped at 4 s, harness 1/player 0,
363 paired F6, zero unpaired, no driver reset. Retry1 closed, no 04 runs.
W-FL60-RETIRE: Windows supervisor and regression tests only, no GPU. Preserve
four-second deadline including capture, use fresh accepted-present status.

`60a03ee5`: lead reviewed pre-shot status budget and independently passed
156 play tests. W-FL60-RETIRE retry2: fresh five grants above, append `-retry2`
to original labels instead of `-retry1`. Same B 02 qualification then conditional
04 A1/B1/A2/B2, each 810 s outer, scoped system-required request and all retry1
session, workload, PID, fault and health limits. Keep four-second watchdog.

`3bf37811` retry2 closed. Lead reviewed both movements: B 02 060019 shown
17.917/7.887, A1 04 060813 20.000/9.014, both 58/58. Different buses, no
paired result. B1 04 intro Vulkan -4; 38 normalized bindings match earlier
WATCH A1. All processes exited, both GPUs recovered; A2/B2 cancelled. Keep
evidence and pinned packages. W-FL60-RETIRE CPU-only device-loss audit; no
GPU or player grant. Compare faults against integrated source before edits.

`1ed97502`: replacement/turnover could free a crossing import before
retirement; two CPU regressions red then green. No proof of eviction during
either loss. W-FL60-RETIRE after lead checks: exclusive CPU, then one
supervised bus 02 lift intro, 60 s + 90 s cleanup (150 s outer), same retry2
session, power, PID, owner-load, watchdog, health and recovery rules. Normal
batching, retain pinned A/B and cache evidence. Stop on first fault. No 04.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 60 --env PSXRS_DIAG_CROSSINGS=1 --label crossing-intro`

**Night close, 2026-12-13.** Windows stood down at `fd2a581f`. Crossing
intro grant cancelled unused; no relink, player, GPU test or power request.
All slots released. Lead passed 7588 GPU tests at `1ed97502`; agent passed
65 focused CPU and two style tests with the new diagnostic. Transfer-only
commands remain in flight and failed waits retain ownership. No runtime
eviction evidence yet. Preserve both fault sequences, pinned A/B hosts,
lift package and warm caches. Next: review the diagnostic, then renew one
bounded bus 02 intro before considering any speed trials. If the ranges
cross but no entries turn over, inspect the full 68+4 dispatch sequence.

### W-FL60-WATCH — Windows lift, base `28c98ed4`

`D:\Projects\psxrs-fl60`, `wave-fl60-watch`, retained local First Light package.
`daf50f3d` lead CLI checks 341 passed, fmt/Clippy clean. Synthetic 12/20-look clean
push −21/20%, OS singleton 477→499 ns. Not a gameplay result. Verify flat spans vs
baseline on identical merged code and calibrated route. Exclusive CPU build/test
slot, host A `bb703aac` vs B `daf50f3d`, one heavy build at a time, no heavy build
beside gameplay. Keep binaries separate; relink before each arm per FLWIN-BASE E0.
Same supervised `@base`, `PYTHONDONTWRITEBYTECODE=1`, `PSXRS_FL60_SUPERVISE=1`,
no discovery or frames-ahead override. One grant per line, 810 s outer each.
Only owned py/Python/player/lift descendants; verify bus and PID trees at launch,
record and check exit. Recovery per AGENTS. No timing claims on mismatched routes.

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label watch-check-a`

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label watch-check-b`

Closed at `6f3e103b`: both 55/55, first A player/image 70064/70020 and B
73368/48876 exited. Lead verified delayed B tutorial exit at 026; no speed result.
Neon 10 s buckets (A/B, 82/78 flips): wave batch waits 1812/1774 ms,
WaveSettles 1858.3/1812.4 ms. Different scopes: all batch waits vs exclusive
timers; do not subtract for status cost. Measure oldest-only, fallback and
direct full paths separately, including status and notifications. Mac confirmed
no overlap on wave_stream_retire or wave_retire_causes.
Full trees in FL60-WATCH. Original 04 grants superseded. Revised `fl60-watch`
adds RUp 0.12 and 5+8 s dwell after 023. Same bounds, pinned hosts, PID rules
and supervision above. One run each:

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label watch-lift-a`

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label watch-lift-b`

Only after both revised checks show movement prompt before walking, matched
camera and booth progression, clean shutdown and GPU health, freeze revised route:

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label watch-a1`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label watch-b1`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label watch-a2`

`py scripts/play.py fl60-watch @base --bus 04 --seconds 720 --label watch-b2`

`41978db4`: lead reviewed 02 lift A/B, both 58/58 with movement prompt and rack.
Shown walk 17.89/18.03, neon 7.78/7.64 FPS, correctness only. 04 A1 on baseline
lost device at startup +28.2 s, 153/4101; 16656/71000/59736/67084/43856/65104
gone, both 5090s code 0. Preserve evidence. Cancel remaining 04 grants.

W-FL60-WATCH isolation: pinned A, same `@base`, PID and supervision rules above,
bus 02 once, 150 s outer, no speed inference. Record whether boundary was exercised.

`py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --env PSXRS_DIAG_DRAW_SETTLE=1 --label watch-boundary`

`dea7bc20`: 62528/33328/72756/74008/59008/72016 exited. 4790 settlements,
player 0, harness 1 cutoff. No proof of cure. B 032 white wedge confirmed
in endpoint sheet; cause unknown. Next: exclusive CPU-only slot for Windows
agent on shared lane kept-copy generation regression and conditional correction.
Mac confirmed no overlap. No active GPU grants.

`a9ee7f0f`: CPU stale kept-copy regression reproduced and fixed by guarding
placement through recording. Device loss and wedge causality unknown.
W-FL60-WATCH exclusive build slot, bus 02 readback, 600 s outer, owned
cargo/test descendants only. Confirm actual device and readback before play.

`PSXRS_VULKAN=1 PSXRS_GPU_BUS=02 cargo test --locked -p gpu --lib kept_interior_store -- --nocapture --test-threads=1`

After success, unset fixture flags. One release rebuild and relink, then one
strict default lift correctness run (810 s outer, @base and PID checks above):

`py scripts/play.py fl60-watch @base --bus 02 --seconds 720 --label watch-generation`

**Report `e21b5925`**. Device test 34988 returned `[7,7,99]` and preserved
60/60 sentinels both with and without retirement. CPU test covers the race.
Lift `225753-watch-generation`, 73320/48796/28812/58644/71344/64496 exited;
host `4A93FE7A`, image `F3BB72D8` (full hashes and PID trees in FL60-WATCH).
Lead reviewed prompt, booth, Circle, canoe rack and ESCAPE DOCKS, 58/58 steps,
quit 0, 8761 paired/0 unpaired F6. No wedge seen in endpoint samples. Shown
17.32 walking / 7.89 neon FPS, guest p95 64.63/202.12 ms. No confirmed FPS gain
or device-loss fix. Grants closed. Next priority: attribute command and wave
wait costs in sustained movement, keeping diagnostics outside speed comparisons.

### W-FL60 — 2026-12-12, Windows lift

Plan briefed from `e4f942da8` in `D:\Projects\psxrs-fl60`, branch `wave-fl60`.
Plan `9c8ce65a` reviewed: 55,643.3 ms / 2,515 flips = 22.12 ms command service;
fix PrintWindow path type and select the owned main HWND. Same agent assigned execution.
Exclusive CUSA00575 read-only source per E0, one heavy build/test at a time (E0 limits).
GPU grants below reference exact commands in `wave-fl60:docs/waves/FLWIN-BASE.md`
at `9c8ce65a`; `@base` expands to `--source target/packages/fl60/FirstLight_data
--exe target/packages/fl60/FirstLight.exe` (absolute paths under the wave also allowed).
Each line is one supervised grant, sequential, no loops. Player deadline plus 90 s outer.

- 02: E1 `fl60-check` and `fl60-hostsync` (430 s each), `fl60-walk` (750 s).
- 02: E2 `fl60-control`, `fl60-cal`, `fl60-two-check`, `fl60-path` (750 s each).
  One second calibration `fl60-cal` for reproducibility. E4 `fl60-watch` (430 s).
- 04: E4 `fl60-a1`, `fl60-b1`, `fl60-a2`, `fl60-b2` (750 s each), only after E2
  route and correctness checks. No other speed arms until further allocation.
- 02: E4 device_batch_scenes A then B, lane and order/label commands, 900 s each.

Owned PIDs only: each command's py/Python/player/lift or cargo/test descendants.
Record each PID tree at launch in the wave log for ledger reconciliation. Check bus,
conflicts and exit before each handoff. Stop on hang, device loss/reset, freeze or fatal
failure; no automatic retry. Inherited reported F6/quit faults require investigation,
not a pass. Additional grants by lead at the next checkpoint.

**E1 safety review, `0a3a142a`:** `fl60-check` 70084→48424→71352→67744→71284,
conhost 69416, all gone. Grant closed. Missed status at 223.11 s, recovered; later quit
at 269.10 s, presentation detached, player exit 0, harness 1 (130/175). Two long gaps,
Clippy concurrent; no identified device loss. No timing inference. CPU tests 8,985 passed.
No concurrent heavy commands during further game runs. Require tested fail-fast supervision
before the next grant: stop on first missed status, failed progress or earlier safety trigger.
After those checks the next grant is **02 `fl60-hostsync` only**, E1 command above, 430 s.
If safe and all PIDs exited, 02 corrected default E1 `fl60-check` with label
`fl60-fixed` (430 s) then existing 02 walk/control/calibration grants. No automatic rerun.
Hold speed trials until route review. Record findings and PID trees per invocation.
If opt-in, set `PSXRS_FL60_SUPERVISE=1` for the harness on these runs.

**Safety stop 18:36, `451a076b` — all Windows GPU grants suspended.** Supervised
`fl60-hostsync` on 02, 63164→71436→68504→22704→70740 and 65320 all gone.
Player/harness 1/1. At 27.36 s runtime stopped, quit acknowledged 27.39 s. NVIDIA
153 and Display 4101 recovery. Fence device loss: 13909 finished, 13910 unfinished
(13 bindings), 13911 not queued. Matches FLWIN-REF; cause unknown. No retries.
Same agent assigned CPU-only investigation, instrumentation and mock fixtures.

**Correction at `7b46e457`:** the old recorder conflated fence readiness with successful
completion. 13904–13909 cannot be exonerated; 13910 has 13 recorded bindings, not a proven
draw count; 13911 acceptance unknown. No demonstrated TDR fix. W-FL60 CPU only continues
with serial-specific completion and producer ranges, 600 s per focused test. No GPU grants.

**Windows resumption, owner revision 2026-12-12.** Supersedes the suspension above.
Both 5090s respond to NVIDIA queries, Windows device codes 0, prior game PIDs gone.
W-FL60 owns the release build and lift relink per E0 after focused CPU checks.
Bus 02, sequential, `PYTHONDONTWRITEBYTECODE=1`, `PSXRS_FL60_SUPERVISE=1`, `@base` as above:

1. `py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --label fl60-loss-check`
   (150 s outer; an incomplete scenario at the intentional cutoff is diagnostic only).
2. After clean startup and exit, `py scripts/play.py fl60-center @base --bus 02 --seconds 720 --label fl60-center`
   (810 s outer; adapt `5dca7741` flmac-center to Windows, verify actual walking).
3. `py scripts/play.py fl60-center @base --bus 02 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-center-two`
   (810 s outer; after verified route, check picture and movement).

Own only launched py/Python/player/lift descendants. Record each PID tree, bus and exit.
No heavy build beside gameplay. Close failed runs, retain diagnostics and verify recovery
before continuing. A recurring loss goes to evidence review before a changed experiment.

**19:14 fl60-loss-check** (`6fa845a3`): loss 25.2 s, both exits 1, events 11788/11789.
65616→68868→69544→62568→59328 and 68960 gone. Both cards responsive, Windows codes 0.
7789 accepted, failed wait, 7790/7791 accepted; no culprit proven. One changed diagnostic
on 02, same ownership, `@base`, supervisor and bytecode settings as above, 150 s outer:
`py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --env PSXRS_DIAG_LANE_TIMES=1 --label fl60-lane-isolate`
Check actual dispatch coverage and wait order. A clean serialized run alone does not
qualify default gameplay. Retain evidence, verify exit and recovery before next decision.

**19:17 lane-isolate** `d3dee175`: 51188→63928→68676→69628→69212 and 70724 gone;
60 s cutoff player 0, harness 1 incomplete. 4,244 d7fe6238 and 80,569 929b8015
dispatches settled. No reset, no evidence of a production fix. Next W-FL60 grants,
one per line, bus 02, same `@base`, supervision, ownership and recovery checks:

1. `py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --env PSXRS_DIAG_FLIGHT=1 --env PSXRS_DIAG_DRAW_SETTLE=1 --label fl60-boundary`
   (150 s outer; only after tested default-off transition probe).
2. After successful boundary and healthy exit, `py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --label fl60-default`
   (150 s outer, uninstrumented startup check, not stability proof).
3. If default succeeds proceed to the already granted `fl60-center` and conditional
   `fl60-center-two`. If default fails but the boundary succeeded, after recovery checks
   allow one isolated route instead:
   `py scripts/play.py fl60-center @base --bus 02 --seconds 720 --env PSXRS_DIAG_DRAW_SETTLE=1 --label fl60-center-isolated`
   (810 s outer, movement only, no performance acceptance). End the series on a failure
of the isolated path. No identical retries.

**19:28–19:38 W-FL60 `eff02274`**: boundary 25704/58340/51996/71288/50452/61548
clean player exit; default 58652/70444/30400/49376/43408/68444 deadline exit 1;
isolated 61788/60056/55656/40168/59552/70776 completed 62/62, then fatal timeout
after successful surface detach. All gone. No driver recovery. Lead reviewed travel.jpg:
translation past officer and booth. Not a speed result. Investigate guest runtime polling.

**Next grants W-FL60**, same `@base`, release build/relink, bytecode off, supervisor on,
verified PID ownership, availability, exit, load and recovery rules. After CPU shutdown
tests and integration of `c8382594`, one per line, sequential. 150 s outer for startup;
810 s outer per other run. First two are required; speed only after correct route.

`py scripts/play.py firstlight-play @base --bus 02 --seconds 60 --label fl60-quit-check`

`py scripts/play.py fl60-center @base --bus 02 --seconds 720 --label fl60-walk-default`

`py scripts/play.py fl60-speed @base --bus 02 --seconds 720 --label fl60-speed-check`

`py scripts/play.py fl60-speed @base --bus 02 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-speed-two`

One speed series with matching walking and neon legs, same warmed host and route:

`py scripts/play.py fl60-speed @base --bus 04 --seconds 720 --label fl60-speed-a1`

`py scripts/play.py fl60-speed @base --bus 04 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-speed-b1`

`py scripts/play.py fl60-speed @base --bus 04 --seconds 720 --label fl60-speed-a2`

`py scripts/play.py fl60-speed @base --bus 04 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-speed-b2`

If a run fails, preserve evidence and diagnose before changing the experiment.

**19:58–20:15 `a70f1f6a`:** startup 56160/72224/71836/50356/71716/68784 clean
close 79 ms; default 71584/64708/9600/72588/69996/66740, 62/62 both exits 0,
161 ms close. Lead reviewed `travel.jpg`: left-stick prompt to Circle past booth.
Speed check 69484/62288/71336/66892/56756/10284: 60/76, player 0 harness 1,
12 first-neon pipeline creations 4,223.3 ms, 79→91 persisted. All gone, no reset.
One changed-cache grant, same package, `@base`, supervisor, ownership and guard, 810 s:

`py scripts/play.py fl60-speed @base --bus 02 --seconds 720 --label fl60-speed-warm`

Verify persisted records loaded and progression. If clean continue existing two-frame
correctness and four bus 04 arms above. If cold misses later in the route alone exhaust
the guard again, verify new persisted records and healthy close before one final
changed-cache 02 qualification, same command with label `fl60-speed-warm2` (810 s).

**20:18/20:26 `a6245612`**: warm 44528/72408/71168/56820/70700/70900 and
warm2 44208/72388/72512/67452/70648/71400 all gone. Both 60/76, player 0/harness 1,
no reset. 91→107→122 persisted. 13 new pipeline builds consumed 3,815.9 ms of a
4,052.066 ms frame. Keep both failures and every stall in results.

Next W-FL60 bus 02 cache discovery only, same package, supervisor, ownership and 810 s
outer. `PSXRS_FL60_CACHE_DISCOVERY=1` permits **only** fresh, verified, consecutive
wave pipeline completion records to demonstrate work while presents pause. Keep
the 4 s no-work watchdog, independent 30 s no-present cap and all other stops.
This is not qualification. Never enable discovery for timed or correctness runs.

`py scripts/play.py fl60-speed @base --bus 02 --seconds 720 --label fl60-discover`

Then one strict 122+ key run, same ownership/810 s, discovery OFF:
`py scripts/play.py fl60-speed @base --bus 02 --seconds 720 --label fl60-speed-warm3`

After strict qualification continue two-frame check and bus 04 quartet as above.

**21:10 `7b9d72e1`**: discovery 70828/54048/45964/69744/69484/69860 and strict
warm3 70532/65480/62192/69396/61508/61996 both completed 76 steps. Warm3 confirmed
walking, neon to canoe rack and ESCAPE DOCKS. Two 69324/66064/60692/68368/61592/72956
diverged after rack, stopped on compilation burst and timed out during particle wait.
All gone. CPU cancellation fix to verify. Supersede long-route series with matched prefix
`fl60-booth` through 034 (walking primary, first neon secondary; no mid-hold shots).
Same W-FL60 package, ownership, supervisor and bytecode rules, discovery off; release
build/relink first, then one grant per line, 810 s outer each, no heavy concurrency:

`py scripts/play.py fl60-booth @base --bus 02 --seconds 720 --label fl60-booth-default`

`py scripts/play.py fl60-booth @base --bus 02 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-booth-two`

After clean checks, same warmed package:

`py scripts/play.py fl60-booth @base --bus 04 --seconds 720 --label fl60-booth-a1`

`py scripts/play.py fl60-booth @base --bus 04 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-booth-b1`

`py scripts/play.py fl60-booth @base --bus 04 --seconds 720 --label fl60-booth-a2`

`py scripts/play.py fl60-booth @base --bus 04 --seconds 720 --env PSXRS_FRAMES_AHEAD=1 --label fl60-booth-b2`

**Integration checkpoint, Windows lift `81c63e24` and macOS `59a73c12`.** All four
completed runs used 322 cached pipelines, 63/63 steps, exits 0/0, no leaked resources
or unpaired F6 events. No GPU allocation active. PID trees (including conhost):

| bus / arm | owned PIDs | result |
|---|---|---|
| 02 default | 66852/49752/66336/46260/61724/7196 | walked and reached canoe rack |
| 02 two | 7520/56328/72500/67700/57428/72580 | same, third slots installed |
| 04 A1 | 68740/65816/67640/47612/57512/70772 | still facing flashlight at 034 |
| 04 B1 | 70860/70544/66308/70192/70648/66860 | left-stick prompt, Circle, canoe rack |

Lead reviewed A1/B1 sheet 3: different progression, no speed comparison. A2/B2 not
launched. Recalibrate before the next series. Windows and Mac scenario insertions
resolved by retaining both sets; all 42 TOML definitions equal their parent versions.
Mac's separate experimental branches are outside this integration.

### FLWIN-BASE — 2026-12-12, Windows lead

Bus 04 released after all PIDs exited. FLWIN-BASE, First Light lift, 340 s (420 s outer limit):
`py scripts/play.py firstlight-play --exe games/FirstLight/FirstLight.exe --bus 04 --seconds 340 --label flwin-base`
with `PYTHONDONTWRITEBYTECODE=1`. Own only the launched harness and its player and lift
children: py 65104, Python 66120, player 27432, lift 61236. Stop on hang/device loss.
`78774cb75`: 175/175 steps, player exit 0, harness exit 1 (32 F6 unlock refusals and
lift-image exit 1). Light pier gameplay 259–319 s: 41.68 fps, median/p95 22.25/31.51 ms,
~1,058 draws/frame. No heavy-pier claim. See `waves/FLWIN-BASE.md`.

### Active resource allocation — core gameplay roadmap (docs/11), 2026-12-03

**FPS goal (owner, 2026-12-03): 60 fps for both Neptunia (CUSA29604) and Tetris Forever
(PPSA25646)**, measured per docs/09 §7.4. Controls are verified unattended (nxrs input parity,
docs/11 §6.2); automated runs always use test-run mode, which blocks user input. GTA VI follows
these two titles. Work order and lanes: docs/11 §5.

| Resource | Owner | Allowed work | Release condition |
|---|---|---|---|
| GPU workloads, both cards | **Standing ownership from 2026-12-04 ~09:10 (no per-run grants):** bus 04 = lane 1 (Neptunia GPU-command half); bus 02 = audit-exec (Neptunia game-code half, LIFT-SPEED.md), with short harness checks from lane 3 coordinated directly. Lane 2 is finished (no open item). Agents report only merge-ready work or decisions. Earlier: **bus 04:** lane 3 f3-reads neptunia-play with lane 2's stall diagnostics. **bus 02:** audit-exec f3-clean2 (harvest fix, watch-check on) | **Main now has F1, F2, F3, F4, F6, F8 (partial) and F9-A by default.** Neptunia: F1 alone 46.5 ms → F4 41.8 ms median (lane 1); f3-clean (F1+F2+F3, no F4) battle median 33–35 ms, reads 307 → ~30 µs/draw (audit-exec). Tetris steady 60 in play. Earlier: bus 04: lane 2 F6 correctness rerun (with the 5-s wait diagnostic). **bus 02:** lane 3 F9 cache pair (cold, warm), then audit-exec f3-check | F1 merged `638ca67c`: device suite 1,470 pass (G45 only); Neptunia and Tetris play correctly with no faults; Neptunia still about 21 fps, now bound by the command thread's ~29 ms/frame (F4 next). F2 default (0 disagreements over 1.8M looks). neptunia-play (lane 3, bus 02, 2026-12-04): full 5-min combat loop, 20.1 fps, no crash; 169 frames over 100 ms, 135 of them inside one submit, attack-triggered. Earlier: next. Earlier: C4 tetris-modes. S8c profile (lane 1, 2026-12-04): Tetris median 16.6, p95 18.0, p99 18.5 ms; 16.2% of frames over 17.5 ms, a heavier frame about every 83 ms; draw building 5.1 ms/frame, of which the vertex stage is 4.29 (the cut). Neptunia end-of-pipe split: buffer-end waits 0.3 ms over 217 frames, so deferred end-of-pipe is dropped; the batch phase (3.8 ms) gets split next; 420 s with no G44 trap. S8b quiet pair (lane 1, load 6–8%): removes 31–34 ms outliers, but median +0.2 ms and p95 unchanged (the wait moves to the batch retirement); parked, not merged. S8a A/B (lane 2, quiet, load median 4–6%): thread 4 imports 472 → 70 per frame; Tetris gameplay median 16.7–16.8 ms, p95 18.0 ms, 15,386 flips over 150–410 s (about 59.2 fps); menu flips +11%; 0 faults. Merged `4711c91` with C5(c) instant pad rescan and the G43 teardown fix (probe: 300/300 clean quits). Main's `target/packages` need a relink to carry S7a/S8a/G43. Lane 1's slot (2026-12-04): device tests passed (0 VUIDs, 300 scenes byte-equal); watch_many made Neptunia slower (looks 5.17 → 6.68 ms, reads 12.7 → 14.6), so it isn't merged; S8b unproven, because lane 2's CPU probe ran during the slot (load to 48%). **Rule from here: A/B slots run in a quiet window with no other lane's builds or tests.** Lane 3's reruns (2026-12-04): C1 again placed no pieces, because the countdown ran past the 8 s first-piece wait at 80% load (now 30 s); C2 captured 24 action/no-input pairs, and only the camera calibrates by region difference; HUD, movement and attack need new measures (CPU). Lane 1's present A/B (2026-12-04, load 6–10%): every swapchain wait about 1 µs, flip 1.43 → 1.29 and 1.34 → 1.04 ms, Tetris median 17.0–17.7 / p95 18.1–18.9 ms either way. The present growth lane 3 saw comes from P06 (clears now in the last batch that present finishes). Merged `009708b`. Lane 3's C1/C2 run (2026-12-04): C1 placed 34 pieces with 9 line clears; G41 cause found; C2 got no captures (a release reply was lost in a frame stall). S7b A/B (lane 2, load 16–20%): flips over 250–290 s 704 → 755 (+7%), frame times no longer step in vblanks; merged `5ee008e` with S7c-1 (64-page merge distance, 73.9% of looks share a report). Lane 1's Neptunia A/B (2026-12-04, matched-load repeat A2/B2 at 18–19%): combat median 65.2–66.8 → 50.4–51.9 ms (4 → 3 vblanks), submit 33.8 → 28.0 ms/frame; device tests and 300 scenes byte-equal; held for G43. Tetris A/B of lane 1's merge (lane 3, 2026-12-04): 46.8 → 58.7 fps, p99 65.7 → 18.6 ms, alone batches 12 → 1 per frame, at load 33% vs 7% (so no gain is quoted); host present mean 0.47 → 0.73 ms, p95 0.56 → 1.96 (lane 1 to explain). C1 stopped at the menu (press not taken), so no placement yet; G41 still untested. Earlier: next: lane 1 device tests + Neptunia A/B (S7d-1/2), then lane 2's S7b A/B. S7a A/B done: merged `ce85a44`; combat median 66.4–67.3 → 50.2–52.1 ms, but load 48–73% vs 16–29%, so no gain is quoted until a load-matched repeat. S1 (lane 3) done 23:14: Neptunia combat 14.1–14.8 fps, Tetris 57.9 fps (HARNESS-LANE.md). Queue: docs/11 §5.2 |
| Heavy CPU build/test gate | none; fresh gameplay agent completed P05 | source/targeted checks and host-only build complete | no repeated full-suite/benchmark cycles |
| W-R3 graphics | archive tag `archive/2026-12-03/wave-r3-graphics`, `0ba5ae5` | unfinished source retained; branch/worktree removed | no first-flip or gameplay claim |
| W-BATCH transport | merged `6aefcf5` | synthetic and sequential title verification accepted for this slice | next X9 slice: profile remaining host cost and verify active combat |
| P07a / G33 / G40 | archive tag `archive/2026-12-03/wave-playability`, checkpoint `325254e` | corrected source `2655cca`; fixture stopped on reply error233; branch/worktree removed | unfinished, not merged; no automatic GPU retry |
| 60-fps implementation plan | reviewed `2b211a1` | source-backed `docs/09-60FPS-PLAN.md`; same agent executes at owner's direction | P01 then P02, independently reviewed and gated |
| P01 / PS5 texture watch | merged `54b56f3` | active Tetris 56.90 fps; completed worktree/output cleaned | sustained controlled 60-fps acceptance remains open |
| P02 / descriptor arenas | merged `08a7e5b` | correctness/device/300-scene equality and lead full gate pass; completed output cleaned; no isolated FPS-gain claim | P03 builds on completion-owned resources |
| P03 / immutable draw objects | merged `86eab42` | corrected device/scene/title and lead full gates pass; completed output cleaned | no isolated FPS-gain or 60-fps claim; historical surface-loss gap remains |
| P04 / draw preparation | merged `d81acbe` | actual PS4 descriptor reads -78.14%, prep reduced; completed output cleaned | G40 remains open; no fault-free title-completion or 60-fps claim |
| Active-control route | merged `09abfd1` | actual Neptunia combat response acquired; completed captures removed after review | sustained/automatic-combat acceptance unproven; G40 and G41 remain open |
| Win32 host parity plan | fresh audit `f2428d9` | `docs/10-WIN32-HOST-PLAN.md`, full nxrs source census, host-only build topology and scenario gaps | implementation before next performance measurement; audit made no runtime claims |

Owner reports only F11 works and Tetris remains at its title. Source audit finds missing
F4–F8 dispatch, live F1 painted behind Vulkan, and an F3 relative-path defect. Normal play
does not run a scenario; separately, watch routes can continue after failed navigation and
report invalid FPS. First implement visible host actions and a fresh-host iteration loop,
then required-route/deadline/report corrections. Advanced nxrs parity stays explicitly tracked
in docs/10; labels or unavailable replies do not count as implemented features. Resume docs/09
with the established execution agent after the operational host/scenario handoff.

Candidate host commits `07e5bb3`/`98364e7`/`3ec2c22` and scenario trust patch `8940438`
are under lead review on the single `wave-host-controls` branch. Source/CPU gates pass;
visible acceptance is pending. The unrelated nxrs compiler observed earlier has exited at
the latest process check. The grant above allows only the existing fresh host, not an owner
process or dist replacement. Programmatic window-message/PrintWindow fixture evidence will be
distinguished from physical keyboard/controller and desktop observation.

First fixture grant refused at preflight with no launch because nxrs processes were listed.
Lead inspection after that report finds PIDs31068/31220 exited; remaining PID20932 is the
normal nxrs launcher with only build child24948. No owner game is present. Grant2 transfers
the same bus04/240s normal-window test to lead via
`py scripts/host_window_check.py --grant X9-HOST-CONTROLS-bus04-240s --output build/host-window-20261203-grant2`.
The immediate conflict check remains mandatory; record the owner's concurrent compiler load,
do not close it, and do not run any other local build/test. No device fault occurred in grant1.
Grant2 likewise launched nothing: the reported child39616 was the compiler's Windows
`conhost.exe`, confirmed through CIM. Narrow build-console classification fixed/tested as
`6fc1931` without exempting games or unknown descendants. Grant3 authorizes lead's same
240s fixture with output `build/host-window-20261203-grant3`, under the corrected immediate
check; compiler load is recorded, and no other local heavy work runs concurrently.
Grant3 launched PID37672/guest40384 on bus04, then stopped on a client reply-reader error;
normal exit0 in0.938s, no Vulkan/device/surface fault, all owned processes exited. The real
owned-pipe reproduction showed CRT errno22 hides normal Windows disconnect; `69b945e` now
uses ReadFile and validates full UTF8 newline-terminated replies before accepting109/233.
CPU suite153 passes. Grant4 authorizes the same bounded fixture after this transport fix,
output `build/host-window-20261203-grant4`; all other allocation constraints still apply.
Grant4 reached real Vulkan frames/F1 and revealed a missing newline on modal rejection plus
off-workarea help at DPI288. Both fixed in `061cf4b`; new host hash
`38f4666553cb577f16d201ab25e97c78559715e4581120a8f80c5faa83c20b4b`, packages unchanged.
Lead re-ran front50 tests/fmt/clippy; new workarea/scroll/real-pipe tests pass. Grant5 authorizes
the same bounded fixture with output `build/host-window-20261203-grant5` against this new host.
Grant4 ended exit0, no detected device/surface fault and no owned processes remained.

Grant5 directly demonstrated readable F1 at DPI288, all help dismissals, input shielding with
advancing real presents, F4 persistence, F3/F8 PNGs and F5 diagnostics. Lead inspected help and
feedback PNGs. It caught stale fullscreen status and focus reconciliation on modal dismissal;
fixed/tested in `5079172`, fresh host hash
`abb1c7447706b5b2bbb6a20ee2c37104a5b43b605f2e6460f8ea9c52ca644288`.
All318/402 package files remain unchanged. Grant5 exited0 without detected device faults and
left no owned processes. Final correction has focused CPU evidence; no final full-window pass
is claimed. F6/F7 remain unavailable, captures retained/synchronous, P07a/G40 still open.

Owner now prioritizes shipping gameplay and explicitly rejects excessive host-testing cycles.
No grant6 run: hand off the existing executable, retain remaining parity as docs/10 backlog,
and return the established agent to concrete gameplay/performance implementation. Avoid broad
reverification; use changed-behavior checks and bounded real gameplay only when needed.
Core host/scenario milestone merged and pushed as `9affc61`. Lead reran the final three
fullscreen/focus regressions (all pass) and opened the existing corrected executable normally
as PID6508. This handoff is a process-image launch confirmation, not another claimed visual
matrix pass. No game translation/relink was required for these host changes.
Owner subsequently confirmed F keys work and reported intrusive white notifications. Removed
the separate popup entirely in `45928ff`; results stay in title/status/log. One14s host-only
build passed with clean identity and hash
`e650efcebf88cc76dd75b156712204be57a242284eb5660fd698bb156063530f`.
PID6508 was already closed; no owner process was stopped. Owner now explicitly requests a
fresh gameplay agent, superseding the earlier same-agent preference. The attempted old-agent
continuation was aborted before making changes. Remaining host parity is backlog, not a gate.
Fresh agent implemented P05 candidate `7db2489`: two completion-owned PS4 recording slots and
packet-ordered deferred EOP writes. Focused CPU cases and one host-only build pass; packages
unchanged. Candidate host hash `9fec0e2c58198bc46fe253e010c1389eb4c91fc6848cd6a94db86b08c3eba987`.
Lead reviews source and runs only the necessary pixel/barrier/ownership device acceptance
above. PS5 counted-clear batching is P06; no new gameplay FPS result yet. P07a/G40 remains open.
Lead acceptance: reviewed completion slots/EOP ordering/dependency lifetime source, reran fmt,
GPU-scoped clippy and focused overlap cases, then the one real device fixture. Exact pixels
and barriers match across24×40 indexed draws; reuse/warm-allocation/counting assertions pass.
P05 is accepted for integration; no title-performance gain or full gameplay completion claimed.
Next concrete work remains P06 counted-clear batching and P07a lifetime integration, with
state-valid gameplay measurement at the next meaningful milestone.

### Cleanup disposition (owner request, 2026-12-03)

**Final branch cleanup:** only local `main`, remote `origin/main` and the main worktree remain.
All six dormant local branches were removed after their exact tips were verified against
annotated archive tags and those tags were pushed atomically. These tags retain source history,
not active branches, checkouts, builds or archived captures. Historical branch names below refer
to these retired snapshots; unfinished changes were not merged merely to clear the branch list.

| Retired branch | Commit | Disposition |
|---|---|---|
| `wave-playability` | `325254e` | Unfinished P07a, retained for integration |
| `wave-r3-graphics` | `0ba5ae5` | Unfinished native graphics, retained for later work |
| `wave-overlap` | `d049ac3` | Earlier implementation superseded by accepted P05 |
| `wave-buffers-step3-wip` | `4a89ef1` | Closed/deferred compute-buffer WIP, not for merging |
| `wave-shaders-buffers-wip` | `13b11d1` | Closed/deferred shader-buffer WIP, not for merging |
| `wave-g12` | `3f161ff` | Withdrawn Kraken verification work, no active product gap |

Each tag is `archive/2026-12-03/<retired-branch>`. Read a preserved file directly with
`git show archive/2026-12-03/wave-playability:docs/waves/X9-PRESENT.md`. Future implementation
starts from current main and reconciles needed archived changes; do not recreate dormant branches.

All secondary Git worktrees are removed. Eight merged local branches and the merged remote
`wave-sampler` branch were removed in the earlier pass; unfinished source now remains in the
archive tags listed above. The
presentation branch's five-line interrupted correction plan is checkpointed as `325254e`.

The obsolete standalone `poc/writewatch` workspace is removed. It was introduced by `75171fa`
as a memory-watch experiment and referenced only by the historical READS wave report, not by
application code, workspace membership or build scripts. Its15 tracked files are retained in
Git history; production write-watch implementations stay in their existing crates. This cleanup
does not add a feature or require a title run/rebuild.
There are no running project test/player/compiler processes at the cleanup check.

Completed-wave `target/accepted-*`, retired-worktree archives and `build/play` outputs have
been deleted, including captures, raw logs and superseded Cargo caches. Historical artifact
paths below and in wave reports record past runs; they no longer imply retained files.
Concise measured results remain in these documents. Current game packages were preserved at
`target/packages/neptunia-slots`, `tetris-slots`, and `neptunia-native`; older existing game
builds were retained under `target/packages` rather than deleting game files as build caches.
Image hashes of both current lift packages are unchanged.

The small input-reference set needed by the optional harness is now outside the checkout at
`%LOCALAPPDATA%/psxrs/references`; the two Neptunia tutorial/loading references have explicit
names there rather than pointing into completed-run output. Maintenance work must update
scenario resolution to those stable paths and produce the requested release distribution.

Release workflow candidate is implemented in `scripts/build/build.ps1` and `prune.ps1`.
Lead source review and fmt/clippy/CLI tests, PowerShell cleanup/rollback fixtures and86 script
tests pass. Candidate real build/relocation/doctor/bundled-C-compiler smoke passed. The final
main release build will publish `dist/psxrs`, then remove its owned compile target and stale
Cargo cache directories while preserving games. Validation logs are temporary, not shipped.
Active scenario paths now use `target/packages` and external input references. A requested
demo must launch normal `play <package>`, without `--test-run`; that earlier instruction to
use quiet tests was why the agents' sessions were background-only and did not deliver an
interactive window to the owner.

Final release built from clean main `c0e6c41064a7cf64e39a62bd9658fa3b0c2bc6a3` with
`pwsh -NoProfile -File scripts/build/build.ps1` (default lean). Compilation, copied hashes,
relocated contract/doctor and bundled C compiler smoke passed. `dist/psxrs/release.json`
records dirty=false. The owned compile target and stale Cargo caches were removed, followed
by obsolete ordinary debug/release executables; game image hashes remain unchanged.
No verification-log directory is shipped. Release host SHA256:
`2bb72bc5e5466f5bb772a9f43f345b96346574f7f99a807792efb5676d153ef3`.

Normal Tetris launched without `--test-run` as PID5540, created a top-level window and reported
frames, no capture activity and no test-run metadata. The owner accidentally closed it; it was
reopened as PID27872 and its own focus command reported focused1. No desktop-control tool was
available, so this is process/window-handle/control-status verification, not a claimed direct
desktop screenshot. Title/menu FPS is not promoted to a 60-fps gameplay result. The player is
left running for the owner; no automated GPU tests are active.

At 17:28, no psxrs/native/lift/compiler/Python test process was found and GPU 1 (PCI bus 04)
reported 0 MiB in use. Windows records an unexpected shutdown at 17:19:58 and boot at 17:21:10;
those events do not establish its cause. Pre-restart runs without completed results are not
accepted evidence. GPU grants require a bus, exact command, timeout and PID owner; agents cannot
self-allocate. Timing runs need not wait for a quiet machine, per the owner's latest direction.

Recovery reports: W-BATCH launched no GPU work in its interrupted continuation. Its new
cancellable-wait changes are saved but uncommitted; the last submitted Python suite was
interrupted. The agent reports 18 completed lifecycle cases and 35 runner tests before the
restart; full post-change workspace/Python gates and title verification remain owed.
W-R3 is paused after checkpoint `4bda2cb`. Lead reruns after restart passed fmt, workspace
clippy, the native crate (22 results, execution opt-in enabled) and 44 Python tests. The first
Python invocation was rejected by the harness's environment guard because the lead left
`PSXRS_NATIVE_EXEC` set; clearing it produced the passing run without source changes.
Neither implementation is accepted as full R3/X9 completion. G33's incomplete work is preserved.

W-BATCH lead title verification resumed with foreground tool supervision: Neptunia run
`20261202-191805-slots-lead-neptunia`, 600.6 s, exit 0, unchanged private image, route complete
at 210.8 s, 0 refusal/fault/stop lines. Capture `130-watch.png` shows the battle tutorial
page 1/5, not free-control combat. The existing 430–513 s progress window gives 14.85 fps
(1,340 flips / 90.2 s of whole counter rows), 67 ms median frames, CPU load 15–17%.
All owned player/guest processes were absent and GPU 1 empty after exit. Tetris's source on
E: is available again; the next grant above validates it. This is not full X9 acceptance.

Tetris run `20261202-192932-slots-lead-tetris` completed its route at 159.4 s and exited 0
at 600.7 s, private image unchanged, test_run_used 0. Active falling-piece interval 180–290 s:
24.46 fps (2,696 flips / 110.2 s), CPU 6–9%, 0 refusal/fault/stop lines throughout the run.
Capture `080-watch.png` shows active play; `100-watch.png` shows GAME OVER. Later 35–37 fps
rows are game-over rendering and must not count as gameplay performance. Post-run report
generation exceeded the terminal's 720 s limit after the player had closed; `result.json`
was written. A separate summary command recovered the counters. All project processes were
absent and GPU 1 empty at 19:41. Both title checks used bus 04 exclusively and no concurrent
project workload. Transport acceptance can proceed to the full workspace gate; X9 remains open.

**Integration:** W-BATCH transport merged as `6aefcf5`; R3 startup merged as `0300616`.
Each candidate passed lead fmt, clippy with warnings denied, `cargo test --workspace --quiet`
and the script gate in `psxrs-x6` (38 scripts for transport, 44 with R3). Lead's native rerun
`20261202-194838-r3-lead-acceptance` reproduced 1,239 imports then the named VideoOut boundary.
Accepted worktrees were removed after preserving outputs under `target/accepted-sampler/`
and `target/accepted-r3/` (the old target/build directory structure is retained). Both
implementation branches remain in git. No full R3, free-control combat or X9 closure is claimed.

**R3 graphics follow-on:** `0ba5ae5` on `wave-r3-graphics` implements scoped identity-memory
access and shared VideoOut/GNM wiring, after reserving guest mappings before device creation.
Agent full CPU gate passed; lead fmt/clippy and native tests (25 results, execution opt-in)
passed. Lead headless probe PID 17100 successfully created the RTX 5090 device at bus 04,
passed VideoOutOpen (handle 1) and buffer registration, and recorded 23,211 imports in 45 s.
No submit/flip counter was printed; the process was terminated by its owned handle at the
deadline (exit -1), not a clean title exit. Log: `psxrs-native-graphics/target/r3-lead-probe/`.
GPU 1 was empty afterward. Next: diagnose pre-submit native execution and measure native
import cost before further performance claims. Graphics follow-on is not merged yet.

**60-fps plan review:** `docs/09-60FPS-PLAN.md` (planning commit `2b211a1`) specifies concrete
patches P01–P08 and conditional native work. Lead independently confirmed its key correction:
at `58a412c`, `renderer/gfx10/resources.rs::Sources::in_memory` reads full texture bytes and
sets `stamp: None`. The earlier W-READS claim that PS5 texture skipping merged with G37 is
incorrect for the current call path. Tetris's preserved 251-frame row records 4,361 ms of
texture reads (17.37 ms/frame); this is existing cost, not a promised saving. P01 restores
the shared helper connection; P02 replaces per-draw descriptor pools with completion-owned
arenas. Owner explicitly requested the same planning agent execute the plan.

**P01 acceptance:** `docs/waves/X9-PS5-WATCH.md` records actual PS5-call-path mutation proof
(old behavior: 1,001 reads; fixed: 1), device pixels for 1,000 unchanged uses and first/last
texel changes, and target-alias refusal. Both device modes pass; known `04441` remains, no
new validation message. Tetris check run `20261202-210916-p01-tetris-check` compares 63,752
unchanged uses with 0 disagreements and observes 1,037 real changed-byte cases. Skip run
`20261202-211553-p01-tetris-skip`: 2,848 flips / 50.1 s = 56.90 fps in active falling-piece
play, median rows 17.4–17.5 ms; checking: 25.82 fps. Fallback read time is 10 ms versus
23,518 ms across the selected windows. Both players exit 0 at 240 s with images unchanged.
Lead inspected active captures and raw timing rows, then reran fmt/clippy/full workspace and
44 Python tests on the integration candidate in `psxrs-x6`; all pass. Unknown fallback in
a real title, Neptunia regression, controlled sustained play and audio acceptance remain open.

**P02 acceptance:** `docs/waves/X9-DESCRIPTORS.md` records one pool total over three actual
128-draw device batches, 384 allocation calls, 256 unique live sets/batch, and 300×40 scenes
byte-equal to the accepted baseline. Known `04441` only. The first Tetris comparison was held
(52.18 versus historical 56.90 fps); a bounded back-to-back pair did not reproduce the slowdown:
P01 53.59, P02 56.76 fps, device cost/draw within 1.2%, wait/frame unchanged. The base has one
extra draw/frame, so neither speedup nor strict equivalence is claimed. Neptunia tutorial is
14.96 fps with no fault. Lead accepts the tested allocation/lifetime foundation for subsequent
reuse, not an FPS win, after reviewing code/captures and rerunning fmt/clippy/workspace plus
44 scripts in the gate worktree. Uncertain submission failures poison and retain resources
until process exit; this is explicitly not leak-free driver-error recovery.

**P03 acceptance (2026-12-03):** full-key sampler/view reuse, allocation-owned image lifetimes
and grouped descriptor writes are implemented. The initial view lookup was held for device
cost regression; `fe7760e` adds a full-key MRU fast path under the same mutex. Actual GPU tests
cover 1,000 replacement/eviction cycles, 32 independent one-shot sampling comparisons and the
300-scene baseline, all byte-equal; only known `04441`. Corrected Tetris active whole window
55.434 fps is 2.085% below the paired P02 baseline, within the predeclared 3% gate. Corrected
Neptunia tutorial is 14.9604 fps (1,350 / 90.238 s), 293 draws/frame, no fault or throughput
regression; setup 2.640→1.516 ms/frame and batch phase 14.095→10.052 versus P02. Neither
comparison establishes an isolated FPS gain. Corrected title runs exit 0, images unchanged.
Earlier candidate surface loss remains unresolved for P07; it did not recur in corrected runs.
Lead reviewed source/captures and reran fmt/clippy/full workspace plus 44 scripts successfully.

**P04 acceptance:** lead reviewed traversal/union/fallback and tracker locking, inspected title
captures and accepted the independently measured read reduction after rerunning fmt/clippy/full
workspace and 44 scripts in `psxrs-x6`. Real PS4 descriptor calls/frame fall 4,447→972 (78.14%),
descriptor time 4.381→0.909 ms/frame and reads phase 17.559→13.026; submit 39.724→33.797.
Watch queries remain 2,228/frame (no bypass); checking mode sees 1,349 real changed comparisons
and 63,339 unchanged equal, 0 disagreements. Device scenes remain byte-equal. Tetris normal
preparation/draw is +0.82%, within its gate. Neptunia has a late surface-loss error despite exit0;
same class predates P04, but exact quit ordering is unproven. It is tracked as G40, not erased
or represented as a fault-free completion. X9 remains open; controls must move beyond tutorial.

**Control support acceptance:** `docs/waves/X9-CONTROLS.md` contains live acquisition evidence.
Lead inspected Neptunia's before/after attack images: unoverlaid world, sword arc, and 61/59
damage feedback; the agent also inspected left/right movement and camera responses. The raw
manually observed encounter span gives 597 flips / 40.089 s = 14.892 fps, not an automated
combat-performance acceptance. Observation mode correctly retains false verification flags.
Tetris verifies 8/9 responses; the final +8 settled-cell transition is correctly inconclusive
instead of pretending a single-piece landing. Runtime G40 recurs in Neptunia; Tetris has no
guest/render fault. Both processes exit, package hashes unchanged. Lead full integration gate
and all 81 scripts pass. This accepts the harness/support slice, not sustained60/input parity.

| Wave | Slice/step | Status | Report / evidence | Numbers recorded |
|---|---|---|---|---|
| W-PKG4 | PS4 fake-package extraction (`info` + `list` on the Senran Kagura dump; retail refused) | `merged` (cf3b195; history rewritten, original SHA f4968e0 orphaned) | docs/waves/PKG4.md; 57 tests at merge (49 package + 7 CLI + 1 style); `info`/`list` re-run by the lead on the dump: PS4, CUSA03235, 209 files, eboot SELF magic ok | sfo entries 16 B (measured); eboot.bin 10,461,853 B; 209 inner files |
| W-PKG5 | PS5 package extraction (FIH, PFS, NAPS, inner image, Kraken memcpy/Huffman, SELF) | `merged` (e10c22c; history rewritten, original SHA 6ef8b5a orphaned) | docs/waves/PKG5.md; full suite re-run by lead; GTA VI pkg-folder oracle passed | 186 files; 107 small files + eboot hash-equal; eboot ELF 195,234,072 B; 87.6 MB/s/thread lead run |
| W-P1 | Unified probe; nxrs-parity front and harness (input/control/metrics/capture/help/reports) | `merged` (97dd632) | docs/waves/P1.md; Rust/Python suites rerun; four final sheets/reports read by lead; all on-route, anomaly-free | four shell scenarios, 10/10 steps, exit 0; metrics/input/capture/report parity |
| W-KRAKEN | Full Kraken (tANS/RLE/recursive), parallel decode, read-in-place VFS | `merged` (b83c6f8) | docs/waves/KRAKEN.md; full suite + lead benchmark/hash run passed | 2,180.5 MiB hash-equal; 1 worker 95.4 MiB/s vs 16 workers 510.2 MiB/s median; 62 files/578,278,740,160 B unverified |
| W-G12 | G1/G2 Kraken real-coverage and resumable full hash verification | `closed` — withdrawn, not a product gap | misclassified: tANS/RLE/recursive are unused by the owned package, and full-package hash re-verification is a test technique, not a feature; branch `wave-g12` left unmerged, no further run | decoder already validated 2,180.5 MiB hash-equal on the consumed data |
| W-NAMES | Remove redundant `psxrs-` library package prefixes; keep product binary name | `merged` (efa4b19) | docs/waves/NAMES.md; full Rust/Python/release probes rerun by lead | no stale prefixed library names; `psxrs-build` and `native-probe` retained |
| W-L1 | lifter integer core | `merged` (6af22e6) | docs/waves/L1.md; full suite + llvm-mingw fixture/benchmark rerun by lead | generated C byte-identical; lead median 0.951 ns/instruction vs native 0.933 (1.019×), synthetic ALU corpus |
| W-L2 | lifter SIMD/FP + wasm lowering | `merged` (c92571a) | docs/waves/L2.md; full suite/oracle/census/benchmark rerun by lead | lead: 5.85 ns scalar, 8.21 ns SIMD128, 7.06 ns SIMD256; GTA 5,240,155 implemented, 2,708 named crypto-extension gaps |
| W-L3 | lifter exceptions/setjmp | `merged` (df5b27c) | docs/waves/L3.md; generated guest unwind/setjmp + four-source EH census rerun by lead | Senran 285 LSDA; inFAMOUS 228; GTA 799, package/folder identical |
| W-R0 | native/run-in-place probes (address, sysv64, TLS, red zone, SIGILL) | `merged` (6c6c5c1) | docs/waves/R0.md; full suite and native-probe rerun by lead | exact PS4/PS5 reservations; ABI 0x4ee; TLS 0xc0de5a17d15ca11e; red-zone overlap removed; VEH lifecycle clean |
| W-R1 | native relinker (ELF/PRX→PE, AMD lowering, NID imports) | `merged` (68d9f41) | docs/waves/R1.md; suite/synthetic PE/LLVM inspection + four real conversions rerun by lead | GTA pkg/folder byte-identical, 302,120,567 B; 132,677 patches; 736 unresolved NIDs; all static AMD/TLS classes lowered |
| W-R2 | native runtime package execution (synthetic headless main) | `merged` (d5f4c12) | docs/waves/R2.md; full suite + repeat execution/probe rerun by lead | deterministic two-thread trace; zero leaked mappings/handlers/TLS slots |
| W-R3 | dual-backend build/harness parity | `in progress`; startup slice merged as `0300616` | docs/waves/R3.md; startup metadata, RELRO binding, thread destructors and backend-labelled headless harness; lead full integration gate and real headless rerun pass the slice's boundary criteria | native Neptunia 1,239 imports, 1,238 Ok, stop at `sceVideoOutOpen`; next: graphics wiring; no first flip or gameplay parity claim |
| W-X2 | shared loader/census for C-lift and run-in-place backends | `merged` (5589c54) | docs/waves/X2.md; full suite + four real-source census runs rerun by lead | GTA VI pkg/folder identical: 3 executables, 326,535 functions, 32,671,894 instructions; 30–35 s real suite |
| W-X3 | shader spike (GCN/RDNA slice 1) | `merged` (40830c6) | docs/waves/X3.md; full suite + GPU 1 + validation rerun by lead | RTX 5090 driver 616.92; exact 0..63; lead dispatch 0.510 ms, validation 0.319 ms; no VUIDs |
| W-X4F | shared dual-backend boot foundation | `merged` (2fde38b) | docs/waves/X4.md; full Rust/Python/release suite rerun by lead | inFAMOUS native build: 1,012 import records, 28 libraries, 421 unresolved slots; no boot claim |
| W-X4-LIFT | production generated-C build/cache/link/runner | `merged` (dfda6fe) | docs/waves/X4-LIFT.md; lead clean/cache/hash/HLE-stop rerun passed | strong 45,194/2,334,215; 354 chunks, 355 objects, 223,956,480 B, SHA-256 `c3060027...4e74ac7`; clean 316.2 s, cached 16.8 s |
| W-X4-NATIVE | real native import binding/module/startup runtime | `merged` (0128f2a) | docs/waves/X4-NATIVE.md; lead real build/run reached boundary twice | 1,012 bound slots; 663-call equal trace; boundary `0x93908a` -> main `0x63b9c0`; zero leaks |
| W-X4 | dual-backend real-title main/parity | `merged` (7ca9211) | docs/waves/X4-PARITY.md; lead real lift/native builds/runs compared | 663 calls each, 0 semantic differences, boundary `0x93908a` → `0x63b9c0`, zero leaks; evidence: docs/waves/evidence/x4-parity-lead-20261129.txt |
| W-X5I | unresolved import partition and PS4 NID-name foundation | `merged` | docs/waves/X5.md inventory section; full suite/release rerun by lead | GTA 736 across 61 groups; inFAMOUS 404 across 28; zero unknown-library ids; no first-flip claim |
| W-X5A | startup memory/TLS/libc/sysmodule/sync HLE | `merged` (abfaf0d) | docs/waves/X5.md active-HLE sections; full suite/release rerun by lead | fixed direct-memory corruption; real trace reaches `scePthreadCreate` with validated attrs |
| W-THREAD | dual-backend guest-thread/callback transport | `merged` (8b19189) | docs/waves/THREAD.md; full suite and real boundary evidence rerun by lead | both backends execute worker entry/self/equal and reach `scePthreadCondWait`; no deadlock |
| W-X5 | kernel/libc/startup HLE substrate | `merged` (520f507) | docs/waves/X5.md; condition waits, clock/NP/system-service/user-service/dialog/net/savedata HLE, teardown fix, 7-for-7 real-trace parity, provenance tables; sources now the games in `P:\Games\PS4\DUMPS` (owner, 2026-11-30, no special title) | first flip re-scoped to W-X6; the inFAMOUS folder at `P:\Games\PS4\RECOMPS\inFAMOUS-Second-Son\CUSA00223` is historical evidence only |
| W-BRINGUP | DUMPS per-title bring-up with the fix loop (census → static import diff → implement with unit tests → real run → fix in-wave; boundary reached when the title needs the GPU, not HLE) | `merged` (closing merge `8a37708`, 2026-11-30): **every DUMPS title and inFAMOUS reach `sceVideoOutOpen`** (Estival 3,234 imports, inFAMOUS 2,989, Peach Beach Splash 449, Burst Re:Newal 439, Neptunia x SK 1,240, Gravity Rush 2 7,878); lead reran the gate, `cargo test` 473 passed. Session 7: `ymm` stores to memory wrote only 16 bytes (every lifted title), NpTrophy with a trophy-package reader, patch-over-base executable overlay and `/app0` served from packages (64 KiB PFS blocks), `maskmovdqu`/`rdtscp`, the executed-lowerings probe, thread-key destructors; registry 263, unique missing 903. History: milestones 1-5 merged (`0d8e145`, `0a6b91b`, `ba1de60`, `69f685a`, milestone 5 below); session 3 from the handover; taken over from the previous session 2026-11-30 (its in-progress work checkpointed as `6e6e13e`) | docs/waves/BRINGUP.md; evidence `docs/waves/evidence/bringup-milestone{1,2,3}-20261130.txt`; lead reran fmt/clippy/`cargo test` (284, 306, 306 passed) at each merge | Estival: builds in 200 s (C 983 -> 215.6 MB, 73 chunks, 4.9 GB peak); fixed jump tables read from the module image and bounded through copied selectors, condattr/static mutexes/signal sets/getpagesize/yields/anonymous mmap HLE, host segment selector reads, an 8-byte stack leak on every host import (the libc `0x55880` crash); milestone 4: module table and `sceKernelGetModuleInfoFromAddr`, 16-instruction jump-table history, `_is_signal_return`, `msync`, guest fatal raises named, import-return regression fixture (fails with the pop removed); Estival now stops at the game's own `sceKernelDebugRaiseExceptionOnReleaseMode` error `0xa0020008` after an unwind walk (an uncaught throw, or libc's unwinder failing on a lifted frame). inFAMOUS unchanged at the X4 boundary (663 calls, 45,194 / 2,334,215); lead reran `cargo test` 314 passed. Milestone 5 (`b340f05`): no module initializer had ever run (every module's `DT_INIT` is 0, read as absent), so malloc was never set up and the `0xa0020008` was an uncaught `bad_alloc`; initializers now run (finalizers are each `DT_FINI`), `libSceLibcInternal` binds to the bundled libc, mutexes are guest-memory objects, and a lifter bug fixed (a false SETcc / 32-bit CMOVcc kept its destination) that affected every lifted title. Estival: 3,220 imports, stops at `sceUserServiceGetUserColor`; inFAMOUS still reaches the X4 point (845 calls, libc/Fios2 init first). Lead reran `cargo test` 333 passed. Session 3 progress (`c34f912`, merged `eebe710`): `/app0` file surface (read-only, served from the probed source), 152 sourced sysmodule ids, user color/name; inFAMOUS reads `playgo.pgm` and stops at `scePlayGoInitialize` (1,216 imports); Estival reaches 3,223 imports, then `sceKernelAllocateDirectMemory` returns EINVAL and lifted code writes to `0x18438e361`, inside `lift-image.exe` (an escape past the guest-range check). Lead reran `cargo test` 339 passed. Owed: a unit test for the `/app0` source mapping. Next per the session-3 handover in BRINGUP.md: the EINVAL, the escape, PlayGo, the other four titles. **Sessions 4-5 (`d793333`..`ffb9705`): four DUMPS titles and inFAMOUS reach the GPU boundary (`sceVideoOutOpen`):** Estival 3,234 imports, inFAMOUS 2,988, Peach Beach Splash 449, Burst Re:Newal 439. The "escape" was a misread diagnostic (a null-pointer store inside guest memory; the exception line now separates instruction, target and guest). Fixed: direct-memory checks in shadPS4's order, PlayGo over `/app0`, a transport slot deadlock and teardown that hid main's stops, `punpck[lh]qdq`/`unpck[lh]pd` interleaving 4-byte lanes and jump-table bounds counted N+1 (both broke every lifted title), more jump-table shapes, `PT_SCE_RELRO` mapped, DiscMap/POSIX/heap-trace/NeoMode/thread-exit HLE. Lead reran `cargo test` 387 passed. Left: Neptunia x SK (stops at `gettimeofday`), Gravity Rush 2 (needs `/app0` served from a `.pkg`, patch over base). Then W-X6. **Session 6 (`63cba4f`..`b18400f`):** method changed (owner, 2026-11-30) to implementing the static-diff worklist in batches without game runs: time of day and sleeps, thread keys/attrs, clocks, RTC, service queries, event flags, semaphores, event queues; registered 168 -> 244, unique missing 1,301 -> 1,236 (the rest need GPU, audio, network, dialogs, a writable mount, or runtime work; listed by reason in BRINGUP.md). Cross-function jump targets become function starts. Neptunia x SK 314 -> 461 imports, stops on a guest write to uncommitted memory in `f_14017ae10`. The four titles and inFAMOUS unchanged at `sceVideoOutOpen`. Lead reran `cargo test` 403 passed. Left: that fault; Gravity Rush 2 (executable overlay, `/app0` from packages); rebuild the four titles on the cross-jump loader change |
| W-BP | build performance (docs/07): memory-gated compile scheduler, job-object compilers, chunks by bytes, lighter resumable emission, G13 bounding | `merged` (`89f2464`) | docs/waves/BP.md; evidence `docs/waves/evidence/bp-20261130.txt`; lead reran fmt/clippy/`cargo test` (270 passed) | inFAMOUS clean build 299 -> 252 s; compilers 24 (or `--jobs N`) at Below Normal, killed with `psxrs-build` within 3 s; 40 resumable functions 378 -> 166 s, 892 -> 401 MB |
| W-BRINGUP5 | PS5 per-title bring-up, same fix loop as W-BRINGUP (census → static import diff → implement in batches with unit tests → real run → fix in-wave); source: the PS5 titles under `E:\Games\PS5` enumerated at run time (today GTA VI, PPSA38500, folder and package) | **`done`** (2026-12-02 review): the PS5 path is brought up on Tetris Forever, which reaches gameplay (W-TETRIS run 37); speed continues under W-X9. Earlier: `in progress` (owner, 2026-11-30: "add this initial run as a wave and let's see how far we get; add follow-up waves as needed"): worktree `psxrs-bringup5`, branch `wave-bringup5`; follow-up waves get their own rows as the run names what it needs (PS5-only libraries, AGC, RDNA) | docs/waves/BRINGUP5.md | starting point: 3 executables, ~326,000 functions, 736 unresolved NIDs at the last census (G3), before W-BRINGUP's HLE. Milestone 1 **merged** after the PS4 check (Burst Re:Newal rebuilt on the branch: 62 units, 1,235 imports, `sceVideoOutOpen` at import 807, stops at `sceNgs2VoiceControl` parameter 0x6 on a Mastering voice, a W-X8 gap); lead reran the gate after merging main. It changes the guest window, TLS stride, link path and loader bounds every PS4 title uses, and every PS4 object recompiles once: 672 unique missing pairs, 206 covered after three batches (466 left: memory, the APR loader, sockets, libc maintenance); the loader's quadratic bounds scan fixed (10 min -> 130 s); 2,708 crypto sites and 34,727 BMI2/ADX/x87 sites lowered and checked against the host CPU; the title is 34.6 M instructions (not the 5.2 M vector-only count), so the link splits into parts; guest window 256 GiB. **Session 2 merged (merge `775aa92`): first link and first run.** Link: eight parts (61-521 MB, 3.12 GB), 325,807 exported functions, 9.9 s, no fix needed. Run: starts in under a second (the feared slow start does not exist), 19 imports all `Ok`, then stops at a direct `jmp` to `0x1441c5944`, an address inside `f_1441c5820` the loader never decoded. The class: 2,435 direct-jump targets are not lifted (2,376 in eboot.bin, 59 in libc.prx), from 2,828 sites. Five libSceRtc conversions (211 of 672 pairs covered). Builds 9 and 10 lost all compilers at once when the agent's turn ended (a build must not be a descendant of an agent tool call; build 12, launched through `Win32_Process.Create`, finished, but compiled one unit at a time: 217 units in 78 minutes, unexplained). Flaky: `lift::schedule::tests::no_unit_starts_after_the_first_error` (once). Note: the `E:` USB enclosure dropped off the bus for 5 minutes during a build |
| W-TETRIS | PS5 bring-up on Tetris Forever (PPSA25646 01.007.000, folder and package under `E:\Games\PS5`), the PS5 test title in place of GTA VI (owner, 2026-12-01: "we still need to continue the ps5 path, but we dont need to spend 3-4 hours building a single game"). First slice: build it, implement its missing non-graphics imports as one batch, run it to its first AGC call, and write down exactly what AGC and the shaders need (W-AGC, W-RDNA) | **`done`** (2026-12-02 review): **gameplay reached in run 37** (Tetris Time Warp's Score Attack, a falling piece; TETRIS.md), and speed is under W-X9 (W-TETRIS-FPS and W-HTILE merged, about 17.5 fps in run 42). Earlier: `in progress` (2026-12-01): worktree `psxrs-bringup5`, branch `wave-bringup5`. First slice **merged** (`e0ce792`, `9ef30c0`, merge `2042822`; lead reran the gate, 780 passed): covered imports 154 -> 201 of 475 (274 missing: 253 AGC, 21 others); the build was refused for `vpsubusb`/`vpsubusw` (fixed, merge `f8834cb`), so nothing had been built or run at that point. Second slice **merged** (M1 `e1b0e54`, memory types `c78621b`, merge `fd00a77`; lead reran the gate, 831 passed): the first build (31 min 42 s on a shared machine, 160 units, 0 unlifted targets; one compiler took about 20 minutes, unit not known), then run 1 (10 calls; a 2 GiB allocation of type `0xb` refused by our PS4 limit on types) and **run 2: 982 traced calls on 3 threads in under a second, both `sceKernelMprotect` calls answered 0, and the stop is `sceAgcInit_0090`, the title's first AGC call** (window: the player's panel only). Other titles need a relink to use `PROTECT`. **Third slice (W-AGC A1, A2, then A3's builders) in progress**, same worktree and branch. Graphics findings and the slices M1, A1-A5, R1-R3, A6 and T1 are in the wave doc: the game's direct calls reach 42 AGC functions (a lower bound), 66 of its GPU programs were disassembled (4,466 gfx10 instructions, 85.2% with a rule today), and AGC flips are `NOP` subtypes that the PM4 executor skips silently (A4). Second slice: build and run it, and M1 (memory protection, `sceKernelMprotect`) with its small part of the runner. R1 follows as its own slice | docs/waves/TETRIS.md | lead's census, with a tool built before W-CFG5 merged (2 s each): 2 executables, 39,161 functions, 2,839,791 instructions (GTA VI: ~325,000 and 34.6 M); 475 unresolved library:NID pairs, 148 covered, 327 missing: libSceAgc 210, libSceAgcDriver 43, 74 others; 22 `.ags` shader files in its root |
| W-CFG5 | Loader: every statically known direct-jump target is decoded into its function or rooted; the build counts (or fails on) any left unlifted. Test: the 2,435 count goes to 0 on GTA VI with PS4 titles' proven tables and decoded counts unchanged. Invalidates the object cache: a full GTA VI recompile (about three hours at 20 jobs, launched outside any agent's process tree) | **`done`** (2026-12-02 review): both slices are merged, and the unlifted-target count is 0 on GTA VI, Neptunia and Burst; the GTA VI recompile is off by the owner's choice. Earlier: `in progress` (2026-12-01; proposed by W-BRINGUP5 session 2): worktree `psxrs-bringup5`, branch `wave-bringup5`. Loader fix **merged** (`e8356f0`); lead reran the gate on current main, 730 passed. Second slice **merged** (`a770c57`): every table compared old against new; one wrong table found (GTA VI `0x14842f1ba`, 12 entries instead of 13: an older compare beat the nearer one) and fixed; 542 of GTA VI's 7,740 table lengths rest on layout and are not settled (30 of the layout-inferred tables sampled at random: 20 supported, 10 undecided, none contradicted; accepted by the lead as not worth holding the recompile). Per-table rows are in `psxrs-bringup5\target\cfg5b\` (not in git: copy them before removing the worktree). No GTA VI recompile for now (owner, 2026-12-01): PS5 work moves to Tetris Forever (W-TETRIS) | docs/waves/CFG5.md | fresh baseline (the 2,435 count mixed jumps and switch cases and came from an older tool): unlifted targets in code GTA VI 1,108 -> 0, Neptunia 239 -> 0, Burst 54 -> 0. Overlong tables had put false code in strong functions (GTA VI 2,540 overlapping pairs in 184 functions, Burst 7; now 0). The first run's stop was a switch (`jmp rax`), already fixed on main by `f4e1a03`. GTA VI load 94.8 -> 121.8 s (a second analysis pass); all 2,234 units miss the cache. Not shown: any run; tables inferred from layout (no compare); the 66 GTA VI, 5 Burst and 1 Neptunia tables only the old loader proved; indirect jumps with no proven table, which are not counted |
| W-LIFT2 | Before GTA VI's recompile: (1) the suspected mistranslations (one-operand byte `mul`/`imul` high half; 32-bit `mul`/`div` zero-extension; a `div` quotient overflow truncated; VEX three-operand `vmovss`/`vmovsd` operand order), each checked against the host CPU; (2) why build 12 compiled one unit at a time under a `Win32_Process.Create` launch | `merged` (`4898637`, `8a99491`, merge `6f38337`, 2026-12-01); lead reran the gate, 707 passed | docs/waves/LIFT2.md | all four suspicions real, plus `imul` CF/OF, registers not written back at a divide error, and SSE2 `movsd` run as the string instruction: 32 of 52 host-compared cases wrong before, 0 after (4,000 inputs each). Build 12 was not compiling one unit at a time: 216 of its 217 objects were written by 00:31 and the last (24.8 MB, almost certainly the dispatch table `functions.c`) at 01:47 (lead, from the cache's file times). The table now compiles without LLVM's quadratic block placement (a GTA-sized synthetic table: 460 s); not timed on GTA VI. Left: SSE2 `cmpsd` (W-LIFT3); split the table (`runner.rs`); slow resumable units are queued by size, so can start late |
| W-LIFT3 | Every instruction form the titles use, compared with the host CPU: SSE2 `cmpsd` first, then a census of forms (Neptunia x SK, Burst Re:Newal, GTA VI) run through the host comparison in order of use; wrong ones fixed, untestable ones listed | `merged` (`523fd50`, `4595ada`, `2b9a73f`, merge `2ff10b8`, 2026-12-01); lead reran the gate (754 passed), the form comparison (wrong=0) and the locked-update test (13 cases, 0 wrong) on the branch with current main merged in | docs/waves/LIFT3.md | 1,763 of the 1,858 forms the three titles use compared with the host CPU, 15,288 cases: 452 forms wrong before, 0 after. They cover 99.392% (Neptunia x SK), 99.705% (Burst Re:Newal) and 99.991% (GTA VI) of sites excluding control flow and traps. Locked updates were separate loads and stores (13 of 13 threaded cases lost updates), now atomic. No SSE2 `cmpsd` in the three titles. Not shown: any game run, conditional jumps executed, the speed cost. `fsin` is not lowered (2 sites in Neptunia); `fsincos` suspected wrong (0 sites) |
| W-LIFT4 | Guest memory ordering and what is left before GTA VI's recompile: (1) plain C loads may be moved out of a loop that waits on another thread (suspected from code): show it or rule it out, and fix it with the cost measured; (2) conditional jumps and other control flow run against the host CPU; (3) `fsin` and `fsincos`; (4) the speed cost of W-LIFT3 and of (1) | `merged` (items 2-4: `0c2ceeb`, `fa62efd`, `7d49719`, merge `0c7d8ef`, 2026-12-01; lead reran the gate, 796 passed, and the opt-in translator tests, 0 wrong): `ret imm16` ignored its bytes (15 sites in GTA VI's proven code), 36,068 jumps compared with 0 wrong, `fsin`/`fsincos` run the host instruction, `fst m32` 213 -> 2.7 ns and other slow lowerings fixed (an uncontended locked update costs about 7 ns, and `pause` 24). Left for W-LIFT5: two call faults in `emit_flow.rs`. Item 1 **merged early** (`1d8e556`, merge `461ca16`) with `psubusb`/`psubusw` (`f1aa82a`, merge `f8834cb`); lead reran the gate (764 passed) and the opt-in translator tests (0 wrong). The fault was real: a wait for another thread to clear a value never ended (3 of 18 cases stuck, and a masked store lost another thread's writes; 18 of 18 right now), at no measurable cost over the old access. The GTA VI recompile is off for now (W-TETRIS) | docs/waves/LIFT4.md | - |
| W-BUILD5 | PS5 build and start time at GTA VI's scale (325,019 functions, 34.6 M instructions, 3.3 GB of C in 2,233 chunks, split link into `lift-part-NN.dll`; ~365,000 imports bound by name at start) | **`closed`, not needed** (2026-12-02 review): GTA VI's first link took 9.9 s and its start under a second (W-BRINGUP5), and the PS5 test title is now Tetris. Reopen only if a title's build or start shows the cost. Earlier: `proposed` by W-BRINGUP5 (2026-11-30) | docs/waves/BRINGUP5.md | — |
| W-MEM5 | PS5 address space and memory manager | **`closed`, not needed** (2026-12-02 review): Tetris runs to gameplay on the existing memory manager plus M1's `sceKernelMprotect`. Reopen if a title stops on it. Earlier: `proposed` by W-BRINGUP5 | docs/waves/BRINGUP5.md | — |
| W-AMPR | PS5 AMM/APR file loader, with a shared-memory guest view | **`closed`, not needed** (2026-12-02 review): Tetris loads and plays without it. Reopen if a title stops on it. Earlier: `proposed` by W-BRINGUP5 | docs/waves/BRINGUP5.md | — |
| W-AGC | PS5 graphics library (AGC) onto the shared PM4 executor, on Tetris Forever (slices A1-A6 in docs/waves/TETRIS.md) | **`done`** (2026-12-02 review): A1-A6 are merged, and Tetris draws its own frames through AGC to gameplay. Open items left from this row are G rows: the stop panel hidden by the swapchain (G34), sRGB display buffers (G35), and no console comparison. Earlier: `in progress` (2026-12-01): A1, A2 and A3's builders **merged** (`625132a`, `ee4cfb0`, `87944e6`, merge `6b7656a`; reviewed, gate 910 passed): 41 of the 42 AGC functions the game's code reaches directly, plus `CbNopGetSize` (`SuspendPoint` still stops by name); the title starts AGC (62 of 62 `CreateShader` calls answer 0) and registers 3 display buffers (1920 x 1080, B8G8R8A8, tiling mode 0). A submit lists its packets, `NOP` subtypes and register tables, then stops by name. **Directory records crossed 512-byte blocks** (Tetris read a name past its buffer): fixed for both consoles (`8674705`; FreeBSD's rule stated by the lead, not checked against a source), not yet run in the title. Runs 9-13 all hit the `Cpu` alignment crash (fixed on main, `27c2827`; the package needs a relink). Directory `lseek` still stops by name. **A4 merged** (`37225a6`, `73a2cbb`, merge `1e4a38c`; reviewed; lead reran the gate, 967 passed): the gfx10 command executor, chosen only by the AGC submit; unknown packets and `NOP` subtypes stop by name. Its flips are tested only on synthetic buffers, where the PS4 executor drops the same flip. In runs 14-20 the `Cpu` crash didn't happen; runs 17-20 stop by name at the first draw with all 15 listed (1 submit, refused; 0 flips). The T# of draw 15 matches draw 1's target, and the title waits for the release label (both read, not run). **A5 merged: Tetris flips its own rendered frames** (`e66fac5`, `00382d3`, `9eb24af`, `4e6890f`, `f8f6c0f`, merge `610bbab`; reviewed; lead reran the gate, 1,085 passed; `cargo fmt --all --check` failed once with its output not kept, then passed 8 of 8 times on the same tree, cause unknown; the agent's device suite on GPU 1 passed, 145 tests). Rectangle lists are made into rectangles, with the fourth corner worked out for the position and every attribute, and checked by a device count. `9eb24af` turns on the NaN, infinity and -0.0 mode for PS4 modules too, on devices that support it. **Run 23's counters:** 614 draws, 40 flips and 40 labels, with 40 of 41 submits finished. **Open:** after that stop, the window showed no stop panel (likely cause, from the code: the Vulkan swapchain stays on the window after a stop and hides the panel drawn with GDI, so PS4 runs probably do it too; the fix waits for W-QUIET); image-view message 04441 (it fits the presenter's upload image, not traced); sRGB display buffers; nothing compared with a console. **A6 in progress:** the dump option is merged (`51e5d21`). Linear textures (`54e8936`, 1,152 passed) and a read-only HTILE check (`842f1ca`, 1,164 passed) are committed on `wave-a6`, on main `673149c`. Each commit's exact tree was gated. **The textures are merged** (reviewed; lead reran the gate on current main; agent's device tests at exactly `54e8936`: 12 passed with and without validation, none skipped; the only message is the known 04441; not used in a title yet). **The HTILE check, its same-submit rule (`d31d01e`) and frame dumps of later flips (`b309290`) are merged** (merge `314493b`; reviewed; lead reran the gate, 1,170 passed; agent's 9 HTILE device tests at `d31d01e` pass with and without validation, none skipped). The full device suite passes at `88a461f` (agent's run with validation on: 171 passed, only message 04441; tests that need PS4 titles' files can return early without saying so). **Run 26** (`tetris-relinked`, headless) stopped at the same draw for a new reason: its OpenGL-style depth range goes from -1 to 1, which Vulkan allows only with `VK_EXT_depth_range_unrestricted` (GPU 1 supports it, but it isn't on). The title hasn't used the HTILE check or the new textures yet. **Fixed and merged** (`2e7ea6a`, branch merge `49a28bc`; reviewed; lead reran the gate on current main; agent's full device suite with validation at `49a28bc`: 208 passed, only message 04441). **Run 27 (headless, `tetris-relinked`, tool from `49a28bc`) draws Tetris Forever's first pictures that aren't plain:** the eclipse, the DIGITAL ECLIPSE logo with TV static, the Gold Master Series logo, then the Tetris logo and legal text. The lead looked at thumbnails of all 59 saved frames. There was no stop in 90 s. The last counters were 578 submits, flips and labels, 9,746 draws and 1,076 `htile_tests`. **The Gold Master frame only looked wrong because the saved PNG keeps the target's alpha.** With alpha ignored, it's a clean logo on black, and the swapchain's composite alpha is opaque. Frame dumps now write opaque alpha (`1dffc37`, on the branch). **It plays the title's own `digital_eclipse.webm`:** 211 draws sampled the movie's planes, as many as it has frames. All nine flips checked match the movie at the same offset of 31, eight of them clearly, with an average difference of 0.8 to 1.0 out of 255 per channel (both pictures shrunk to 96x54). BT.601 limited range fits best, and BT.709 is close. Nothing has been compared with a console. The dump fix and a log of every vertex z are merged (`2bf7ef0`; gated together with W-PKG, 1,319 passed; the agent's device suite passed, 251 tests). **Run 28** (same package, headless and silent): all 3,623 draws with the -1 to 1 range have a z line, and every z is 0. That covers run 27's screens, but run 27's 343 draws weren't matched one by one. **The photosensitivity warning shows clearly** (the lead looked at flip 760), then a quote starts. **Run 30 shows every 9th flip from 1181 to 1667: both quotes, then the TETRIS FOREVER title logo fading in** (the lead looked at flip 1667). **Run 31 ends on the title screen with "PRESS ✕ TO PLAY" fading in** (the lead looked at flip 1674). The blue shape is an animation: it grows and turns through flips 1662 to 1674, and more appear. The four draws at the stop have z 0 at every vertex. Draws 1 to 3 share one matrix (to the digits printed), and both matrices keep z and set w to 1, so the first two have the same constant depth. They look like a depth mask, but haven't been drawn. Nothing has been pressed, and there's no menu yet. **Run 29, the first quiet windowed run of a PS5 title:** nobody used the window in any of 14 status checks, the title bar showed FPS in each, and `PrintWindow` pictures show that the window ignores alpha. No speed was measured. **It stops by name at a draw that writes depth with the -1 to 1 range;** the next draw tests greater-or-equal. **The depth clamp is merged** (`14a3e48` with `72c423a`, `67c4f2f` and `3b6c83c`, as `521e709`; reviewed; gated, 1,467 passed; the agent's full device suite passed on `7d60f6a`'s exact tree, 322 tests, only `04441`). It uses `VK_EXT_depth_clamp_control` (hand-written structs from Vulkan-Headers v1.4.309), clamped to the title's 0 to 1, with the clamp in the pipeline key. A -1 to 1 draw is refused by name on a device without it, which is narrower than before on such devices. -1 to 1 tests and depth writes are allowed, but **a surface with HTILE is still required** (otherwise the part of a new image outside its first draw's area is undefined, G19). NaN is open, as before. **Also merged:** a draw without colour may leave out a pixel program that its instructions prove restores its starting lanes before each export (`449c9551` is left out). A program with jumps, `v_readfirstlane_b32`, an export without the valid mask, or helper lanes on at an export is refused. A refused buffer's report also gives each draw's vertex z. **Run 32** (the new package on run 31's host, headless): it stopped at the same place, with the same screens about 7 flips later and every z in 3,636 -1 to 1 draws still 0. **Run 33 (quiet window, host `AC005CFA` from `7d60f6a`, the new package): past the old stop, and after one Cross, the first menu** ("PLAY TETRIS!", Chapter 1 "The Perfect Game" and the other chapters, OPTIONS and PLAY GAMES; the lead looked at `047.png`). It ended through the pipe, and nobody used the window. That's the first PS5 title past its title screen. No console picture was compared, and no speed was measured. **Run 34:** Square at the menu stopped by name 0.25 s later, at `libSceSaveData_native` `sceSaveDataCreateTransactionResource`, which isn't implemented. No gameplay was reached. It ended through the pipe, and nobody used the window. **Run 35:** got past save setup, then stopped at a wrong stop of A6's own (`sceSaveDataSaveIconByPath` on a read-only mount; both references write the icon there). Fixed by A6 and being gated, then run 36. **Save-data batch merged** (`3047320` as `9dba441`; 1,737 tests passed): the 4 missing PS5 calls (create and delete transaction resource, Prepare, SaveIconByPath) are reference-matched, and cases where the references disagree stop by name. Saves go only to the test run's own folder. **Next:** run 35, the same route, after W-READS' GPU turn. **Validation layer:** use the 1.4.363 layer (`RecompLauncherEnginebuild	oolsksdk-xBin` via `VK_LAYER_PATH`). The registered 1.3.268 one doesn't know `VK_EXT_depth_clamp_control`, and 9 clamp tests fail under it. The agent has read the Vulkan spec (v1.4.309): the user-defined range replaces the viewport's, the depth test and write both use the clamped depth, and clipping is set apart from it. The spec doesn't guarantee equal depths between draws whose state differs, so that needs an exact device test. **The Tetris rebuild that its package was relinked from has W-BATTLE's old compare helper.** The corrected count is 5 places in 3 functions (the earlier 231 was a bug in the scan). W-BATTLE's recount and A6's separately written scan agree. Nothing shows that any of the five ever changed a screen. **The new full build finished** (17:39:23 to 17:52:06 with other builds running, so not a speed; `psxrs-bringup5\target\tetris-fixed`, image `90ef55dc…`), with a tool from main at `8d8f6a2`, which has both flag fixes. All 155 generated files match the last rebuild's, the header differs only in the two fixes, and `runner.c` matches `tetris-relinked`'s. **No title has run it.** In its objects, no place has the fault, and the scan followed every one. **It has fewer inlined compares (3,606 of the helper's shape; 4,821 before), which is explained, with limits.** In the game's own functions, 1,269 of the 1,309 fewer compares are now calls to a kept copy. The other 40, in 39 functions, come back with LLVM's tail merging off. In the units checked, the optimised code has the same counts with both headers, and no path was found that loses its compare. With markers, all 5,178 uses in the C are kept, and the 97 synthetic functions match the CPU. **Limits:** the markers change how the code is optimised, the path check doesn't compare memory or follow the flags after a call, and no Tetris function has been run against its original code. **Possible speed item:** forcing the helper to be inlined got every compare in 3 units inlined again, with no fault (no speed measured). Run 32 comes next, headless on run 31's host, changing only the package. **The next stop was found early:** the draw that only writes depth has a pixel program that changes the lane mask. Leaving out a program whose translation only exports colour is committed on the branch (`67c4f2f`; not reviewed or merged, and no title has run it). **The fix covers** only a -1 to 1 range, less-or-equal, with no depth write, on a surface whose depth comes only from its last full clear. Clipping at both planes is shown on the device, and the clipping tests fail with it turned off. Flat depths are exactly z/w. Whether rounding on slopes could matter for this draw is open until run 27 shows its vertices. Other cases still stop by name. **Run 24, the first run of `tetris-relinked`** (headless, silent, with the dump-only host; reported): no fault, refusal or transfer stop found, and the same stop as run 23 (word 1395, the depth test with HTILE at `0x888938000`), with 509 draws, 33 flips and 33 labels. The planes, HTILE and targets are at the same addresses as in run 23. Loading was slower (7.1 s to `manuals`, against 2.4 s), because `_read` took about 3.6 ms a call, against 0.1 ms. **Run 25 (the dump run; reported)** was fast again (1.7 s, 0.08 ms a call), which fits the file cache, and stopped in the same place with the same counts. **The planes are flat** (16 in 1280x720, 128 in both 640x360 planes; zero until the submit that stops; the lead looked at four of the pictures), which fits a black video frame but doesn't prove it's video. Row pitches of 1,536, 768 and 768 bytes match both the data and the title's allocator. HTILE is all zeros in submits 30-33. The title's allocation is `0xa0000` bytes, as both references' size rule says, and nothing contradicts the check. All-zero HTILE makes the accepted gap (a CPU clear that writes the same bytes) more than theoretical, so the check is being narrowed to a clear and a test in the same submit before any title uses it. Guest HTILE is never written, and no title run uses the check until the dump has been looked at. The HTILE range is compared before every depth test (0.05 ms on synthetic data). The depth and stencil planes aren't (9.0 ms a test for a 4K surface), so CPU writes to them are an open gap. The window is plain black, as the title's clears and copy imply. It then stops by name in a later submit: a depth test on a surface with HTILE at `0x888938000`. That draw's first three textures look like Y, U and V planes in guest memory (not proven). **First submit reached** (reported, run 16, about 25 s in, 1,416 words): the relink took 29 s with 160 of 160 units cached, 0 of 3 runs crashed, the directory stop is gone, and `manuals` opens at about 2 s (63 s in run 8; the package and host tool both changed). It holds 14 three-vertex auto draws, one 6-index draw, a flip and a `RELEASE_MEM`. A4 stops at the first draw, so this frame's flip needs A5 and R3. `scePadSetVibrationMode` and `AcquireMem` with bit 14 over all memory are **merged** (`c0ead97`; reviewed, 946 passed). **All 15 draws' state** (reported, run 17; names not proven): 14 clears of 7 colour targets (one is display buffer 0, swizzle mode 27; the rest swizzle mode 0) and 7 depth/stencil targets (swizzle mode 24), then one 6-index draw to display buffer 0, which probably samples draw 1's 4K target (T# not decoded), so the first picture may be plain. **Open for A5:** cleared registers the references disagree on (seven listed), unorm targets shown through an sRGB display buffer, and whether the title waits on the 64-bit `RELEASE_MEM` label (no interrupt). Earlier note: A4 (gfx10 state and `NOP` subtypes in the executor) after that | docs/waves/TETRIS.md | - |
| W-LIFT5 | After a call, the caller doesn't see its callee's changes to rbx, rbp and r12-r15 (shown for rbx), or its flags (W-LIFT4's `call_compare`). Search the titles for code that depends on either (context switches, fibers, custom conventions), and fix `emit_flow.rs` if any does, with the cost measured | `merged` (search and measurements `c87f35a`, merge `44a45e7`, 2026-12-01; lead reran the gate, 841 passed): no title found that depends on either fault, so call code is unchanged (not proof: two GTA VI functions and the paths listed in the wave doc are undecided). **Tetris Forever's current package needs a rebuild for the fall-through fix, after W-LIFT6's tail calls.** Neptunia doesn't need one. **Fall-through fix merged early** (`dade185`, picked as `3d6aaf1`, merge `ec6286e`; lead reran the gate, 820 passed, and the opt-in translator tests, 0 wrong). It treated an end in `ud2` as one that can continue (no wrong execution reported, but false unlifted counts and nearly every chunk changed). **Corrected** (`0533954`, picked as `ad0657a`, merge `61e1d53`; reviewed, 834 passed, opt-in 0 wrong): 4 of Tetris's 159 chunks and 27 of Neptunia's 189 change, unlifted in code is 0 in both, and ends reached only if a call returns are counted apart (871 in Neptunia) | docs/waves/LIFT5.md | found on the way: a lifted function whose end runs into the next one returned to its caller instead (9 of 24 call cases were wrong, 0 now). Tetris has 4 such places, all in its emulated CPU; GTA VI has 281 (272 in its two interpreters' address ranges); the search found no live ones in Neptunia or Burst. **Measured on a synthetic case, not fixed (W-LIFT6):** where the dispatch isn't a tail jump (floating-point code), a loop across functions uses 224 more bytes of host stack on every round; all four Tetris loop bodies use floating point. **Shown in a compiled case, not fixed (a wave after that):** `longjmp` returns to its C caller, not the `setjmp` site (2,000 of 2,000 inputs wrong); the C++ unwinder probably does the same (read, not run). W-L3's support isn't connected to the lift runner |
| W-LIFT6 | Jumps between lifted functions use a fixed amount of host stack (guaranteed tail calls first, through every dispatcher), with the cost measured; then, as its own slice, `longjmp` and C++ exceptions in lifted code (also W-LIFT7 and W-REBUILD) | `merged` (2026-12-01). **It's cleared as a suspect for Neptunia's missing draws:** the cause was `LX_COMIS`'s flag fault, and the candidate built with LIFT6 and the flag fixes draws them (run 43). **the tail calls are merged** (`0deb2e3`, merge `d05b6d3`; reviewed; lead reran the gate, 949 passed, opt-in translator tests 0 wrong, the real-table loop test passed): no extra host stack over 2,999,999 dispatches through the real table, as one image or two. WebAssembly without `-mtail-call` is not covered. Every chunk and table recompiles on a title's next full build; one chunk of each title and Tetris's table were compiled, with no title build or run. **W-LIFT7's exceptions and `longjmp` are merged** (`ed8b895`, `4d89342`, merge `44e7100`; reviewed; lead reran the gate: 1,115 passed; opt-in: 25 calls compared with 0 wrong, 1,882 forms with 0 wrong, 58 runner and relink tests). Real clang-built C++ exceptions and `longjmp` match the host CPU through the real runner, as one image and as two DLLs. After each call, the caller checks `rip` and `rsp` (at most about 1.1% slower in one of six call tests), and anything it can't place stops by name. Landing pads are now lifted: 12,200 in Tetris, 37,966 in Neptunia and 1,329 in Burst. 18,770 of Neptunia's 47,385 unwind records belonged to removed functions and are now dropped (earlier builds' function starts never came from them). 0 unlifted targets in code in all three, and every chunk changes. Sample chunks: Tetris +1.4% code; Neptunia -33.9% code, with compile time 126.5 to 28.1 s (machine load varied). Relink's `CODE` is now 2. **Not proven:** no title has run a throw or `longjmp` in lifted code. **Known stops:** exceptions on a guest-made stack and a switch that returns on another stack. Guest threads started with x87 control word 0 and all registers marked in use: fixed and **merged** (`fb50fae`, merge `e596b99`; reviewed; 1,142 passed, 60 opt-in runner tests; all five kinds of guest start tested, and all five fail on the old code): every guest thread now starts as after `fninit`. **W-REBUILD** (worktree `psxrs-x78`, branch `wave-rebuild`) is building both titles in full with that fix. It also found two runner-only faults, approved as separate commits to add by relink: (1) the host's x87 control word is `0x27f` (53-bit) on `_beginthreadex` threads (shown in a small program), so `long double` arithmetic on guest threads other than main was rounded: shown in the real runner, fixed and **merged** (`4bb4d8d`; reviewed; the new tests fail on the old code; titles get it by relink, and it isn't shown in a title); (2) threads start with MXCSR `0x1f80`, but shadPS4Plus (PS4), rps5e and AnyPS5 (PS5) all use `0x9fc0` (flush to zero, denormals are zero). Both titles' own libcs agree (`__fe_dfl_env`: MXCSR `0x9fc0`, x87 control `0x037f`, reported by the agent), so it's fixed and **merged** (`88aa158`; reviewed; it changes results, and it isn't run in a title yet). Two exits in generated code (trapped instructions and an invalid resume point) return without restoring the host's MXCSR, and already did before this change. The runner now restores it after every entry into the guest, all in `enter_guest` (6.9 ns an entry, measured outside the runner). The new test fails at both start values without the guard. The opt-in form tests already covered `0x9fc0` (agent's run: 1,788 of 1,882 forms compared, 0 wrong). What denormals cost isn't measured. The exits themselves wait for a change that needs a full build anyway. **Neptunia's full build finished** (reported; `target\rebuild\neptunia` in `psxrs-x78`): 516 s with 8 jobs and a cold cache. Package 28's took 1,801 s with the same settings, but Tetris's build ran beside almost all of it, so **the difference isn't a clean measure of the new code** (nearly all of it is compile time: 1,781 against 496 s). 0 unlifted targets in code, and a 307 MB image (408 MB before: `.text` -82.4 MB and `.rdata` -18.1 MB; the removed per-instruction resume labels are the likely cause, not proven). Against package 28, the modules, 3,402 imports, 5,551 exports and entry are the same. It has 283,250 more instructions (probably the landing pads) and 4 more functions, neither traced. It hasn't been run. **Tetris's full build finished too** (reported; `target\rebuild\tetris` in `psxrs-x78`): 501 s with 8 jobs and a cold cache. Build 2 took 1,901 s with the same job count, but with Neptunia's build beside almost all of it, so the same caution applies. 155 units; 0 unlifted targets, in code and in decoded data; and a 288 MB image (340 MB before). At most 2.5 GB of memory was seen in use, and `chunk_00030` was the slowest at 180 s (from 10 s samples). The modules, 1,578 imports, 2,926 exports and entry match `tetris-lift-2`; it has 6 more functions and 58,784 more instructions (probably the landing pads, not traced). It includes the fall-through fix and hasn't been run. **Relink works on both full titles** (reported; notes merged as `69431d9`): host only took 0.71 s (Neptunia) and 0.61 s (Tetris), and changed only the manifest and the headless runner. With the new runner it took 1.61 and 1.51 s, and `runner.c` and the image changed too. Every object, source and module kept its hash, and a copy of package 28 was refused by name with none of its files changed. `neptunia-relinked` and `tetris-relinked` have `88aa158`'s runner; the unmodified builds are kept beside them. **No package has been run:** run 37's player had GPU 1 open for the 10-minute wait. A release host from main `69431d9` is at `psxrs-x6\target\try-69431d9` (built; only `contract` was run). Still open: the guest's x87 precision-control bits are ignored. **MXCSR flags merged** (`6705e72`, merge `6b1539b`; reviewed; 1,015 passed; opt-in: 1,882 forms, 0 wrong): the form test counted flag differences without failing on them, which hid 62 forms, including `roundps` (`fesetround` and `feclearexcept` clear the flags, and `nearbyint` sets no inexact flag). 32 are fixed, and most now use the real instruction. Agent's timings on a busy machine: `roundss` -99.6%, `cvttss2si` -95%, x87 loop -88%, but the scalar floating-point loop +3.0% (cause open). The other 30 are an exact list that the test enforces: AVX compare predicates 8-31 and half conversions (flags only), and 11 `vrcp`/`vrsqrt` forms whose values aren't compared. **Merged earlier, as its own commit:** the runner allocates each guest thread's `Cpu` with `calloc` (16-byte alignment promised, 32 needed), an intermittent crash seen in Tetris runs 5 and 6 (the lead confirmed it from the fault: `vmovaps` to `Cpu.ymm` at `0x1809A75B5`). **Merged** (`e520b62`, merge `27c2827`; reviewed, 875 passed, opt-in runner tests too). It can affect any title with more than one guest thread; titles need at least a relink for the fix. The same merge makes the flaky `no_unit_starts_after_the_first_error` test deterministic (200 of 200 runs pass; it fails with the rule removed) | docs/waves/LIFT6.md | in W-LIFT5's test piece, the address-taken MXCSR slots block the tail call. Eboot sites: `__cxa_throw` Tetris 6,636, Neptunia 113, others none; `setjmp`/`longjmp` Tetris 12/1, GTA VI 6/1. None is reached by direct calls or jumps from the initializers; from the entry, only Neptunia's 8 `__cxa_throw` sites and 1 `__cxa_rethrow` are (indirect paths not followed) |
| W-RDNA | RDNA (gfx10) shaders into the shared IR, on Tetris Forever's programs (slices R1-R3 in docs/waves/TETRIS.md) | `merged` for R1-R3 (2026-12-01); the 61 compute programs continue in W-SHADERS: R1 **merged** (`35dfc15`, merge `cd69925`; lead reran the gate, 819 passed). R2 **merged** (`ace51b9`, `51d74a1`, merge `b514275`; lead reran the gate, 871 passed): 42 of 42 pixel and 2 of 25 vertex programs compile, 0 rejected; `vex_clear_vv` with `pix_clear_p` drew exactly the right pixels on GPU 1 with 0 validation messages (read back and asserted, no picture saved); the 66 operation cases and 1,296 16-bit float export pairs are right on the GPU; `sprite` and `sprite_saturation` match their GL formulas; gfx7 modules unchanged (same fingerprint). Not shown: textures, derivatives and the other pixel programs on a GPU. Merge note: the new GPU tests include gpu's device files by path, so W-X6's `services::phases` must be added to `crates/gpu/tests/services/mod.rs` when both are in. R3 **merged** (`47bdd7a`, merge `8bbaf0b`; reviewed; lead reran the gate, 1,012 passed): all 25 vertex and 42 pixel programs compile, 0 rejected. On GPU 1 (agent's runs), `sprite`'s programs drew a made-up textured quad with 0 of 160 pixels wrong in each of 6 draws, and both of the first frame's clear programs drew correctly (they are not `vex_clear_vv` and `pix_clear_p`). Each clear is a rectangle list, and one triangle covers only half its target. **gfx7 faults fixed:** 16-bit packing (82 of 150 exported values wrong, 0 now) and `v_med3_f32` with NaN (13 of 150, 0 now); read-only buffers now say `NonWritable` (a Vulkan rule, no wrong pixel seen). The NaN, infinity and -0.0 mode is correct when on (25 of 150 wrong without it), but stays off for gfx7 until gpu sets it (in A5). The gfx7 fingerprint is now `0c359afa25aa6b49`; 520 of Neptunia's 570 modules change, 308 of them through packing or the median, not yet run in a title. **Open:** the title's V# formats, the 61 compute programs, gfx7 `v_cvt_f16_f32` rounding, and image-view message 04441 from `device_textures` (seen before the merge, not rerun) | docs/waves/RDNA.md | R1: 128 of 128 programs (66 in the title's shader files, 62 in its eboot; 4,913 + 1,570 instructions) decode to their end and match LLVM's gfx1013 in text, length and encoding, except two SDWA moves LLVM cannot decode (settled by rps5e, AnyPS5 and the title's GL source). gfx1030 leaves 834 dwords undecoded and lists only 88 of the 128 programs as gfx1013 does, so desktop RDNA2 tables don't fit. All 128 are wave64. The 24 vertex programs in the shader files have three NGG prologue sequences in two shapes, and the game shape's holds two real additions (`v5`, `v8`). gfx7 coverage unchanged (1,389 of 1,615). Not shown: any translation or run on a GPU |
| W-PSML, W-AUDIO5, W-NP5, W-DIALOG5 | PS5 PSML, audio, NP and dialog libraries | `proposed` by W-BRINGUP5; each starts when the run reaches it | docs/waves/BRINGUP5.md | — |
| W-HOST | The game's FPS in the psxrs title bar, as nxrs shows it, and a host-only relink of a built game (`psxrs-build relink`, and the launcher's Relink host) (owner, 2026-12-01: "the psxrs window is missing the fps in the title bar like nxrs", "are we able to rebuild the host window only? or has that not been implemented?") | `merged` (2026-12-01; the launcher half is on nxrs `gameplay-harness` as `944c55c`, CI green, and in the local launcher build); **not yet tried: a real psxrs relink from the launcher.** **The title's FPS is merged** (`ecefa5c`, merge `395798d`; reviewed; 1,022 passed; the lead looked at the capture of a synthetic 20 fps window): it counts only presents the swapchain accepts, and drops to 0.0 in a stall. Not checked in fullscreen or in a title. **`psxrs-build relink` is merged** (`0c7607a`, `23f5ba5`, merge `c79cda0`; reviewed; 1,061 passed, and 55 opt-in runner and relink tests). It replaces the player and headless runner, and compiles and links the generated runner only if the image doesn't already hold it. It checks everything first and swaps the files together, rolling back if a swap fails. If it's killed during the swap, there's no automatic recovery. Small synthetic builds took 0.05-0.07 s for the host programs only and 0.9-1.7 s with the runner. The launcher half (`b70ef92`) passed its gate (131 tests). **None of the 16 existing packages the agent checked can be relinked yet:** each needs one full build (`psxrs_cpu.h` differs, or `runner.c` is missing or has no usable import data), and W-LIFT7 will require another for builds made before it. Not tried: a relink of a real game, or a successful one from the launcher with the real engine. Before this wave: `psxrs-build play <package>` uses the window in the `psxrs-build.exe` it's started with, so it needs no game rebuild for window changes; a launcher build keeps its own copy (`<name>.exe`), and nothing updates it without a full build | docs/waves/HOST.md | - |
| W-CE | The PS4's constant engine: constant command buffers run beside the draw buffers, ordered by their counters (Neptunia stops on `WriteConstRam` after its battle loading screen, run 34) | `merged` (`9d5d0b7`, 2026-12-01; reviewed; lead reran the gate, 1,042 passed). **Seen in a title:** in Neptunia's run 47 (survey on), its packets ran in every row from 420 s on (1,165 to 7,957 a row, about 3,300 dumps a row), through the battle. That shows they ran, not that their results were right. The documented Sea Islands set (write, dump, load, constant increment, difference wait and indirect buffers; the draw buffer's wait and increment). The draw stream leads, and the constant stream runs only as far as the counters need, so a dump can't change an earlier draw. No progress, and unequal counters when a constant buffer starts, stop by name. A stop lists every packet not run. Host code only, so no title relink. `device_constants` passes on GPU 1 (agent's run: two submits of two draws each, every pixel right; on the old code it fails with run 34's refusal). The full opt-in gpu suite passes on `9d5d0b7` (agent's run: 123 passed; the tests that need a title's files return early). **Open:** a title run; changed constants read by a shader on the device (the device test changes a texture); and, already there before this wave, the draw stream's `IndirectBuffer` ignores its chain and reserved bits (read, not run) where it should stop by name | docs/waves/CE.md | - |
| W-QUIET | A test-run mode for the player: control-pipe input only, no focus or coming to the front, and its own settings, saves, data and logs | `merged` and in use (2026-12-01): windowed title runs by agents must use it. Silent audio is **merged** (`2cc99aa`, merge `78e2e6b`; reviewed; 1,106 passed): `--silent-audio` on `play` and `lift-run` opens no device and keeps the pacing. Its pacing is tested on a fake clock, and wasn't compared with a real device. The native backend's `native-run` has no such switch. **Test-run mode is merged** (`29acade`; reviewed; gated together with A6's commits, 1,137 passed): `--test-run <folder>` on `play` and `lift-run`. Only pipe input reaches the game, and no controller is opened. The window is meant to stay behind the others and never take focus, all its files go in its own folder, and it's silent by default. It needs `CREATE_NO_WINDOW` or a console. **The window test hasn't run, so none of this has been tried on a real window, and windowed title runs still wait for it.** `lift-run` now ends its guest however it ends (`dff9cae`, A6; its test fails on the old code). Alt+F4 now closes the window in normal play, as in nxrs (`779060b`; decision tested, not tried on a window), and `scripts/quiet_play.py` (`d968e18`; tried only with a pretend player) leaves the player running if its window was used or that isn't known. **The window test passed on a real window** (lead's run, 2026-12-01, built at `a85d9a4`; exit 0, not skipped): no foreground change, 33-39 frames a second while covered, 32 after a minimise, status silent and unused, nothing left running. **`quiet_play.py` works with the real player on a synthetic package** (W-BATTLE's run; exit 0 after 25.3 s): silent and unused throughout, the foreground window unchanged at the start and the player never in front, its four pad events logged, and it closed itself at the limit. The shared files that were checked didn't change. **Open:** the same with real game frames, a used window, or a player that has to be ended; the pipe can't send sticks or part-pressed triggers | docs/waves/QUIET.md | - |
| W-BATTLE | Neptunia's first battle, on the rebuilt and relinked package, in quiet test runs | `done` (2026-12-01; its last commits are merged as `b4b60d7`; the title runs continue in W-BATTLE2). It used worktree `psxrs-render`, branch `wave-battle`. The test script worked on a synthetic package first. **Run 38, the first run of `neptunia-relinked` (host `a85d9a4`; quiet): the picture is wrong.** The save icon, the "create data" panel with its frame, and the highlighted button are missing, and only the text is drawn (the lead compared the captures with run 37's). Nothing was refused, and no stop line was found up to about 140 s. The driver refused to press past the wrong screen, so the battle wasn't reached. **The cause is in the rebuilt lifted code (reported, runs 39-41, the same host each time):** package 35 gives the right picture. The unmodified rebuild gives the same wrong one, so the relinked x87 and MXCSR fixes aren't needed to cause it. In the notice frames, the wrong run never sends three draws that all 36 complete frames of the right run have, and nothing was refused. The cause isn't found yet. **Build B (`6b1539b`, before LIFT7; run 42) is wrong too, so LIFT7 isn't needed to cause it.** What's left is W-LIFT7's item 1 (`6705e72`) and everything from `d12b7ba` to `d05b6d3`. `e1b0e54`'s real `sceKernelMprotect` was suspected and is ruled out: Neptunia doesn't import that function, and the agent found no other path that uses its `PROTECT` request. Build A (`d05b6d3`) is compiling. **In the scratch harness, 637 of 643 distinct SSE helper forms give the same results with the old and new headers (they aren't compared with the CPU).** The 6 that differ are all rounding float-to-integer conversions. Two were checked against the CPU: the new header matches, and the old one is wrong after some old `roundss` calls, which leave x87's rounding mode changed. So the old fault may have hidden another one. x87's results and status flags are the same with both headers, so the 53-bit error is in both packages. Ten whole libc functions match the CPU with the new code in all 1.2 million checks. The old code gets four rounding functions wrong after its rounding changes the x87 mode; no module imports them and no lifted function calls them directly. No evidence that the 686 continued ends into real functions are reached, but they weren't counted in a run. The `Cvt`/`Vcvt` rule changes 21 functions. **A lifter fault is proven in `6705e72`'s `LX_COMIS`:** it takes ZF, PF and CF out of one assembly block (`=@cc`), and clang can put flag-changing instructions before it reads CF. In the real objects of build B and both rebuilds, one function gives 940 of 3,240 results that differ from the game's original code on this CPU, and another makes 12 to 26 of 176 choices that differ from a direct `ucomiss`/`setb`. Package 35 has 0 of both. The single-call tests couldn't see it, because it depends on the surrounding code. **Not yet shown to cause the missing draws.** The fix is approved: save the flags inside the assembly. `LX_CAS`, the only other `=@cc` use (one flag, not shown wrong), gets the same change. **How common it is (corrected 2026-12-01):** 16 places in 16 functions in build B (of 4,603 compares it can follow), 21 in 20 in Neptunia's rebuild (of 4,469), and 0 in package 35. Tetris's old rebuild has 5 in 3 functions (of 4,849). **The earlier counts were wrong:** 485 in 327 (also in `3d6d142`'s commit message), 429 in 290, and 231 in 187 for Tetris. That scan kept going past the helper's own `setb` and counted later, unrelated ones. The two functions' wrong results come from running the real objects against this CPU, not from a scan, and still stand. The scans show where the fault is, not what runs. **Both fixes are merged** (`030648f`): `3d6d142` (`LX_COMIS`) and `300c771` (`LX_CAS`), reviewed; 1,323 workspace tests, 107 opt-in translator tests and 62 cli lift tests passed. The header changes, so packages built before this need a full build. In the new test of 97 whole synthetic functions, the old helper gives 44 functions that differ from the CPU, and the fixed helper gives none. All 630 of the fixed helper's compares have their three sets straight after. The test's count of 64 changed-flag places in the old helper is being checked, because it may also count too many. Of the 20 loop-free game functions that differed, 9 still did. **Eight of those** differ only after `__stack_chk_fail`, which the real function never returns from, and not when the stand-in stops the run. **The other** (`f_1402e6330`) differs on one input, where the CPU agrees with the fixed code. Functions with loops aren't tested. **Separate finding (G15):** that function also differs from the CPU on 58 inputs in both package 35 and the fixed code. Only NaN bits differ in the registers; the stored memory isn't checked, and the cause isn't known. Build A was stopped at 127 of 190. **The old rebuild's `LX_CAS` code** shows no sign of the fault, but isn't cleared: of its 523 locked exchanges (not counting the 16-byte one), the flags are unchanged when ZF is read in 473, 37 have something in between that can be a test of its own, and the scan can't follow 13. **The candidate full build finished on its second try** (17:24:21 to 17:32:49, image `6e4b1a8c…`, with objects reused from the first). The first try failed at chunk 67 with no compiler error text. That compiled on the second try, and the cause isn't known. Between about 17:22 and 17:24, commands from several agents also ended, or were reported as ended, with exit 1. Two of those were still running and finished. All six agents found nothing they ran that ended another's work. A failed compile, link or version check now says how the tool ended, even when it printed nothing (`7f35cbb`, merged; 1,348 workspace tests and 66 cli lift tests passed). **In the candidate,** all 192 generated files match the unmodified rebuild's by hash, and the header differs only in the two helpers. In 4,137 of its 4,149 compares, the three sets come straight after. The other 12 aren't all listed yet. All 523 locked exchanges (not counting the 16-byte one) read ZF with the flags unchanged. The old rebuild's 50 that weren't clear aren't traced, so any change in the picture goes to both fixes together. **Run 43, the probe: the missing pieces are back** (same host file as runs 38 to 42). The save icon, the dialog's frame and panel, and the highlighted "Yes" show. The lead looked at its two captures and at run 40's (package 35). The dialog looks the same and the notice differs only in the animated icon, but they weren't compared pixel by pixel or with a console. All seven kinds of draw that were missing are back. The panel scores 0.06, the same as run 40's. The icon scores 39 (it must be at least 30; the saved right captures scored 58 to 113). **In the lifted code, the two flag fixes are the only difference from the wrong rebuild.** The candidate's runner also has the x87 and MXCSR fixes, but run 38 had those and was still wrong, so they aren't enough by themselves. Which compare made the game skip those draws isn't known. The 12 compares in the candidate that the scan can't follow are all in `f_141f00d90`, each followed straight away by a `jae`. **Before the owner gets this package:** compare the code that main's tool generates with the candidate's. **The game code that current main's tool generates matches the candidate's** (192 of 192 cache hits; the generated files, header, runner, module images and final image match), so the candidate (`6e4b1a8c…`) is accepted as the good build. It isn't for the owner yet. **Run 45 (title run 2 of 4, 17:55:09 to 18:09:53, ended through the pipe, exit code 0, no stop or fault) reached the first battle, and it responds.** She runs, attacks, hits (63 and 54 on two Legion Dogoos) and jumps, and Options opens the System Menu. The lead looked at 134, 155, 184, 194, 196, 226 and 241. Not tested: Triangle, L2, L3, the camera, guard (one R1 press was a guess, so it shows nothing) and taking damage. **It's slow:** 10-second medians of about 1,100 to 1,900 ms a frame (about 0.5 to 0.9 fps) while other builds ran, so that isn't a clean speed. **Where a flip's 1,197 ms of submit time goes** (W-BATCH, 39 intervals, 310 flips, one submit and 262 draws per flip): reading guest memory for draws 49%, not timed 14.5%, draws 14%, texture checks 10%, buffers 6%, pipelines 5.5% (before the pipeline cache) and the rest 2%. Batching can save at most the draws' 14% (W-READS takes the reads). **It skipped 6,972 draws, all for the one format below.** There's no evidence either way that the constant engine ran. **How it got there:** It went from the title screen through the three story parts, using scripted presses that each needed a matching screen, and it got past loading. The first 3D picture was at 476 s: Purple Heart in a castle courtyard, then the mission text and the "Basic Controls 1: Normal Attack" page (the lead looked at captures 134 and 155). **Only with the draw survey on:** it had skipped 1,292 draws by 18:03:15, all to a colour target of data format 11, number type 7 (a 3072x3072 target, tile mode 14, perhaps a shadow map). Without the survey, the game would stop at the first one, and anything missing from the picture could come from them. **W-TARGETS** takes that format. Whether the run used the constant engine (W-CE) isn't shown yet, but it didn't stop where runs 34 and 35 did. The speed wasn't measured. **Don't offer the owner the rebuilt packages, and no full builds or Relink host with today's psxrs, until it's fixed** | docs/waves/X6.md | - |
| W-BATCH | PS4 drawing speed: cached programs and pipelines, then many draws recorded before one wait (from W-X6); a chained draw-stream `IndirectBuffer` stops by name | **`in progress` again (2026-12-02). CPU-side work merged** (`e40731f` .. `595c6d6` as `b457045`; 2,067 tests; device suite 874 passed): part images are kept after their batch's fence and reused (releases 62.4 s down to 0.0), and the index range is one pass (33.9 s down to 3.3), with read timers. **Neptunia's battle: 5.83 fps** (quiet machine, from 4.97). Left of a frame's 56 ms of submits: batches 23 ms (about 11 of it end-of-pipe waits), reads 19, programs 3, set-ups 3. **Overlap (two batches in flight, deferred end-of-pipe writes) built on `wave-overlap` (`d049ac3`), not merged:** exact (device suite 938 passed, 300 scenes byte-equal), and it halves Neptunia's batch waits (22.9 to 10.2 ms a frame), but the frame rose only 1.3% (6.09 to 6.17 fps), and Tetris ran 5 to 10% slower twice (19.81 and 18.82 against 20.85; renderer time identical, so the gap is outside it, cause not found). **What paces Neptunia:** thread 1, which flips, spends 85 to 91 ms a frame in lifted code outside HLE; thread 104 yield-spins. **Next:** an opt-in sampler of thread 1's lifted code (brief in `wave-overlap`'s BATCH.md). **Option (c) merged** (`19618a7` .. `bd6461f` as `8cfa5fc`; 2,025 tests): draw memory was host memory (a memory-type print: type 2, host heap), so kept streams now live in device-local 64 MB blocks, uploaded once and held until their batches' fences. **Neptunia's battle: 4.97 fps** (from 4.77); full batches went from 22.9 to 8.7 ms of GPU each, and the `put` from 52.4 to 4.2 s. Draw memory in type 4 (resizable BAR) added nothing (4.75) and wasn't merged. The CPU side now dominates a frame (reads 23 ms, releases 12, set-ups 7, of 81 ms of submits). Earlier: **`done`** (2026-12-01). **Counters merged** (`9d1a08e` as `b167777`) and **the draw-memory fix merged** (`12f7183` as `c854773`; 1,808 tests passed). Run 49 (main without the fix) made and freed 16 draw buffers per batch, about 1,150 per 10 s (69% of device set-ups), with 0 new targets. Run 50 (with the fix; owner-touched, so counts only) cut that by about 90%; the rest is one chunk per full batch. **Next, W-BATCH-TIME:** keep that chunk, and measure GPU time and the CPU's wait per batch before choosing to defer end-of-pipe flushes. **All four steps merged.** **Step 4, batching, is merged** (`b57196f` as `d0f63ff`; 1,734 tests passed): PS4 draws are recorded into one command buffer per flush. Every draw buffer ends with a flush, as do end-of-pipe and end-of-shader events and waits. The agent's device suite ran with validation and sync validation (56 programs, 573 tests, only `04441`), and 300 scenes matched the base. A recording-level test checks the barrier before a second draw into the same target, and fails without it. The sync validation layer didn't report these hazards, so its "no hazard" is weak evidence. Its speed will be measured in the next Neptunia run. Worktree `psxrs-batch`, branch `wave-batch`. Step 1 is **merged** (`2ed6211`; reviewed; lead reran the gate): chain or reserved bits, an unaligned address or a wrong length in a draw-stream `IndirectBuffer` now stop by name (the top eight bits only choose the address space), and the draw log's switch is read once (about 0.06 ms saved for 300 draws). **Step 2, the program cache, is merged** (`5603c72`; reviewed; gated together with `ce3b454`, 1,290 passed; **its speed hasn't been measured**). A PS4 program is compiled once from its key alone, and every byte read to make it is compared on each use. The agent's 300 random scenes match the old code on every pixel, and its gpu device suite passed (202 tests). **Step 3, the pipeline cache, is merged** (`734096e` as `aa6e883`; reviewed; gated, 1,375 passed; its speed hasn't been measured). A pipeline is made from its key alone. Every field of the request and the key is named, so new state there can't be left out unnoticed (but state from elsewhere isn't covered). The agent's device suite (267 tests, only `04441`) ran on its exact tree, and 300 scenes match the old code on every pixel. **`read_target` and flips now take only formats listed as having 4 bytes per texel** (`1ff105c`, `67b30b3`, merged as `8f7a5de`; 1,396 passed; the agent's 23 device programs passed, 197 tests, only `04441`). Every colour format that a draw can make today is on the list. **Next:** the G19 fix (a new target is zeroed in full when it's made; written, not run on the device; it also covers a target whose first draw is refused and skipped by the survey), then batching with counts of its flush reasons. Batching can save at most the draws' share of a battle flip (about 168 of 1,342 ms, an estimate) | docs/waves/BATCH.md | - |
| W-SHADERS | Tetris Forever's 61 PS5 compute programs (RDNA R4), then the 226 gfx7 programs that don't compile yet (X7) | `done` (2026-12-01; everything is merged, up to `3c42cf4`; buffers, the lockstep rule and whole-quad continue in W-BUFFERS). It used worktree `psxrs-x7b`, branch `wave-shaders`. The first slice is **merged** (`fce8818`: how compute programs start, dispatches sized in threads, 34 new operation cases; reviewed; lead reran the gate, 1,217 passed). On GPU 1 (agent's runs), all 1,024 thread places were right in each of 16 dispatches, and the two broken thread limits fail; 105 operation cases, 0 wrong, with R2's denormal differences still allowed. **Fault found in that slice by its own agent:** the `v_readfirstlane_b32` rule can accept a value that differs between lanes when a branch was skipped. No Tetris program is affected, because only six compute programs use that opcode and none compiles on main. **That fix is merged** (`b31de48` in `345d640`; reviewed; gated, 1,344 passed). The 5 accepted shapes were exact on GPU 1 (46,080 threads, the agent's run). No PS4 module changed. **A second fault in the same rule, shown by a failing test:** it also accepts a value loaded from a buffer, which another thread may write between two threads' loads. No program on main is affected. Its fix refuses loaded values and comes before buffers. 24 of the 61 compiled on the branch before either fix (not committed, and not compared with the interpreter or run on the GPU), and that count will be measured again. **Whole-quad mode has a gap:** writes by lanes that `s_wqm_b64` turns on aren't modelled or refused. A static check of all 1,384 compiled PS4 modules, following every branch and loop, finds only 14 pixel programs (4 Estival, 10 Neptunia) where a live lane could be turned back on. Which of them it can affect isn't settled. No rule changes until it is. Estival's `b2826be1` and `67d16df0` are right only with a 2D image. **Compute:** one thread's store reaching another's load too early isn't covered yet, so any program where that could happen must be refused. In the lane audit (evidence, not proof), 17 of 1,389 PS4 programs differ in which lanes run an instruction. No fault that's certain for the real images and dispatches was found in them. Four programs with skipped rounds aren't cleared. **Fault in PS4 compute programs that compile on main (found by reading `loops.rs::region`):** between loops, every load is emitted before the first store. So a load that follows a store can run before it and read old data. Four of the 12 Gravity Rush 2 programs listed so far have such a load (14 compile; two are still being listed). That's the code's order, not proof of wrong output. No path is known that runs a title's compute programs, and no Neptunia or PS5 compute program compiles on main. **Both fixes are merged** (`bc6c5c6` refuses a loaded value for `v_readfirstlane_b32`; `8e03cfd` refuses a load after a store in the same stretch; reviewed; gated, 1,359 passed). Exactly five compute modules, all Gravity Rush 2's, stop compiling: 1,384 PS4 modules now compile, fingerprint `f4617dd6103dc266`, and the rest are byte-identical. No pixel or vertex module that still compiles has a store, so **no draw is affected**. PS5 is still at 67 of 128, with 0 of 61 compute. A program that writes its own table and then reads it isn't covered. Next: the buffers, by a fresh agent, after the lane fixes. Emitting loads and stores in program order comes after the buffers. On main, 0 of the 61 compile, but all now get as far as memory access: 26 stop at buffers, 34 at images and 1 at `v_movrels_b32`. None uses LDS, GDS, atomics or barriers, and the largest group is 64 threads. The PS4 modules are unchanged | docs/waves/RDNA.md | - |
| W-PLAYER | The stop panel after frames have been shown, sticks and part-pressed triggers through the control pipe, then the missing system functions in X8 and G14, worked from a fresh import diff | `done` (2026-12-01; every commit is merged, up to `b93bd7b`; its 11 proposed waves and what remains are in `PLAYER.md`). It used worktree `psxrs-ce`, branch `wave-player`. **The stop panel is merged** (`f7d92db`; reviewed; the lead looked at the captures and reran the gate; agent's gpu device suite, 153 passed). It's presented through the swapchain from a thread of its own, and captures still give the last game frame. Proven on a quiet synthetic window: the old code shows only the last frame, and the new one shows the whole reason and log path, also after resizes, repaints and a late frame. **Not tried:** a title, real fullscreen, a real move to a screen with another scale, a minimised window or a lost device. **Sticks and part-pressed triggers through the pipe are merged** (`7f1be8c`; reviewed; lead reran the gate and the script tests): nxrs's stick words, plus our own `L2:0.5`. All 256 values of each axis reach `scePadRead` and `scePadReadState` unchanged in tests with a PS4 and a PS5 title's functions, and the commands worked in a real quiet window. No title has read them yet. **Missing system functions:** the fresh diff (705 registered) had missing imports of 406 in Gravity Rush 2, 304 in Bullet Girls, 258 in Neptunia, 228 in Tetris, 216 in Estival, 205 in Gal Gun, 177 in Burst and 144 in Peach Beach (Samurai Maiden couldn't be read). Many may never be called. **Batch 2 is merged** (`ce3b454`): `sceRtcParseDateTime`, `sceRtcFormatRFC2822`, `sceRtcGetDayOfWeek` and the toolkit's unregister call. Forms that the references disagree on stop by name. 3 fewer are missing for Gravity Rush 2, 2 fewer for Neptunia and Bullet Girls, and 1 fewer for Estival and Gal Gun. **Batches 3 to 5 are merged** (`319f317`, `a3836fe`, `77c0376`): NP's older state callback and online id comparison, the message and save dialogs' `GetStatus`, and two AppContent calls that answer that there's no entitlement. Measured after them (716 registered): Gravity Rush 2 399, Bullet Girls 300, Neptunia 256, Tetris 228, Estival 213, Gal Gun 201, Burst 177 and Peach Beach 144 missing. **Batches 6 and 7 are merged** (`6e40a76`, `f2669db`, `52212bd`; gated together, 1,333 passed): Ngs2 systems and racks in the title's own buffers, and the POSIX `mkdir`, `rename` and `sleep`, kept to the mounts. Their diff isn't measured yet. No title has been run to check any of these batches. **65 Gnm functions** are missing in at least five of the seven PS4 titles. shadPS4Plus has more than 8 lines for 27 of them, 21 of which only write command packets (found by searching, not by reading each one). **No test ends a process by its ID any more** (`b6d5a7c`, merged; 1,334 passed): the guest ends itself, and the style check refuses that program's name. A guest ended from outside is no longer tested | docs/waves/PLAYER.md | - |
| W-PKG | Samurai Maiden's two PS4 packages (CUSA35122) are refused at `0x10000`, field `dirent` (found by W-PLAYER's import diff) | **merged** (2026-12-01, `d3dee3a`; reviewed; gated together with A6's `2bf7ef0`, 1,319 passed). They're fake packages, not retail. Each has a directory of several blocks whose full blocks have no terminator, and both now list (3,161 and 1,061 files). Peach Beach Splash's update failed the same way and now lists 2,344. Empty files with one block now open, and reads of a package's last blocks no longer run past the end of the file. All five files that failed now read in full, and all 41,742 sampled reads that already worked are unchanged. **In the loader:** a stored LSDA pointer of 0 now means no LSDA. `bringup` and `census` print the same for the 8 other packages over 16 MiB and the 4 folder dumps. No title was built, so lifted output wasn't compared. **Samurai Maiden's import diff:** 876 pairs, 370 covered, 506 missing. Its 8 modules under `Media/` aren't counted (W-MODULES). **Open:** 308 add-on packages still fail `list` as before. 46 of the update's empty files replace non-empty base files, and only running the title can show whether it expects that | docs/waves/PKG4.md | - |
| W-TARGETS | PS4 colour targets of data format 11, number type 7 (from run 45's draw survey), and how the game uses the target later | **`done` and merged** (2026-12-01). **The fp32 blend is merged** (`1ecce31` and `ffc95bf` as `a97b632`; 1,744 tests passed): a blend into a two-float target is done by the device in 32-bit floats, reference-matched (shadPS4Plus `vk_pipeline_cache.cpp:387`, PS4Recomp `ps4_gnm_resources.mm:2330`), and factors that read the missing alpha are refused by name. All 2,032 of run 47's refused draws match the blended rule. 8 device tests pass with validation, and both blend tests fail at every texel with the device blend off. **Open:** the console's rounding and special values. Run 48 is the in-game check. Earlier: `4db41d8` (a refused draw's survey line now has its colour output state and program hashes; 1,376 passed) and `ce805bb` (`R32G32_SFLOAT` targets and sampling them; merged as `113dcdb`, 1,419 passed). The agent's full device suite passed on `ce805bb`'s exact tree, before `67b30b3` was merged (288 tests, only `04441`). Draws that write neither channel skip the state and export checks. A draw that writes one is refused by name for unsettled blending (a bypass is drawn unblended), fast clear, compression, DCC, MSAA, slices, endian swaps, blend clamps, logic operations other than copy, exports that don't match, and a tile mode change over written texels. So is any texture over the target that isn't its exact layout. **Open, for every colour target:** a new size, pitch or format starts a new image, and CPU and DMA writes to a target's memory aren't seen. Stencil, kills and counts in draws that write neither channel aren't tested. **Not shown in a title yet:** W-BATTLE2 runs it | docs/waves/TARGETS.md | - |
| W-READS | PS4 draws re-read their guest data for every draw, whole textures included: about half of submit time in run 45's battle | **`in progress` again (2026-12-02): option (g), skipping re-reads of guest memory nobody wrote since the last read. PS4 textures are merged** (`75171fa` .. `4599687` as `c53b84a`; 1,924 tests passed, and the script tests pass). The runner reserves guest memory with `MEM_WRITE_WATCH`, and the host asks `NtGetWriteWatch` before each texture use. An unchanged range uses the kept image with no read; any doubt reads in full. Older images without the flag fall back on their own. **The proof:** the proof of concept had 0 misses in 3.2 billion stores, and the checking run (`PSXRS_WATCH_CHECK=1`) had 1,361,488 unchanged answers with 0 disagreements. **Neptunia's battle went from 2.80 to 3.92 fps** (full 1,500 s run, 25% load), with texture reads down from 22.1 s to 0.0 s and 99.65% of uses skipped. **PS4 streams merged** (`c478910`; the checking run had 0 disagreements in 4.9 M stream uses, with 3,664 real changes all flagged). **PS5 textures merged with G37** (`54c74f7`; Tetris's checking run had 0 disagreements, with 1,136 real changes all flagged). **Tetris gameplay is at about 21 fps on a quiet machine** (24 in later rows; run 42: 17.5; the 29.4 first recorded here didn't reproduce, see G38), through the `tetris-gameplay` route in `play.py`. PS5 streams were left out on purpose (about 68 ms per 10 s). **Neptunia's battle with textures and streams skipped: 4.31 fps** (`streamskip`, the full 1,500 s; stream reads 141.7 s down to 0.7 s). The gain is smaller than the reads saved because the looks themselves (11.5 M `NtGetWriteWatch` calls) and copying kept stream bytes now take about 180 s of the 218 s reads phase (estimated, not timed). Both packages under `target\packages` are now the write-watch relinks (`a66ec9c`). **(g)'s cost merged** (`641682d`): timers for the looks and kept copies. Copies were the cost (106.8 s, 18.6%); the looks were 25.7 s at about 2.5 µs each. A batched look was rejected as not exact (a new descriptor with an old texture). Kept stream bytes are now handed over without a copy (`Arc`). **Neptunia's battle: 4.77 fps** (`shareskip`; the device suite passed 780). **Next is in W-BATCH:** batches are 37.5% of submit time, mostly the GPU's own time on full batches (22.9 ms each, about 11 GB/s, which fits draw memory in system memory). Being checked. Both titles are now limited by these reads (Neptunia run 52: 57% of submit time; Tetris run 42: texture reads 3.33 s per 10 s). **(f) merged as W-TEXREADS** (2026-12-02; `a03e64f` as `98c413d`; 1,890 tests passed): a kept texture is compared as it's read, in 256 KB blocks, with no copy, and every byte is still read on every use. 300 scenes matched, and the full device suite passed on bus 04. **W-STREAMS** (G26 and reading only the used vertex range) is next. **`done` for this session** (2026-12-01): measuring, (c) and once-per-draw are merged. **Once-per-draw merged** (`5a86dae` as `dc4fe28`; 1,800 tests passed): a stream with the same range as an earlier one in the same draw copies its bytes. 300 scenes matched on bus 04, and the suite passed 626. **(f) for textures is planned in `READS.md`, not built;** it's decided by the next battle run on main with (c). The (b) stream design needs G26 first. **(c) merged** (`0c30c68` as `b09af20`; 1,749 tests passed): a draw's reads go into reused buffers (256 MB, 256 buffers), every byte still read every time; 300 scenes matched and the suite passed 578. Next: once-per-draw reads, then (f). `in progress` (2026-12-01): worktree `psxrs-reads`, branch `wave-reads`. **The measuring is merged** (`5fe5b9d`, `f40b1c8`, `086be31` as `32627ad`; reviewed; gated, 1,556 passed). The device check passed: in the synthetic scenes, including a constant-buffer draw, the events, error text, memory and every pixel match with measuring off and on, and a broken hook fails it. **The large "not timed" in the synthetic run was `stderr` writes from the `not run` lines** (1.0 ms with output to NUL, and 11 to 35 ms to a file, in the same test). A normal PS4 submit prints nothing there. The counts don't depend on the times. A test with known sleeps checks every line. **Options (a scratch benchmark on a machine that wasn't quiet; none is built):** reading textures in 256 KB blocks and comparing each with the kept bytes ("f") took about 1/1.8 to 1/2.6 of today's time for 1 to 16 MB, and it still checks every byte on every use. It's accepted in principle, after the title numbers. Reading once between points in the stream ("a") is **rejected**: the console's cache and read order aren't known, and neither is how much a title relies on timing. `GetWriteWatch` ("e") missed at least 7 of 8 pages that were decommitted and recommitted. **Being studied ("g"):** the host write-protects kept ranges, and guest write faults mark the pages in a map shared with the host. Every other writer must mark its pages too. Nothing like it may merge without the lead's decision | docs/waves/READS.md | - |
| W-BUFFERS | Tetris's 61 PS5 compute programs (buffers first), the lane-race (lockstep) rule and the whole-quad rule (after W-SHADERS, which is done). **Reopened 2026-12-05 for GTA VI** (owner: "where is that in the ledger and why havent we started that"): compute on the device for every compute program GTA VI ships (translator buffers, then dispatches on the gfx10 graphics and async-compute queues), with the static scan of GTA VI's shaders; branch `wave-buffers` | **`in progress`** (2026-12-05). Earlier: **`closed`** (2026-12-02 review): the rules are done and merged. The buffers aren't needed: Tetris reaches gameplay without its compute programs, and no title stops on one. Reopen if a title needs compute. The two WIP branches (`wave-shaders-buffers-wip`, `wave-buffers-step3-wip`) are kept. Earlier: **Rules `done` and merged; buffers not started** (2026-12-01). The dispatch rule (`4555176` as `888dd20`): a program that stores runs only after its own dispatch is checked. 9 Gravity Rush 2 compute modules (plus 42 of Samurai Maiden's) are refused, and no graphics module changed. The whole-quad rule with its fix and loop test (`f8af469`, `416bdd3`, `6d8049a`, merged as `0c59996`, `4de3fd3` and `a559cc4`) changes no module in any set. **Still 0 of Tetris's 61 compute programs compile, even with the check.** Buffers (step 3, about 3 to 4 hours) and step 4 aren't started. They start only if Tetris needs compute. Its GPU batch is ready and hasn't run (the lead resumes it on its turn). WIP branch `wave-buffers-step3-wip` isn't for merging. Earlier notes: worktree `psxrs-x7b`, from W-SHADERS' WIP (`13b11d1`, not for merging; 24 of 61 compile there) and its brief (`BUFFERS-WIP.md`). The lockstep rule comes before any buffers, and refuses the eight gfx7 compute modules that both load and store unless each is shown safe. The whole-quad rule needs its module list checked first. Dispatches must check that loaded and stored ranges don't overlap, once dispatch code exists | docs/waves/RDNA.md | - |
| W-BATTLE2 | Neptunia's first battle with the draw survey off (no draw skipped), and where its time goes (takes over the title runs from W-BATTLE, which is done) | **`done`** (2026-12-02 review): the battle runs with no draw skipped (run 48 on), and its runs moved into `scripts/play.py` (W-HARNESS, run 52 at 2.80 fps); speed is under W-X9. Earlier: `in progress` (2026-12-01): worktree `psxrs-render`, branch `wave-battle2`. Same package (`6e4b1a8c…`), a new host from main, and title run 3 of 4 approved when its GPU 1 turn comes. Its logs give shares, not clean speeds | docs/waves/BATTLE2.md | - |
| W-GNM | PS4 `libSceGnmDriver` functions that only write command packets (W-PLAYER's list of 21: markers, indirect draws, dispatches, shader setters and VGT control) | **`closed`** (2026-12-02 review): no work was done, and no title stops on these packet writers (both test titles reach gameplay). The list stays in W-PLAYER's notes; reopen if a title stops on one. Earlier: `paused` (2026-12-01, stopped by the lead before any work: too many agents running). Worktree `psxrs-gnm` and branch `wave-gnm` are kept, unchanged. Each function needs two references that agree, or a settled source. The executor must run each packet or stop by name. Dispatches only write packets (title compute isn't run) | docs/waves/GNM.md | - |
| W-FIXES | G21 (callbacks called with a lock held), G23 (a flip whose read fails can show an unread buffer), and a proposal for G22 (the 30 s guest-call limit) | **`closed` as a wave** (2026-12-02 review): no work was done. Its items stay open as their own gap rows (G21, G23), and get fixed there. Earlier: `paused` (2026-12-01, stopped by the lead before any work: too many agents running). Worktree `psxrs-fixes` and branch `wave-fixes` are kept, unchanged | docs/waves/FIXES.md | - |
| W-LIFT8 | Open differences in lifted code: the crash in W-BATTLE's comparison of functions with loops, the NaN bits (G15), the old `LX_CAS` places, and forced inlining of the compare helper (speed) | **`closed` as a wave** (2026-12-02 review): item 1 is settled. The remaining differences stay open as gap rows (G15 for the NaN bits); none is known to change a screen in either test title. Earlier: `paused` after item 1 (2026-12-01, stopped by the lead: too many agents running). **Item 1 is settled: the crash was the test's own 512-page table, not the lifter.** With room for 16,384 pages, both programs finish all 1,007 functions × 200 inputs (201,400 results each), and old and fixed give 0 differing results. Comparing against the original code, in a contained child process, had found no lifter fault before it stopped. Every difference so far was the test's, approximate `rsqrt`, or NaN bits. Not finished: those counts, NaN bits (G15, including `dpps` and `dppd`, 21 sites in Neptunia), the old `LX_CAS` places and forced inlining. The notes (`docs/waves/LIFT8.md`) aren't committed. Worktree `psxrs-tests` is kept | docs/waves/LIFT8.md | - |
| W-MODULES | Game modules outside `sce_module/`, and `sceKernelLoadStartModule` and its related calls (from W-PKG and W-BRINGUP). Samurai Maiden has 8 under `Media/`, including a 64 MB `Il2CppUserAssemblies.prx`, and Gravity Rush 2 has `sysdata/libSceSecure.prx` | **`done`** (2026-12-02 review): its work is merged (`f45f42e`, `cda40db`, `a0bf1f1`, `7234981`). What's left is in gap rows: G22 (the 30 s guest-call limit), G24 (address 0) and G36 (`atexit` with a startup `DT_FINI`). Earlier: `in progress` (2026-12-01): worktree `psxrs-pkg`, branch `wave-modules`. The package reader takes only `eboot.bin` and `sce_module/`, and no load call is implemented. **`done`; the four main commits are merged** (`f45f42e`, `cda40db`, `a0bf1f1`, `7234981` as `0c59996`; reviewed; 1,603 workspace and 72 lift probe tests passed). The lock fix (`70b131e`, G21) is being gated. A title's own modules outside `sce_module/` are found by their bytes, lifted and linked after every other module, and loaded through `sceKernelLoadStartModule`, `StopUnloadModule` and `Dlsym`. An import from one fails by name before it's loaded. Its data slots fault at an address that names the symbol. **A guest function or once function that halts now answers `ERROR` (G20 fixed),** so it's never taken as a result. Generated code for titles without late modules is unchanged (Estival, Burst, Tetris). **No title with late modules has been built or run.** Still open: the 30 s guest-call limit (G22), address 0 (G24), and `atexit` with a startup `DT_FINI`. The earlier notes follow. The agent decoded all 9 real modules (none was run). It found no planned stop that a normal load would reach, and fixed two rules that were wrong. `DT_INIT`'s third argument is a function to call, so it gets 0 (the module param there would have been a jump into data). Only `DT_INIT` is called, because it's the whole start routine. **Import pairs missing, startup modules only and whole game:** Samurai Maiden 504 and 2,779 (2,198 of them `libSceNpCppWebApi`, in `PSNCore.prx`), and Gravity Rush 2 399 and 390. Samurai Maiden's lift plan has 15.2 million strong instructions, 8.9 million of them il2cpp, which is about 46 minutes at 8 jobs if time grows in proportion to Neptunia's (a rough guess). **No build of it unless the owner asks.** Known differences from the console: `module_start` runs on a new thread, and late modules are mapped before they're loaded. No title builds or runs in this wave | docs/waves/MODULES.md | - |
| W-X6 | VideoOut HLE and PM4 executor to the first real flip | **`done` (2026-12-01): the plan's line, "a capture of the first frame", has been met many times.** Neptunia shows its logos, notices, title, story parts and its first 3D battle (runs 43 to 46), and Tetris shows its movie, warnings and title. Speed and the battle's remaining draws continue under W-X9 (W-BATCH, W-READS, W-TARGETS, W-BATTLE2). It used worktree `psxrs-x6`, branch `wave-x6`. Milestone 1 (VideoOut HLE and present) **merged** (`1f6cb7e`) after session 2 reconciled it with main (lead's decisions: AudioOut and Pad are W-X8's, so the branch's duplicate AudioOut was removed and its pad port is provisional until W-X8's lands; Ult stays in W-X6; the read-back capture is accepted, a `PrintWindow` check on an unlocked desktop owed). Lead reran the gate, `cargo test` 521 passed. Owed to W-X8: `sceAudioOutOutputs` (Burst and Peach Beach Splash import it). **Submit path and executor core merged (`3cf82bc`):** direct-memory release, GnmDriver init/shader/draw writers, the submit calls, and a PM4 executor core proven on synthetic buffers (draws stop at a named renderer boundary; no device renderer yet); lead resolved a `lib.rs` add/add conflict with W-X8 and reran the gate (green). Neptunia x SK: 26,349 imports, five GnmDriver calls answered, then a guest read of address 0xc at `rip=0x1408616e0` (title code copying user data from a null pointer right after `sceGnmSetPsShader350`), before any submit: the executor has run no real packet. **Byte division merged (`6a9a254`, merge `63dd313`):** the null pointer was a mislifted instruction: byte `div`/`idiv` was lowered like the wide forms (it divides AX into AL and AH and leaves rDX alone), so Gnmx's input cache computed a wrong chunk. Neptunia now makes 26,428 imports and 43 GnmDriver calls, reaches its first `sceGnmSubmitCommandBuffers`, and the executor stops at `DmaData (0x50)`, word 738 of draw command buffer 0. Lead reran the gate (green). Suspected in the same file, not fixed: one-operand byte `mul`/`imul` puts the high half in DL instead of AH; 32-bit `div`/`idiv`/`mul` don't zero-extend rAX and rDX; wide `div` truncates an overflowing quotient instead of faulting. **Device renderer merged (`d2115ed`, merge `8178516`):** a renderer behind `Renderer` draws from executor state: first draw on psxrs's window (`docs/waves/evidence/x6-first-draw-window-20261130.png`, a `PrintWindow` capture; three quads with real GCN programs from Burst's eboot on a synthetic buffer; lead opened the picture). `DmaData`; depth/stencil-only draws, clears by draw, clip control. Two lifter fixes: a scalar move into an XMM register zeroes the rest of it (Neptunia's audio thread ran with a corrupt `this`); jump tables whose base register is loaded in another block are proven (libc `printf`; 65 threads had stopped silently). Neptunia's first submit: nine of nine draws execute, nothing refused; the display buffer is opaque black; **no frame presented yet**: the start-up job on thread 3 stops at an unproven jump table (`0x140787eb2`, a second table reached through the first). Lead reran the gate (green). Not built: tiled textures (no detiler), MRT, caching (one pipeline per draw, read-back per flip). Suspected: VEX three-operand `vmovss`/`vmovsd` operand order; plus the earlier `mul`/`div` list. **First presented frames merged (merge `2a5ea7b`; the agent was cut off by a usage limit with its code committed, the lead committed its last notes):** Neptunia x SK runs its frame loop with no stop (221 frames in 240 s headless, 242 in 175 s in the window); every frame is black and the same seven draws (`x6-neptunia-first-flip-window-20261201.png`, opened by the lead). Fixed: the chained jump table (no instruction or table lost on Neptunia or Burst, `x6-chained-tables-20261201.txt`), import addends, `sceKernelMunmap`, a late condition waiter taking an earlier waiter's wake, a host thread per import call, a colour target sampled through a smaller texture. The lead moved the Rudp and PS5 Rtc helper modules under their families (`os/src/lib.rs` was at 201 lines after the merge) and ran the gate: 702 passed. Open: what the title waits for before it draws anything else; about 5.6 frames a second falling to one every few seconds (the fall unexplained; each import is a text round trip over two pipes); sampled depth targets bound whole; no detiler; translator tables with targets outside their function's decoded instructions (Neptunia 15, Burst 8: loader and translator keep separate bound logic); a host fault line at exit. **`sceKernelCheckReachability` merged (`7d4ea44`):** "no stop" above was wrong: thread 74 called this missing function, which halted every thread without a message while main waited. A failed import off the main thread is never printed (`lifecycle_fault` hides the halt report, and `lift-run` prints the fault only after main's `DONE`). After the fix no import fails and the start-up goes further (293 submits), but the frames are still black and the cause is not known. Import rates fall and recover (machine load not separated out). Thread 3's samples in the long frame are all in libc heap lock/unlock imports, not timed. **Visible faults and missing imports merged (`bd76ae5`, `4ad1199`, merge `1f5c6cf`):** a failed import on any thread is printed at once and ends `lift-run` with exit 1 (a second-thread test hung for 30 s on the old build). Neptunia's missing imports 282 -> 260; none of the missing ones is in an audio or save-data library (`sceNpCheckCallbackForLib` tells its callback once, like our plain one; neither reference calls it). Lead reran the gate, 747 passed. Run 26 (710 s in the window, with W-LIFT2): no failed import, 326 submits, 4,358 file reads (run 25: 293, 2,755), same draws, window still black, cause unknown; thread 3 was last in libc code called from `0x1403ec83f` and `0x1403eb9d3` (not identified). **An uncontended lock and unlock pair takes 394-457 us:** from the code, each call also reads the guest's mutex handle, and the runner starts a thread for that read. Run 26's `lift-image` was still exiting 22 minutes after the run (one thread, over half a core) and locks the package's exe. Threads that halt without a failed import are reported but don't end a run. **Cheaper calls merged (`38fb7b0`, `37e1a48`, merge `1946f5c`; lead reran the gate, 759 passed):** an uncontended lock and unlock pair 391-478 -> 81-87 us, four threads 176-200 -> 24-27 us per pair (the registry was copied on every call, about 126 us; guest memory is now read and written directly where the image answers `BASE`, as Neptunia's does, with no relink). Run 26's process went by itself after about 34 minutes: not reproduced, cause unknown. A request-thread handle leak that slows process queries is fixed (titles need a relink; direct memory access already removes most of it). Left: a call slot in shared memory (proposal); `registry.call` keeps a trace entry for every call until the run ends (memory not measured). **Why Neptunia never reached a scene (run 27, `7ff2ff2`, merge `e440209`; gate 799 passed):** start-up state 13 parses the JSON number `0.4999999999999999`, and libc's conversion never returned, because the package's `shl r32, cl` masked its count with 63 instead of 31. W-LIFT3 had already fixed that after this package was built. In a harness, fixing that one mask ended the hang and gave the host's result, and so did the branch's current translator. Imports no longer crawl (all 4,358 reads done at 55 s, about 690 s in run 26, whose trace and load differed), and the guest exited in 0.53 s (about 34 min before). Found on the way: the registry keeps every import call in memory (the player grew to about 4 GB in 15 minutes; suspected link), and `.gitattributes` was missing (a `.bin` test file gained a byte on checkout and failed on main, fixed). **First real pictures of any title (run 28, 2026-12-01; package from `d12b7ba`, host `6248900` on `wave-render`, not merged yet; the lead looked at the captures):** start-up finishes, then the Idea Factory / Compile Heart, Marvelous, Acquire and CRIWARE logos, the auto-save notice, and the prompt "System data will be created." (the player at 265 MB at 124 s). Captures are kept under `psxrs-render\target\neptunia-run28` (game art, not in git), and not compared with a console. **Run 29 (same package, host `cc7ac53`, not merged yet; the lead looked at the dialog and the title screen): the title screen, "PUSH ANY BUTTON".** Cross through the control pipe got past the notice and the dialog, and the title wrote its first save (into the run's own folder). The missing icon, dialog frame and button were draws refused for 8-bit unsigned integer vertex attributes (fixed on the branch, with a device test). Slow: 2.1 flips a second on the title screen; each flip reads its picture back (about 49 ms), and most of the 185 ms submit isn't explained yet. **Later in run 29, the first story dialogue** (the lead looked at it; a new game started from the title screen, and the title wrote its first auto-save; about 1.5 frames a second). **Found on the way, for every lift title:** each small host write to guest memory made Windows query the whole region first (3.0 ms for 16 bytes in 512 MB, now 0.23 us; `9eecd66`, picked as `1884b45`, **merged early** as `56fa422`, 872 passed). Short audio buffers went out at about 40% of real time (fixed, `1c017c4`; the owner listened on 2026-12-01: "sound plays at full speed, but the fps looks behind", without saying which game or copy), and a flip copies on the device instead of reading back (about 60 ms to 0.5 ms, `ed4e8a2`). **The branch is merged at `6decb33`** (reviewed; lead reran the gate, 944 passed; its opt-in device tests not rerun on that commit). **Run 31 (host `6634fc0`, one run, other load on the machine):** median frame times of 70-73 ms on the logos, 150-160 on the title screen and 321-328 in the first dialogue (runs 29's averages: about 220, 460 and 645). It went past three skipped story parts to a battle loading screen (the lead looked at it). Whether that ends isn't known: runs 31 and 33 ended on it, with frames of 15.5-17.2 s late in run 31 while thread 3's samples were mostly in the JSON parser and libc's heap (21,000-26,000 heap locks per 10 s). Its black bars, and at least one of the title screen's two dark wedges, are the title's own draws. The rest of the branch is merged (`2c1bbd3`, merge `ac097aa`; 950 passed; the agent's `PSXRS_VULKAN=1` run had 68 passed). **Next, in progress (W-SPEED1):** `lx_trace_dispatch` calls `getenv` on every dispatch through the table (found by W-LIFT6). Fixed in `61d6de8`: the variable is read once, and a dispatch on a synthetic 40,000-entry table goes from 2.9-3.3 µs to about 0.045 µs (a title gets it with a relink, and what it changes in one isn't measured yet). Neptunia was relinked into a new folder in 21 s, with 190 of 190 units cached. **Run 34** (package 34, host `61d6de8`, no R3; reported; the host and `e520b62` also changed since run 31): median frames of about 39 ms on the logos, 107-109 on the title and 238-252 in the first dialogue, on a busier machine. **Loading moves forward** (parser positions read from the stack), past where run 31 ended. The run then stopped by name at 569 s, still on the loading screen: `WriteConstRam` (0x81) in a constant command buffer (W-CE). `scePthreadSelf` (10,300-16,400 calls a second from thread 3 in part of that run's loading; its cost per call and share of the time weren't measured, and an earlier 67-84 µs figure here was worked out by assuming the calls filled the time) is now answered in the image: **merged** (`d6e3350`; reviewed; 1,026 passed, and 40 opt-in runner tests). A call now costs 0.014-0.018 µs instead of 34-41 µs (measured with the real runners outside a title), which gives an estimated 35-67% of thread 3's time in that phase of run 34. **Run 35** (package 35, run 34's exact host): that phase took about 40 s instead of 60, on a busier machine. Title and dialogue frames were about the same, and the parser phase, mostly locks, is still about 6.1 s a frame. There, thread 3 makes about 6,200 locks and 6,200 unlocks a second. In the host's own timing, a lock takes 2.2-2.4 µs and an unlock 61-62 µs, so unlocks take about 38% of its time. **Likely cause (the lead read the code; not measured yet):** each unlock wakes every thread waiting on any mutex or condition, through one shared condition variable. Measured through the registry, outside a title: an uncontended unlock takes 0.35-0.37 µs with no other thread parked, 45-118 µs with 10 and 51-127 µs with 70. With the host-only fix (one condition variable for each mutex and condition; not committed yet), in the same test on both builds, an uncontended unlock with 10 threads parked goes from 29-210 to 0.36-0.39 µs, and with 70 from 50-119 to 0.36-0.39 µs (load sampled at 20-48%). **The gain depends on the load:** at 3-7%, with nothing unrelated busy, 10 parked threads go from 3.5-4.4 to 0.31-0.33 µs (10 to 14 times faster) and 70 from 18-46 to 0.32-0.34 µs. **Merged** (`91bbb70`, `3b57d1e`, merge `ef77fea`; gate 1,093 passed; reviewed, including every place that frees or removes a mutex or condition; lead reran the gate). Counting the waiters that return for nothing, per 20,000 pairs: 144,000-1,127,000 before and 0 now; beside unrelated busy condition variables, the worst round still has 47,338, with a 0.81 µs unlock (cause not isolated). A stop now also reaches a waiter that is about to sleep. **In the title's start-up** (9-31 s, package 35; run 35 against run 37's host `91bbb70`, which also has R3, W-CE and other changes; single runs): an unlock went from 60.1 to 1.9 µs a call (36.9% to 1.6% of thread 3's time, host time only). Locks didn't get cheaper (2.2 and 3.1 µs). The parser phase wasn't reached. **Run 37** matched every screen up to the first dialogue, then left itself running when the owner's controller pressed L2 at 208 s. The battle hasn't been reached. Test runs share the owner's controller, focus and window settings file; W-QUIET adds a mode that keeps them apart. The controller's L2 was pressed twice more (385 and 428 s). When last checked (about 13:22), run 37 was still open. W-SPEED1's final notes are merged (`b4e7f69`). It stopped at the same `WriteConstRam`, at 518 s (569 in run 34), but someone used the window from 396 s, so later timings aren't compared. **Correction (found later in run 34's log):** someone also used run 34's window (focus changes from 11 to 394 s, and a keyboard Cross at 417.9 s that the script didn't press). So every comparison with run 34 after 11 s, including its earlier ones with run 31 and that 60-to-40 s one, isn't clean. The costs measured outside a title still stand. The host's counts leave these calls out, and the image reports them itself. Neptunia is relinked with it in a new folder (package 35; 190 of 190 units cached). For locks, there's only a design, because a correct version needs shared memory. After that: cache programs and pipelines, and batch draws (each is submitted and waited for on its own). The missing `mouth03` files look normal (not found in the dump by name, though a compressed container could hide them). Next: the fixed writes measured in the title, then gameplay | docs/waves/X6.md; evidence `x6-present-20261130.txt` (on the branch) | no title has presented a frame; VideoOut and a letterboxed present proven on the front window with a known surface (GPU 1). Titles past `sceVideoOutOpen`: Burst 652 imports, Peach Beach Splash 664, Estival 3,436, all stopping at `sceNgs2SystemQueryBufferSize` (so W-X8 does Ngs2 first); Neptunia x SK 25,957, stopping at `sceKernelReleaseDirectMemory` |
| W-TILE | PS4 textures for a title's first real picture: a detiler for the tile modes the DUMPS titles use, the block-compressed and other common formats, mip levels and array layers, and tiled display buffers; checked on the titles' own texture files | `merged` (`5f58b86`, merge `193eb8c`, 2026-12-01); lead reran the gate (791 passed) and looked at Neptunia's contact sheet | docs/waves/TILE.md | 139,642 texture descriptors read from the titles' files (Neptunia 13,225, Burst 59,865, Peach Beach 66,500, Estival 52; Gravity Rush 2 not read): all 1D thin but 52 thick volumes, BC1-3, BC6, BC7, RGBA8, R8 and RGBA32F; computed sizes match every one. Detiling matches shadPS4Plus's own code for modes 0-5, 9, 10, 13, 14 and 19, AnyPS5 agrees for those but 19 (except 16-byte display elements, where AMD's library, read not run, agrees with ours), and the titles' textures look right. Reusing a texture compares all its bytes (about 0.4-0.8 ms per MB each use; only write tracking would remove it). Not shown: in a running title. Left: anisotropic samplers refused (suspected next stop); stale targets under uncompressed textures; targets sampled in their rendered format, depth targets bound whole; unfiltered cube edges; `VUID-VkImageViewCreateInfo-image-04441` on present (older). Why it was done now: Neptunia x SK's black frames are what it draws (two clears to opaque black, two depth clears and full-screen copies, no texture from guest memory, nothing lost: run 17's draw log), so its first scene is where textures start to matter. What keeps it from that scene is W-X6's |
| W-X7 | real shaders | **`done` (2026-12-01): the plan's line, "logos and menu", has been met** by the titles' own shaders: Neptunia's logos, menus and first battle (PS4), and Tetris's logos, title screen and first menu (PS5, run 33). Every slice is merged. 1,375 of 1,615 PS4 programs compile now, after refusing 9 compute modules on purpose, and 67 of 128 PS5 ones. The rest (compute, `image_store`, whole-quad) continue in W-BUFFERS, under W-X9 | docs/waves/X7.md; lead reran fmt/clippy/`cargo test` (green) | slice 2: a gfx7 class decoder (13 classes, opcodes from `data/gfx7_opcodes.tsv`), 25 opcodes translated, SPIR-V for compute/vertex/fragment; the full-screen copy pair draws an 8x8 texture byte-equal on GPU 1 (0 of 64 texels differ, 0.818 ms warm), `spirv-val` and the Vulkan validation layer clean, bytes assembled independently with `llvm-mc`. Census merged (`8e07f5b`): 3,378 stored records, 1,614 distinct programs (832 pixel, 682 vertex, 64 compute, 36 other stages in Gravity Rush 2), 424,615 instructions, 234 opcodes across the five DUMPS titles; all decode to their end but one Gravity Rush 2 program; evidence `docs/waves/evidence/x7-shader-census.txt`. Decision (owner away, docs/04 §6): one lane, forward branches if-converted, loops (135 programs) refused by name until a structurizer. Not scanned: Gravity Rush 2's two `.psarc` chunks, Peach Beach Splash's 237 DLC packages. Lead reran the gate (green). Coverage batch 1 merged (`d29f00e`): float ALU, VOP3 output multiplier and clamp, compressed exports; 324,499 of 424,615 instructions (76.4%, 51 opcodes) have a rule; 26 of 1,615 programs compile and pass `spirv-val` under assumed registers, 0 emitted modules rejected. First blockers: `s_swappc_b64` fetch-shader call 640, descriptor loads 364, `s_mov_b64` masks 223, scalar reads outside user data 139, constant-buffer loads 112. Decision to check: `v_sin_f32`/`v_cos_f32` take the angle in turns (AMD ISA text and LLVM) against shadPS4/AnyPS5's plain `sin`; weak evidence, a census of what feeds each `v_sin` is owed. Lead reran the gate (441 passed). Batches 2-4 and part of 5 merged (`948cc77`, merge `d920ce3`): masks and if-converted forward branches, descriptor paths and constant buffers, the fetch-shader call, typed loads as buffer reads, integer ALU, depth export: **1,128 of 1,615 programs (69.8%) compile and pass `spirv-val`** (pixel 522/832, vertex 603/682, compute 3/65), 0 rejected, 98.4% of instructions have a rule. Sin/cos in turns confirmed by a census of the feeding instruction (1,464 of 1,587 uses fed by a multiply by 1/(2 pi)). The Gravity Rush 2 program decodes (two encodings in no public table, refused by name at translation). Lead reran the gate (502 passed). **Sample forms merged (`9b44568`, merge `aa6f9c5`):** every `image_sample` form (level, compare, constant offset), `image_load`, `image_get_resinfo`, the cube instructions, image shapes from the T# type: **1,311 of 1,615 (81.2%)** (pixel 634/832, vertex 671/682, compute 6/65), 0 rejected; lead reran the gate (green). **Loops merged (`a379ea0`, merge `264a583`):** all 131 loop programs are reducible single-entry loops (644 loops), lowered to structured SPIR-V loops with carried registers: **1,335 of 1,615 (82.7%)**, 0 rejected; only 24 of the 131 compile end to end, the rest now stop at `ds_swizzle_b32`. No loop module has been executed. The coverage run takes 92 s against 13 s before (unexplained). **Quad derivatives merged (`978f90f`, merge `f8d33f6`):** every `ds_swizzle_b32` in the dumps (1,037 uses, three patterns) is a quad-lane broadcast whose difference is a coarse derivative: **1,389 of 1,615 (86.0%)**, 0 rejected. Three predicate changes that affect all masked code came with it (one value per lane-bits computation, nested selects on one predicate, reads through an implied mask): not reviewed line by line by the lead. **Alpha-test discard fixed (`f0822b6`, merge `b997463`):** a valid-mask export at a kill tail discarded pixels that never reached it (364 compiled pixel programs have that shape); coverage unchanged at 1,389, 0 rejected; not yet drawn on a GPU. Shader work paused here until a real frame names a program. Left: `image_sample_cd` (33), `image_store` and compute, packed buffer formats, entry-state registers; integer and depth-compare image types wait for the T# format at draw time (W-X6) (62 of 65); packed vertex formats; a GPU check of a real program |
| W-X8 | audio, pad, movies, saves; harness | **`done` (2026-12-01): the plan's line, "menu navigation with sound and movies, harness run", has been met.** W-BATTLE's and W-BATTLE2's harness runs navigate Neptunia's menus, dialogs and story with pad input through the control pipe, and create its system data (saves). Tetris plays its own movie (run 27). The owner reported Neptunia's sound playing at full speed. Every slice is merged, and W-PLAYER's gap batches are merged. **Still open, as later rows:** Burst's `libSceDepth` (needs its firmware file or a console measurement), and the gaps in `PLAYER.md` and `X8.md` | docs/waves/X8.md; lead reran the gate | 22 ports, mono/stereo, S16/float, volume; a 1.003 s 440 Hz tone consumed in 0.993-1.195 s (device-paced; nobody listened); 8-channel refused by name. Import census: all five titles import AudioOut, Pad, SaveData; four import `libSceAvPlayer` and `libSceNgs2`; none `libSceVideodec`. Decision (lead, owner away, docs/04 §6): AvPlayer decodes through Windows Media Foundation behind a trait in `services/platform`, as nxrs's `os::media` does for H.264. **Pad, saves, Ngs2 merged (`538d019`, merge `82c1ded`):** 14 `libScePad` calls over `os::PadInput` (sticks, triggers, motors, light bar; W-X6's provisional port removed), verified through the P1 harness scenario `ps4-folder-pad` (12/12 steps; Cross+Up `0x00004010`, R2 255, touch); the first writable mount and 11 `libSceSaveData` calls with real `param.sfo` under `%LOCALAPPDATA%\psxrs\savedata`, plus the file write calls; 10 `libSceNgs2` calls with a real sampler → submix → mastering render (reverb/custom racks, VAG, ATRAC9, filters, envelopes stop by name); `sceAudioOutOutputs`. Lead reran the gate, `cargo test` 537 passed. Unproven: no title has run through any of it; no physical pad attached (G5 open). **Ngs2 event 0, AvPlayer, directory reads merged (`cd16b1a`, merge `bf29593`):** Burst's "parameter 0x6 on a Mastering voice" was an event block with event id 0 (the real events are 1, 2, 4, 8, 16, 32): it now leaves the voice as it is (reference-matched to rps5e; AnyPS5 throws; a decision to revisit, since the mastering voice is then never played and the mix would be silent). Burst real run: nine Ngs2 calls and two AudioOut calls, stops at `sceNetPoolCreate` (1,245 imports). 16 `libSceAvPlayer` calls over Media Foundation: Gravity Rush 2 movies decode byte-equal to ffmpeg (93 of 93 frames at 720x404; 1,568 frames at 1080p, first 24 compared); the Senran titles ship no AvPlayer movie. `sceKernelGetdirentries`/`Getdents`, writable `/data`, `/temp`, `/temp0`, the save free-space check. Lead reran the gate, `cargo test` 590 passed. **Net setup merged (`bc4c1fd`, merge `fca3ff0`):** nine libSceNet / libSceNetCtl calls answering a disconnected console (pools as objects with ids, state, result, callbacks told once); Burst passes `sceNetPoolCreate` and stops at `sceNpGetNpId` (libSceNpManager), with the audio thread now reaching `sceNgs2SystemRender` twice. Lead reran the gate (green). **Online libraries merged (`e77b929`, merge `1c85385`):** 81 functions answering a signed-out, offline console (NpManager 15, Net sockets 4, Ssl 2, Http 13, NpMatching2 18, Rudp 21, NpScore 6, NpWebApi 2; codes reference-matched); Burst from `sceNpGetNpId` to `libSceJson2`'s `MemAllocator` constructor (756 imports), not yet at `sceGnmSubmit*`. libSceJson2 is a C++ class library (18 imports; the title derives its own allocator, so it needs guest-callable vtables): its own slice. **Ngs2 event-0 evidence:** at every `sceNgs2SystemRender` the mastering voice is not playing and the output peak is 0 (no sampler voice plays yet either); the decision needs a revisit once samplers play. Lead reran the gate (green). **libSceJson2 merged (`52ac150`, merge `529f9b8`):** the 18 functions Burst imports (console layouts, the title's allocator called through its vtable, a real parser); Burst made 3 of the 18 calls (no parse yet) and stops at `sceNpWebApiCreateContextA` (768 imports). Lead reran the gate (green). **NpWebApi, Remote Play, dialogs merged (`1e27278`, merge `b997463`):** 33 functions (NpWebApi 9, Remoteplay 3, MsgDialog + SaveDataDialog 15, ErrorDialog 6; a dialog `Open` stops by name, the front has no dialog surface); Burst rebuilt with the byte-division fix reaches 3,011 imports on six guest threads and stops at `libSceDepth` `sceDepthQueryMemory` (PlayStation Camera depth; no reference implements it, the title allocates with the three sizes it answers; Burst imports 31 camera/depth/hand functions). **Blocked on a source for its answer:** firmware `libSceDepth.sprx` lifted beside the title, or a console measurement. Lead reran the gate (green). |
| W-X9 | gameplay | `in progress` (2026-12-01). **Tetris run 42 (W-HTILE, merged as `f86f4d2`): about 17.5 fps** (frame median 56 to 58 ms; run 41b about 15). HTILE-test draws now join batches after their full check, and counted clears stay alone. Each frame is one batch of about 21 draws plus 12 clears. **Next for Tetris:** texture reads (3.33 s per 10 s) and the 12 clears. **Run 52 (main `288885b`, through `play.py`, 21% load, clean): Neptunia's battle at 2.80 fps** (run 51: 1.10; run 48: 1.18), 0 refused draws. Streams fell from 733 to 147 MB a frame. Reads are 57% of submit time (textures 22.1 s, streams 9.2 s), batches 23%. **Tetris speed (W-TETRIS-FPS, merged as `48d7427`): gameplay went from about 10.8 to about 15 to 16 fps** (runs 39 to 41b). The changes: kept PS5 modules, PS5 textures through the kept-texture compare, and batching of PS5 draws without HTILE. That batching gains nothing in Tetris, because about 31 of 32 draws a frame test HTILE and stay alone. **Next for Tetris:** a study of batching HTILE-test draws (exactness of checking HTILE at record time). **Next for Neptunia:** run 52 through `play.py` (W-HARNESS), measuring the three read changes. **Run 51 (main `c4b9732`, survey off, bus 04, clean): device set-ups fell from 14.5% to 1.5% of submit time, and no draw buffers were made in the battle** (run 49: 1,072 per 10 s). About 1.1 fps, but the CPU load was 48% against run 48's 22%, so not comparable. Batch times: the GPU works about 97 ms a frame (full batches 28 ms each, end-of-pipe batches 1.7 ms), so **the CPU side is the limit**, and reads are 56.6% of it. **Next for speed:** W-TEXREADS ((f) for textures), W-STREAMS (G26, then reading only the used vertex range) and W-TETRIS-FPS (PS5 recompiles both programs every draw). **Tetris Forever (PS5) reached gameplay in run 37:** title, menu, Square, the GAME LIBRARY, Tetris Time Warp, PLAY GAME, Time Warp's title, SINGLE PLAYER, TIME WARP SCORE ATTACK, START, then a falling I piece with its ghost, HOLD, NEXT, LINES, LEVEL, SCORE and TIME. After 30 s with no input, the piece was halfway down and the clock at 00:00:09. That needed the save-data batch, the icon fix and the plain unmount (`9dba441`, `c150530`, `299c6a0`). Presses are held 0.3 s, since the game runs at about 9 fps (not measured cleanly; a Yoshi build was running). It ran on bus 04, and nobody else used the window. **Still open for X9: both titles' speed against the FPS goal.** **Run 48 (on main with the fp32 blend, batching and the zeroing fix; survey off; bus 04): Neptunia's first battle with nothing refused.** Purple Heart's shadow shows for the first time (by eye; no console picture). About 1.2 fps in the battle (97 flips in 82.5 s; run 47 was about 0.6 fps with draws skipped). Shares: reads 48.6%, device set-ups 14.5%, batches 13.8%, not listed by the renderer 21.7%. No input that wasn't ours. **Next for speed:** W-BATCH explains the set-ups and the unlisted share; the next battle run uses main with (c). Tetris run 36 is next. The plan's line is "first controllable gameplay at the FPS goal". **Controllable gameplay is reached:** in Neptunia's first battle (run 45, with the draw survey), she runs, attacks, hits and jumps, and Options opens the menu. **Not met:** the FPS goal (about 0.5 to 0.9 fps while other builds run), and drawing without the survey. Run 46 (survey off) stopped while loading the battle, at a float-pair blend. **Run 47 (survey on)** reached the battle. All 5,496 of its refused draws were that one blend (`0x40000504`, export format 4, shader mask `0xf`), from three program pairs. W-TARGETS' fp32 blend (reference-matched from shadPS4Plus and PS4Recomp) covers all of them, and its device tests come next. Run 47's battle share of submit time: reads 46%, draws 24%, textures 9%, buffers 8%, not listed 10%. The same scenario through run-in-place where it's supported (W-R3) isn't done either. Tetris is at its first menu (run 33) and goes for gameplay in run 34. Carriers: W-BATTLE2, W-TARGETS, W-BATCH, W-READS, A6 | — | — |
| W-X10 | launcher integration; docs/03 | `merged` (`26b3f4b`; nxrs side LAUNCH-ENGINES `b9c5bea`), done ahead of X6-X9 at the owner's direction (2026-11-30) | docs/waves/X10.md; docs/03 written; lead reran fmt/clippy/`cargo test` after merging main, and read the captures | Burst Re:Newal (CUSA11712) imported, built (62/62 units, Below Normal) and played from the nxrs launcher; the player window shows the icon, title ID and version and states the stop at `sceVideoOutOpen` (no graphics until W-X6). Unproven: a capture of build progress in the launcher window (the session was disconnected), PS5 sources, Estival through the launcher |
| W-L4 | web lane (on request) | `not started` | — | — |

## Issue list

| Id | Source | What | Status |
|---|---|---|---|
| W-FLWIN | owner (2026-12-11): "fix the crashing, fix the stuttering and get us to as close to 60fps as possible on this hardware and fix the graphical issues like textures not loading", studying PS4Recomp, rps5e, rpcsx and Kyty (cloned under `D:\Projects`) | inFAMOUS First Light on Windows (`E:\Games\PS4\DUMPS\inFAMOUS-First-Light\CUSA00575`, build `games\FirstLight`). At `3cca0c78`: 95 frames, then a stop at 6.3 s, "a draw reads 0x21dfe000 bytes at 0x848022000" (draw command buffer 6), or an access violation about 7.6 s in; opt-in `wave_f64` crashes (access violation) before and after `1f98fb41`; macOS: 6.3 fps on the pier with picture defects (docs/20, GFX-FL). Worktree `D:\Projects\psxrs-flwin`, branch `wave-flwin` from `3cca0c78`; bus 02 for correctness runs, bus 04 for speed runs; wave doc `docs/waves/FLWIN.md` | open. Round 1 merged 2026-12-11 (wave-flwin): the 7.6 s access violation and `wave_f64` were one invalid binary64 module; the 6.3 s stop was a 542 MiB storage buffer across two sections (views now placed at guest addresses so neighbouring sections form one run); 25 of 216 modules invalid, now all validate; lane ranges ≤ 8 MiB copied through device-local scratch, images and memory pooled. Seen on bus 04: title 34 fps (median 29.1 ms, p99 33.5); `firstlight-play` 175/175 twice; pier 5.2 fps (median 202 ms), time in the Windows write watch harvest (no Windows clean-range tracker yet). Round 2 merged 2026-12-11 (`cf559dc2`, Opus): measured plan in FLWIN.md R2; A2 stopped runs end clean; A1 `VK_EXT_device_fault` report at device loss; C2 draws copy read-only buffers ≤ 64 KiB on a discrete card; C7 lane ranges crossing the 256 MiB import grid get their own import; C4 per-stripe "all armed" bit in the tracking block (Windows; relinked packages need the new host). Seen on bus 04 (`firstlight-play` 240 s): title 34.4 → 44.2 fps (median 29.0 → 22.0 ms); boat cutscene 4.9 → 5.8 fps (median 130 → 98 ms, worst still 2.9 s); pier has two states on one route, light 11.8 → 18.8 fps, heavy 5.1 → 7.8–8.1 fps. B1 start-up stalls diagnosed: device imports of about 7 GB in 256 MiB pieces (`NtGdiDdDDICreateAllocation`). Next: C3 per-draw cost (draw packets, bindings 11–15 ms each, pool takes 7–11 ms at the heavy pier), C5 packet runs, C6 second recording thread, B1 import stall; picture (seen, bus 02 captures): face drawn apart from the hair (D3, predates round 2, frequent), a face drawn black but for eyes and teeth (captures 014/015, cause not separated from C2/C7/C4), pink hair (D2). Round 3 delegated 2026-12-11 from `2436ec65`, two waves: speed (`wave-flspeed`, `D:\Projects\psxrs-flspeed`, bus 04, build `games\FirstLight`, doc `docs/waves/FLWIN-SPEED.md`) and picture (`wave-flpic`, `D:\Projects\psxrs-flpic`, bus 02, build `games\FirstLightPic`, doc `docs/waves/FLWIN-PIC.md`). Picture wave merged 2026-12-11 (`30b91356`): the black face and the face apart from its head were one cause, not a round 2 regression (bisect: every host from `fed38afd` shows it): the Windows run never registered `os::watch::DeviceMemory`, so device writes (skinning dispatches) never reached the write watch and draws reused old vertex bytes (`PSXRS_WATCH_CHECK=1`: 64,130 stale stream uses; after the fix 0). Seen on bus 02: faces whole in the re-run captures; pink hair is the torch's warm light (agrees with GFX-FL); nothing missing or placeholder in 42 route captures. Unproven: pier textures not byte-checked (check mode under 1 fps there); more stream re-reads after the fix (73,310 vs 4,216 "changed"), speed effect for the speed wave to measure. Speed wave merged 2026-12-11 (`16350616`): fine timers only at `PSXRS_LIFT_PROGRESS=2`; read pool by size class (16,384 buffers); mimalloc as the Windows host's allocator (largest gain); compute programs keyed by number; a range bound twice (read and stored) shares one lane scratch slot. Seen on bus 04 (`firstlight-play` 240 s, interleaved, merged base `97d6a648` → `6242e936`): title 47 → 53–54 fps (median 20.6 → 18.5 ms); boat cutscene 6.2–6.6 → 12.8 fps (p95 338 → 129 ms, worst 2.9 → 1.9 s); light pier 17.3 (round-2 base) → 26 fps (median 34.4 ms); heavy pier 10.3–12.0 → 13.9 fps (25 µs a draw, from 41). Device-write fix costs 0.2–0.3 ms a frame. C6 measured unneeded (recording already on its own thread, waiting 24 of 42 samples). Next: the pier needs about 6 µs a draw (a restructure of how a draw's request is built, not more small cuts); 37 µs per dispatch unnamed; cutscene batch waits are image-storing draws read back at once (deferred image write-back); B1 stalls 1.8–2.2 s at 3.4, 6.7, 66 s (driver serialises imports; parallel import disproved; fix is lane imports of only the reached pieces, needs `a8b68717` `v_cvt_f64_i32` on the lane path) and one at 81.5 s undiagnosed. Round 4 delegated 2026-12-11 from `b9c885d8`, two waves: draw (`wave-fldraw`, `D:\Projects\psxrs-fldraw`, bus 04, build `games\FirstLight`, doc `docs/waves/FLWIN-DRAW.md`: per-draw and per-dispatch command-thread cost) and stall (`wave-flstall`, `D:\Projects\psxrs-flstall`, bus 02, build `games\FirstLightB`, doc `docs/waves/FLWIN-STALL.md`: B1 import stalls, `a8b68717` on the lane path, deferred image write-back, the 81.5 s stall). Stall wave merged 2026-12-11 (`1e57cc77`): the 4.6 GB start-up import was the lane path's (not the wave model's); lane dispatches now import only the pieces they reach; `a8b68717` runs on the lane path with SPIR-V doubles where `shaderFloat64` exists (refused by name elsewhere); one view per section; guest memory imported ahead by a paced worker (no import after about 10 s); detile in bands on 8 threads; texture uploads not waited for (8 slots). Sparse buffers disproved (RTX 5090 sparse allows only device-local type 1). Seen on bus 02 (240 s, interleaved): 6.7 s stall gone; start-up 2.0 → 1.8–1.95 s (merged into one at about 5 s); loading 1.9–2.1 → 1.1–1.6 s; shot change at 81.5 s 2.1 → 1.7–2.1 s (847 ms compute burst of about 3,600 dispatches is the floor); frames over 250 ms 31/54 → 21–23; cutscene unchanged (12 fps, batch waits 2.0 s / 10 s). Side finding: the wave model's software `v_fma_f64` is wrong in 2 of 64 lanes (lane path matches the host). Next: deferred image write-back (needs read-arming in the runner's write watch plus a host message), the per-dispatch device cost of small dispatches, start-up pinning. Write-back wave delegated 2026-12-11 from `873aa611` (`wave-flback`, `D:\Projects\psxrs-flback`, bus 02, build `games\FirstLightB`, doc `docs/waves/FLWIN-BACK.md`). Draw wave accepted and merged 2026-12-11 (`docs/waves/FLWIN-DRAW.md`, with origin/macos FAULT-FL, FPS2-FL, DEV3-FL, DEV4-FL merged first): copied storage buffers through the write watch (86–94 % shared at the pier), dispatch programs kept by address (100 %), kept ranges in a hash map, one module object per distinct SPIR-V, T# set-up kept across draws; draw-stage reuse disproved (68 % reuse, proving it costs what the load costs). Seen on bus 04 (240 s, interleaved, merged tree): command-thread work 19.9 → 15–16.5 µs a draw; title 34 → 47–50 fps; light pier 23 → 24–26 fps; heavy pier 12–16 fps (23–30 µs a draw of whole frame); cutscene unchanged (12 fps). 60 fps at the heavy pier needs about 6 µs a draw, so per-draw trimming is not the route there. Command thread now: 25 % waiting at a buffer's end for compute runs, 10 % in dispatches waiting for the recorder to submit live-read draws. Next: hand a dispatch's submission to the recorder's queue (or send only when its stores reach a live-read range); the 37–44 µs dispatch itself. Reference study merged 2026-12-11 (`docs/waves/FLWIN-REF.md`, designs only, the reference is GPL-2): ranked next work is range-based barriers between dispatches in place of one after every dispatch, labels waiting only for the work queued before them, a second thread building bindings off the PM4 thread, dispatches recorded by the recorder in the draws' stream, guest buffers cached in device memory; check the mode-2 fast-clear draw `renderer/targets.rs` refuses. Reference wave delegated 2026-12-11 to the study's agent from `176d1dd6` (`wave-flref`, `D:\Projects\psxrs-flref`, bus 04, build `games\FirstLight`, doc `docs/waves/FLWIN-REF.md`). Write-back wave accepted and merged 2026-12-11 (`docs/waves/FLWIN-BACK.md`): deferred write-back not built (First Light makes no draw store to guest memory: 0 in 380 s); draws that store only to render targets are recorded with their batch (the storing pass 4,761 → 28 ms of device time per 10 s); GDS in device-local host-visible memory; a read-only range copied earlier in an open lane run is bound again from that copy. Seen on bus 02 (240 s, interleaved): cutscene 12.7 → 16–20 fps, batch waits 2.2 s → under 0.3 s per 10 s; shot change 1.7 s → 0.73–0.86 s; loading screen 21.6 → 46 fps; start-up and loading stalls unchanged (the game's own loading plus 214–268 MB of new textures). Lead decision: enable `fragmentStoresAndAtomics` / `vertexPipelineStoresAndAtomics` when supported (pixel programs store without them; given to the reference wave). Open: multi-second frames late in the route where the game submits nothing (7.1 s, 9.7 s), not diagnosed; `wave_gds` device tests fail at their fixture (`MapViewOfFile3`), not checked on base. Reference wave accepted and merged 2026-12-12 (`docs/waves/FLWIN-REF.md`): R1 (no barrier between a run's dispatches), R2 (labels wait only for a later write to their bytes) and R4 (a dispatch does not wait for live-read draws to be submitted) each measured alone on bus 04 against a base on the same tree, no change in any scene, all three reverted; R10 (mode-2 fast-clear draw) never occurs on the route, closed; kept: store features enabled when supported, `PSXRS_DIAG_RETIRES=1` names each compute-run wait's cause. Base `e8802410` (240 s): title 53 fps, cutscene 19–20 fps, heavy pier 17 fps; heavy pier frame is the command thread's per-draw work (15.3 µs × ~2,600 draws ≈ 40 ms of a 57 ms median), compute waits under 1 %. Next: R3, draw bindings built on a second thread; the cutscene's ~900 ms per 10 s compute waits broken down with `PSXRS_DIAG_RETIRES=1`. Binding-thread wave (R3) delegated 2026-12-12 from `b94f067b` (`wave-flbind`, `D:\Projects\psxrs-flbind`, bus 04 timing, bus 02 pictures, build `games\FirstLight`, doc `docs/waves/FLWIN-BIND.md`). Binding-thread wave accepted and merged 2026-12-12: B1 kept, the command thread works out a draw's targets, state and programs at its packet and hands the draw to `gpu-binds`, which reads guest memory and builds the bindings (memory lent for one submission, `platform/lent_memory.rs`; drained before every packet that writes guest memory or waits and at each submission's end; `PSXRS_DIAG_BIND=0` turns it off); the executor's ordered memory is per submission. Seen on bus 04 (base `737448e2`, 8 runs interleaved): command thread 18.2 → 5.7 µs a draw; heavy pier 17.3–17.7 → 19.9–22.0 fps (median 51–60 → 39–47 ms); cutscene 1,400-draw state 19.7 → 22.4 fps; title 54 → 54.5; picture the same on bus 02. The second thread is now the bottleneck at 13.2 µs a draw. Cutscene compute waits: 39 % host reads of a run's stores (now the second thread's), 35 % reads where a queued label or copy writes, 16 % label landings, 10 % the run limit. Lead's note: a panic inside a submission would unwind past the drain (production code has none by rule). Next: R5, guest buffers cached in device memory, to make the second thread's reads cheaper. The rest of the reference plan (R5 device-resident buffers, R6, R7, R8, R11, R12) delegated 2026-12-12 to the study's agent (`wave-flvram`, `D:\Projects\psxrs-flvram`, bus 04 timing, bus 02 pictures, build `games\FirstLight`, doc `docs/waves/FLWIN-REF.md`). Round 3 accepted and merged 2026-12-12: the binding thread's 13.2 µs a draw is 57 % write-watch looks, 13 % byte copies (cdb profile); R5a (look path without per-draw lists), R5c and R5c' (unchanged answers kept across draws; exact, 0 disagreements in 8.5 M uses, but slower) and R5b (kept storage buffers bound from device memory) measured neutral or slower and reverted; R6 already in the tree; R8 not detiling (stalls are looks 2.3 s and descriptor reads 1.8 s, texture bytes 80 ms); R11 nothing on First Light (no wave-model program; subgroups fixed at 32); kept: R7, a draw records pipeline, scissor and blend constants only when they differ in its pass (title +1–2 fps), and R12, `PSXRS_DIAG_RETIRES=1` names the packet behind each compute wait (the rest are indirect draws reading GPU-built arguments, ~1 % of the cutscene). State: title 53–55 fps, cutscene 22–23, light pier 34–37, heavy pier 20–22. Lead decision on the agent's question: lever 1 (one texture look a frame) is declined, docs/09 §6.2 rejects cross-draw unchanged shortcuts (fresh pointer with a stale texture); next are lever 3 (the binding thread split into two pipelined stages, looks then reads and recording) and lever 2 (indirect draws executed on the device). Round 4 merged 2026-12-12 (doc only): lever 3 came from macos BIND-FL and was measured on Windows (merged `e0a03431` vs `f5c078ea`, bus 04): binding stages 12.8 µs → ~8 µs a draw each; light pier 37 → 42–46 fps; cutscene 22 → 23–26 fps; title ~52; heavy pier not reached in the merged runs. Lever 2 not built (cutscene compute waits are 1.3 %, indirect reads ~0.7 %). Open: dispatch cost 29–34 → 40–69 µs since the merge (DEV6-FL's split lighting kernel suspected, unchecked); one merged run with 8 frames over 250 ms and a 2.2 s cutscene frame. The reference plan is complete. Round 5 (fixes for those, plus WAIT-FL's hold and join measured on Windows) delegated 2026-12-12 to the same agent (`wave-flfix`, bus 04). Movie wave accepted and merged 2026-12-12 (`docs/waves/FLWIN-MOVIE.md`): First Light's films were refused on Windows (no sceVideodec decoder); now decoded by Media Foundation's H.264 MFT behind the same host interface, display-order wrapper skipped for it (`VideoDecoder::display_order`). Seen on bus 02 (`firstlight-movie`, 182 s, exit 0): boot film 367 units and the therapy cutscene 1,594 units each became pictures at the film's pace, no refusal; decode median 8–10 ms, p95 24–28 ms a picture. Open: film audio sync not measured; hardware decode (D3D11 device manager) if load starves it. macos WAIT-FL merged the same day. Round 5 accepted and merged 2026-12-12 (wrapped up at the owner's call after 5 h): macos FEED-FL makes WAIT-FL's hold and join MoltenVK-only (Windows pier ~1,300 draws 29.6 → 32.6 fps, light pier 39.5 → 42.8, cutscene 25 → 26; heavy pier 23–24); dispatch-cost rise explained (13–16 µs waiting on the binding stages' backlog; DEV6-FL's cut neutral, kept); WaveFlight lock release and a freeing thread disproved; heavy pier set by the title's one frame in flight. Kept: an always-on in-flight record printed on device loss, `PSXRS_VIDEODEC=0`. **Open, a crash:** device loss about 1 run in 10, 20–27 s in after the splash; NVIDIA TDR; all four reports stop in one 13-draw batch after a finished lane submission, suspects 7 skinned depth draws (vertex module `67899446`, guest `506f6d8a`/`fb2b730d`, three storage buffers), no loop; timing-dependent, inferred host-side race (bones read before written). Next: skip-vertex bisect (~30 runs an arm), `PSXRS_WATCH_CHECK=1` on those buffers, the order of their looks against the storing run's retirement; movie A/B. macos ISSREF merged (MoltenVK-only items; two frames in flight with the Windows lx_hook route from `wave-flhook`, off on Windows, `PSXRS_FRAMES_AHEAD=1`, not yet timed); 8b measured on Windows (pier 33.3 off vs 31.8 on) and reverted on macos |
| W-ABI | owner (2026-12-05): "code changes shouldnt require every game to be rebuilt. we need to figure out why that is and separate code changes from game rebuilds." | Object keys hashed the whole `psxrs_cpu.h` (every helper), the guest bound was a literal in game code, and the compiler identity named its install path, so any runtime or helper edit rebuilt every title. W-ABI (docs/waves/ABI.md, branch `wave-abi`, bus 04): keys cover only the header items an object uses, normalized; cold helpers out of line in a runtime linked at relink; guest base and bound link-time values, per package (PS4 256 GiB; PS5 8.5 TiB span, 1 TiB window); identity without paths. One last full build of Neptunia and Tetris; GTA VI after the merge (GTA agent). **Result:** Neptunia 3 min 10 s and Tetris 4 min 28 s full builds (code 3, protocol 3); speed unchanged (Neptunia combat median 16.63 → 16.63 ms, p95 17.36 → 17.34; Tetris 16.85 → 16.63, p95 17.51 → 17.39; bus 04); cost workloads -0.25%; relink proof: a helper moved out of line and back, 0 compiles each way, images byte-identical after the revert | report |
| G47 | lanes 2 and 3, `20261204-065006-f3-reads` (2026-12-04) | **Neptunia's long stalls have two causes.** (1) Reads-dominated frames (150; about 160 MB of textures and 100 MB of streams re-read per frame after attacks): one written page invalidates the whole kept texture or stream. (2) Multi-second frames outside submit: machine contention from our own parallel lanes (load 53–92%), with thread 1 waiting for a starved vblank/flip; not game, os or runner code (`fed72886`). Shader/pipeline creation is not a cause (F9 data) | (1) open: audit-exec builds page-granular patching of kept textures and streams. (2) no code change; final play runs are made with nothing heavy alongside |
| G46 | lane 2's cond_races probe (`512198b`, 2026-12-04) | **The host mutex implementation (the current default) can starve a lock waiter.** With timed condition waits under about 50 µs, the timed waiter retakes the mutex the instant its time runs out, ahead of a thread already waiting to lock it; the probe livelocked. F6 passes the same case | **closed for the default:** F6 is the default (`12f84112`) and passes the case. It remains in the host fallback (`PSXRS_LIFT_SYNC_HOST=1`) only |
| X9-NEP | lanes 1b and audit-exec (2026-12-04, main `ada3bd98`) | **Neptunia combat median 17.4 ms (about 57 fps)**, 0.7 ms from 16.7. Interpreter 9.86 ms/frame after cut 1 (one batched look per draw) and 16-draw batches; game thread own work about 7.3 ms. Remaining: tracker per-page cost (batched looks 1.54 ms, about 12 ns/page; audit-exec per-block stamps) and the fixed guest window (lift). **Both merged (main, audit-exec):** fixed guest window (lifted code 4.8 to 3.7 ms/frame, own work 7.3 to 6.2 ms; Neptunia and Tetris runs) and block-wise "unchanged" (batched looks 1.54 to 0.73 ms; 0 disagreements over 9 M uses). Measured separately, about 1.9 ms off together; the combined median and the tracker's Tetris regression check come from the final play runs. **Final run (lead, 2026-12-04, `build/play/20261204-162128-final-nep2`, fresh package, bus 04):** real combat reached and drawn correctly, but at 467 s `scePthreadCreate` failed ("lift protocol guest call: ERROR") as a second tutorial opened, and the guest stopped. Combat rows 330–467 s: median 17.0 ms, mean 55.8 fps, p95 31.2 ms (16.7/33 ms bimodal). Not at the bar; one agent owns crash then combat frames (docs/waves/X9-NEP.md). Tetris regression on the same code (`build/play/20261204-163029-final-tetris`, fresh package, bus 02): 315 s, all steps, no anomaly, median 16.7 ms, p95 18.0, mean 59.4 fps, play and restart drawn correctly. **Merged (X9-NEP agent, docs/waves/X9-NEP.md):** crash = guest thread ids never reused (255th thread refused at LX_THREADS); ids now reused. 33 ms frames = flip pacer waiting a second tick after a late completion; now counts vblanks, and the ini fps limit sleeps on a high-resolution timer. `build/play/20261204-180853-nep-final2` (bus 04): no crash past the 2nd tutorial, all 297 steps; combat 330–467 s median 16.76 ms, mean 59.3 fps, p95 17.7, worst 60 s 59.1. Tetris `20261204-180217-tetris-nep2`: 59.93 fps, p95 17.4. Left: about 1 ms of serial frame work (thread 1 ~7 ms + interpreter submit ~8.5 ms, reads 4.1). **Merged (NEP2, X9-NEP.md §3):** CPU flips complete by the flip rate as on the console (presents stay in order; `PSXRS_CPU_FLIP_IN_ORDER=1` restores the old order), and unmap/protect wait for queued GPU work. `build/play/20261204-192759-nep2-final` (bus 04): all 297 steps, no fault, combat 330–467 s median 16.64 ms, mean 59.88 fps (vblank ceiling 59.94), p95 17.3, p99 17.6. Tetris `20261204-191828-tetris-nep2`: 59.97 fps, p95 17.3. Packages relinked to dist. Watch: a few ~200 ms guest-side bursts per run (in the baseline too), cause unknown | done: Neptunia and Tetris at 60 |
| LAUNCHER | owner (2026-12-04): "we need a launcher for psxrs. maybe clone the nxrs launcher and update the branding and change the default color to our blue. then get a gif of that like we have for nxrs" | psxrs launcher ported from nxrs `src/launcher` (origin/main), psxrs branding, Blue accent default (dark `#6fa8ff`, light `#1f5fbf`; lead's pick, no psxrs blue existed), driving `psxrs-build`; then the README hero GIF of it (README-GIF wave, as nxrs's). docs/waves/LAUNCHER.md. **Launcher merged** (`launcher/`, own workspace; `dist/psxrs/psxrs.exe`; CI job `launcher`): Add game → Build → Play verified with Tetris (scratch data, bus 04); lead read the shots (PSXRS wordmark, blue accent, build progress, title screen). Play through the launcher with sound needs a connected desktop (G49). **README hero GIF merged** (docs/waves/README-GIF.md): 960x592, 12 fps, 36 s, 9.2 MB; library → Build (sped up) → Play for Tetris then Neptunia, into Tetris play and Neptunia combat; captured with the launcher's `--record` and the player's `game-shot` (session disconnected), game segments from later launcher Play runs of the same builds; lead read the decoded contact sheet | done |
| W-GTA6 | owner (2026-12-05): "see how far we get with gta6, what breaks and what we need to fix. then create a plan and execute." Worktree `psxrs-gta6`, branch `wave-gta6` from `658cf6eb`; bus 04; package `target\packages\gta6-slots` | Build 1 (dist tool, 24 jobs, WMI launch): exit 0 in 59 min 24 s, 325,024 functions, 34.8 M instructions, 2,347 units, 0 unlifted jump targets. Runs: stopped at `sceKernelReserveVirtualRange` (implemented in-wave, protocol 3); then the game's own `ud2` after a fixed reserve at `0xfa00000000`, past the 256 GiB lift guest window. Plan in docs/waves/GTA6.md (12 stops; only the window needs a full rebuild of every title). Follow-ups roll into this row. The window moved to W-ABI (bound change reverted, `46734584`); GTA VI builds once after W-ABI merges, and no GTA VI run until then. Relink-only since (crates/os, unit tests each): `sceKernelMtypeprotect`, `sceKernelMlock`, APR file ids (8 resolve forms, stat, size), APR command buffers with a host engine (reads, address/counter writes, counter waits, results, waits by id), 14 AGC measure functions. Regression on bus 02 with protocol 3 (Tetris and Neptunia relinked, then restored from `-pre-gta6`): tetris-play 60.0 fps, neptunia-play 59.6 fps, pictures read. Batch 2: `sceAgcDcbStallCommandBufferParser`, `sceAgcSetNop`. Batch 3 (relink-only, crates/os + crates/gpu, unit tests each): AGC jumps (call/chain), conditional execution, rewinds and their patches, with the gfx10 run following calls, returns, chains, skips and rewinds; index count, listed (`DRAW_INDEX_2`) and indirect draws (arguments read when the draw runs), indirect bases, dispatch builders, direct register setters, acquire-engine and end-of-pipe data patches. Dispatches stop by name (no device compute on the gfx10 queue yet); DmaData, fused shaders, the ACB set and `SubmitAcb` owed (handover in the wave doc). Merged gameplay-60fps (W-ABI, `a5ffb9a8`) as `e938a2a2`. Regression on bus 02 with the merged host (packages relinked from kept objects after backups, then restored): tetris-play 60.0 fps over [170, 480] s, p99 17.60 ms, 0 stalls; neptunia-play 59.5 fps over [300, 600] s, p99 17.62 ms, 6 stalls over 100 ms (dist build running alongside); sheets read, pictures correct. GTA VI build 2 (new layout, merged host) started 05:32. Batch 4: DmaData, the ACB set, `SubmitAcb` on per-queue compute state, fused shaders, TF ring, timed rwlocks; build 2 failed at the part link (lld takes no verbatim `\\?\` folder; fixed, a failed link names its command); build 5 linked (six parts, the W-ABI layout proven on a real title). Runs on bus 02 then past: PS5 module ids, NpEntitlementAccess, Coredump, Setguardsize, `param.json` app parameters, NpManager country/age/reachability/callbacks, a loader fix (code a RIP-relative `lea` takes is a demand root; build 6, 1,226 s), PS5 PlayGo `plgx`, `/download0`, VideoOut output status and blend space, `sceKernelVirtualQuery` over direct mappings, R8G8B8A8 display buffers. **GTA VI now stops at 5.8 s at `sceAmprAmmGetVirtualAddressRanges` (AMM; the runner must map past its 1 TiB window)**; handover in the wave doc. Regression (packages backed up, relinked, restored): neptunia-play bus 02 59.7 fps over [300, 600] s, p99 17.60 ms; tetris-play on bus 02 measured 55.9 then 29.8 fps (the display card), so A/B on bus 04: dist host 60.0 fps, branch 60.0 fps (p99 17.62/17.60 ms, 0 frames over 33 ms); sheets read, pictures correct. Batch 5: the taken-roots rule tightened to gaps of the proven code (census: Neptunia would have gained 14,175 roots, 14,174 past the code; now 1; Tetris 0; GTA VI 26); AMM (window 512 GiB at 8 TiB, GTA VI reads only the start; GiveDirectMemory into an automatic pool; MapAsPrt/UnmapToPrt/AllocatePaForPrt on an AMM engine mapping through `os::mapper::GuestMapper`; the runner commits past its 1 TiB window, the host mirrors the AMM window); then the run's stops: `.` in VFS paths, RELEASE_MEM clock writes, depth clipping off, polygon mode, `s_lshl_b64`, gfx10 dword buffer loads. **GTA VI now stops at its first vertex program's V# built in registers (shader discovery), and its watchdog ends the run at about 36 s**; handover in the wave doc. Regression bus 04 (backed up, relinked, restored): tetris-play 59.8 fps, neptunia-play 59.7 fps (p99 17.61 ms); sheets read, pictures correct. Batch 6 (host-only, no GTA VI rebuild; shader, gpu, os, unit tests each): V#s and S#s built in registers followed through the program and worked out by the draw (`BuiltResource`); flat inputs (`v_interp_mov_f32` P0, `FLAT_SHADE`); gfx10 SOPK, `s_bfm_b32`, `s_load_dwordx8`, 64-bit literals (bit 31 clear), pointers in VCC, `image_sample_a`; cache-flush events, red-first display targets, rectangle lists unculled (AnyPS5's rule); `pthread_get/setschedparam`; TextToSpeech2 (EOPNOTSUPP), Share, ContentExport, ContentSearch, ContentDelete. **GTA VI no longer stops: 60 s of flips at about 27 fps, no fault, but a black picture; the main thread waits in `sceKernelWaitEventFlag(0x18f)` from about 6 s** (next: who sets it); AMM window not yet mapped into, so its reach is unrecorded. Regression bus 04 (shared change: the shader translator; backed up, relinked with 0 compiles, restored): tetris-play completed, 59.8 fps over [170, 480] s, row medians 17 ms, 0 refusals, sheets correct; neptunia-play completed, 59.8 fps over [300, 600] s, 0 refusals, pictures correct, but its battle load (a Black Heart tip screen) lasted from 294 s to about 565 s at 60 fps with the machine idle, where earlier runs loaded in about 40 s (Purple Heart tip); a repeat was ended at 148 s when its window was closed (focus 1, the owner at the machine), so whether this batch slows that load is unproven. Batch 7: Neptunia's load rerun on bus 04 with the batch-6 host (relinked, then restored): 34, 117 and 85 s against 44-53 s for the batch 3-5 hosts and 16-42 s on 2026-12-04, so the 283 s was not a one-off; the game waits with flat memory (main thread in `sceGnmSubmitDone`/`sceKernelWaitEqueue`, eight workers in `nanosleep`); not bisected (lead, owner's direction: no Neptunia/Tetris runs from this wave); numbers in the wave doc. GTA VI: the 0x18f wait is a job barrier (last job sets the flag) and was a start-up race: every run since 11:07 (the batch-6 host's too) passes it. Fixed since (relink-only, unit tests each): a window close stops blocked waits (DONE instead of the handle), AMPR failures named, `scePadIsRemoteController`, `scePadSet/GetTriggerEffect(State)`, IME keyboard open/close/update, `sceAppContentTemporaryDataMount2`. **GTA VI now stops at 6.8 s at `sceAudioOut2Initialize`** (AudioOut2, 19 functions, next) | docs/waves/GTA6.md | docs/waves/GTA6.md | **in progress.** Plan realigned 2026-12-08 (owner: pause, research, plan): docs/waves/GTA6-PLAN.md. 30 fps standard; no run has reached player control yet (stops at 411-700 s); the loading screen holds 29.9 fps; diagnostic list p25diag has 657 refusal lines (dispatch programs that don't compile 480, check refusals about 70, draws about 75); packages WP0 (untruncated refusal text, green merged gates) to WP9 (long tail by hash). `main` is `f0bcf3cf` |
| LIFT-1 | audit-exec, LIFT-SPEED.md (merged `7e0fed52`, 2026-12-04) | **Lift speed, first batch:** `-O3 -march=x86-64-v3`, flag liveness (calls and returns per the SysV psABI; `PSXRS_LIFT_EXACT_FLAGS=1` for exact mode), MXCSR loaded once per thread, inline trace check. Neptunia combat thread 1: lifted 15.2 → 4.8 ms, runner 2.9 → 1.5 ms, own work 19.0 → 7.3 ms; frame about 18.9 ms. Also fixed: `vaddps` NaN operand order (inline asm). Tetris regression check passed. Packages now require AVX2/BMI2/FMA | done; next: fixed guest window (item 2) |
| G51 | owner (2026-12-05): "psxrs should be able to read pkg files" | **PS5 packages aren't served in place at run time.** `lift_run/app0.rs` returns no `/app0` for `SourceKind::Pkg5` ("A `\x7FFIH` package source is not served yet"), so a PS5 title must run from an extracted folder (GTA VI: 541 GB folder against a 202 GB `.pkg`). PS4 packages are read in place (`os::PackageMount`). W-PKG5's reader (FIH, PFS, NAPS, Kraken) is used only for build-time extraction | open; separate from W-GTA6 (owner: "thats a separate issue from the recomp") |
| G52 | W-GTA6 picture track, runs n3/o3 (2026-12-06) | **The runner's view log holds one entry per separately mapped section, and GTA VI keeps about 57,000 live.** The 65,536-entry log filled at 702.7 s in n3; two AMM `AllocatePaForPrt` maps were answered "placed at 0x0" and the story load hung silently. o3's growth lines: every entry live, none awaiting the host, none free. Raised to 262,144 (`b850a3ae`), which holds the bound for 64 KiB AMM pieces (13.5 GiB / 64 KiB ≈ 221k) but not for 16 KiB pieces; a failed commit now names its step, the system error and the log's counts | open: raised and bounded for GTA VI; structural follow-up is one section per 2 MiB granule with pages committed inside it, so entries scale with granules (changes decommit; not started) |
| G53 | W-GTA6 shader track, batches 12-16 (2026-12-07) | **Shader and dispatch-check rules that copy a reference, not a console measurement of ours** (`reference-matched`, per the "no invented evidence" rule). Full table with file and line in docs/waves/RDNA.md, "Reference-matched rules, in one place": `ds_*_addtid` address (rps5e `memory.rs:311`, AnyPS5 `SharedMemoryInstructions.cpp:302`); a literal as a 64-bit scalar operand (AnyPS5 `SubwordPacking.cpp:17`); 16-bit interpolation fields (rps5e `interp_f16`); an SDWA 16-bit result (rps5e `write_vgpr_half`); V# range checks 0 to 3 and the stride-times-count footprint (rps5e `shader/memory.rs`, `pipeline/sharps.rs`; shadPS4Plus `resource.h`); buffer stores and loads by format (rps5e `memory.rs` `format_store`, `convert.rs`, `buffer_format`); the `_a` S# reserved bits (AnyPS5 `ResourceTracker.cpp:302-335`); a 2D-array access over a plain 2D T# is the 2D access (rps5e RDNA2 measurements); undrawn-level, HTILE and DCC start rules (AnyPS5 `DepthSurface.cpp`, `State.cpp`). Open assumptions that no reference measured (thread-private LDS does not wrap, a loop that ends has every lane leave once, wave 64 is two subgroups of 32, racing writes to one texel, `v_ldexp_f32` saturation, `v_movreld` of an unwritten register) are listed beside it | open: confirm each against the console when one is measured; none is claimed as console-measured |
| G50 | W-GTA6 picture track (2026-12-05) | **File reads are served one at a time.** GTA VI's story load issues about 1,500 small scattered reads per 10 s from E: (a USB hard disk, 9.3 ms per random 64 KiB read, 146 MiB/s sequential, measured), spending 9.9 of every 10 s waiting; a console keeps many requests in flight | open; in the W-GTA6 picture queue (parallel reads) |
| G49 | LAUNCHER wave (seen, 2026-12-04) | With no audio device (owner's session disconnected), a launcher-started player stops at `host audio waveOutOpen: MMRESULT 2` instead of playing silent; a player started with no arguments has no way to ask for `--silent-audio` | **closed** (README-GIF wave): no output device at start, or a device lost mid-run, plays silent and says so in the log; other device errors still stop by name; tested |
| G48 | lane 3's standing check (`20261204-082238-stand-tetris`, main `b02144c`) | **Tetris hangs at start-up: no frame in 300 s.** Threads 1, 3 and 4 sit in F6 condition waits that are never signalled (value 0, seen 0); thread 2 polls `QOQtbeDqsT4`. No fault; quits cleanly. Likely F6 (merged `12f84112`, verified only on PS4 Neptunia) missing a PS5 path. Same check: Neptunia combat 42.1 fps (median 23.1, p95 27.3, p99 31.9 ms), 21 frames over 100 ms in 285 s, 1 reads stall | **cause found and fixed (lane 2, `61ebb033`, merge pending):** F6's map lacked the PS5 POSIX `pthread_cond_signal` alias (`2MOy+rUfuhQ`), so Tetris's signals reached os's record and F6 waiters never woke; Neptunia signals only through `scePthreadCondSignal`. A guard test now asserts F6 maps every os alias of the calls it answers. Hardware: Tetris about 60 fps (median 16.8 ms) with F6 on. Closes after the gate and a Neptunia regression run |
| G45-closed | lane 1 (`59c51a7e`, merged `b02144c0`) | **Closed:** the draw counts were a race in the test, since F4 records draws on the recorder thread. The test now checks label order, batches per write, all draws recorded and pixels. The device suite passes 1,507/0 | closed |
| G45 | lane 1's device_batch_label run (2026-12-04) | **`device_batch_label` fails on main** (`7e251c4`): it sees `[(3, 0), (0, 0), (0, 2), (0, 0)]` where `[(2, 1), (1, 0), (0, 1), (0, 0)]` is expected. Lane 1's batch split (merged `89adc29`) fixes the batch half; the draw counts (3 and 0 for 2 and 1) are still wrong | open; carrier: lane 1 (gpu executor), after F1 |
| G44 | lane 2's Neptunia profile (2026-12-04, `20261204-033224-p1-neptunia-profile`) | **Neptunia stopped on its own abort trap at 337 s**: `int 0x44` at `0x14204ec36`, reached from `0x1420001e8`, with no message from the game first. Sustained combat; package relinked on main `4711c91` (S7a mutex path, G43 teardown fix); sampler on. Seen once. The same trap appeared in bring-up when an import answered an error | open; lane 2. **Diagnosis so far:** it's libc's malloc lock release. `scePthreadMutexUnlock(mstate+0x378)` returned nonzero on thread 1, and the guest asserts with `int 0x44`. `0x1420001e8` is the unlock PLT entry. G43 is ruled out (no thread had halted). S7a (the image answers unlock) is the prime suspect, although no defect was found in source; this run also had the sampler suspending thread 1 about 600 times a second. Next: error-path logging on both sides, then one rerun, plus one with `PSXRS_LIFT_MUTEX_HOST=1` if needed. **2026-12-04 runs:** image-answering (417 s) and host-answering (550 s), both sampler-on, neither trapped, with 0 refused unlocks. Totals: 1 trap in about 70 min of image-answering combat, 0 in about 9 min host-answering, so S7a is neither confirmed nor cleared. The refused-unlock logging is merged (`4a24558`) and acts as the standing watch; no more dedicated runs. **Caught 2026-12-04 (`20261204-045521-gyA1`, bus 02):** thread 3's unlock of libc's malloc lock (mutex `0x800000000`) was refused EPERM by the image because the lock word read 0 (no owner) while the guest held it; the host never answered. Frames fell from 60 to 0 over 213–259 s and thread 3 asserted. **Cause: S7a's image/host lock-word protocol.** **Closed:** S7a has been deleted, and F6 (one owner record per mutex and condition in the runner, `WaitOnAddress`) is the default, merged as `12f84112`. The F6 Neptunia run (`20261204-061411-f6-neptunia-2`, 560 s) had no refused unlock, no halt and no stall. Up to 32 refused unlocks are still logged as the watch. `PSXRS_LIFT_SYNC_HOST=1` falls back to os |
| G43 | lane 1's Neptunia A/B, run B2 (2026-12-04) | **A guest thread faulted during quit:** thread 82 hit a host access violation at 307 s, after the quit command and after presentation detached, but before `DestroyWindow`. Seen in 1 of 2 runs with S7c/S7d, and in 0 of 2 without. Measured rows end before it | open; carrier: lane 2. **Not caused by the S7 cuts** (lane 1 diagnosis, `2e8e045` X9-PREPARE.md): a runner-process teardown race. Thread 82, a `ThreadPool3` worker parked in `scePthreadCondWait`, was still running when `DONE` and `stop_threads()` ended the guest threads; the fault is a runner-side read (`0x10ff8c8`) inside a system DLL. The runner is identical with and without the cuts, so the cuts were merged as `b51978c` |
| G42-update | audit-exec F8 (`e2d3f5d`, merged `5e3a741`) | Neptunia refused programs **21 → 16**: `s_brev_b32`, `v_cvt_flr_i32_f32` and `v_mad_u64_u32` (gfx7 carry form) implemented. The 9 untyped V#-format load programs need the PS4 draw path to pass each draw's buffer format (lane 1, after F1) G42 stayed open for those. **Then (lane 1, `72d9b510`, merged `aeb0ad01`):** V#-format untyped loads are implemented. In the Neptunia correctness run (`20261204-071937-f4b-nep`) no program refused its format and nothing else refused. The route has no sky scene, so the sky programs' pictures are unseen; G42 closes when longer play shows one |
| G42 | docs/11 R1 (lane 2, `271f363`) | **Neptunia: 21 of 591 shader programs refused** (14 graphics: 9 untyped V#-format loads, mostly sky programs in `skyvs.cat`/`vshader.cat`, `s_brev_b32` ×3, `v_mad_u64_u32`, `v_cvt_flr_i32_f32`, imgui `image_sample`; 7 compute). None is drawn on the current routes (a refusal stops the run). Tetris: every graphics program compiles. List in docs/waves/X7.md "R1" | open; stop risk for C4 (longer play); R2 implements them when a route reaches one |
| G41 | X9-CONTROLS live Tetris | Last hard-drop probe observes +8 settled cells instead of +4; two pieces land, strict single-piece verifier correctly stays inconclusive. Input repetition/capture latency/game behavior not yet distinguished. | **closed** (lane 3 C1, `ba89bc2`, 2026-12-04): 30 of 30 drops landed exactly, with 10 line clears confirmed and Hold on R1, using re-capture after each drop until the settled cells stop changing. The run stopped at 434 s when Time Warp switched to a Game Boy-style board the reader can't see (C4 decides the sustained mode). Cause: the harness board reader, not input. The hard drop's fading trail was read as settled cells: 23 of 34 landings had extra cells, at both 0.15 s holds and 0.05 s taps. The player now re-captures until two captures agree (`ef68d72`). Same run: 34 pieces placed, 9 line clears confirmed, Hold on R1. Closes when the next C1 run shows exact landings |
| G40 | BATCH/P03/P04 title runs | `VK_ERROR_SURFACE_LOST_KHR` can be logged near window shutdown while the harness reports exit0. P04 error follows the 350 s block; quit/window closure at 360.02–360.05 s, but the error is untimestamped, so order/cause is unproven. | **closed** (lane 1, merged `5ed61d1`): close now detaches presentation before `DestroyWindow`, and every step logs a timestamped `close-order` line; errors are still returned. Device fixture: detach .137 before destroy .146. Title quits (lane 3, Tetris "after" and C1 runs, 2026-12-04): detach before DestroyWindow, no surface error |
| G3 | X2/R1 imports | partition complete (GTA 736, zero unknown libraries); HLE bodies unresolved | open; carrier: X5 HLE entry |
| G4 | L2 | wasm SIMD emitted but never executed | open; carrier: L4 when requested |
| G5 | P1 | physical Sony pad button transition unproven | **closed** (docs/11 C5, merged `2a3f1c4`): DualSense and DualShock 4 USB, Bluetooth and short reports, plus XInput, are built byte by byte from SDL3's layouts. Every button, hat, stick and trigger reaches `scePadRead` through the real parsers, source merge and `PadRoute`. Input now matches nxrs `d0849db` (dead zone, PS/touchpad, DualSense rumble mode). No hardware pad is attached to this machine; the owner chose unattended verification (2026-12-03). Remaining nxrs parity (ini mapping, gyro, instant rescan) is lane 2 |
| G6 | audit | lead performance numbers lack committed evidence summaries | convention landed; historical five close on natural reruns |
| G7 | X4-LIFT | conservative code ownership yielded 77,552 unsupported/data-like lift sites | closed by W-X4-LIFT; zero unsupported strong sites |
| G8 | X4-NATIVE | 421 host imports and startup metadata block real native execution | closed by W-X4-NATIVE; evidence in docs/waves/X4-NATIVE.md |
| G10 | X5 real trace | lift had one synchronous import channel and could not service spawned-thread callbacks | closed by W-THREAD |
| G12 | X5 lift trace | lift main loops a libc TLS/dlopen cycle (sixteen `__tls_get_addr` at caller `0x1402189c8` returning the same block under mutex lock/unlock cycles) and issues no further import, while native passes the region; evidence in docs/waves/X5.md | open; carrier: W-BRINGUP. Since the import-return fix (milestone 3) inFAMOUS with `PSXRS_X5_CONTINUE=1` makes 889 calls and idles with threads 2-3 in `scePthreadCondWait`; the `__tls_get_addr` cycle no longer appears (the stack leak may have been its cause). Milestone 4: 70 `__tls_get_addr` calls then 109 more imports including thread creation, but main then idles within 60 s and no SystemService/Net call is reached, short of the X5 parity point (recorded while the stack leaked). Checked (`b2fbba1`): a build without the import-return pop behaves identically (889 calls, same libraries), and X5.md's own bounded lift runs describe this state, so not a regression of W-BRINGUP; which run produced the "seven past `sceSystemServiceParamGetString`" line is open. **Closed 2026-11-30 (W-BRINGUP milestone 5):** with module initializers running and the SETcc/CMOVcc fix, the inFAMOUS continue run no longer loops or idles: 858 calls, then on to `sceKernelOpen("/app0/playgo.pgm")` from libSceFios2 |
| G14 | W-BRINGUP milestone 5 side findings | **fixed (`476cb5d`, W-PLAYER; not run in a title):** `sceSystemServiceParamGetInt` now also answers ids 2 to 5 (Estival asks 3, 4, 5); still open: id 7, and summer time that isn't an hour. The rest of this row is open unless another row says otherwise: the native backend registers no module table, process param or flexible memory; cond/condattr/rwlock/thread-attr handles are still host addresses; flexible memory is never released; a detached thread that returns keeps its attribute record; the lift runner's READ/WRITE requests don't range-check the guest address; the user name differs between `sceUserServiceGetUserName` ("Player") and `sceSystemServiceParamGetString` ("PS4User"); a stale `DONE` source; `lx_trace_dispatch` faults on unmapped memory; class-5 halts don't name the instruction; the new lowerings (`addsubpd`, saturating adds/subs, `sfence`, `crc32`) are checked as emitted text only (now executed in the opt-in probe); the `param.sfo` string reader accepts the integer format code for string keys; dump-tool-layout folders don't serve `/app0/sce_sys`; Burst Re:Newal's and Peach Beach Splash's update packages beside their folder dumps are not layered; Gravity Rush 2 imports `sceKernelLoadStartModule` and ships `sysdata/libSceSecure.prx` outside `sce_module`; `semaphores_count_block_signal_and_delete` failed once under machine load and passed on rerun (a timing-sensitive test); trophy unlocks don't persist (no writable mount); the native backend has no thread-finish request; a PS5 package source has no `/app0` | parked; carrier: W-BRINGUP as the titles reach them |
| G13 | 07-BUILD-PERFORMANCE-PLAN (F1) | W-BRINGUP's uncommitted change adds a function at every relocation target, each running to the next *strong* function (`lift_demand.rs:23-25`), so overlapping demand functions repeat the same code: Estival's C grew 187 MB / 442 chunks -> 983 MB / 712 (chunks to 14.6 MB, ~20 min and 2.1 GB each), the main cause of builds freezing the machine. Fix: bound each demand function by every known root (strong or demand); no instruction emitted twice | fixed in W-BP (merged `89f2464`): every root bounds a demand function; reproduced bringup seeding on Estival gives demand instructions 7.84 M -> 125,749 (ratio 1.00 to unique addresses). **Verified on the real Estival build (W-BRINGUP milestone 1):** C 983 MB / 712 chunks -> 215.6 MB / 73, largest chunk 3.18 MB, clean build 200 s at 4.9 GB peak (never finished before) | closed |
| G15 | W-BATTLE's whole-function comparison | Neptunia's `f_1402e6330` gives different NaN bits from the CPU on 58 of 200 inputs, in both package 35 and the fixed compare code (package 35 also differs on one more). Every vector lane that differs is a NaN in both results. Some stored memory differs too, and it isn't known whether only in NaN bits. The cause isn't known. To check: which operand's NaN an add or multiply keeps when the compiler swaps its operands (a guess) | open; doesn't hold up the candidate build. It can't explain Neptunia's missing draws, because package 35 has it too |
| G16 | W-BATTLE's exit-code gate | `startup_sync::tests::a_condition_wait_frees_and_retakes_its_mutex` (`os`) failed once: `COND_DESTROY` returned `0x80020016`. It then passed 20 of 20 times on its own, and the next full run passed. A possible race is that the test counts a spurious wake-up as a step (not proven). It could be in the test or in the condition wait | **fixed and merged** (`95d3350`; gated, 1,353 passed). Both were wrong. A thread that had been signalled still counted as a waiter until it ran, so destroying the condition straight afterwards was refused, and the woken thread still looked the condition up. Each wait now has its own wake flag. A condition with a thread still blocked on it is still refused. The test could take a spurious wake-up for the wait for the mutex. The original failed 17 of 800 runs under load, and the fix failed none of 800. No title is known to have hit it |
| G17 | W-MODULES' gate | `a_wake_releases_the_count_it_names` (`os`) can hang, which blocks any gate. It hung once, for about 11 minutes. A possible cause, from reading the test (not reproduced), is a sleeper that isn't asleep yet when the only wake comes. It isn't known whether our code could also lose a wake. | **fixed and merged** (`047aed7`, `abba617`; merged as `b93bd7b`; 1,376 workspace tests and 66 cli lift tests passed). The test was wrong, not our code: a wait compares, queues and sleeps under the lock that a wake takes. The test now waits until all three threads are asleep and has a time limit. It passed 800 of 800 runs under load. A test that could hang when a check failed (`sync_cost.rs`) is fixed too. Other waits that could hang were searched for by text, so some may have been missed |
| G19 | A6, from reading the code | `record.rs` starts a new image as zeros only inside its first draw's render area (the smaller of the colour and depth targets' sizes). If the sizes differ, the rest of the larger image is undefined, and a later draw loads it. Ordinary 0 to 1 depth tests without HTILE can already read that. Not tested, and it isn't known whether a game reaches it. A6's -1 to 1 rule keeps requiring HTILE because of it | **fixed and merged** (`a04a8a1` as `70d0e5e`; 1,645 tests passed; the agent's device suite ran with validation and sync validation, 484 tests, only `04441`; 300 scenes matched the base). Every new colour, depth or stencil target is zeroed in full when it's made, before any draw that uses it. That covers PS4 and PS5, and also a target whose first draw is refused by the survey. The old code fails 3 of the 5 new tests, which fill each new image with non-zero values first. A zeroed target never counts as an HTILE full clear. `take_new_targets()` counts how many are made and the time that takes |
| G20 | W-MODULES' full-path test | When guest code called through `FUNCTION` halts by itself (for example, on `ud2` or an unlifted jump), the runner answers with whatever is in `rax`, as if the function had returned. The halt shows only on stderr, so JSON, AvPlayer, NP, NetCtl, AGC and module callbacks can get a made-up result. `INVOKE` (used by `scePthreadOnce`) has the same gap | **closed** (docs/11 §4.7, checked 2026-12-03): `FUNCTION` and `INVOKE` answer `ERROR` when the guest halts (`build/src/lift/runner_transport_c.rs:74-75`, `34ea991`; tests `lift/tests/runner_halt.rs`). Earlier status: carrier W-MODULES. The `FUNCTION` fix (answer its existing `ERROR`) is approved as its own commit, with a check of every user. It changes `runner.c` for every title, and existing packages need a relink to get it, not a full build. `INVOKE` is a separate decision. Neptunia and Tetris must be relinked in separate folders and run before any owner package uses it |
| G21 | W-MODULES, from reading the code | NetCtl and `sceNpCheckCallback` hold their table lock while they call the title's callback: a temporary in a `for` loop's expression lives until the loop ends. A callback that registers or unregisters there would block. Not reproduced | **closed**: merged `112a4e1` (callbacks called without the table lock). Earlier status: W-MODULES may fix it after its build commit, in a separate commit. The rest of `crates/os` needs a search for the same pattern |
| G22 | W-MODULES, from reading the code | The host waits 30 s for a guest function's answer. A longer callback or `module_start` (il2cpp's constructors, perhaps) fails by name while its thread keeps running | open; W-MODULES proposes a limit |
| G23 | W-BATCH, from reading the code | If a flip can't read guest memory (`host/from_memory.rs`), the window can briefly show an unread or partly read buffer before the error is returned. Not tested | suspected, no carrier |
| G24 | W-MODULES, from reading the code | `mmap` rounds its address up, but direct and flexible memory calls pass a title's address on unchanged, and Windows rounds it down to a 4 KiB page. So a title that asks for address 1 could map page 0 | open; W-MODULES still has to send the exact calls |
| G25 | W-BATTLE2's run 46, W-BATCH's reading | Presenting a PS4 flip (inside `sceVideoOutSubmitFlip`) went from 0.5 ms to 190 to 380 ms when another window took the foreground (from 340 to 353 s, then Windows Terminal to the end). Loading frames then took 500 ms each, which is probably the title's own wait plus the slow flip. Nothing in psxrs has a 500 ms limit, and nothing in presenting changed since run 45's host. Not shown: whether the player's window was covered, or what slows the present (possibly the window manager or driver for a background window) | open, no carrier yet (W-PLAYER's area). It needs per-flip times for acquire, copy and present, the present mode, and the window state, then one short window run |
| G26 | W-READS' (b) design | **psxrs enables no Vulkan robustness feature, so a vertex or buffer read past the end of a bound buffer is undefined on the device. The console returns 0 for it.** Nothing shows a title doing this today. Any change that binds shorter buffers (such as (b), reading only the used vertex range) needs `robustBufferAccess2` or a refusal by name first. | **fixed and merged** (W-STREAMS, `377db74`..`29bb1c2` as `cd3e43f`; 1,903 tests passed): `robustBufferAccess2` is on when the device has it, and each stream is bound with its own size, so a fetch past its records reads 0. A 1- to 3-channel float fetch past the records (where Vulkan gives w = 1 and the console 0) is refused by name, only when the draw's indices reach past them. Without the feature, such draws are refused by name. **Each draw now reads only the vertex range its indices use.** 300 scenes matched, and 734 device tests passed on bus 04 |
| G27 | W-BATTLE2's run 48 | **psxrs picked its Vulkan device by the loader's index, and the loader's order flipped around 20:15, so index 1 became bus 02, the card that drives the monitor.** Run 48 (stopped at 263 s), A6's runs 34 and 35, and W-READS' device turn for (c) may have run on it. Their results (screens, stops and pixel checks) don't depend on the card; their timings don't count. | **fixed and merged** (`e27ed37` as `a612014`; 1,789 tests passed): an index counts discrete GPUs by PCI address, as `nvidia-smi` does, so index 1 is bus 04 whatever the loader lists first. The graphics line names the bus. Hosts built before `a612014` must be rebuilt. Every GPU turn checks its own program is on bus 04 |
| G28 | W-STREAMS (seen) | **The console's primitive reset-index enable is never read:** psxrs never restarts primitives, so every index counts. | open; no wave |
| G29 | W-STREAMS (seen) | **Instance step rates (v1, v2) aren't built:** every instance stream steps once per instance. | open; no wave |
| G30 | W-STREAMS (seen) | **An attribute that runs past its record's stride** reads 0 in whole at the V#'s last record, while PS4Recomp zeroes only the dwords past `stride * records`. This predates W-STREAMS. | open; no wave |
| G31 | W-STREAMS (seen) | **A V#'s channel selects aren't applied to vertex attributes.** | open; no wave |
| G32 | the lead's gate of W-HARNESS | **One of `scripts/`'s 31 tests failed once in four runs** (passed on the other three; the failing name wasn't captured). Probably a timing test (the watcher's 2 s or the 30 s looks) on a busy machine. | open; next harness work |
| G33 | W-HTILE's device suite | **A new validation message, `VUID-vkQueueSubmit-pSignalSemaphores-00067`** (4 times, all in `present_in_window`): a swapchain semaphore signalled again before it's waited on. Not traced. | **closed** (P07a, lane 1, merged `5ed61d1`): one render-finished semaphore and present fence per swapchain image, an acquire semaphore per CPU slot, and retirement after the fences. Device fixture with validation: 1,359 presents, 12 sizes, 3 minimizes, 3 swapchain lifetimes, 0 VUID messages |
| G34 | W-AGC (moved here in the 2026-12-02 review) | **The stop panel doesn't show after a stop in a window that has presented frames:** likely cause, from the code, is that the Vulkan swapchain stays on the window and hides the panel drawn with GDI. PS4 runs probably do it too. | open |
| G35 | W-AGC (moved here in the 2026-12-02 review) | **sRGB display buffers:** unorm targets shown through an sRGB display buffer aren't handled. | **closed, no change needed** (lane 1 R4, `41ec2eb`): PS5 targets are UNORM and the display scans stored bytes out as sRGB-encoded. psxrs copies the bits and blits sRGB to sRGB unchanged, which is correct. A device fixture shows a 0x80 grey target and reads 0x80 back from the window. No console capture exists to compare against (W-AGC) |
| G36 | W-MODULES (moved here in the 2026-12-02 review) | **`atexit` with a startup `DT_FINI`** isn't handled. | open |
| G37 | W-READS (g)'s Tetris validation run (2026-12-02) | **Two threads submit to one `VkQueue` at once** (`UNASSIGNED-Threading-MultipleThreads-Write`: the window's `main` thread presenting while `lift-import` submits draws). The queue must be externally synchronized, and `Context` holds a bare `vk::Queue` used from `graphics/draw.rs`, `dispatch.rs`, `resources/commands.rs` and `present/swapchain.rs`. **The likely cause of the device loss** (nvlddmkm 153) in the first Tetris run at 26 fps; not proven. It predates the write watch. | **fixed and merged** (`79fecc1` as `54c74f7`): one lock (`platform/queue.rs`) is taken by every submit, present and device-wide wait, for that call only. A test with 16 threads fails without it. The device suite with validation passed 777 on bus 04 with no threading message, and the Tetris run with the layer (`tetrisg37b`, 600 s, gameplay) had no threading error and no device loss. One clean run doesn't prove the race can't recur |
| G38 | W-BATCH (c)'s Tetris check (2026-12-02) | **Tetris on main measured about 20 fps** (main's own host `100d6c5`, 200 to 590 s; batchc 19.5, the same within spread) **against the 29.4 recorded in `tetrisg37b`.** Both ran while nxrs Yoshi boots ran on the other GPU, loading the CPU. Either that load or a regression on main since G37. | **closed: not a regression** (quiet runs, load 12 to 13%): main `6e7603f` 20.94 fps and the G37 merge `54c74f7` 21.71 fps over 200 to 590 s, the same shape (about 17 fps to 330 s, then about 24). **`tetrisg37b`'s 29.4 isn't reproduced by its own code;** it was one run, with the validation layer on and a game state that differs run to run. **Tetris on main is about 21 fps** (24 in later gameplay rows) |
| G39 | W-BATCH overlap's first main run (2026-12-02, `20261202-132959-overlapmain`) | **Neptunia stalled on a story dialogue ("Hm?") at about 1 fps** with psxrs-build busy on about 14 cores (load 70%) and the renderer idle, so the slowness was on the guest or HLE side. The same host (`dd3cd5d`, crates identical to the 5.83 fps run) reached the battle normally in the next run. Seen once; cause unknown. | open; if it recurs, record the busy threads (`PSXRS_LIFT_WHERE`) |
| G18 | W-MODULES' gate | The opt-in lift probe `the_table_flags_avoid_the_quadratic_pass` failed once while other builds were running (3.94 s against 6.47 s; it needs less than half), then passed twice on its own. The load is the likely cause (not proven) | **fixed and merged** (`b98cd17`, with G17). It now checks that the pass runs only with the ordinary flags. It also compares clang's own processor time, best of three, with the same limit as before. The original failure wasn't reproduced, and processor time can still rise when the machine is busy |

## Audit 2026-11-29: discrepancies and gaps

Audit of every merged wave against the repository (agent audit; tests, clippy, fmt and the release
build were re-run green at `4d2950d`). No claim in the ledger was found false; the corrections below
reconcile references and counts.

### Discrepancies (resolved)

- Orphaned merge SHAs: the W-PKG4 row named `f4968e0` and W-PKG5 `6ef8b5a`, neither an ancestor of
  `main`; the true merges are `cf3b195` and `e10c22c` (identical trees; history around them was
  rewritten). Rows corrected, originals kept in the parenthetical.
- Missing merge SHAs: W-KRAKEN (`b83c6f8`), W-NAMES (`efa4b19`), W-R1 (`68d9f41`), W-X3 (`40830c6`)
  were merged without a recorded SHA; rows now carry them.
- W-PKG4 test count: ledger said "59 tests"; the merge commit `cf3b195` counts 57 `#[test]`
  (49 package + 7 CLI + 1 style). Corrected.
- W-R0 evidence: docs/waves/R0.md had no recorded-results section; its numbers existed only in the
  ledger row. R0.md now carries a "Recorded results" section marked as ledger-sourced.

### Gaps at the audit point (G3–G6 remain open; G1–G2 withdrawn as non-gaps; G7–G8 added later, now closed)

| Id | Source | What | Status |
|---|---|---|---|
| G1 | docs/waves/KRAKEN.md | withdrawn: codecs unused by the owned package; decoder already validated on consumed data; was a test-coverage note | not a gap |
| G2 | docs/waves/KRAKEN.md | withdrawn: full-package hash re-verification is a test technique, not a product requirement | not a gap |
| G3 | docs/waves/R1.md, docs/waves/X2.md | 736 unresolved NIDs in the GTA VI relink | open; frontier for W-X5 |
| G4 | docs/waves/L2.md | Web (wasm SIMD128) execution path structurally gated but never run | open; blocked on W-L4 |
| G5 | docs/waves/P1.md | Physical Sony pad button delivery unproven (real connect event only) | open; verify at W-X8 |
| G6 | docs/05-LEDGER.md rows vs wave docs | Lead-rerun benchmark numbers not traceable to stored artifacts; wave docs must carry the rerun notes | open; notes added this audit |
| G7 | docs/waves/X4-LIFT.md | Real lift build originally had 353 unsupported records / 77,552 sites | closed; strong ownership + demand roots, zero unsupported strong sites |
| G8 | docs/waves/X4-NATIVE.md | Real native run originally lacked imports/startup metadata | closed; reached user main boundary twice with zero leaks |

Benchmark-number pairs, ledger (lead rerun) vs wave doc, to reconcile when artifacts are stored:

| Wave | Ledger | Wave doc |
|---|---|---|
| W-PKG5 | 87.6 MB/s/thread | 83.6 MB/s per thread |
| W-KRAKEN | 1 worker 95.4 / 16 workers 510.2 MiB/s | 1 worker 96.6 / 16 workers 522.1 MiB/s |
| W-L1 | 0.951 ns gen vs 0.933 native (1.019×) | 0.961 ns gen vs 0.839 native (1.145×) |
| W-L2 | 8.21 ns SIMD128, 7.06 ns SIMD256 | 8.151 ns SIMD128, 7.233 ns SIMD256 |
| W-X3 | dispatch 0.510 ms, validation 0.319 ms | dispatch 0.558 ms; validation run 0.502 ms dispatch |

Remediation plan: docs/06-REMEDIATION-PLAN.md (G1–G2 withdrawn 2026-11-29 as non-gaps).
