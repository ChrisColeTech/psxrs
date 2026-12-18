# FLMAC-RELEASE — lean Apple silicon release

## Built

Plan on `macos` at `2ddf62c3`. Extend `scripts/build/build.ps1` using
the existing shared staging, validation, rollback and cache ownership
rules. Add Mac package helpers and fixtures, native launcher, build CLI
and native runner, Vulkan loader and a relative MoltenVK manifest.
Teach the Mac CLI to discover the packaged runtime at startup without
overriding explicitly configured paths. Keep games outside the release.

## Tests

Use disposable packaging fixtures, focused CLI tests, and a real locked
release. Check relocation without SDK lookup, host identity, launcher
discovery, compiler, signatures, hashes, cache cleanup and unchanged
First Light image. No title launch or gameplay measurement.

## Verified

2026-12-17 Mac Studio, arm64 PowerShell 7.5.3 and Rust 1.100.1.
`pwsh -NoProfile -File scripts/build/tests.ps1` passed including
relative loader symlink handling, escape refusal, SDK fallback,
incomplete patched build refusal, driver precedence and ICD relocation.
`cargo fmt --all --check` and PowerShell syntax checks passed.
Disposable Cargo directory, controller 22816 load 3.28/2.78/3.16:

* `cargo test --locked --offline -p cli --bin psxrs-build cli::bundle::`
  PID 22826, 2 passed.
* `cargo clippy --locked --offline -p cli --bin psxrs-build -- -D warnings`
  PID 23295 exit 0.

Clean `f58722ff00f392e649d8287000fb82a4d8456778`:
`pwsh -NoProfile -File scripts/build/build.ps1 -Jobs 12` PID 23545,
load 3.08/3.01/3.21, exit 0 in 55.128 s. Engine and native runner
24.49 s, separate launcher workspace 27.34 s. Checked arm64 slices,
executable signatures, dependencies, CLI contract and identity, and
Apple clang 21 C smoke. Under the stage's `relocated release` path,
launcher 0.1.0 `--doctor` with SDK lookup directed to an absent path
found the adjacent CLI and enumerated Apple M2 Ultra through MoltenVK
1.4.2. No game, window or rendering benchmark.

Post-publication PID 24798 load 8.18/4.71/3.84 exit 0. `dist/psxrs`
manifest covers 15 payload files, 49,977,669 bytes; all hashes and
lengths verified. CLI reports the clean revision, protocol/code 3/3,
SHA-256 `2904efee287605045a71eb7ad21345237b4554eb2afafda99c5046be05a93ac4`.
Packaged driver byte-equal to `build/moltenvk`. No `target/` or
release staging directory remained. The First Light lift image and
manifest in `games/FirstLight/FirstLightClock_data` retained hashes
`9d43da74752a1c867e1446fcbd389c69d6f562700eda6a69723f5d904e1720d0`
and `f91cd39a95acb825dfdac092413a9fe50e90616cb7b6b688234dcb759f428d45`.

## Unproven

Windows packaging was not executed on Studio. The successful real run
used the patched driver; stock SDK selection was fixture-tested. The
release is not a new game build. Keep the distribution together and
use Apple command line tools to compile games.

## Slips

None.

## Questions

None.
