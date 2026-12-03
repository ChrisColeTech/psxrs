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

Implemented in `45928ff`. Removed the popup window, its state and constants; title/status/log
results remain. Updated the optional fixture to reject an unexpected popup rather than require
one. Owner had closed the player before the build; no process was stopped.

`cargo fmt --all --check`, front all-target clippy with warnings denied, and diff check pass.
One `scripts/build/host.ps1` build passed in14s. No live matrix or full-suite repeat.
Fresh executable: `target/x86_64-pc-windows-msvc/release/psxrs-build.exe`.
SHA256: `e650efcebf88cc76dd75b156712204be57a242284eb5660fd698bb156063530f`.
Source identity45928ff, clean, protocol/code2. No translation/relink or game-file edits.
The owner confirms F keys work; this popup removal has compile/source evidence, with no new
visual pass claimed. Gameplay work transfers to a fresh agent as explicitly requested.
