# X9-HOST-FEEDBACK — remove intrusive action notifications

Base `8c97a27`, branch `wave-host-feedback`. Owner has manually validated the F keys and
reports a white notification panel appearing/staying over the game on every action.

## Plan

Remove the separate action-result popup. Keep action results in title, control status and
run.log, with no extra window covering gameplay. Preserve the explicit F1 Controls window.
Remove the popup's state/module/constants and update the existing optional window fixture
to assert title/status feedback without requiring a popup. Build the host once; focused
compile/lint checks only, no repeated live window matrix. Then use a fresh gameplay agent.

## Verification

Pending implementation and narrow host build. Owner's current player is not to be closed or
overwritten while running. Fullscreen/focus corrections and manual F-key validation are
already recorded; do not restart their verification cycle.
