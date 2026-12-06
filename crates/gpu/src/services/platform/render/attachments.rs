//! The views a draw draws through. A target of one level is drawn through its image's own
//! view; one with more, through a view of the level drawn, as an attachment names one level.
//! The draw keeps the view until its batch has finished.

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;

use super::Target;
use crate::model::Error;
use crate::services::platform::resources::{ImageView, ViewKey};
use crate::services::renderer::request::{DrawRequest, TargetSpec};

/// The view of each target the draw draws into, in `DrawRequest::drawn_into`'s order (its
/// colour targets, then its depth target): the drawn level's for a target of more than one,
/// else `None` (the image's own). The level views are kept in `kept`.
pub(super) fn level_views(
    request: &DrawRequest,
    targets: &HashMap<u64, Target>,
    kept: &mut Vec<Arc<ImageView>>,
) -> Result<Vec<Option<vk::ImageView>>, Error> {
    let view = |spec: TargetSpec| {
        if spec.levels == 1 {
            return Ok(None);
        }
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
        let handle = view.handle;
        kept.push(view);
        Ok(Some(handle))
    };
    request.drawn_into().map(view).collect()
}
