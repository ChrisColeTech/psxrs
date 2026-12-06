//! A dispatch's bindless tables of T#s (`ValueKind::TableImage`), read in its check: every
//! whole T# in each table's memory, read as the dispatch's other tables are, so that a store
//! over them is an overlap with a table (`dispatch_overlaps.rs`). Each T# that isn't all
//! zeros (the null image) must have the type the module addresses. Whoever runs the dispatch
//! binds them as one array, the null image after them, and gives the table's binding the
//! memory of all its images (`DispatchModule::table_image_words` reads them before the
//! check, to work that memory out).

use super::built_buffers::built_words;
use super::dispatch_module::{DispatchModule, refuse};
use super::draw_values::DrawValues;
use super::{Error, ImageShape, ValueId};
use crate::constants::gfx10::ADDRESS_HIGH_MASK;
use crate::constants::{BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, DWORD_BYTES, IMAGE_TYPE_SHIFT};

/// Each bindless table's T#s, by binding.
pub type TableImages = Vec<(u32, Vec<[u32; 8]>)>;

/// The bytes of one T# in a bindless table.
pub(super) const TABLE_ENTRY_BYTES: u64 = 32;
/// The most T#s a dispatch binds from one table, each made as a texture. Not a console
/// limit: a bigger table is refused by name.
pub const DISPATCH_TABLE_ENTRIES: u64 = 16_384;

/// The address and the number of whole T#s of a table's V#.
pub(super) fn table_extent([low, high, records, _]: [u32; 4]) -> (u64, u64) {
    let stride = high >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK;
    let address = u64::from(high & ADDRESS_HIGH_MASK) << u32::BITS | u64::from(low);
    let bytes = u64::from(stride.max(1)) * u64::from(records);
    (address, bytes / TABLE_ENTRY_BYTES)
}

/// Each table's T#s, by binding, read through `values`.
pub(super) fn table_images(
    module: &DispatchModule,
    values: &mut DrawValues<'_>,
) -> Result<TableImages, Error> {
    let plan = &module.shader.resources.table_images;
    let descriptors: Vec<[ValueId; 4]> = plan.iter().map(|table| table.table).collect();
    let words = built_words(&module.shader.ir, &descriptors, values)?;
    let mut found = Vec::new();
    for (table, descriptor) in plan.iter().zip(words) {
        let (address, entries) = table_extent(descriptor);
        if entries > DISPATCH_TABLE_ENTRIES {
            let limit = DISPATCH_TABLE_ENTRIES;
            return refuse(format!("a bindless table of {entries} T#s, past {limit}"));
        }
        let mut images = Vec::with_capacity(entries as usize);
        for entry in 0..entries {
            let mut words = [0; 8];
            for (index, word) in (0..).zip(&mut words) {
                let at = address + entry * TABLE_ENTRY_BYTES + index * DWORD_BYTES as u64;
                *word = values.dword(at)?;
            }
            let kind = words[3] >> IMAGE_TYPE_SHIFT;
            if words != [0; 8] && ImageShape::of_type(kind) != Some(table.shape) {
                return refuse(format!(
                    "binding {}: entry {entry} of a bindless table has type {kind}, and the \
                     module addresses a {:?} image",
                    table.binding, table.shape
                ));
            }
            images.push(words);
        }
        found.push((table.binding, images));
    }
    Ok(found)
}
