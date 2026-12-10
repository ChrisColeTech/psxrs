//! A wave-model dispatch's texture read (`compute_wave_images.rs`): a drawn target it reads
//! is bound as it, and a surface the device already holds (a dispatch stored to it) as it
//! is; any other is read from guest memory once per T# and shared by the bindings that name
//! the same words (`docs/waves/M7.md` §21), its levels made again only when its bytes changed
//! (`wave_texels.rs`, §26).

use std::sync::Arc;

use os::GuestAccess;

use crate::model::Error;
use crate::model::descriptors::Texture;
use crate::services::platform::RenderDevice;
use crate::services::renderer::bound::target_read;
use crate::services::renderer::gfx10::dispatch_images::texture_span;
use crate::services::renderer::request::StoredKey;
use crate::services::renderer::wave_texels::TexelCache;

/// One texture's levels read for this dispatch, by the T# that described them.
pub(super) type Read = Vec<(Texture, Arc<Vec<Vec<u8>>>)>;

/// The drawn target a T# reads (`is_target`: the one at its address, or the depth target
/// whose stencil plane it is, `stencil_planes.rs`), bound as that target, one held surface
/// with its Z. A store to a stencil plane is refused: the DB draws the device's plane.
pub(super) fn sampled_target(
    texture: &Texture,
    stored: bool,
    is_target: &dyn Fn(u64) -> Option<u64>,
) -> Result<Option<u64>, Error> {
    let at = texture.address;
    let sampled = is_target(at).filter(|_| target_read(texture, true));
    if stored && sampled.is_some_and(|it| it != at) {
        let text = format!("a wave-model store to the stencil plane at {at:#x}");
        return Err(Error::Unsupported(text));
    }
    Ok(sampled)
}

/// The texels the dispatch uploads for `described`: none for a drawn target or a surface the
/// device already holds, else the levels, read once per identical T#.
pub(super) fn texels_for(
    described: &Texture,
    target: bool,
    keeps: Option<&RenderDevice>,
    key: &StoredKey,
    (read, cache): (&mut Read, &mut TexelCache),
    guest: &dyn GuestAccess,
) -> Result<Option<Arc<Vec<Vec<u8>>>>, Error> {
    let kept = !target && keeps.is_some_and(|device| device.keeps(key));
    match target || kept {
        true => Ok(None),
        false => match read.iter().find(|(it, _)| it == described) {
            Some((_, levels)) => Ok(Some(Arc::clone(levels))),
            None => {
                let (texture, bytes, _) = texture_span(*described)?;
                let levels = cache.levels(&texture, bytes, guest)?;
                read.push((*described, Arc::clone(&levels)));
                Ok(Some(levels))
            }
        },
    }
}
