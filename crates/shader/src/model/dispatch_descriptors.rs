//! A dispatch's descriptors, read once, and whether the module can use them.
//!
//! **A raw buffer (stride 0) is accessed without a record index.** Every access must end by
//! the V#'s record count, which is then in bytes. That is in range under gfx7's rule and
//! gfx10's range checks 1 to 3, so the console wouldn't drop it. gfx10's check 0 drops every
//! access to a buffer with stride 0, so it is refused.
//!
//! **A buffer with a stride is accessed with `idxen` only** (`RecordAccess`). Every access's
//! index must be below the record count, and its dword must end inside its record. That is
//! in range under gfx7's rule and gfx10's checks 0 and 1. **Checks 2 and 3 with a stride**
//! (GTA VI's `c7982181`: check 3, stride 1) look at no record: check 3 keeps an access inside
//! the V#'s record count in *bytes*, check 2 drops none while it is not zero. An access
//! without `idxen` that ends inside the buffer (check 3: the count in bytes; check 2: stride x
//! records, rps5e's footprint) is in range under both, and one with `idxen` is refused: its
//! index adds `index * stride` to an address that neither check limits. Swizzling, adding the
//! lane number, and (at compile time) formats and `addr64` are refused.

use super::built_buffers::built_words;
use super::dispatch_memory::DispatchMemory;
use super::dispatch_module::{DispatchModule, refuse};
use super::dispatch_tables::{TableImages, table_images};
use super::draw_values::DrawValues;
use super::fetch_plan::needed;
use super::{Error, Generation, ImageShape, WordPath};
use crate::constants::gfx10::{
    ADDRESS_HIGH_MASK, V_ADD_LANE, V_RANGE_SHIFT, V_SWIZZLE, V_TWO_BITS, V_TYPE_SHIFT,
};
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, GFX7_ADDRESS_HIGH_MASK, IMAGE_DESCRIPTOR_DWORDS,
    IMAGE_DESCRIPTOR_SHORT_DWORDS, IMAGE_TYPE_SHIFT,
};

pub(super) struct Descriptors {
    pub buffers: Vec<(u32, [u32; 4])>,
    pub images: Vec<(u32, [u32; 8])>,
    pub samplers: Vec<(u32, [u32; 4])>,
    pub tables: TableImages,
    /// A V#'s bits 28-29 of word 3 are its range check (gfx7 has none there).
    pub gfx10: bool,
}

/// `count` words from `location` on, zero-extended to `N`.
fn words<const N: usize>(
    values: &mut DrawValues<'_>,
    location: &WordPath,
    count: usize,
) -> Result<[u32; N], Error> {
    let mut found = [0; N];
    for (index, slot) in (0..).zip(found.iter_mut().take(count)) {
        let Some(word) = location.offset(index) else {
            return refuse(format!("no word {index} after {location}"));
        };
        *slot = values.at(&word)?;
    }
    Ok(found)
}

