//! PS4 colour targets of two 32-bit floats (data format 11, number type 7). What would change
//! the picture in a way that isn't settled, or needs something the device lacks, is refused
//! by name. The other target formats don't come here, and PS5 draws don't either.
//! reference-matched: shadPS4Plus `video_core/amdgpu/pixel_format.h:26,74` (the numbers),
//! `regs_color.h:217-227` (swap 0 is red then green), `:73-93` (the logic operation),
//! `:126-189` (the target's words), `renderer_vulkan/liverpool_to_vk.cpp:643-644` (the device
//! format), `regs_shader.h:141-160` and `shader_recompiler/frontend/translate/export.cpp:30-94`
//! (the export formats and the channels they take; a 16-bit float export is four halves,
//! whatever the target). A target that bypasses blending isn't blended:
//! `renderer_vulkan/vk_pipeline_cache.cpp:387`, and PS4Recomp
//! `pkg/runtime/modules/libSceGnmDriver/ps4_gnm_resources.mm:2330`.

pub(super) mod blend;
mod drawn;
mod sampled;
pub(super) use sampled::Sampled;

use std::collections::HashMap;
use std::sync::Arc;

use ash::vk;
use os::GuestAccess;

use super::modules::Modules;
use super::request::{DrawRequest, TargetSpec};
use crate::constants::registers::*;
use crate::constants::tiling::{IMAGE_2D, LINEAR_GENERAL};
use crate::model::descriptors::Texture;
use crate::model::{Error, Registers, draw_state};

pub(super) const FORMAT: vk::Format = vk::Format::R32G32_SFLOAT;

/// What every target needs: it is drawn into and sampled, and a smaller texture over it is a
/// copy of its part.
const NEEDED: [vk::FormatFeatureFlags; 4] = [
    vk::FormatFeatureFlags::COLOR_ATTACHMENT,
    vk::FormatFeatureFlags::SAMPLED_IMAGE,
    vk::FormatFeatureFlags::TRANSFER_SRC,
    vk::FormatFeatureFlags::TRANSFER_DST,
];

fn refuse<T>(what: &str, address: u64) -> Result<T, Error> {
    Err(Error::Unsupported(format!(
        "a target of two 32-bit floats with {what} at {address:#x}"
    )))
}

/// A target a draw has used, and how its texels lie in memory.
#[derive(Clone, Copy, PartialEq)]
struct Used {
    spec: TargetSpec,
    /// `None` is a PS4 Pro layout, which no texture here has.
    tile_mode: Option<u32>,
    /// Whether a draw has written either channel.
    written: bool,
}

impl Used {
    /// Refuses a texture that would read other texels than the target's own, as they are.
    fn texture(&self, texture: &Texture) -> Result<(), Error> {
        let target = &self.spec;
        let same = (texture.data_format, texture.number_format) == (11, 7)
            && (texture.kind, Some(texture.tile_mode)) == (IMAGE_2D, self.tile_mode)
            && (texture.base_level, texture.last_level) == (0, 0)
            && (texture.least_level, texture.base_layer) == (0, 0)
            && !(texture.padded || texture.neo)
            && texture.pitch == target.width
            && texture.width <= target.width
            && texture.height <= target.height;
        match same {
            true => Ok(()),
            false => refuse(&format!("{texture:?} over it"), target.address),
        }
    }
}

/// The targets of two floats, and what the device can do with their format. The map is shared
/// with each draw's `Sampled` until a draw changes it.
pub(super) struct FloatPairs {
    features: vk::FormatFeatureFlags,
    used: Arc<HashMap<u64, Used>>,
}

impl FloatPairs {
    pub fn new(features: vk::FormatFeatureFlags) -> Self {
        let used = Arc::default();
        Self { features, used }
    }

    /// Refuses a draw that can't have the targets of two floats that it draws into. Otherwise
    /// notes what each address it draws into now holds, and answers what its textures are
    /// checked against: the targets as they were before it (`Sampled::check`). `request`
    /// needs only its targets (`DrawRequest`'s shell, `request_draw.rs`).
    pub fn targets(
        &mut self,
        request: &DrawRequest,
        registers: &Registers,
        modules: &mut Modules,
        memory: &dyn GuestAccess,
    ) -> Result<Sampled, Error> {
        let color = request.first_color();
        if let Some(color) = color.filter(|it| it.target.format == FORMAT) {
            let target = color.target;
            self.drawn()?;
            self.blended(color.blend.enabled)?;
            drawn::state(registers, target.address)?;
            let address = draw_state::stage_program(registers, PIXEL_PROGRAM).address;
            let program = modules.program(address, memory)?;
            drawn::exports(registers, &modules.exports(&program)?, target.address)?;
        }
        let sampled = self.now();
        let tile_mode = draw_state::color_target(registers, 0)
            .map(|target| target.tile_mode.unwrap_or(LINEAR_GENERAL))
            .filter(|_| registers.get(COLOR_0_BASE + 4) & COLOR_INFO_ALTERNATE == 0);
        let written = drawn::written(registers) != 0;
        for spec in request.drawn_into() {
            self.note(spec, tile_mode, written)?;
        }
        Ok(sampled)
    }

    /// The targets as they are now, for a draw's textures.
    fn now(&self) -> Sampled {
        let (features, used) = (self.features, Arc::clone(&self.used));
        Sampled { features, used }
    }

    /// Notes the target a draw uses. Another size, pitch or format is a new image, as it is
    /// for every target. The same one in another tile mode would be the same image, but its
    /// texels would be elsewhere: that is refused once it holds some and the draw adds more.
    fn note(
        &mut self,
        spec: TargetSpec,
        tile_mode: Option<u32>,
        written: bool,
    ) -> Result<(), Error> {
        let mut now = Used {
            spec,
            tile_mode,
            written,
        };
        let before = self.used.get(&spec.address);
        if let Some(before) = before.filter(|it| it.spec == spec && it.written) {
            if written && before.tile_mode != tile_mode {
                let modes = (before.tile_mode, tile_mode);
                return refuse(&format!("tile modes {modes:?}, old and new,"), spec.address);
            }
            now = *before;
        }
        // The map is copied only when a draw changes it while a queued draw still holds it.
        let held = self.used.get(&spec.address).copied();
        match spec.format {
            FORMAT if held != Some(now) => {
                Arc::make_mut(&mut self.used).insert(spec.address, now);
            }
            FORMAT => {}
            _ if held.is_some() => {
                Arc::make_mut(&mut self.used).remove(&spec.address);
            }
            _ => {}
        }
        Ok(())
    }

    fn drawn(&self) -> Result<(), Error> {
        NEEDED
            .into_iter()
            .try_for_each(|it| sampled::need(self.features, it))
    }

    /// A draw that the device blends needs it to blend the format.
    fn blended(&self, enabled: bool) -> Result<(), Error> {
        match enabled {
            true => sampled::need(
                self.features,
                vk::FormatFeatureFlags::COLOR_ATTACHMENT_BLEND,
            ),
            false => Ok(()),
        }
    }

    #[cfg(test)]
    fn sampled(&self, stage: &super::request::StageRequest) -> Result<(), Error> {
        self.now().sampled(stage)
    }
}

#[cfg(test)]
#[path = "tests/float_pairs.rs"]
mod tests;
