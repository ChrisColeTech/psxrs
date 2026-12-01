# W-PKG4 — PS4 fake-package extraction

Wave agent doc (docs/04 §3–5). Branch `wave-pkg4`, worktree `D:\Projects\psxrs-pkg4`, base `e6b5498`
(scaffold). Slice P4 of docs/01-PLAN.md §2. Sources owned: the Senran Kagura Estival Versus dump at
`P:\Games\PS4\DUMPS\Senran Kagura Estival Versus [CUSA03235].pkg` (11.1 GB, read in place, never copied).

## Goal

`psxrs-build info <pkg>` and `psxrs-build list <pkg>` work on the owner's real PS4 fake package:

- `info` prints console (PS4), title id `CUSA03235`, title `Senran Kagura Estival Versus`, version
  (`APP_VER` from `param.sfo`), content id `UP1023-CUSA03235_00-0000000000000000`.
- `list` names every inner PFS file including `eboot.bin`, `sce_sys/param.sfo`, `sce_sys/icon0.png`
  (exact names recorded from the real run).
- `eboot.bin` read through the package starts with the PS4 SELF magic `4F 15 3D 1D`.
- A retail package is refused by name: an RSA unpad failure on the fake-package key chain is an error
  that says the package is retail, never a guess (docs/00 §3).

## The chain (docs/02 §2.12, brief §3; facts taken, code not transcribed)

Big-endian `\x7FCNT` header of 0x1000 bytes; 32-byte entry rows (id, name offset, flags1, flags2,
offset, size, padding); names live in entry 0x200. Decryption: entry 0x10 → dk3 (RSAES-PKCS1v15 with
the PkgDerivedKey3 keyset, first 32 bytes); entry 0x20 → SHA-256(raw 32-byte entry row ‖ dk3) → iv
key, AES-128-CBC decrypt of the 256-byte image key (key = iv[16..32], iv = iv[0..16]), then RSA with
the FakeKeyset → ekpfs (32 bytes); seed = 16 bytes at `pfs_image_offset + 0x370`; HMAC-SHA256(ekpfs,
LE-u32(1) ‖ seed) → tweak key [0..16], data key [16..32]; AES-128-XTS over 0x1000-byte sectors
(IEEE P1619 tweak doubling, 0x87 reduction); "PFSC" found from 0x20000 in 0x10000 steps in the
decrypted image; sector map and blocks (stored 0x10000 or zlib); inode table (0xA8 stride, Mode@0,
Size@8, Blocks@96, loc@100, stop at Mode 0); dirent walk ("flat_path_table" at 0x10 marks uroot, "."
at 0x10 with ".." at 0x28 starts the name walk, ino/type/namelen/entsize s32 each, name at 16, types
2 file / 3 dir / 4 self / 5 parent, stop at ino 0); file bytes read block-wise by `inode.loc` through
the sector map, XTS sector `(pfsc_offset + offset) / 0x1000`, read aligned back to 0x1000, last block
truncated to the inode size.

The two RSA keysets are written as our own Rust `pub const` arrays, one file per keyset
(crypto/keys_dk3.rs, crypto/keys_fake.rs), owner decision Q11 (docs/01 §0, docs/02 §2.12). DebugRif
is not used and is not ported. `param.sfo` is parsed by its own small reader (`\0PSF`, key table at 8,
data table at 12, 20-byte index entries; TITLE, TITLE_ID, APP_VER).

## Probed header of the owned dump (read once, read-only, 2026-11-29)

magic 7F434E54; file_count 15; entry_count 27; entry table at 0x2A80; body 0x2000; content id
`UP1023-CUSA03235_00-0000000000000000`; flags 0xA000000; pfs_image_offset 0xA80000; pfs_image_size
0x2C6D90000; pkg_size 0x2C7810000 (equals the real file length); pfs_cache_size 0x880000
(decrypted cache 0x1100000 bytes = 4352 sectors).

## Recorded from the real run (2026-11-29)

- `param.sfo` index entries are **16 bytes** (key offset u16, type u16, value length u32, value max
  length u32, value offset u32), not the 20 the brief carried; keys sit before values in this
  dump's image (`key_table 0x194 < data_table 0x300`). The reader accepts either table order and
  was verified against the dump's own `param.sfo` (scratch copy in the temp dir).
- `info` prints: console PS4; title id CUSA03235; title `SENRAN KAGURA ESTIVAL VERSUS` (the dump's
  sfo carries it in capitals, not the mixed case the brief expected); version 01.00; content id
  `UP1023-CUSA03235_00-0000000000000000`. Exit 0.
- `list` prints 209 inner files (eboot.bin, sce_discmap.plt, session_image.png, Fnames/, Movie/,
  saveicon/, sce_module/ with libc.prx et al, sce_sys/keystone and sce_sys/about/right.sprx,
  sound/, system/, tpk/). Exit 0. This package keeps `param.sfo` and `icon0.png` as CNT entries
  (read for the probe), not inside the inner tree — recorded as seen.
