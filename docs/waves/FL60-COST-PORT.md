# Windows lift — W-FL60-COST-PORT

Plan from `015d7376`: transplant only the three dispatch diagnostic
changes and reports (`7022ad87..560c9116`), not the isolated host.
Preserve lead descriptor reads, lane proof, and queue ordering. Check
style, format, focused and full GPU CPU tests and Clippy serially
after the lane-reach gate releases. No player or GPU allocation.

## Built

Ported `6fd27aed`, `dd62fe8f`, `2e71d443` and their three reports.
Kept the lead's module lookup by current direct image types, proof
scope, trace and `descriptors` helper. Passed the resolve probe
through that helper so refusals and recompiles stay on their original
paths. Timed send around existing stream barriers. The isolated
producer and crossing-import work is outside this port.

## Tests

Windows CPU only, Dec 14. Serial gates, 1200 s per wrapper, all exit 0.
PowerShell PIDs:

* 87072 `cargo test --locked -p gpu --lib dispatch_cost --quiet`: 14 passed.
* 66920 `cargo fmt -p gpu --check`, `cargo test --locked -p cli --test style
  --quiet` (2 passed), `cargo clippy --quiet --locked -p gpu --all-targets -- -D warnings`.
* 83104 `cargo test --locked -p gpu --quiet`: full suite passed;
  library 889 passed, 3 ignored.

## Verified

Reviewed all three conflict sites against the lead and isolated trees.
The opt-in diagnostic still uses completed-submit boundaries.

## Unproven

No live validation of this combination. Historical NVMe-13 totals
belong to the isolated Windows host only. No gameplay speed result.

## Slips

None.

## Questions

None.