impl Descriptors {
    pub fn read(
        module: &DispatchModule,
        dispatch: &DispatchMemory<'_>,
        values: &mut DrawValues<'_>,
    ) -> Result<Self, Error> {
        // Formatted loads: `dispatch_fetched.rs`.
        let plan = &module.shader.resources;
        if plan.built.iter().any(|built| !built.sampler) {
            return refuse("a V# a dispatch builds in registers has no check");
        }
        let mut found = Self {
            buffers: Vec::new(),
            images: Vec::new(),
            samplers: Vec::new(),
            tables: table_images(module, values)?,
            gfx10: module.generation == Generation::Gfx10,
        };
        for buffer in &plan.buffers {
            let descriptor = words(values, &buffer.location, 4)?;
            check_buffer(module.generation, dispatch, buffer.binding, descriptor)?;
            found.buffers.push((buffer.binding, descriptor));
        }
        for image in &plan.images {
            let count = match image.short_descriptor {
                true => IMAGE_DESCRIPTOR_SHORT_DWORDS,
                false => IMAGE_DESCRIPTOR_DWORDS,
            };
            let descriptor: [u32; 8] = words(values, &image.location, count)?;
            // The module's image has the shape of the T# it was compiled with, or without one
            // (a T# in a table), the shape the instruction gave it.
            let kind = |words: [u32; 8]| words[3] >> IMAGE_TYPE_SHIFT;
            let compiled = match image.descriptor {
                Some(words) => kind(words) == kind(descriptor),
                None => Some(image.shape) == ImageShape::of_type(kind(descriptor)),
            };
            if !compiled {
                return refuse(format!(
                    "binding {}: the module wasn't compiled for this T#'s type, {} (it was for \
                     {:?}, {:?})",
                    image.binding,
                    kind(descriptor),
                    image.shape,
                    image.descriptor.map(kind),
                ));
            }
            found.images.push((image.binding, descriptor));
        }
        // A T# the dispatch works out: its words were read as the tables were, so a store
        // over them is an overlap with a table. The module has the instruction's shape.
        let program = &module.shader.ir;
        let built = built_words(program, &module.shader.built_image_values(), values)?;
        for (image, descriptor) in plan.built_images.iter().zip(built) {
            let kind = descriptor[3] >> IMAGE_TYPE_SHIFT;
            if ImageShape::of_type(kind) != Some(image.shape) {
                return refuse(format!(
                    "binding {}: the module addresses a {:?} image, and the T# has type {kind}",
                    image.binding, image.shape
                ));
            }
            found.images.push((image.binding, descriptor));
        }
        for sampler in &plan.samplers {
            let descriptor = words(values, &sampler.location, 4)?;
            found.samplers.push((sampler.binding, descriptor));
        }
        // An S# built in registers touches no memory: its words are worked out as a draw's.
        for id in needed(
            &module.shader.ir,
            plan.built.iter().flat_map(|it| it.descriptor),
        ) {
            values.add(id)?;
        }
        for built in &plan.built {
            let mut descriptor = [0; 4];
            for (slot, id) in descriptor.iter_mut().zip(built.descriptor) {
                *slot = values.word(id).ok_or_else(|| {
                    let text = format!("a word of the S# at binding {} varies", built.binding);
                    Error::InvalidIr(text)
                })?;
            }
            found.samplers.push((built.binding, descriptor));
        }
        Ok(found)
    }

    pub fn memory_bindings(&self) -> impl Iterator<Item = u32> {
        let buffers = self.buffers.iter().map(|buffer| buffer.0);
        let images = self.images.iter().map(|image| image.0);
        let tables = self.tables.iter().map(|table| table.0);
        buffers.chain(images).chain(tables)
    }

    /// A buffer's stride (0 for a raw one) and record count.
    pub fn shape(&self, binding: u32) -> Option<(u32, u32)> {
        let found = self.buffers.iter().find(|buffer| buffer.0 == binding);
        let stride = |high: u32| high >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK;
        found.map(|(_, descriptor)| (stride(descriptor[1]), descriptor[2]))
    }
}

/// The fields are at the same bits on gfx7, which has no range check field:
/// reference-matched, shadPS4Plus `video_core/amdgpu/resource.h:15-32`.
fn check_buffer(
    generation: Generation,
    dispatch: &DispatchMemory<'_>,
    binding: u32,
    [low, high, _, control]: [u32; 4],
) -> Result<(), Error> {
    if high & V_SWIZZLE != 0 || control & V_ADD_LANE != 0 || control >> V_TYPE_SHIFT != 0 {
        return refuse(format!(
            "the V# of binding {binding} is swizzled, adds the lane number, or isn't a buffer's"
        ));
    }
    let stride = high >> BUFFER_STRIDE_SHIFT & BUFFER_STRIDE_MASK;
    let range = control >> V_RANGE_SHIFT & V_TWO_BITS;
    if generation == Generation::Gfx10 && stride == 0 && range == 0 {
        return refuse(format!(
            "binding {binding}: range check 0 drops every access with a stride of 0"
        ));
    }
    // With a stride, checks 0 and 1 limit the index to the record count (check 0 also keeps an
    // access in its record); checks 2 and 3 limit none (`bytes_only`).
    let high_mask = match generation {
        Generation::Gfx7 => GFX7_ADDRESS_HIGH_MASK,
        Generation::Gfx10 => ADDRESS_HIGH_MASK,
    };
    let address = u64::from(high & high_mask) << u32::BITS | u64::from(low);
    let bound = dispatch.bound(binding)?.address;
    if bound != address {
        return refuse(format!(
            "binding {binding} starts at 0x{bound:x}, and its V# at 0x{address:x}"
        ));
    }
    // A dword access drops the low two bits of its address, so they must all be the offset's.
    if !address.is_multiple_of(4) {
        return refuse(format!(
            "binding {binding}: 0x{address:x} isn't a whole dword"
        ));
    }
    Ok(())
}