- `eboot.bin` reads through the package: 0x400000 bytes starting `4F 15 3D 1D` (PS4 SELF);
  `sce_module/libc.prx` likewise. The real-dump test runs in 0.09 s (only the 17 MB cache is
  decrypted; file reads touch only their own blocks).

## Expected files

New in `crates/package/src`: `constants/pkg.rs`, `constants/pfs.rs`, `model/cnt.rs`, `model/pfs.rs`,
`crypto/mod.rs`, `crypto/keys_dk3.rs`, `crypto/keys_fake.rs`, `crypto/keys.rs`, `crypto/derive.rs`,
`crypto/xts.rs`, `formats/mod.rs`, `formats/cnt.rs`, `formats/sfo.rs`, `formats/pfsc.rs`,
`formats/pfs_tree.rs`, `services/mod.rs`, `services/pkg4.rs`, `services/pkg_read.rs`. Changed:
`lib.rs`, `constants/mod.rs`, `constants/cnt_ids.rs` (entry ids 0x10/0x20), `constants/limits.rs`,
`constants/magic.rs` (PFSC), `model/mod.rs`, `model/game.rs` (Console display), `Cargo.toml`
(aes, sha2, hmac, rsa, flate2). New in `crates/build/src`: `cli/info.rs`, `cli/list.rs`; changed:
`cli/mod.rs`, `constants/words.rs`, `constants/out.rs`. New tests: `crates/package/tests/`
(cnt, crypto, sfo, pfsc, tree, error, dump_ps4 opt-in), updated `crates/build/tests/cli_tests.rs`.
Docs: this file.

Out of scope: extraction to disk, window/front/config, PS5 formats, SELF unwrapping beyond the magic
check, updates/DLC, PS5 Np entries.

## Verification lines

1. `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` — green;
   default run seconds-fast (synthetic fixtures only).
2. Unit tests: CNT header/entries/names on synthetic bytes; SHA-256, HMAC-SHA256, AES-128-CBC and
   AES-128-XTS on published hard-coded vectors; the GF(2^128) doubling; sfo on a built fixture;
   zlib block decompress; error Display names file, offset and field; the dirent walk on synthetic
   decompressed blocks; the retail refusal by name on a garbage-key synthetic package.
3. Real-dump test (runs in every `cargo test`; without `PSXRS_DUMP_PS4` it reports and passes):
   with `$env:PSXRS_DUMP_PS4` set, `cargo test --release -p package --test dump_ps4_tests`
   asserts console PS4, title id CUSA03235, the dump's title, content id, the file list contents,
   and the SELF magic of `eboot.bin`'s and `libc.prx`'s first 4 bytes.
4. The real CLI: `target\release\psxrs-build.exe info "<dump>"` (exit 0, the five info lines) and
   `... list "<dump>"` (exit 0, 209 inner files). Outputs recorded verbatim in the report.
5. The style check stays green: every new file within 200/250 lines wrapped at 100 columns; the two
   key files are exactly two, one per keyset.

## Risks

- `pfs_cache_size * 2` as the decrypted-cache length comes from the reference ("seems to be ok");
  the probed value gives 0x1100000 bytes. If the PFSC tree does not fit that cache, the failure is
  reported honestly and the length derivation is revisited with the dump's own numbers.
- The dirent walk relies on listings ending at `ino == 0` and blocks starting at dirent boundaries,
  as the reference does; the real run's file list is checked for completeness (`eboot.bin`,
  `sce_sys/param.sfo`, `sce_sys/icon0.png` present, counts sane).
- RSA unpad strictness: a fake package's ciphertexts unpad cleanly under PKCS1 v1.5; a retail one
  does not. Both RSA failures name the package as retail in the error.

## W-PKG: directories of several blocks (2026-12-01, branch `wave-pkg`, from main 7384c38)

**Problem.** Both Samurai Maiden packages (CUSA35122) were refused at `0x10000`, field `dirent`
("file ends inside this field"). Peach Beach Splash's update failed `list` the same way.

**Cause (read from the decrypted trees).** They are fake packages: the fake-package keys open
them. Their outer PFS is like that of the packages we read (version 1, mode `0xd`, 64 KiB
blocks), and so is the inner one (version 1, mode `0x8`, 64 KiB blocks in a PFSC). Each has one
directory of more than one block, and no package read before has any. In every block of that
directory except the last, the last entry ends exactly at the block's end, so no entry with
inode 0 follows it. The walk stopped only at inode 0, and read an entry's header past the block.

| Package | Inodes | The directory | Entries in each of its blocks |
|---|---|---|---|
| Samurai Maiden 1.00 | 3,177 | inode 10, blocks 21 to 26 | 554, 471, 525, 494, 692, 47 |
| Samurai Maiden update | 1,077 | inode 10, blocks 15 and 16 | 542, 475 |
| Peach Beach Splash update | 2,420 | inode 9, 2 blocks from 18 | 1638, 74 |

