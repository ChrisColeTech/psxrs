//! What a pixel program's module is compiled for besides its code: the draw's registers.

use super::Key;
use crate::constants::registers::{COLOR_EXPORT_FORMAT, PRIMITIVE_TYPE};
use crate::model::Registers;

/// `SPI_SHADER_COL_FORMAT`'s values for a compressed export of normalized 16-bit integers
/// (`UNORM16_ABGR`, `SNORM16_ABGR`): `v_cvt_pknorm_*` packed them, not halves.
const NORMALIZED: [u32; 2] = [5, 6];

/// The register with every target's format that a gfx7 module does not depend on cleared:
/// a compressed export is of 16-bit floats unless its target's format is a normalized one.
pub(super) fn normalized_exports(register: u32) -> u32 {
    let field = |target: u32| register >> (4 * target) & 0xf;
    let kept = (0..8).filter(|target| NORMALIZED.contains(&field(*target)));
    kept.fold(0, |formats, target| formats | field(target) << (4 * target))
}

impl Key {
    /// A pixel program's draw rasterizes primitives of the class its registers say. A gfx7
    /// draw's target has one layer and one sample, so the rest of the ancillary input is 0.
    /// Its MRT1 export is target 0's second source when that target blends with one
    /// (reference-matched: shadPS4 `renderer_vulkan/vk_pipeline_cache.cpp:224-236`, the
    /// enabled equation's color factors and, when separate, its alpha ones). Its compressed
    /// exports are read as `SPI_SHADER_COL_FORMAT` says (`normalized_exports`).
    pub fn with_pixel(mut self, registers: &Registers) -> Self {
        let class = super::super::formats::primitive_class(registers.get(PRIMITIVE_TYPE));
        self.primitive_class = Some(class);
        let blend = crate::model::pipeline_state::blend(registers, 0);
        let (color, alpha) = (blend.color, blend.alpha);
        let factors = [color.0, color.2, alpha.0, alpha.2];
        self.dual_source = blend.enabled && factors.iter().any(|it| (15..=18).contains(it));
        self.color_formats = normalized_exports(registers.get(COLOR_EXPORT_FORMAT));
        self
    }
}

#[cfg(test)]
mod tests {
    use super::normalized_exports;

    /// Floats to targets 0, 2 and 4, unsigned normalized integers to target 1, 32-bit
    /// channels to target 3; then floats only; then both normalized kinds.
    #[test]
    fn only_the_normalized_targets_are_kept() {
        assert_eq!(normalized_exports(0x0004_9454), 0x50);
        assert_eq!(normalized_exports(0x4444_4444), 0);
        assert_eq!(normalized_exports(0x6000_0005), 0x6000_0005);
    }
}
