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

1. Build a game from its package or folder:
   `psxrs-build build <game.pkg or folder> --outdir target/packages/<name>`.
   The first build of a game takes a few minutes.
2. Play it: `psxrs-build play target/packages/<name>`.

F1 shows the controls. The keyboard and pads both work; F11 or Alt+Enter toggles fullscreen.

## Build from source

With [Rust](https://rustup.rs/), PowerShell 7, the Visual Studio Build Tools and llvm-mingw:

```powershell
git clone https://github.com/ChrisColeTech/psxrs
cd psxrs
pwsh -File scripts/build/build.ps1
```

This builds the app into `dist/psxrs`. Contributors: read `AGENTS.md` and
`docs/00-ARCHITECTURE-AND-STYLE-GUIDE.md` first.

## Credits

Built with what we learned from PS4Recomp, shadPS4, AnyPS5, rps5e, pkg-to-anyps5, OpenOrbis and
ps4libdoc, and on nxrs; see [LICENSES](LICENSES/) and `PROVENANCE.tsv`. psxrs is MIT licensed and not
affiliated with Sony Interactive Entertainment.
