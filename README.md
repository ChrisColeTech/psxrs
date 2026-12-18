<h1 align="center">psxrs</h1>

<p align="center">Turn your PlayStation 4 and PlayStation 5 games into native PC games.</p>

<p align="center">
  <a href="https://github.com/ChrisColeTech/psxrs/actions/workflows/ci.yml"><img src="https://github.com/ChrisColeTech/psxrs/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-blue.svg" alt="License: MIT"></a>
</p>

<p align="center">
  <a href="#install">Install</a> •
  <a href="#getting-started">Getting started</a> •
  <a href="#build-from-source">Build from source</a> •
  <a href="#credits">Credits</a>
</p>

<p align="center">
  <img src="docs/images/readme/hero.gif" alt="The psxrs launcher building Tetris Forever (PS5) and pressing Play: the game boots through its Digital Eclipse, Gold Master Series and Tetris logos to the Tetris Forever title screen" width="100%">
</p>

> [!IMPORTANT]
> No games, keys or firmware are included. Use your own legally obtained dumps.

## Key features

- **Recompiled, not emulated.** Each game's x86-64 code is lifted to C and compiled ahead of time.
- **PS4 and PS5.** GNM and AGC graphics on Vulkan, with the system libraries reimplemented.
- **Bring your own games.** PS4 and PS5 `.pkg` files or extracted game folders, with updates.
- **Built in Rust,** from the translator to the runtime.

## Install

There is no release download yet; build from source (below). psxrs runs on Windows 10 / 11 and needs a
64-bit CPU with AVX2 (x86-64-v3) and a Vulkan graphics card. `psxrs-build doctor` checks your PC.

## Getting started

1. Open `psxrs.exe` (the launcher, in `dist/psxrs` beside `psxrs-build.exe`).
2. **Add game**: choose a `.pkg` or a game folder. Its title and icon are read from it.
3. **Build**: the game's code is lifted to C and compiled. The first build takes a few minutes.
4. **Play**.

The command line does the same: `psxrs-build build <game.pkg or folder> --outdir <dir>`, then
`psxrs-build play <dir>`.

F1 shows the controls. The keyboard and pads both work; F11 or Alt+Enter toggles fullscreen.

## Build from source

Install [Rust](https://rustup.rs/) and PowerShell 7. Windows x64 also needs the Visual Studio
Build Tools and llvm-mingw. On Apple silicon use native arm64 tools, Xcode's command line
tools and the LunarG Vulkan SDK (`~/VulkanSDK` or `VULKAN_SDK`).

```powershell
git clone https://github.com/ChrisColeTech/psxrs
cd psxrs
cargo fetch --locked
cargo fetch --locked --manifest-path launcher/Cargo.toml
pwsh -File scripts/build/build.ps1
```

The build runs offline after the initial fetch. It verifies the relocated package before
replacing `dist/psxrs`, then removes its Cargo output and prunes recognized caches.
Use `-KeepCache` for repeated builds or `-Jobs 8` to limit compiler parallelism.

On macOS, run `./dist/psxrs/psxrs` or `./dist/psxrs/psxrs-build doctor`. Keep the
distribution together: it includes its Vulkan loader and MoltenVK. The script uses
the patched driver if `build/moltenvk` is present (build it with
`bash scripts/build/moltenvk_mac.sh`), otherwise the SDK driver. Explicit loader
and driver environment settings take precedence. Compiling games still needs Apple
clang. Keep game output under `games/`, separate from `dist/` and `target/`.

Contributors: read `AGENTS.md` and `docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md` first.

### Keep build caches small

On macOS and Windows, run the standalone pruner with PowerShell 7 from the repository root:

```sh
pwsh -NoProfile -File scripts/build/prune.ps1 -WhatIf
pwsh -NoProfile -File scripts/build/prune.ps1
```

The first command previews the paths and their combined logical size. The second removes
recognized caches older than 14 days and trims the oldest remaining ones to a 5 GiB budget.
Use `-BudgetGB 0 -KeepDays 0` to clear all recognized caches. The budget applies when you
run the command, not during compilation. On macOS it includes `target/launcher` and explicit
Apple target triples. The pruner also checks for stale, marked release stages.

This does not build a release or remove `target/` wholesale. Games, the lift object cache,
published releases, tools and unrecognized paths stay in place. For occasional builds,
`CARGO_INCREMENTAL=0 cargo build --locked` on macOS avoids retaining incremental state.

## Credits

Built with what we learned from PS4Recomp, shadPS4, AnyPS5, rps5e, pkg-to-anyps5, OpenOrbis and
ps4libdoc, and on nxrs; see [LICENSES](LICENSES/). psxrs is MIT licensed and not
affiliated with Sony Interactive Entertainment.
