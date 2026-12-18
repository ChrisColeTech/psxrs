# FLMAC-RETIRE — First Light lift, Studio

## Built

Close out the December 13 Mac diagnostics. Before removing `build/retained`,
use the synchronized R1/O moving cuts one last time to separate the
non-`6353e48b` draw preparation overlap by guest pixel program. Check
the previous aggregate and both recording-clock bounds. Record results
and limitations here. No new build, title run or production change.

## Tests

`PYTHONDONTWRITEBYTECODE=1 /opt/homebrew/bin/python3 -` at `5ff84733`,
2026-12-17. PID 22350, 115 s alarm, launch load 3.22/5.37/5.21, exit 0.
Checked both recorder map SHA-256s and zero-loss footers, resolved XML
references and repeated the ordered recorder P/E to Metal Encoding
join at each joint endpoint and midpoint in [post-encode](FLMAC-POST-ENCODE.md).
No assignment by nearest time or by reused Vulkan handle. Same buffer
sets and 1023/1054 matched incoming gaps. The original 40 moving flips
per run are the denominators. No extra route samples.

For each executing draw outside guest pixel `6353e48b`, intersect its
entry-to-command-start interval with the gap preceding its own buffer's
first Active and that buffer's union of proven waiting intervals
`[next draw ready, waiting draw taken)`. Verify same producer, ordered
ready times and serialized recording. Group by declared guest pixel ID;
this identifies the draw cohort, not the operation responsible for CPU
time. A pass's first draw can include work closing the previous pass.

## Verified

**No single remaining guest pixel family reached 2 ms/flip of strict
setup overlap.** In each cut 181 of 262 remaining IDs touched the
intersection. The [O result](FLMAC-RESOURCES.md) reproduces exactly
to the published precision, including the touched and whole counts.

| Non-`6353e48b` draws | R1 | O |
|---|---:|---:|
| Total / touched / wholly inside at midpoint | 70046 / 18695 / 16258 | 74979 / 19267 / 17322 |
| Preparation elapsed ms/flip | 22.217696 | 23.789486 |
| Strict ns total, low / midpoint / high offset | 179462242 / 179586751 / 179712615 | 199974852 / 200100833 / 200227342 |
| Strict ms/flip at midpoint | 4.489669 | 5.002521 |
| Of which first draw in pass | 0.576690 | 1.414372 |
| Of which continued | 3.912979 | 3.588149 |

Largest contributors in either cut, midpoint strict ms/flip:

| Guest pixel | R1 | O | Interpretation |
|---|---:|---:|---|
| `c8034cb3` | 0.53281 | 0.58193 | Continued draws only; 5349/5701 touched |
| `15180d14` | 0.22015 | 1.07033 | First draws only; 171/163 touched, highly variable |
| `1318ddd4` | 0.25133 | 0.26883 | Continued draws, two linked variants |

The largest O cohort varies from 1.07028 to 1.07039 across clock
endpoints, far less than its cross-run variation. Do not infer that
the shader caused that preparation time. If revisiting CPU performance,
look for common setup work across families rather than specializing a
single hash. These are elapsed intersections, not recoverable time.

### Decisions from retired experiments

* [Driver split](FLMAC-DRIVER-SPLIT.md): 2.763/2.701 ms per flip
  overlapped driver processing. The scheduled marker followed first
  Active in 334/366 matched gaps. No exact dependency-ready join.
* Repeated resource lease sharing: 0.452 ms/flip strict measured
  exposure. Paced lock fixtures (`89c024ed`) scaled to 0.109–0.495;
  descriptor scratch about 0.062. Reject as multi-ms changes.
* The recurring 1920×1088 pass averaged 4.942/5.040 ms overall and
  2.675/2.149 exclusive. Following copies 0.022/0.019. Guard grouping
  was test-only; no certified translation bundle or title output parity.
  Preserve the single complete P/CCSSLLLLLLLL/E requirement. No
  widening, stitching, alternate CONTROL or schedule recommendation.
* O/lazy/reject/witness contained 117/118/0/0 exact passes. In reject
  and witness first linked CONTROL was about 11.94/12.35 s after arm,
  outside the cut. Neither input histories nor visible tutorial
  progression isolated a cause. Close route work as indeterminate.
* Restart census (`f69a66a3`): 70,619 nonindexed draws across 14 keys,
  reset disabled. No blanket restart change or warning suppression.
  Swizzle diagnostic (`86346ac0`): 96 byte-equal readback comparisons
  across three drivers; not evidence of a gameplay speedup.

### Local artifact policy

The old `build/retained/` paths, worktree names and experimental
commit IDs in these reports are historical identifiers. Remove the
raw profiles, logs, screenshots, stale shader caches, old binaries
and recovery bundle together. No replacement archive. The current
package is in `games/FirstLight/`, the release in `dist/psxrs/`, and
the patched driver in `build/moltenvk/`. The walking save is separate
([fingerprint](FLMAC-SAVE-CHOICE.md)); PID 22400, load 3.84/5.17/5.15,
verified the snapshot and found no game package, save or ICD in the
retired directory.

## Unproven

No unprofiled improvement, precise CPU leaf attribution, safe queue
change, exact visibility cause or 60 FPS result. Raw trace reanalysis
would require a new capture.

## Slips

None. Concurrent report restores hit Git's index lock; retried together.

## Questions

None.
