//! A dispatch's buffer bound from before its V#'s base (`ResourcePlan::offsets`): the runner
//! binds it at an offset the device can take, aligned down, and puts the bytes it moved in the
//! word block; an access adds them back. reference-matched: shadPS4
//! `video_core/renderer_vulkan/vk_rasterizer.cpp:872-879` (the binding aligned down, the
//! adjust passed to the shader) and `shader_recompiler/backend/spirv/
//! spirv_emit_context.cpp:259` (the shader reads it per binding).

use rspirv::spirv::Word;

use super::super::{Emitter, backend_error};
use crate::constants::BYTE_TO_DWORD_SHIFT;
use crate::model::Error;

impl Emitter<'_> {
    /// For a dword `index` of `buffer`, whose runtime array is `length` dwords: the limit the
    /// index is checked against, and the index to address the array with.
    pub(super) fn offset_by_binding(
        &mut self,
        buffer: Word,
        index: Word,
        length: Word,
    ) -> Result<(Word, Word), Error> {
        let plan = &self.analysis.discovery.resources;
        let Some(first) = plan.offsets else {
            return Ok((length, index));
        };
        let ids = &self.ids;
        let found = (plan.buffers.iter()).position(|it| {
            let id = ids.get(it.value.0 as usize).copied().flatten();
            id == Some(buffer)
        });
        let Some(position) = found else {
            return Ok((length, index));
        };
        let member = first + u32::try_from(position).map_err(|_| Error::Spirv("offsets".into()))?;
        let bytes = self.block_word(member)?;
        let word = self.types.word;
        let shift = self.builder.constant_bit32(word, BYTE_TO_DWORD_SHIFT);
        let before = (self.builder)
            .shift_right_logical(word, None, bytes, shift)
            .map_err(backend_error)?;
        let limit = (self.builder)
            .i_sub(word, None, length, before)
            .map_err(backend_error)?;
        let addressed = (self.builder)
            .i_add(word, None, index, before)
            .map_err(backend_error)?;
        Ok((limit, addressed))
    }
}
