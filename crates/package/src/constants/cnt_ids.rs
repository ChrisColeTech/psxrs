//! Well-known `\x7FCNT` entry-table ids (docs/02-PS4-RECOMP-STUDY.md sections 2.10 and 2.12). Names come
//! from the entry whose id is `ENTRY_ID_NAMES`; the fixed ids below name entries that carry no name.

/// The entry holding the file-name table for the whole package.
pub const ENTRY_ID_NAMES: u32 = 0x200;

/// The entry holding the keys: a seed digest, seven digests, seven encrypted keys; key 3 decrypts
/// into dk3 with the PkgDerivedKey3 keyset.
pub const ENTRY_ID_KEYS: u32 = 0x10;

/// The entry holding the encrypted image key: its raw entry row and dk3 derive the iv key.
pub const ENTRY_ID_IMAGE_KEY: u32 = 0x20;

/// `param.sfo`: title, title id, version, category (PS4).
pub const ENTRY_ID_PARAM_SFO: u32 = 0x1000;

/// `playgo-chunk.dat`.
pub const ENTRY_ID_PLAYGO_CHUNK_DAT: u32 = 0x1001;

/// `license.dat`.
pub const ENTRY_ID_LICENSE_DAT: u32 = 0x0400;

/// `icon0.png`.
pub const ENTRY_ID_ICON0: u32 = 0x1200;

/// `param.json`: title, title id, version (PS5).
pub const ENTRY_ID_PARAM_JSON: u32 = 0x2000;
