//! Parsed `\x7FCNT` header and entry-table rows (pure types; parsing lives in `formats`).

/// The big-endian header fields a package reader needs. The full header is 0x1000 bytes
/// (`constants::pkg`); the byte offsets live there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CntHeader {
    pub file_count: u32,
    pub entry_count: u32,
    pub entry_table_offset: u32,
    pub body_offset: u64,
    pub body_size: u64,
    pub content_offset: u64,
    pub content_size: u64,
    /// The 36-byte ASCII content id; the title id is bytes 7..16 of it.
    pub content_id: [u8; 36],
    pub content_flags: u32,
    pub pfs_image_offset: u64,
    pub pfs_image_size: u64,
    pub pkg_size: u64,
    pub pfs_cache_size: u32,
}

impl CntHeader {
    /// The title id: the 9 ASCII bytes at content-id offset 7 (e.g. `CUSA03235`).
    pub fn title_id(&self) -> String {
        let from = crate::constants::pkg::TITLE_ID_OFFSET_IN_CONTENT_ID;
        let to = from + crate::constants::pkg::TITLE_ID_SIZE;
        self.content_id[from..to]
            .iter()
            .map(|b| *b as char)
            .collect()
    }
}

/// One 32-byte entry-table row (big-endian on disk).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CntEntry {
    pub id: u32,
    pub name_offset: u32,
    pub flags1: u32,
    pub flags2: u32,
    pub offset: u32,
    pub size: u32,
    pub padding: u64,
}

impl CntEntry {
    /// The row's raw big-endian bytes, as they sit in the entry table. The image-key derivation
    /// hashes exactly these bytes (docs/02 section 2.12: DK3 ‖ entry row).
    pub fn raw_row(&self) -> [u8; 32] {
        let mut row = [0u8; 32];
        row[0..4].copy_from_slice(&self.id.to_be_bytes());
        row[4..8].copy_from_slice(&self.name_offset.to_be_bytes());
        row[8..12].copy_from_slice(&self.flags1.to_be_bytes());
        row[12..16].copy_from_slice(&self.flags2.to_be_bytes());
        row[16..20].copy_from_slice(&self.offset.to_be_bytes());
        row[20..24].copy_from_slice(&self.size.to_be_bytes());
        row[24..32].copy_from_slice(&self.padding.to_be_bytes());
        row
    }
}
