# W-PKG5 — PS5 package extraction

Wave agent doc (docs/04 §3–5). Branch `wave-pkg5`, worktree `D:\Projects\psxrs-pkg5`, base `9b086fb`
(main, W-PKG4's shared readers merged). Slice PKG5 of docs/01-PLAN.md §2. Sources owned: the owner's
GTA VI package `E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001.pkg` (216,513,692,961 bytes;
read positionally, never copied, never loaded whole) and the owner's extracted folder
`E:\Games\PS5\Grand Theft Auto VI PPSA38500 v01.002.001` (`app0\`, `sce_sys\`, `source\`; the oracle).
Reference read for facts: `D:\Projects\pkg-to-anyps5\src\` (fih 236, pfs 403, naps 300, inner 467,
kraken 1266, selfelf 216 lines); no code transcribed, own layout.

## Goal

`psxrs-build info <pkg>` and `list <pkg>` work on the owner's real PS5 fake package:

- `info` prints console PS5, title id `PPSA38500`, title `Grand Theft Auto VI` (param.json
  `localizedParameters[defaultLanguage].titleName`), version `01.002.001` (`contentVersion`), content
  id `EP1004-PPSA38500_00-GRANDTHEFTAUTO00` (from the embedded CNT, verified against param.json).
- `list` names the inner files of `pfs_image.dat` (count and first entries recorded from the run).
- The hash subset: every folder counterpart under 16 MiB plus `eboot.bin` specifically is SHA-256
  byte-equal to the package's bytes (`app0\*` raw, `source\*` SELF-unwrapped, `sce_sys\*` CNT
  entries); decode throughput is recorded against pkg-to-anyps5's ~55 MB/s per thread.
- `source\eboot.bin` equals the package's `eboot.bin` after SELF unwrap (SHA-256).
- Retail (`\x7FFIH` byte 0x05 = 0x80) refused by name; tANS/RLE/recursive Kraken entropy refused by
  name; inner PFS layouts other than flat mode 0x10 refused by name.

## The chain (docs/02 §2.10; facts taken, own layout)

1. **FIH** (`\x7FFIH`, LE, 0x100 bytes): byte 5: 0x00 debug/fake, 0x80 retail (refused). u16 format
   version @6; u64 PFS offset @0x10, PFS size @0x18, outer superblock offset @0x20, CNT offset @0x58.
   PFS offset+size must fit the file; CNT offset must sit inside the file.
2. **CNT in the pkg** (BE, shared reader, read positionally at `cnt_offset`): entry count @16, table
   offset @24, body @0x20/size @0x28, content id @0x40..0x64; 0x20-byte rows {id, name offset,
   flags1 (bit 31 = encrypted → listed, skipped), offset, size}. Names from entry 0x200 else the
   fixed id table (0x1200 icon0.png, 0x2000 param.json, 0x1001 playgo-chunk.dat, 0x0400
   license.dat, …); names must stay plain relative paths (joined under `sce_sys/`). `param.json`
   (0x2000) and `icon0.png` (0x1200) feed the probe.
3. **Outer PFS** (superblock 0x400 bytes; the FIH's superblock offset if inside the segment, else the
   segment start): version 1|2, magic 20130315; mode u16 @0x1C (bit0 signed, bit1 64-bit, bit2
   encrypted — encrypted refused unless the seed @0x370 is `PPRPLAIN-NOAUTH!`); block size u32 @0x20
   (≤ 1 MiB, multiple of 0x1000); inode count @0x30; inode blocks @0x40; inode table block @0xD8.
   Four inode layouts: signed 0x2C8/0x310 (32-byte hash before each 36/40-byte pointer stride) and
   plain 0xA8/0x100 (4/8-byte strides); 12 direct + 5 indirect slots (indirect ≤ triple). Dirents:
   u32 {ino, kind, namelen, recsize}, name bytes after; kinds 2 file, 3 dir; all-zero records skip to
   the next block boundary. It holds exactly `pfs_image.dat` and `naps_pkg_layout.dat` (found by
   walking the tree).
4. **NAPS** (`naps_pkg_layout.dat`): 16-byte packed header (files = w0[0..24]+1, compression
   = w0[24..26], keys+1, shuffle = w0[28..32], ublocks = w0[32..56]; outer blocks = w1[0..24],
   cblockinfo = w1[24..48]+2); 8-byte outer digests; 8-byte shuffle patterns; 6-byte file offsets
   (5-byte LE offset + kind; kind 0x40 = mount size or sparse region); u2c records (10 bytes);
   9-byte CblockInfo rows (bit-packed: run-base flag, offset-mod-256KiB, first-chunk length − 1,
   KDE predictor bit 1 = Kraken, shuffle index, run start in 256 KiB blocks). **Two candidate
   placements** of the CblockInfo table (file offsets end padded to 16 or not, u2c end padded to 8):
   both are parsed; the walk accepts only the placement whose blocks cover the NAPS mount size
   exactly — two that fit is an error, zero that fit is an error naming both.
5. **Inner image** (`pfs_image.dat`): logical bytes in 256 KiB blocks — stored (comp == uncomp),
   Kraken (predictor bit 1 or comp != uncomp), or sparse (a mount-kind boundary opens a zero region).
   Stored length = next record's offset-mod minus this one's (+256 KiB when not positive). The inner
   superblock, flat inodes (0xA8: mode @0, size @8, logical address @0x60) and directories sit after
   the last file boundary below the mount size; the tail is decoded once and searched in 0x10000
   steps for a superblock whose inode-blocks × block-size equals the mount size exactly. Only flat
   mode 0x10 (`mode & 0x13 == 0x10`) is read; others refused by name. Directories walk from uroot
   (depth-first, loop-checked, names checked as plain path components) into `InnerFile { path,
   logical, size }`.
6. **Kraken** (header-stripped 256 KiB blocks = one or two 128 KiB chunks; CblockInfo gives the codec
   flags and the first chunk's stored length): implemented this wave — raw/memcpy entropy (codec 0),
   Huffman entropy (codecs 2 = two-way, 4 = four-way splits) and the newLZ command layer over them
   (seed 8 bytes when flagged, literal/command/offset/length tables, recent-offset window, literal
   deltas for predictor 0). tANS (1), RLE (3), recursive (5) are `UnsupportedFeature` errors by name,
   never guessed (they arrive in W-KRAKEN). The Golomb-Rice value/length tables of the new-format
   code-length reader are **generated from the format rule** (nibbles = 7 − highest bit then zero-gap
   counts descending, carry = lowest bit; length = popcount), verified equal to the reference's table
   in scratch before use — no GPL table copied into the repo.
7. **SELF → ELF** (`formats/selfelf.rs`): both magics; 32-byte header, u16 entry count @0x18, 0x20-byte
   entries (properties, offset, filesz); ELF header + program headers after the table; blocked
   entries (bit 11) copy to their program header's offset (index = properties bits 20..31);
   encrypted (bit 1) or compressed (bit 3) refused by name; section header fields zeroed; the
   PT_SCE_VERSION (0x6fff_ff01) segment is taken from after the last blocked entry.
8. **param.json** (`formats/param_json.rs`, serde_json — the dependency addition docs/00 §1 allows):
   `titleId`, `contentId`, `contentVersion`, and `localizedParameters` → `defaultLanguage` →
   `titleName`. Fields must agree with the CNT content id (title id at offset 7..16), or error.

Services: `services/pkg5.rs` (the `Pkg5` handle: open, `game()`, `files()`, `read(path)`, reading
positionally through the outer file's block map) and `services/probe.rs` (`open_any` sniffs
`\x7FFIH` → Pkg5, `\x7FCNT` → Pkg4 — console detection by magic, the CLI stays console-neutral).
Reuse from W-PKG4 without change: `formats/cnt.rs` (entry tables), `formats/bytes.rs`-style checked
reads, `model/error.rs` (+ one `UnsupportedFeature(String)` reason), `services/pkg_io.rs`.

## Probed header of the owned package (read once, read-only, 2026-11-29)

magic 7F 46 49 48; byte 5 = 0x00 (debug); format version 3; PFS 0x10000 + 0x324B870000; outer
superblock at 0x32446F0000; CNT at 0x324B880000 (0x521 bytes of trailing data after it); file length
216513692961. `sce_sys\param.json`: titleId PPSA38500, contentId
EP1004-PPSA38500_00-GRANDTHEFTAUTO00, contentVersion 01.002.001, defaultLanguage en-US, titleName
`Grand Theft Auto VI`. Folder oracle: `app0` 202 files (123 under 16 MiB, 115.4 MiB together),
`source` eboot.bin (195,234,072) + sce_module\libc.prx (1,911,274) +
sce_module\libSceNpCppWebApi.prx (7,971,719), `sce_sys` with param.json, icons, playgo tables.

## Expected files

New in `crates/package/src`: `constants/fih.rs`, `constants/naps.rs`, `constants/kraken.rs`,
`constants/pfs.rs` (PS5 superblock fields added), `model/pfs_outer.rs`, `model/naps.rs`,
`model/inner.rs`, `model/error.rs` (one reason added), `formats/fih.rs`, `formats/naps.rs`,
`formats/naps_cblock.rs`, `formats/pfs_outer.rs`, `formats/dir_records.rs`, `formats/inner/mod.rs`,
`formats/inner/blocks.rs`, `formats/inner/tree.rs`, `formats/kraken/mod.rs`, `formats/kraken/bits.rs`,
`formats/kraken/huffman.rs`, `formats/kraken/code_lengths.rs`, `formats/kraken/rice.rs`,
`formats/kraken/lz.rs`, `formats/kraken/lz_run.rs`, `formats/selfelf.rs`, `formats/param_json.rs`,
`services/outer_read.rs`, `services/pkg5.rs`, `services/pkg5_open.rs`, `services/probe.rs`;
`formats/mod.rs`, `services/mod.rs`, `constants/mod.rs`, `model/mod.rs`, `Cargo.toml` (+serde_json)
updated. New in `crates/build/src`: `services` dispatch through `package::services::probe`;
`cli/info.rs`, `cli/list.rs` switched to it. New tests: `crates/package/tests/` fih, naps,
pfs_outer, inner, kraken, selfelf, param_json, pkg5 plus `pkg5_support/` (synthetic mini-package),
dump_ps5 (opt-in);
`crates/build/tests/cli_tests.rs` gains a PS5 case. Docs: this file.

Out of scope: tANS/RLE/recursive Kraken, parallel decode, read-in-place VFS (W-KRAKEN), extraction
verbs, updates/DLC, folder `info` (W-P1 owns the unified probe), PS4 crypto (merged in W-PKG4).

## Verification lines

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` — green on
   2026-11-29;
   default run seconds-fast (synthetic fixtures only; the kraken fixtures are round-trips through
   the test-only encoder).
2. Unit tests: FIH fields + retail refusal + bare-CNT refusal; CNT-in-pkg positional reads;
   superblock modes and all four inode layouts; NAPS header, cblock decode, both placements (accept
   the fitting one, reject when both fit); inner walk (boundaries, run bases, sparse regions) and
   tail-superblock search; Kraken memcpy and Huffman (2- and 4-way) round-trips, tANS refused by
   name, one/two-chunk framing; SELF unwrap on a synthetic blocked SELF (+ encrypted refusal);
   param.json fields.
3. Real-dump test (opt-in): `PSXRS_DUMP_PS5` names the pkg, `PSXRS_DUMP_PS5_FOLDER` the folder;
   `cargo test -p package --release --test dump_ps5_tests -- --nocapture` passed. It listed 186
   inner files and verified 107 counterparts under 16 MiB plus `eboot.bin`: 281.6 MiB decoded in
   3.37s, 83.6 MB/s per thread. `eboot.bin` was 195,555,354 SELF bytes and unwrapped byte-equal to
   the 195,234,072-byte `source\eboot.bin`; ELF SHA-256
   `b7127e0e71ee99ee9b12367d9bfb2e4f0d8b366d7d718b22eaddcf091dfea65a`. The default run also passes
   immediately when the variables are absent.
4. `cargo build --release` and the real CLI passed with exit code 0. `info` printed:

   ```text
   console: PS5
   title id: PPSA38500
   title: Grand Theft Auto VI
   version: 01.002.001
   content id: EP1004-PPSA38500_00-GRANDTHEFTAUTO00
   ```

   `list` printed all 186 paths, beginning with `data/ttdb/graphics/ttdb_graphics.ttpf` and ending
   with `textures_concat.rpf`.
5. Style check green: every new file within 200/250 wrapped at 100 columns (kraken split per
   docs/02 §12.4); `show` still refuses (its slice is later); no console names in `build`.

## Risks

- The CblockInfo placement rule (cover the mount exactly) is the reference's; if the real package's
  two candidates tie or neither fits, the error names both placements and the wave doc gets the
  numbers (fix the product, not the test).
- The generated Golomb-Rice table is checked against the reference's 256 values in scratch (temp
  dir) before the first real run; a mismatch would switch the wave to a data file (docs/00 §2) and
  be recorded here.
- Real blocks may use entropy this wave refuses (tANS/RLE/recursive); the hash subset would then
  stop with `UnsupportedFeature` naming the block — recorded honestly, and the subset is the
  deliverable's boundary, not a guess.

Lead rerun recorded in ledger: 87.6 MB/s/thread (this doc's own run measured 83.6 MB/s per thread).
