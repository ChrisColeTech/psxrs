//! Levels of a colour target that nothing drew into, read by a T# (a draw's or a dispatch's).
//! The console reads their memory; the device's image holds zeros there, so the read is right
//! exactly when the memory says zeros: the level's DCC keys all say the clear to zero (0x00),
//! or all say uncompressed (0xff) and its texels are zeros. Texels that aren't zeros (or keys
//! that say another code) need the level read from memory into the image, which is refused by
//! name with what was found.

use std::collections::BTreeMap;

use os::GuestAccess;

use crate::model::Error;
use crate::model::gfx10::surfaces::{CLEAR_ZERO_KEY, Layout, Rendered, Target, UNCOMPRESSED_KEY};
use crate::services::renderer::request::Bound;

/// A draw's bound target, once the levels its T# shows that nothing drew into are known to
/// hold zeros in memory; anything else is as it was bound.
pub(super) fn shown(
    bound: Bound,
    rendered: &Rendered,
    memory: &dyn GuestAccess,
) -> Result<Bound, Error> {
    let Bound::Target(at, texture) = &bound else {
        return Ok(bound);
    };
    let drawn = rendered.drawn_levels(*at);
    let range = texture.base_level..=texture.last_level;
    let undrawn: Vec<u32> = range.filter(|level| !drawn.contains(level)).collect();
    let Some(target) = rendered.at(*at).filter(|_| !undrawn.is_empty()) else {
        return Ok(bound);
    };
    hold_zeros(target, &undrawn, memory).map_err(|error| {
        Error::Unsupported(format!(
            "{undrawn:?} of the render target at {at:#x} sampled (T# levels {}..={}, levels \
             {drawn:?} were drawn): {error}",
            texture.base_level, texture.last_level
        ))
    })?;
    Ok(bound)
}

/// Whether `levels` of `target` hold zeros in memory, as the device's image does.
pub(super) fn hold_zeros(
    target: &Target,
    levels: &[u32],
    memory: &dyn GuestAccess,
) -> Result<(), Error> {
    let at = target.address;
    let refuse = |level: u32, what: String| {
        Error::Unsupported(format!(
            "level {level} of the render target at {at:#x}, which nothing drew into, holds \
             {what} in memory (reading it into the image is owed)"
        ))
    };
    let surface = target.surface()?;
    let layout = surface.layout()?;
    let mut raw: Option<Vec<u8>> = None;
    for &level in levels {
        let here = Target {
            layout: Layout {
                level,
                ..target.layout
            },
            ..*target
        };
        if let Some((keys, bytes)) = here.keys() {
            let size =
                usize::try_from(bytes).map_err(|_| refuse(level, "keys too large".into()))?;
            let mut found = vec![0; size];
            memory.read(keys, &mut found)?;
            let mut codes = BTreeMap::new();
            for key in found {
                *codes.entry(key).or_insert(0u64) += 1;
            }
            if codes.keys().all(|code| *code == CLEAR_ZERO_KEY) {
                continue;
            }
            if !codes.keys().all(|code| *code == UNCOMPRESSED_KEY) {
                let codes: Vec<String> = (codes.iter())
                    .map(|(code, count)| format!("{code:#04x} x {count}"))
                    .collect();
                return Err(refuse(level, format!("DCC keys {}", codes.join(", "))));
            }
        }
        if raw.is_none() {
            let size = usize::try_from(layout.bytes)
                .map_err(|_| refuse(level, "a surface too large".into()))?;
            let mut whole = vec![0; size];
            memory.read(at, &mut whole)?;
            raw = Some(whole);
        }
        let placed = layout.levels.get(level as usize);
        let placed = placed.ok_or_else(|| refuse(level, "no place".into()))?;
        let texels = surface.read_level(raw.as_deref().unwrap_or_default(), placed, 0)?;
        if texels.iter().any(|byte| *byte != 0) {
            return Err(refuse(level, "texels that are not zeros".into()));
        }
    }
    Ok(())
}
