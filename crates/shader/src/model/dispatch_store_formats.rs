//! The words a dispatch's formatted stores through V#s in tables need (`BuiltFormat`): each
//! V#'s second and fourth words, read from the dispatch's user data and the memory its tables
//! are in, as its buffers' words are (`buffer_memory`).

use super::dispatch_module::refuse;
use super::draw_values::{DrawValues, ReadDword};
use super::{DispatchModule, Error, ValueKind};
use crate::constants::gfx10::V_SWIZZLE;

/// The V#'s second word (swizzle) and fourth (format, selects, range, type).
const WORDS: [u32; 2] = [1, 3];

impl DispatchModule {
    /// Each such store's words for a dispatch with this user data, by the store's byte offset
    /// and in program order: what `ShaderRegisters::store_formats` takes.
    pub fn store_formats(
        &self,
        user_data: &[u32],
        read: ReadDword<'_>,
    ) -> Result<Vec<(usize, [u32; 2])>, Error> {
        let program = &self.shader.ir;
        let records = &program.built_formats;
        if records.is_empty() {
            return Ok(Vec::new());
        }
        let mut values = DrawValues::new(program, user_data, read, self.generation);
        let mut found = Vec::with_capacity(records.len());
        for record in records {
            let mut words = [0; 2];
            for (word, index) in words.iter_mut().zip(WORDS) {
                let Some(path) = record.location.offset(index) else {
                    return refuse(format!("no word {index} after {}", record.location));
                };
                *word = values.at(&path)?;
            }
            found.push((record.offset, [words[0] & V_SWIZZLE, words[1]]));
        }
        Ok(found)
    }

    /// For each buffer binding the program loads a constant dword of, one past the highest
    /// such dword: what `ShaderRegisters::buffer_dwords` needs to know of a dispatch's binding
    /// for every such load to be in range (`backend/spirv/draw_lengths.rs`).
    pub fn constant_reach(&self) -> Vec<(u32, u32)> {
        let program = &self.shader.ir;
        let mut reach: Vec<(u32, u32)> = Vec::new();
        for value in &program.values {
            let ValueKind::BufferWord { buffer, dword } = &value.kind else {
                continue;
            };
            let constant = program.values.get(dword.0 as usize).map(|it| &it.kind);
            let Some(ValueKind::Constant(dword)) = constant else {
                continue;
            };
            let mut buffers = self.shader.resources.buffers.iter();
            let Some(binding) = buffers.find(|it| it.value == *buffer) else {
                continue;
            };
            let end = dword.saturating_add(1);
            match reach.iter_mut().find(|it| it.0 == binding.binding) {
                Some(found) => found.1 = found.1.max(end),
                None => reach.push((binding.binding, end)),
            }
        }
        reach.sort_unstable();
        reach
    }

    /// Whether the module was compiled for `formats` (as `store_formats` gives them).
    pub fn compiled_for(&self, formats: &[(usize, [u32; 2])]) -> bool {
        let records = self.shader.ir.built_formats.iter();
        records
            .map(|it| (it.offset, it.words))
            .eq(formats.iter().copied())
    }
}
