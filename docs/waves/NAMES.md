# NAMES - Unprefixed crate package names

## Goal

Remove the redundant `psxrs-` prefix from library and module package names without renaming crate
directories or changing public behavior. Follow nxrs's package pattern: internal packages are unprefixed,
while the product executable remains `psxrs-build` and the native probe remains `native-probe`.

The final package names by unchanged directory are:

| Directory | Package |
|---|---|
| `crates/package` | `package` |
| `crates/front` | `front` |
| `crates/config` | `config` |
| `crates/input` | `input` |
| `crates/relinker` | `relinker` |
| `crates/runtime_native` | `runtime_native` |
| `crates/build` | `cli` |

Future package names are `translator`, `runtime`, `loader`, `os`, `gpu`, and `shader`.

## Reference

nxrs's manifests at `D:\Projects\RecompLauncherEngine` name its internal packages `translator`,
`runtime`, `front`, `config`, `os`, and `graphics`. Dependency aliases are used only where nxrs needs a
different Rust crate name, while branded names belong to shipped binaries such as `nxrs-build`.

## Plan

1. Rename each package in its existing `Cargo.toml`; keep both requested binary names unchanged.
2. Update dependency keys and package aliases so Rust imports become `package`, `front`, `config`,
   `input`, `relinker`, and `runtime_native`.
3. Update Cargo package selectors, tests, CI, README, current architecture prose, and historical wave
   commands or prose that identify a library by its former package name.
4. Regenerate `Cargo.lock` through Cargo, then prove no stale old library package or import names remain.
5. Run format, clippy, Rust tests, Python harness tests, a release build, and both requested binary
   smoke tests.

## Expected files

- Workspace/package metadata: the seven crate `Cargo.toml` files and `Cargo.lock`.
- Rust call sites: `crates/build`, `crates/front`, `crates/config/tests`, `crates/input/tests`,
  `crates/package/tests`, `crates/relinker/tests`, and `crates/runtime_native` sources/tests.
- Command and prose references: `README.md`, governing/planning docs, relevant historical wave docs,
  test documentation, and CI configuration found by the stale-string scan.
- This wave document, updated with final verification and exact grep exceptions.

## Verification

- `cargo fmt --all --check`
- `cargo clippy --all-targets -- -D warnings`
- `cargo test`
- `PYTHONDONTWRITEBYTECODE=1 py -m unittest scripts.test_play`
- `cargo build --release`
- `target\release\psxrs-build.exe info`
- `target\release\native-probe.exe`
- stale-string greps for all seven old package names and six old Rust import identifiers

## Stale-string exceptions

The targeted final grep for the six former library package prefixes and their Rust identifiers returned
no matches. The package-name grep returned only `crates/build/Cargo.toml:12`, where `psxrs-build` is the
required binary target rather than a package.

The broader `psxrs-` grep has these exact allowed string groups:

- `psxrs-build` or `psxrs-build.exe`, always the product binary or its interface, in `AGENTS.md`,
  `README.md`, `scripts/play.py`, `scripts/test_play.py`, `crates/build/Cargo.toml`,
  `crates/build/src/main.rs`, `crates/build/src/constants/words.rs`,
  `crates/build/tests/cli_tests.rs`, docs/00, docs/01, docs/02, docs/03, and wave docs P1, PKG4,
  PKG5, and NAMES.
- `psxrs-engine` in docs/02 and docs/03, the branded product installation directory.
- `psxrs-<wave>`, `psxrs-kraken`, `psxrs-p1`, `psxrs-pkg4`, `psxrs-pkg5`, and the
  `psxrs-p1-*` evidence paths in docs/04 and wave docs KRAKEN, P1, PKG4, and PKG5; these are repository,
  worktree, or evidence directory names. The generic prefix wording in NAMES and the W-NAMES ledger row
  also names the repository convention, not a crate.
- Test-only product-scoped paths `psxrs-no-such-show-source.pkg`, `psxrs-cli-folder-*`,
  `psxrs-no-such-source.pkg`, and `psxrs-not-a-pkg.bin` in `crates/build/tests/cli_tests.rs`;
  `psxrs-folder-*`, `psxrs-pkg5-synth-*`, and `psxrs-pkg4-retail-test` in package tests; and
  `psxrs-vfs-kinds-*` in `crates/package/src/services/pkg5_parallel_tests.rs`.

The broader `psxrs_` grep has only the product IPC name `psxrs_ctl_` in
`scripts/play_control.py`, `crates/front/src/constants/control.rs`, and wave P1, plus the product window
class `psxrs_window` in `crates/front/src/constants/window.rs`.

## Results

- `cargo check --workspace`: passed; Cargo reported all seven final package names.
- `cargo fmt --all --check`: passed with no output.
- `cargo clippy --all-targets -- -D warnings`: passed for all seven packages.
- `cargo test`: passed, including CLI, style, package, front, input, config, relinker, native runtime,
  and doc tests. Real-dump tests followed their existing environment-controlled behavior.
- `PYTHONDONTWRITEBYTECODE=1 py -m unittest scripts.test_play`: 5 passed.
- `cargo build --release`: passed and produced both requested binaries.
- `target\release\psxrs-build.exe info`: printed the retained product usage and exited 2, the expected
  bad-arguments result when no source is supplied.
- `target\release\native-probe.exe`: all reservation, ABI, TLS, red-zone, and VEH probes passed; exit 0.
