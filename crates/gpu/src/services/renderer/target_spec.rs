//! A draw's targets in the device's terms (`request.rs`).

use ash::vk;

/// A render target: a host image keyed by the guest address the registers give it, of
/// `width` x `height` at level 0, with `levels` levels, of which a draw draws into `level`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct TargetSpec {
    pub address: u64,
    pub width: u32,
    pub height: u32,
    pub format: vk::Format,
    pub levels: u32,
    pub level: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DepthSpec {
    pub target: TargetSpec,
    /// The depth the target is cleared to before the draw.
    pub clear: Option<f32>,
    /// The value its stencil plane is cleared to before the draw.
    pub stencil_clear: Option<u32>,
}

impl TargetSpec {
    /// Whether the format has a stencil plane.
    pub fn has_stencil(&self) -> bool {
        self.format == vk::Format::D32_SFLOAT_S8_UINT
    }

    /// Whether both are the same image, whatever level each draws into.
    pub fn same_image(&self, other: &TargetSpec) -> bool {
        TargetSpec { level: 0, ..*self } == TargetSpec { level: 0, ..*other }
    }
}
