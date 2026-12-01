//! What a flip of a PS5 display buffer shows. Its tiling is not the PS4's, and the graphics
//! host reads a tiled buffer with the PS4's, so it is never given a PS5 buffer as tiled.
//!
//! **What was rendered into the buffer comes first,** whatever its memory holds, as on the PS4
//! (`gpu`'s `Host::present`). Memory is looked at only when the host says nothing was rendered
//! there. The memory of a rendered buffer is old, and may hold one value.
//!
//! There is no gfx10 detiler, so memory can be shown in one case: every texel of the buffer's
//! whole extent is the same. Tiling moves texels and changes none, so the buffer is then also
//! right as linear rows, and is shown as those. Any other buffer is refused by name, with the
//! first texel that differs.
//!
//! The extent is whole 64 KiB blocks of 128 x 128 texels (reference-matched: AnyPS5
//! `Execution/src/DisplayBuffer.cpp:147-148`; the buffers registered here have 4-byte texels).

use crate::video_out_port::{Attribute, Service};
use crate::{RegistryError, Surface};

const NAME: &str = "sceVideoOutRegisterBuffers2";
const BLOCK_BYTES: usize = 0x1_0000;
const BLOCK_SIDE: u32 = 128;
const TEXEL_BYTES: usize = 4;

/// Shows slot `index` if it is a PS5 buffer. Answers false, with nothing done, if it is not.
pub(super) fn present(
    service: &Service,
    index: i32,
    surface: Option<Surface>,
) -> Result<bool, RegistryError> {
    let Some(surface) = surface else {
        return Ok(false);
    };
    if group(service, index)?.is_none_or(|group| group.ps5.is_none()) {
        return Ok(false);
    }
    if service.host.present_rendered(&surface)? {
        return Ok(true);
    }
    if let Some((offset, value, first)) = other_texel(service, &surface)? {
        let detail = format!(
            "a flip of buffer {index} at {:#x}: PS5 display buffers are shown only when they \
             hold one colour, and the texel at byte {offset:#x} is {value:#010x}, not \
             {first:#010x}",
            surface.address
        );
        return Err(RegistryError::new("Unimplemented", NAME, detail));
    }
    let rows = Surface {
        tiled: false,
        ..surface
    };
    service.host.present(Some(&rows), &*service.memory)?;
    Ok(true)
}

fn group(service: &Service, index: i32) -> Result<Option<Attribute>, RegistryError> {
    let port = service.port()?;
    let slot = usize::try_from(index)
        .ok()
        .and_then(|index| port.slots.get(index).copied().flatten());
    Ok(slot.and_then(|(group, _)| port.groups.get(group).copied().flatten()))
}

/// The first texel that differs from the buffer's first one: its byte offset and value, and the
/// first texel's value.
fn other_texel(
    service: &Service,
    surface: &Surface,
) -> Result<Option<(u64, u32, u32)>, RegistryError> {
    let blocks = surface.pitch.div_ceil(BLOCK_SIDE) * surface.height.div_ceil(BLOCK_SIDE);
    let mut bytes = vec![0; BLOCK_BYTES];
    let mut first = None;
    for block in 0..u64::from(blocks) {
        let start = block * BLOCK_BYTES as u64;
        service.memory.read(surface.address + start, &mut bytes)?;
        for (index, texel) in bytes.as_chunks::<TEXEL_BYTES>().0.iter().enumerate() {
            let value = u32::from_le_bytes(*texel);
            let expected = *first.get_or_insert(value);
            if value != expected {
                let offset = start + (index * TEXEL_BYTES) as u64;
                return Ok(Some((offset, value, expected)));
            }
        }
    }
    Ok(None)
}
