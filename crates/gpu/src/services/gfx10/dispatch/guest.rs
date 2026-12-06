//! A dispatch that reads guest memory through pointers in VGPRs (docs/waves/RDNA.md batch 12):
//! what it needs before it runs. The runs themselves and the check of what they read are
//! `guest_rounds.rs`.

use os::sections::GuestSections;
use shader::{DispatchInputs, DispatchModule, MemoryRange};

use super::super::Outside;
use super::program::refused;
use crate::model::Error;
use crate::services::platform::GuestImports;

/// The guest map's binding, the guest's sections and the imports, for a module that reads by
/// address.
pub(super) type ByAddress<'a> = Option<(u32, &'a dyn GuestSections, &'a mut GuestImports)>;

/// Whether the module stores to an image (a texel store or an atomic).
fn stores_images(module: &DispatchModule) -> bool {
    let plan = module.resources();
    let images = plan.images.iter().map(|image| image.binding);
    let images: Vec<u32> = images
        .chain(plan.built_images.iter().map(|image| image.binding))
        .collect();
    let accesses = module.accesses().iter();
    accesses
        .filter(|access| access.stores)
        .any(|access| images.contains(&access.binding))
}

/// What a module that reads guest memory by address needs; refused by name when there isn't.
/// A run that wanted memory not yet imported runs again (`guest_rounds.rs`): its buffer
/// stores went to copies, but the device keeps an image's texels, so a second run would store
/// to them twice. A module that only reads images runs again as it ran.
pub(super) fn prepare<'a>(
    module: &DispatchModule,
    outside: Outside<'a>,
    imported: &'a mut Option<GuestImports>,
) -> Result<ByAddress<'a>, Error> {
    let Some(binding) = module.resources().guest_map else {
        return Ok(None);
    };
    if stores_images(module) {
        return Err(refused(
            "reads guest memory by address and stores to images, which a second run would \
             store to again: no rule",
        ));
    }
    let sections = outside.guest.sections().ok_or_else(|| {
        refused("reads guest memory by address, which isn't kept as sections here")
    })?;
    let imports = match imported {
        Some(imports) => imports,
        empty => {
            let source = outside
                .source
                .ok_or_else(|| refused("has no device to run on"))?;
            let context = source.host()?.lock()?.context().clone();
            empty.insert(GuestImports::create(context)?)
        }
    };
    Ok(Some((binding, sections, imports)))
}

/// The memory of the bindings in `stored`.
pub(super) fn stored(inputs: &DispatchInputs<'_>, stored: &[u32]) -> Vec<MemoryRange> {
    let bound = inputs.memory.iter();
    let bound = bound.filter(|bound| stored.contains(&bound.binding));
    bound.map(|bound| bound.range).collect()
}
