//! A draw's targets in the device's terms (`request.rs`).

use ash::vk;

use crate::model::pipeline_state::Blend;

/// A render target: a host image keyed by the guest address the registers give it, of
/// `width` x `height`, with `levels` levels and `layers` layers: a draw draws into `level` and
/// `layer` (gfx7's `CB_COLOR0_VIEW` slices).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TargetSpec {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
    pub levels: u32,
    pub level: u32,
    /// The image's layer count, and the layer this draw draws into.
    pub layers: u32,
    pub layer: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DepthSpec {
    pub target: TargetSpec,
    /// The depth the target is cleared to before the draw.
    pub clear: Option<f32>,
    /// The value its stencil plane is cleared to before the draw.
    pub stencil_clear: Option<u32>,
    /// Its stencil plane's guest address: a texture there reads the plane (`StencilPlanes`).
    pub stencil_plane: Option<u64>,
}

impl DepthSpec {
    /// A depth target the draw neither clears nor names a stencil plane of.
    pub fn new(target: TargetSpec) -> Self {
        Self {
            target,
            clear: None,
            stencil_clear: None,
            stencil_plane: None,
        }
    }
}

/// One colour output: the pixel program's export `index` (its output location and the
/// attachment's place), the target it is written to, and how it is blended there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColorSpec {
    pub index: u32,
    pub target: TargetSpec,
    /// What a new target holds before its first draw, zeros if `None` (`gfx10/dcc_start.rs`).
    pub start: Option<[f32; 4]>,
    pub blend: Blend,
    /// The source and target factors of colour, then of alpha, and the two functions: the
    /// blend equations in the device's terms.
    pub factors: [vk::BlendFactor; 4],
    pub functions: [vk::BlendOp; 2],
}

impl super::DrawRequest {
    /// The images the draw's stages store texels to, which the device binds as storage images
    /// and writes back after the draw.
    pub fn stored_images(&self) -> impl Iterator<Item = &super::StoredImageSpec> + '_ {
        let stages = [Some(&self.vertex), self.pixel.as_ref()];
        stages
            .into_iter()
            .flatten()
            .flat_map(|stage| stage.stored())
    }

    /// Whether a stage stores to an image in guest memory (`StageRequest::writes_back`): the
    /// draw is then drawn alone and its image written back (`execution.rs`).
    pub fn writes_back(&self) -> bool {
        let stages = [Some(&self.vertex), self.pixel.as_ref()];
        stages
            .into_iter()
            .flatten()
            .any(|stage| stage.writes_back())
    }

    /// Every target the draw draws into: its colour targets, then a render target its pixel
    /// program stores texels to, then its depth target.
    pub fn drawn_into(&self) -> impl Iterator<Item = super::TargetSpec> + '_ {
        let colors = self.colors.iter().map(|color| color.target);
        let stored = self
            .stored_images()
            .filter(|spec| spec.target)
            .map(|spec| spec.target_spec());
        colors
            .chain(stored)
            .chain(self.depth.map(|depth| depth.target))
    }

    /// The depth target's address when the draw only reads its depth plane (no depth write or
    /// clear; the stencil plane may be written): the draw may then sample that depth too, as
    /// the target is attached read-only (`platform/render/record.rs`).
    pub fn read_only_depth(&self) -> Option<u64> {
        let depth = self.depth.as_ref()?;
        (!self.depth_test.write && depth.clear.is_none()).then_some(depth.target.address)
    }

    /// The colour targets' addresses the draw changes no texel of: every export into one is
    /// masked off (`Blend::write_mask`), with no start value to fill a new one with, and no
    /// stage stores to it. A copy of such a target made before the draw is still the target
    /// after it, as for `unchanged_depth` (`platform/render/attach.rs`).
    pub fn unchanged_colors(&self) -> Vec<u64> {
        let stored = || self.stored_images().filter(|spec| spec.target);
        let written = |address: u64| {
            let exported = |it: &&ColorSpec| it.blend.write_mask & 0xf != 0 || it.start.is_some();
            let mut colors = self.colors.iter().filter(exported);
            colors.any(|it| it.target.address == address)
                || stored().any(|spec| spec.target_spec().address == address)
        };
        let addresses = self.colors.iter().map(|it| it.target.address);
        addresses.filter(|it| !written(*it)).collect()
    }

    /// The depth target's address when the draw changes none of its texels: it only reads the
    /// depth plane and has no stencil test or clear. A copy of the target made before such a
    /// draw is still the target after it (`platform/render/attach.rs`).
    pub fn unchanged_depth(&self) -> Option<u64> {
        let depth = self.depth.as_ref()?;
        let stencil = self.stencil.is_some() || self.depth_test.stencil;
        let kept = !stencil && depth.stencil_clear.is_none();
        self.read_only_depth().filter(|_| kept)
    }

    /// The targets a draw may not also sample: those it draws into, but a read-only depth.
    pub fn written_targets(&self) -> impl Iterator<Item = u64> + '_ {
        let read = self.read_only_depth();
        let drawn = self.drawn_into().map(|spec| spec.address);
        drawn.filter(move |address| Some(*address) != read)
    }

    /// The colour output of export 0, if it has one (the PS4's only colour target).
    pub fn first_color(&self) -> Option<&ColorSpec> {
        self.colors.iter().find(|color| color.index == 0)
    }

    /// The target of export 0's output, if it has one.
    #[cfg(test)]
    pub fn color_target(&self) -> Option<TargetSpec> {
        self.first_color().map(|color| color.target)
    }

    /// For a test: the first colour output, which it has.
    #[cfg(test)]
    pub fn color_mut(&mut self) -> &mut ColorSpec {
        &mut self.colors[0]
    }
}

impl TargetSpec {
    /// Whether the format has a stencil plane.
    pub fn has_stencil(&self) -> bool {
        self.format == vk::Format::D32_SFLOAT_S8_UINT
    }

    /// Whether both are the same image, whatever level or layer each draws into.
    pub fn same_image(&self, other: &TargetSpec) -> bool {
        let clear = |spec: TargetSpec| TargetSpec {
            level: 0,
            layer: 0,
            ..spec
        };
        clear(*self) == clear(*other)
    }
}
