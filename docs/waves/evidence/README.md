# Wave evidence summaries

Small committed summaries make lead reruns traceable without committing game binaries or large logs.
Each file names the date, host, command shape, source, measured totals/medians, hashes and verdict. Raw
outputs and game-derived artifacts remain under ignored `build/` or `target/` paths.

Measuring tests/probes should emit this summary when `PSXRS_EVIDENCE=1`; the lead reviews it before
commit. Keep each summary below 20 KiB. Never include game bytes, keys, user data or secrets.
