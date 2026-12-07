//! A bindless table as a draw binds it (lead, 2026-12-06): one descriptor array kept on the
//! device per guest table, made once and changed only where the table's memory changed. A draw
//! names the table and brings the entries that changed since the draw before that used it
//! (`renderer/kept_tables.rs`); the device keeps the array and its images
//! (`platform/render/tables.rs`).

use std::sync::Arc;

use shader::ImageShape;

use super::{SamplerSpec, TextureSpec};
use crate::constants::gfx10_draw::{SAMPLER_ENTRY_BYTES, TABLE_ENTRY_BYTES};
use crate::model::descriptors::Texture;
use crate::services::platform::TableImage;

/// A table: where it is, its whole entries, and what they are. The device's array has one
/// element more, the null image or the sampler of zeros, which an index past them picks.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct TableKey {
    pub address: u64,
    pub entries: u32,
    pub kind: TableKind,
}

/// T#s, as images of the program's type, or S#s.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum TableKind {
    Images(ImageShape),
    Samplers,
}

impl TableKey {
    /// The bytes of one entry: a T# is eight words, an S# four.
    pub fn entry_bytes(&self) -> u64 {
        match self.kind {
            TableKind::Images(_) => TABLE_ENTRY_BYTES,
            TableKind::Samplers => SAMPLER_ENTRY_BYTES,
        }
    }

    /// The table's memory.
    pub fn bytes(&self) -> u64 {
        u64::from(self.entries) * self.entry_bytes()
    }

    /// The device's elements: the entries, then the one an index past them picks.
    pub fn elements(&self) -> u32 {
        self.entries + 1
    }
}

/// What an element becomes.
#[derive(Clone)]
pub(crate) enum TableEntry {
    /// A T# of zeros: the null image, which reads 0 as the console reads such a T#.
    Null,
    /// A T# whose image the device already has, under its words (`TableImages`).
    Made(Arc<TableImage>),
    /// A T# new to the device, with its texture's bytes, shared with the use kept for a draw
    /// made again (`kept_prepared.rs`).
    New(Arc<TextureSpec>),
    /// The same T# as the element given, changed before this one in the same use: its image.
    As(u32),
    /// A render target drawn earlier, by its guest address, as the T# shows it: the device's
    /// element is a view of the target's image (`platform/render/table_targets.rs`).
    Target(u64, Texture),
    Sampler(SamplerSpec),
    /// A T# whose texture isn't read yet: a use reads only so many bytes of new textures
    /// (`kept_budget.rs`), the rest come in later uses. The null image until then.
    Pending,
}

/// One element that changed: its index, the words it holds now (an S#'s four, then zeros)
/// and what it becomes.
#[derive(Clone)]
pub(crate) struct TableChange {
    pub element: u32,
    pub words: [u32; 8],
    pub entry: TableEntry,
}

/// A draw's use of a kept table. `step` counts the changes the renderer sent the table before
/// these: the device's array is in step when it has had as many (`changes` empty included);
/// one out of step is refused, not drawn with other entries. `stamp` is the write watch's look
/// made before the changed entries were read (READS.md (g)).
pub(crate) struct TableUse {
    pub key: TableKey,
    pub step: u64,
    pub stamp: Option<os::watch::Stamp>,
    /// The drawn targets' count of changes when the use was made (`Rendered::changes`).
    pub targets: u64,
    pub changes: Vec<TableChange>,
}
