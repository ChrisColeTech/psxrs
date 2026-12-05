//! A dispatch's descriptors, read once, and whether the module can use them.
//!
//! **Only a raw buffer (stride 0) has a bounds rule here, and only with no record index.**
//! Every access must end by the V#'s record count, which is then in bytes. That is in range
//! under gfx7's rule and gfx10's range checks 1 to 3, so the console wouldn't drop it.
//! gfx10's check 0 drops every access to a buffer with stride 0, so it is refused. So are
//! strides, swizzling, adding the lane number, and (at compile time) `idxen`, formats and
//! `addr64`.

use super::dispatch_memory::DispatchMemory;
use super::dispatch_module::{DispatchModule, refuse};
use super::draw_values::DrawValues;
use super::{Error, Generation, WordPath};
use crate::constants::gfx10::{
    ADDRESS_HIGH_MASK, V_ADD_LANE, V_RANGE_SHIFT, V_SWIZZLE, V_TWO_BITS, V_TYPE_SHIFT,
};
use crate::constants::{
    BUFFER_STRIDE_MASK, BUFFER_STRIDE_SHIFT, IMAGE_DESCRIPTOR_DWORDS,
    IMAGE_DESCRIPTOR_SHORT_DWORDS, IMAGE_TYPE_SHIFT,
};

pub(super) struct Descriptors {
    pub buffers: Vec<(u32, [u32; 4])>,
    pub images: Vec<(u32, [u32; 8])>,
    pub samplers: Vec<(u32, [u32; 4])>,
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
        let plan = &module.shader.resources;
        if !plan.fetched.is_empty() {
            return refuse("a formatted load in a dispatch has no check");
        }
        if !plan.built.is_empty() {
            return refuse("a V# a dispatch builds in registers has no check");
        }
        let mut found = Self {
            buffers: Vec::new(),
            images: Vec::new(),
            samplers: Vec::new(),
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
            // The module's image has the shape of the T# it was compiled with.
            let kind = |words: [u32; 8]| words[3] >> IMAGE_TYPE_SHIFT;
            if image.descriptor.map(kind) != Some(kind(descriptor)) {
                return refuse(format!(
                    "binding {}: the module wasn't compiled for this T#'s type, {}",
                    image.binding,
                    kind(descriptor)
                ));
            }
            found.images.push((image.binding, descriptor));
        }
        for sampler in &plan.samplers {
            let descriptor = words(values, &sampler.location, 4)?;
            found.samplers.push((sampler.binding, descriptor));
        }
        Ok(found)
    }

    pub fn memory_bindings(&self) -> impl Iterator<Item = u32> {
        let buffers = self.buffers.iter().map(|buffer| buffer.0);
        buffers.chain(self.images.iter().map(|image| image.0))
    }

    /// How many bytes of a raw buffer are in range.
    pub fn size(&self, binding: u32) -> Option<u64> {
        let found = self.buffers.iter().find(|buffer| buffer.0 == binding);
        found.map(|(_, descriptor)| descriptor[2].into())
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
    if stride != 0 {
        let text = format!("binding {binding}: a stride of {stride} has no bounds rule");
        return refuse(text);
    }
    if generation == Generation::Gfx10 && control >> V_RANGE_SHIFT & V_TWO_BITS == 0 {
        return refuse(format!(
            "binding {binding}: range check 0 drops every access with a stride of 0"
        ));
    }
    let address = u64::from(high & ADDRESS_HIGH_MASK) << u32::BITS | u64::from(low);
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
