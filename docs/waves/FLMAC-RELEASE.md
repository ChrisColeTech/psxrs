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
