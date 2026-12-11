//! The surfaces a dispatch binds (`stored.rs`), each held by the dispatch while it runs: an
//! image the device keeps from an earlier dispatch's store, a new one, or a drawn colour
//! target's own image. A target's binding shows the levels its T# names in the T#'s number
//! type (`sets::target_key`, as a draw samples it); a stored one is one level, with no channel
//! selects, in a format of the target's family the device can store to (targets are made with
//! storage usage where their format allows it, `storage_usage`). A target stored to is no
//! longer fresh, and its parts are copied again (`writes`). Every surface goes back where it
//! came from even when the dispatch fails, but a new image, which holds nothing then.

use std::sync::Arc;

use ash::vk;

use super::super::RenderDevice;
use super::super::sets::target_key;
use super::super::targets::Target;
use super::{DispatchImage, Stored};
use crate::constants::objects::KEPT_WAVE_SAMPLED;
use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::context::Context;
use crate::services::platform::resources::{Image, ImageView, ViewKey};
use crate::services::renderer::request::StoredKey;
use crate::services::renderer::textures::target_views::{target_view, view_family};

/// Texels a dispatch uploads (`DispatchImage::texels`).
type Texels = Arc<Vec<Vec<u8>>>;

/// An image a dispatch only sampled, kept with the texels uploaded to it: the next dispatch
/// given the same texels (the texel cache's same `Arc`, after it compared every byte) binds it
/// without an upload.
pub(in crate::services::platform::render) struct Sampled {
    key: StoredKey,
    image: Image,
    from: Texels,
}

/// A surface the dispatch holds.
pub(super) enum Owned {
    /// Kept from an earlier dispatch's store.
    Kept(StoredKey, Image),
    /// Made for this dispatch; kept after it when it stores.
    New(StoredKey, Image, bool),
    /// A drawn target, and whether the dispatch stores to it.
    Target(Target, bool, Vec<super::target_parts::Part>),
    /// Sampled only, with the texels it holds (`Sampled`); whether they are there already.
    Sampled(StoredKey, Image, Texels, bool),
}

impl Owned {
    pub fn image(&self) -> &Image {
        match self {
            Self::Kept(_, image) | Self::New(_, image, _) | Self::Sampled(_, image, ..) => image,
            Self::Target(target, ..) => &target.image,
        }
    }

    pub fn image_mut(&mut self) -> &mut Image {
        match self {
            Self::Kept(_, image) | Self::New(_, image, _) | Self::Sampled(_, image, ..) => image,
            Self::Target(target, ..) => &mut target.image,
        }
    }

    /// Whether the image holds its texels already, so the dispatch uploads none.
    pub fn holds_texels(&self) -> bool {
        matches!(self, Self::Sampled(_, _, _, true))
    }
}

/// Whether the device stores to images of `format`.
fn stores_to(context: &Context, format: vk::Format) -> bool {
    let features = context.format_features(format);
    features.contains(vk::FormatFeatureFlags::STORAGE_IMAGE)
}

/// The usage a colour target of `format` adds so a dispatch can store to it: where the format
/// or another of its family does (an SRGB target is stored to through its UNORM view, the
/// image made with extended usage, `Image::with_parts_in`).
pub(in crate::services::platform::render) fn storage_usage(
    context: &Context,
    format: vk::Format,
) -> vk::ImageUsageFlags {
    let family = view_family(format);
    match stores_to(context, format) || family.iter().any(|it| stores_to(context, *it)) {
        true => vk::ImageUsageFlags::STORAGE,
        false => vk::ImageUsageFlags::empty(),
    }
}

/// A drawn target's binding's view (see the module's notes).
pub(super) fn shown_target(
    context: &Context,
    target: &Target,
    image: &Image,
    (wanted, texture): (&DispatchImage, &Texture),
) -> Result<Arc<ImageView>, Error> {
    let at = target.spec.address;
    if wanted.atomic {
        let text = format!("an image atomic on the render target at {at:#x}");
        return Err(Error::Unsupported(text));
    }
    let kind = wanted.view.kind;
    if !wanted.stored {
        let (mut key, _) = target_key(context, target, texture)?;
        key.kind = kind;
        return image.sampled_view(key);
    }
    let (format, _) = target_view(texture, target.spec.format)?;
    // The view's format stores, and the target was made able to (its family stores).
    let family = view_family(target.spec.format).contains(&format);
    let made = !storage_usage(context, target.spec.format).is_empty();
    if !stores_to(context, format) || !made || !(family || format == target.spec.format) {
        return Err(Error::Unsupported(format!(
            "a dispatch that stores to the render target at {at:#x} as {format:?}, of format \
             {:?}, which the device can't store to",
            target.spec.format
        )));
    }
    let (plain, color) = (vk::ComponentMapping::default(), vk::ImageAspectFlags::COLOR);
    let level = (texture.base_level, 1);
    let mut key = ViewKey::new(kind, format, plain, color, level, (0, 1));
    if format != target.spec.format {
        key.usage = vk::ImageUsageFlags::STORAGE;
    }
    image.sampled_view(key)
}

#[cfg(test)]
#[path = "tests/stored_srgb.rs"]
mod tests;

impl RenderDevice {
    /// The surface `key`'s bindings show, held for the dispatch.
    pub(super) fn take_surface(
        &mut self,
        key: &StoredKey,
        bindings: &[&DispatchImage],
    ) -> Result<Owned, Error> {
        let stored = bindings.iter().any(|it| it.stored);
        if bindings.iter().any(|it| it.target.is_some()) {
            let at = key.address;
            let target = self.targets.remove(&at);
            let target =
                target.ok_or_else(|| Error::Driver(format!("no render target at {at:#x}")));
            return Ok(Owned::Target(target?, stored, Vec::new()));
        }
        let sampled = self.held.sampled.remove(&key.address);
        let kept = self.held.stored.remove(&key.address);
        let texels = bindings.iter().find_map(|it| it.texels.clone());
        Ok(match (kept.filter(|it| it.key.covers(key)), texels) {
            (Some(kept), _) => Owned::Kept(*key, kept.image),
            (None, Some(texels)) if !stored => {
                let same = |it: &Sampled| it.key == *key && Arc::ptr_eq(&it.from, &texels);
                match sampled.filter(same) {
                    Some(it) => Owned::Sampled(*key, it.image, texels, true),
                    None => {
                        let image = super::stored_parts::new_image(self, key, false)?;
                        Owned::Sampled(*key, image, texels, false)
                    }
                }
            }
            (None, _) => Owned::New(
                *key,
                super::stored_parts::new_image(self, key, stored)?,
                stored,
            ),
        })
    }

    /// Puts each surface back: a new one only after a dispatch that `ran`.
    pub(super) fn put_back(&mut self, owned: Vec<Owned>, ran: bool) {
        for surface in owned {
            match surface {
                Owned::Kept(key, image) => {
                    self.held.stored.insert(key.address, Stored { key, image });
                }
                Owned::New(key, image, true) if ran => {
                    self.held.stored.insert(key.address, Stored { key, image });
                }
                Owned::New(..) => {}
                Owned::Sampled(key, image, from, _) if ran => {
                    if self.held.sampled.len() >= KEPT_WAVE_SAMPLED {
                        self.held.sampled.clear();
                    }
                    let sampled = Sampled { key, image, from };
                    self.held.sampled.insert(key.address, sampled);
                }
                Owned::Sampled(..) => {}
                Owned::Target(mut target, stored, _parts) => {
                    if stored && ran {
                        target.fresh = false;
                        target.writes += 1;
                    }
                    self.targets.insert(target.spec.address, target);
                }
            }
        }
    }
}
