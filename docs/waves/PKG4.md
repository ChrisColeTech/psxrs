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

Lead rerun recorded in ledger: 57 tests at merge (49 package + 7 CLI + 1 style); the ledger row
previously said 59 (audit 2026-11-29).
