# W-FL60-RETIRE — Windows lift, 02515a0d

## 23:12 plan

Ledger 21–29. Exclusive CPU slot. Instrument only `PSXRS_DIAG_RETIRES=1`:
short Unix-time buckets per thread, packet/cause/detail, direct full
vs oldest-only vs oldest falling back to full. Count actual waits,
separate their elapsed time from full cleanup and notifications and
residual bookkeeping. Preserve errors, lifetime, ordering and default
timing. No hazard changes. Test routing, attribution, boundaries and
failure behavior, GPU fmt/Clippy, style, release CLI and retained relink.

One strict supervised `py scripts/play.py fl60-watch --source
target/packages/fl60/FirstLight_data --exe target/packages/fl60/FirstLight.exe
--bus 02 --seconds 720 --env PSXRS_DIAG_RETIRES=1 --label retire-causes`
(810 s outer, bytecode off). Verify owned PIDs, bus, exits, health,
prompt, booth travel and neon separately. Align complete buckets with
hold seconds 2–11 and frame work. Do not sum overlapping renderer
phases. WAIT-FL §4: reduced settle time alone did not shorten frames
on Mac. Require a falsifiable Windows target, not a speed claim.
