//! Four-byte container magics, little-endian byte order as they appear at offset 0 of a file.
//! Sources: docs/01-PLAN.md and docs/02-PS4-RECOMP-STUDY.md sections 2.10 and 2.12 (read from the
//! format studies, not guessed).

/// PS4 package (fake or retail): `\x7FCNT`, also the inner container a PS5 package embeds.
pub const TITLE_DATA_MAGIC: [u8; 4] = [0x7F, 0x43, 0x4E, 0x54];

/// PS5 package header: `\x7FFIH`.
pub const FIH_MAGIC: [u8; 4] = [0x7F, 0x46, 0x49, 0x48];

/// PS4 SELF/fSELF container.
pub const SELF_MAGIC_PS4: [u8; 4] = [0x4F, 0x15, 0x3D, 0x1D];

/// PS5 SELF/fSELF container.
pub const SELF_MAGIC_PS5: [u8; 4] = [0x54, 0x14, 0xF5, 0xEE];

/// Plain ELF: a decrypted executable, or one already unwrapped from a SELF.
pub const ELF_MAGIC: [u8; 4] = [0x7F, 0x45, 0x4C, 0x46];

/// `param.sfo` (PSF) header magic.
pub const PSF_MAGIC: [u8; 4] = [0x00, 0x50, 0x53, 0x46];

/// The compressed-block container inside a decrypted PS4 PFS image.
pub const PFSC_MAGIC: [u8; 4] = [0x50, 0x46, 0x53, 0x43];

/// `sce_sys/playgo-chunk.dat`: `plgo` (shadPS4Plus `core/file_format/playgo_chunk.h:11`, and the
/// first bytes of every DUMPS title's file).
pub const PLAYGO_MAGIC: [u8; 4] = *b"plgo";
/// A PS5 package's `playgo-chunk.dat`: `plgx`, the same layout (rps5e `ps5hle/playgo.rs:9-10,81`,
/// AnyPS5 `libScePlayGo/Export.cpp:64`; GTA VI's file size and tables are where `plgo` has them).
pub const PLAYGO_MAGIC_PS5: [u8; 4] = *b"plgx";
