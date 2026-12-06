//! The views a draw draws through. A target of one level is drawn through its image's own
//! view; one with more, through a view of the level drawn, as an attachment names one level.
//! The draw keeps the view until its batch has finished.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::Target;
use crate::model::Error;
use crate::services::platform::resources::{ImageView, ViewKey};
use crate::services::renderer::request::DrawRequest;

/// The colour and the depth target's level views, `None` for a target of one level (or no
/// target). The views are kept in `kept`.
pub(super) fn level_views(
    request: &DrawRequest,
    targets: &HashMap<u64, Target>,
    kept: &mut Vec<Arc<ImageView>>,
) -> Result<[Option<vk::ImageView>; 2], Error> {
    let specs = [request.color, request.depth.map(|depth| depth.target)];
    let mut views = [None; 2];
    for (slot, spec) in views.iter_mut().zip(specs) {
        let Some(spec) = spec.filter(|spec| spec.levels > 1) else {
            continue;
        };
        let at = spec.address;
        let missing = || Error::Driver(format!("no render target at {at:#x}"));
        let target = targets.get(&at).ok_or_else(missing)?;
        let key = ViewKey::new(
            vk::ImageViewType::TYPE_2D,
            spec.format,
            vk::ComponentMapping::default(),
            target.image.aspect,
            (spec.level, 1),
            (0, 1),
        );
        let view = target.image.sampled_view(key)?;
        *slot = Some(view.handle);
        kept.push(view);
    }
    Ok(views)
}
