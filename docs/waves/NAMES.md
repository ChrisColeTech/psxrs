# NAMES - Unprefixed crate package names

## Goal

Remove the redundant `psxrs-` prefix from library and module package names without renaming crate
directories or changing public behavior. Follow nxrs's package pattern: internal packages are unprefixed,
while the product executable remains `psxrs-build` and the native probe remains `native-probe`.

The package mapping is:

| Old | New |
|---|---|
| `psxrs-package` | `package` |
| `psxrs-front` | `front` |
| `psxrs-config` | `config` |
| `psxrs-input` | `input` |
| `psxrs-relinker` | `relinker` |
| `psxrs-runtime-native` | `runtime_native` |
| `psxrs-build` package | `cli` |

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

The final grep may retain `psxrs-build` only where it names the unchanged executable or its product
interface. Exact file and line exceptions will be recorded after all edits; no old library package or
Rust import identifier is allowed.
