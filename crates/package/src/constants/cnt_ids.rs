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

/// The fixed name of a CNT entry whose id names no metadata file.
pub const UNNAMED_ENTRY: &str = "unnamed.bin";

/// The well-known name of a CNT entry that carries no row in the name table (docs/02 section
/// 2.10). The full table both consoles share; unknown ids are `UNNAMED_ENTRY`.
pub fn well_known_name(id: u32) -> &'static str {
    match id {
        0x0001 => "digests.bin",
        0x0010 => "entry_keys.bin",
        0x0020 => "image_key.bin",
        0x0080 => "general_digests.bin",
        0x0100 => "metas.bin",
        0x0200 => "entry_names.bin",
        0x0400 => "license.dat",
        0x0401 => "license.info",
        0x0402 => "nptitle.dat",
        0x040A => "imagedigs.dat",
        0x1001 => "playgo-chunk.dat",
        0x1200 => "icon0.png",
        0x1220 => "pic0.png",
        0x1240 => "snd0.at9",
        0x1280 => "icon0.dds",
        0x12A0 => "pic0.dds",
        0x2000 => "param.json",
        0x2010 => "playgo-hash-table.dat",
        0x2011 => "playgo-ficm.dat",
        _ => UNNAMED_ENTRY,
    }
}
