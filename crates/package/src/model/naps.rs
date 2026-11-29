//! Parsed `naps_pkg_layout.dat` types (pure; parsing lives in `formats::naps`).

/// The packed header's six counts (`constants::naps`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counts {
    pub files: u32,
    pub compression_type: u8,
    pub keys: u32,
    pub shuffle: u32,
    pub ublocks: u32,
    pub outer_blocks: u32,
    pub cblock_infos: u32,
}

impl Counts {
    /// The u2c table covers the ublock count rounded up to whole bytes-of-8.
    pub fn u2c_count(&self) -> usize {
        ((self.ublocks + 8) >> 3) as usize
    }
}

/// One file-offset record: the logical offset of a file boundary and its kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FileOffset {
    pub kind: u8,
    pub offset: u64,
}

/// One 9-byte CblockInfo record, unpacked. Run-base rows hold a 256 KiB start; data rows hold the
/// codec flags and the first Kraken chunk's stored length.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cblock {
    pub is_run_base: bool,
    /// This record's stored bytes' offset within its 256 KiB block.
    pub offset_mod: u32,
    /// The first Kraken chunk's stored length, minus one.
    pub clen_even_minus1: u32,
    pub kde_predictor: u8,
    pub shuffle_idx: u8,
    /// Run base only: the run's 256 KiB block index, doubled.
    pub start_256k: u32,
}

impl Cblock {
    /// The first Kraken chunk's stored length.
    pub fn even_comp(&self) -> u32 {
        self.clen_even_minus1 + 1
    }

    /// KDE predictor bit 1 selects the Kraken codec.
    pub fn kraken(&self) -> bool {
        self.kde_predictor & 2 != 0
    }

    /// The codec flags word passed to the Kraken decoder.
    pub fn kraken_flags(&self) -> u32 {
        u32::from(self.kde_predictor) | (u32::from(self.shuffle_idx) << 4)
    }

    /// Where a run base's stored bytes sit: its 256 KiB start plus the next record's offset.
    pub fn run_on_disk(&self, next: &Cblock) -> u64 {
        u64::from(self.start_256k / 2) * crate::constants::naps::UBLOCK_SIZE
            + u64::from(next.offset_mod)
    }
}

/// One placement of the CblockInfo table that passed the structural checks. Only the walk over all
/// blocks can tell two placements apart, and two that both cover the image are an error.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Candidate {
    /// The placement's start offset inside `naps_pkg_layout.dat`.
    pub start: usize,
    pub cblocks: Vec<Cblock>,
}

/// One inner-image block as the walk resolved it: logical position, stored position and codec.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UBlock {
    pub logical: u64,
    /// Offset in `pfs_image.dat`; 0 marks a sparse block that reads as zeros.
    pub on_disk: u64,
    /// Stored bytes; 0 marks a sparse block.
    pub comp: u32,
    pub uncomp: u32,
    pub kraken: bool,
    pub even_comp: u32,
    pub flags: u32,
}

/// Block-kind counters of a resolved walk.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlockStats {
    pub stored: usize,
    pub kraken: usize,
    pub sparse: usize,
}
