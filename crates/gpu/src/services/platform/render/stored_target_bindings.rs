//! Bind logical target parts alongside any whole-target views, retaining all view owners.
use std::sync::Arc;

use super::super::super::{RenderDevice, Target};
use super::super::DispatchImage;
use super::super::stored_parts::{upload, view};
use super::super::stored_surfaces::shown_target;
use super::Part;
use crate::model::Error;
use crate::services::platform::compute_images::BoundImage;
use crate::services::platform::resources::{Image, ImageView};
use crate::services::renderer::request::StoredKey;

fn shown(
    device: &RenderDevice,
    key: &StoredKey,
    target: &Target,
    image: &Image,
    wanted: &DispatchImage,
    views: &mut Vec<Arc<ImageView>>,
) -> Result<(u32, u32, ash::vk::ImageView, bool), Error> {
    let made = match wanted.target {
        Some(texture) => shown_target(&device.context, target, image, (wanted, &texture))?,
        None => view(device, image, key, wanted)?,
    };
    let binding = (wanted.binding, wanted.element, made.handle, wanted.stored);
    views.push(made);
    Ok(binding)
}

pub(in crate::services::platform::render::stored) fn bind<'a>(
    device: &RenderDevice,
    key: &StoredKey,
    target: &'a mut Target,
    parts: &'a mut [Part],
    bindings: &[&DispatchImage],
    views: &mut Vec<Arc<ImageView>>,
) -> Result<Vec<BoundImage<'a>>, Error> {
    let mut whole = Vec::new();
    for (index, wanted) in bindings.iter().enumerate() {
        if !parts.iter().any(|part| part.bindings.contains(&index)) {
            whole.push(shown(device, key, target, &target.image, wanted, views)?);
        }
    }
    let mut cropped = Vec::with_capacity(parts.len());
    for part in parts.iter() {
        let mut group = Vec::with_capacity(part.bindings.len());
        for &index in &part.bindings {
            group.push(shown(
                device,
                key,
                target,
                &part.image,
                bindings[index],
                views,
            )?);
        }
        cropped.push(group);
    }
    let mut found = Vec::with_capacity(parts.len() + 1);
    if !whole.is_empty() {
        let texels = bindings
            .iter()
            .filter_map(|it| it.texels.as_deref())
            .max_by_key(|it| it.len());
        found.push(BoundImage {
            stored: bindings.iter().any(|it| it.stored),
            upload: texels
                .map(|it| upload(&device.context, key, it))
                .transpose()?,
            image: &mut target.image,
            views: whole,
        });
    }
    for (part, views) in parts.iter_mut().zip(cropped) {
        found.push(BoundImage {
            stored: part.stored,
            upload: None,
            image: &mut part.image,
            views,
        });
    }
    Ok(found)
}
