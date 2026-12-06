//! Render targets in kept tables (lead, 2026-12-06): GTA VI's table holds the targets its
//! draws write (the G-buffer), so a draw may bind a table that shows one of its own
//! attachments. Such an element is a view of the target's own image, in the feedback-loop
//! layout (`VK_EXT_attachment_feedback_loop_layout`): a target a kept table has shown is from
//! then on drawn into and sampled in that layout (`Target::in_table`), so an element of a
//! draw's attachment is valid, and reads what the console's would, as long as the program
//! doesn't sample texels it writes. A draw moves its tables' other targets into that layout
//! (`record.rs`), a barrier only where the layout changes. An element whose target has
//! another image now (the target was made again) is viewed again before the draw. A T# that
//! shows part of a target is refused by name.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use ash::vk;

use super::super::sets::target_key;
use super::super::targets::Target;
use super::DeviceTables;
use super::table_apply::missing_target;
use super::table_set::{DeviceTable, Elements, TableImage};
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::Context;
use crate::services::renderer::request::TableKey;

/// The element of a target `texture` shows: a view of its image, and the target is from now on
/// in the feedback-loop layout.
pub(super) fn shown(
    context: &Context,
    target: &mut Target,
    texture: &Texture,
) -> Result<Arc<TableImage>, Error> {
    let address = target.spec.address;
    if !context.supported.feedback_loop {
        return Err(Error::Unsupported(format!(
            "the render target at {address:#x} in a kept bindless table, on a device without \
             VK_EXT_attachment_feedback_loop_layout"
        )));
    }
    let whole = target.image.extent;
    if texture.part_of((whole.width, whole.height)).is_some() {
        return Err(Error::Unsupported(format!(
            "part of the render target at {address:#x} in a kept bindless table"
        )));
    }
    let (key, _) = target_key(context, target, texture)?;
    target.in_table = true;
    Ok(Arc::new(TableImage {
        _image: None,
        view: target.image.sampled_view(key)?,
        layout: vk::ImageLayout::ATTACHMENT_FEEDBACK_LOOP_OPTIMAL_EXT,
        target: Some((address, target.image.image, *texture)),
    }))
}

/// The image the elements of `address` were viewed in.
fn viewed(table: &DeviceTable, elements: &[u32]) -> Option<vk::Image> {
    let Elements::Images(images) = &table.elements else {
        return None;
    };
    let first = images.get(*elements.first()? as usize)?.as_ref()?;
    first.target.map(|(_, image, _)| image)
}

impl DeviceTables {
    /// Whether a target that an element of `key` shows has another image now, or is gone.
    pub(super) fn stale(&self, key: &TableKey, targets: &HashMap<u64, Target>) -> bool {
        let Some(table) = self.tables.get(key) else {
            return false;
        };
        (table.targets.iter()).any(|(address, elements)| {
            let now = targets.get(address).map(|it| it.image.image);
            now.is_none() || now != viewed(table, elements)
        })
    }

    /// Views every element of `key` whose target has another image again, and notes the
    /// table's targets in `shown`. The table's draws have finished (`tables.rs`).
    pub(super) fn refresh(
        &mut self,
        key: &TableKey,
        (targets, context): (&mut HashMap<u64, Target>, &Context),
        shown_targets: &mut HashSet<u64>,
    ) -> Result<(), Error> {
        let Some(table) = self.tables.get_mut(key) else {
            return Ok(());
        };
        let stale: Vec<(u64, Vec<u32>)> = (table.targets.iter())
            .filter(|(address, elements)| {
                let now = targets.get(*address).map(|it| it.image.image);
                now != viewed(table, elements)
            })
            .map(|(address, elements)| (*address, elements.clone()))
            .collect();
        shown_targets.extend(table.targets.keys());
        if stale.is_empty() {
            return Ok(());
        }
        let held = format!("the kept table at {:#x} is held by a draw", key.address);
        let table = Arc::get_mut(table).ok_or(Error::Driver(held))?;
        let Elements::Images(images) = &mut table.elements else {
            return Ok(());
        };
        let mut written = Vec::new();
        for (address, elements) in stale {
            let target = targets
                .get_mut(&address)
                .ok_or_else(|| missing_target(address))?;
            for element in elements {
                let place = images.get_mut(element as usize);
                let Some(Some(old)) = place else {
                    continue;
                };
                let Some((_, _, texture)) = old.target else {
                    continue;
                };
                *old = shown(context, target, &texture)?;
                written.push(element);
            }
        }
        written.sort_unstable();
        table.write(&written);
        Ok(())
    }
}