**Layout, and its sources.** A directory is a run of blocks. An entry never crosses a block, and
a block's entries end at inode 0 or at the block's end. Only a directory's first block has "."
and "..". The inode gives the directory's first block and block count. Facts from
`rps5e/crates/ps5pkg/src/pfs.rs` (the notes on directories), `pkg-to-anyps5/src/pfs.rs`
(`Dirents`) and shadPS4Plus `pkg.cpp` (its loop also ends with the block), checked against the
three packages' own inodes.

**Plan.** `formats/dirent.rs` says where a block's entries end (fewer than 16 bytes left, all
zero). `formats/pfs_tree.rs` uses it for directories. A block that does not start with "." must
be a later block of the current directory, inside its inode's block count and size. More names than the
superblock's inode count is an error as soon as it happens. Errors inside a tree block give the
offset in the decompressed tree, not in the block. The super-root's listing must still end at
inode 0, because the root's inode number comes from its count. `formats/cnt.rs`: the check of
the PFS image's end cannot overflow. New tests: `tests/directory_blocks_tests.rs`, and the
opt-in `tests/directory_blocks_dump_tests.rs`, over the package in `PSXRS_DUMP_PS4`.

**Empty files.** Samurai Maiden's update has 132 regular files of size 0. Each has one block in
its inode, and the reader refused them. A file now needs exactly the blocks its size fills, and
one if it is empty, so an empty file opens with size 0. A size with too few blocks (or none), or
too many, is refused. Nothing in the 132 inodes marks them as anything but files: their flags
(`0x10`) are those of other files, and 86 of them are not in the base, so they do not stand for
base files. The other 46 have the path of a base file that is not empty (274,091,031 bytes
together). As for any file, the update's copy wins. No run of the title has shown that this is
what it expects. Tests: `tests/file_size_tests.rs`.

**The last blocks of a package.** Each block was read with 0x11000 bytes, whatever its size, so a
block near the package's end was refused: the read went past the file. The reader now reads only
the whole 0x1000-byte sectors that hold the block. A file that ends inside them is still refused.
Five files did not read whole before: one in each of Bullet Girls' two packages, one in Burst
Re:Newal's update and two in Peach Beach Splash's. They now read in full, at the sizes in their
inodes (the largest is 4,572,323,400 bytes). The CPK and AWB files start with their formats'
signatures. The three CAT files have none that we know. Tests: `tests/block_read_tests.rs`.

**Checked** on the 318 packages, read-only: `info` and `list` are the same as before, except that
the three packages' lists now read (3,161, 1,061 and 2,344 files; with the directories and the
path table, that is every inode). In the ten packages over 16 MiB, five 4 KiB reads of every
file gave 41,742 results identical without and with the block-read change. The 13 that failed
without it now read. Every package's stored digests match what was checked: the image's first
64 KiB (header `0x460`), the plain metadata entries (entry `0x1`), and up to 263 sampled 64 KiB
blocks of the image, with its last 64 (`playgo-chunk.sha`, 4 bytes of SHA-256 for each block).
Those digests cover the stored bytes, not the decoded files.

**Not read:** the 308 add-on packages. They are refused as before: 285 at the PFS cache size, and
23 at the PFS image's range. The updates of Burst Re:Newal and Peach Beach Splash, which have
only folder dumps beside them, are refused by `bringup` as before. That is correct, as an update
is not the whole game, and the error says that the application package must be in the same folder.

**Samurai Maiden's import diff** then stopped in `libc.prx`, at `0xf2b12` ("unsupported
DW_EH_PE format"). That address is in `.eh_frame`, right after a record whose stored LSDA pointer
is 0: its function has no LSDA. The loader added the pointer's base to the 0, and read unwind
data as an LSDA. A stored 0 is now no LSDA (`crates/loader/src/formats/eh_fde.rs`, the one change
outside this crate; the fact is from AnyPS5 `55106ef002`, `Unwind.hpp:87`). `bringup` and
`census` print the same with and without the change for the eight other packages over 16 MiB
and the four folder dumps. No title was built, so lifted output was not compared.

For the base, and for the update over it, the diff gives 876 library and NID pairs, 370 covered
and 506 missing. The two outputs are identical, although all 12 executables in the update differ
from the base's. **These counts are not the whole game:** the census reads `eboot.bin` and
`sce_module`, and not the 8 modules under `Media`, one of them `Il2CppUserAssemblies.prx`
(64 MB). Those modules' own imports are not counted, and 26 of the 506 are from the library
`Il2CppUserAssemblies`, which has the name of that module and is not a system library.

Lead rerun recorded in ledger: 57 tests at merge (49 package + 7 CLI + 1 style); the ledger row
previously said 59 (audit 2026-11-29).
