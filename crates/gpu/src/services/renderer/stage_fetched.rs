//! A pixel program's images read from a colour attachment (ISSREF item 6, the reference's
//! framebuffer fetch): an image the program reads only at the fragment's own pixel
//! (`ImageResource::own_pixel`) whose T# is one of the draw's colour targets, at its address,
//! in its format, its channels in order, from level 0, as a plain 2D image. The module reads
//! it as a subpass input with the attachment's index (`ShaderRegisters::fetched`); the draw
//! binds the attachment itself (`Bound::Attachment`), makes no copy, and leaves the pass open.
//! Only where the driver reads attachments so (`Context::reads_attachments`).

use ash::vk;
use os::GuestAccess;

use super::{Module, Texture, words_at};
use crate::model::{Error, Registers};
use crate::services::renderer::targets::colors;
use crate::services::renderer::textures::target_views::target_view;

/// T# type 9: a 2D image.
const PLANE: u32 = 9;

/// The module's images the draw reads from its colour attachments, by binding, with each
/// attachment's index among the draw's.
pub(super) fn fetched(
    module: &Module,
    registers: &Registers,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<(u32, u32)>, Error> {
    let images = module.resources.images.iter();
    let mut own = images.filter(|it| it.own_pixel && !it.stored).peekable();
    if own.peek().is_none() || !module.writes_color {
        return Ok(Vec::new());
    }
    let targets = colors(registers)?;
    let mut fetched = Vec::new();
    for image in own {
        let words = words_at(&image.location, user_data, memory, 8)?;
        let texture = Texture::from_words(words[..8].try_into().unwrap_or_default());
        if texture.kind != PLANE || texture.base_level != 0 {
            continue;
        }
        // The attachments sit at their export indexes (`record.rs`, a null view between).
        for (index, target) in &targets {
            let index = *index;
            if target.address != texture.address || target.layers != 1 || target.layer != 0 {
                continue;
            }
            let (format, channels) = target_view(&texture, target.format)?;
            if format == target.format && in_order(channels) {
                fetched.push((image.binding, index));
            }
        }
    }
    Ok(fetched)
}

/// Whether the view shows the channels as the attachment holds them.
fn in_order(channels: vk::ComponentMapping) -> bool {
    use vk::ComponentSwizzle as S;
    let each = [
        (channels.r, S::R),
        (channels.g, S::G),
        (channels.b, S::B),
        (channels.a, S::A),
    ];
    each.iter().all(|(it, own)| *it == S::IDENTITY || it == own)
}
