# psxrs

A standalone recompiler project: PlayStation 4 and PlayStation 5 games relinked into native Windows
programs — the game's own x86-64 runs in place, rewritten ahead of time only where the host differs —
with reimplemented system libraries, a Vulkan GPU stack for GNM (PS4) and AGC (PS5), and the nxrs launcher
driving the result. A clean implementation in Rust: rps5e, AnyPS5, PS4Recomp, shadPS4 and pkg-to-anyps5
are the references we read; the code here is written new. MIT licensed.

Status: package lane (PS4/PS5), loader/census, both CPU backends (C-lift and run in place) and the
shader spike merged; W-X4 headless boot is in progress. Nothing runs a game yet. The plan and its
verification lines: `docs/01-PLAN.md`.
The study everything here came from: `docs/02-PS4-RECOMP-STUDY.md`.

## Build

```
cargo build --release          # the workspace, including psxrs-build
cargo test                     # seconds-fast unit and CLI tests
cargo fmt --all --check        # CI also runs clippy --all-targets -- -D warnings
```

## Use

`target\release\psxrs-build.exe` — verbs arrive with their slices (`info` and `show` in P1); an unbuilt
verb refuses and says why.

Verification against real dumps is opt-in through environment variables (`PSXRS_DUMP_PS4`,
`PSXRS_DUMP_PS5`); the default test run needs nothing.

## Rules

Read `AGENTS.md` (short) and `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md` (full) before changing anything.
Delegated work follows `docs/04-DELEGATION-PROTOCOL.md`. The ledger is `docs/05-LEDGER.md`.

## Credits

| Project | What we took |
|---|---|
| nxrs | the plan's home, the style rules, the launcher contract shape, pieces to be ported (front, pad, media, toolchain) with `PROVENANCE.tsv` rows |
| PS4Recomp | the format studies behind docs/02, the GNM/HLE order of work, the C-emitter's lessons |
| shadPS4 / shadPS4Plus | shader recompiler design, the PS4 fake-package chain, `cpu_patches` facts |
| AnyPS5 | the relink-to-native model, the GCN-through-RDNA shader design, the run-in-place precedent |
| rps5e | native-execution runtime facts: TLS trampolines, the red zone, SIGILL emulation |
| pkg-to-anyps5 | the PS5 package format layers and the safety rules psxrs adopts |
| OpenOrbis / ps4libdoc | PS4 module and NID facts |
