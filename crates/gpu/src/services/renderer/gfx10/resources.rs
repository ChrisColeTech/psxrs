//! What a PS5 draw's programs read: their draw words, and its indices. **Buffers, textures,
//! samplers and formatted loads are refused by name.**

use ash::vk;
use os::GuestAccess;
use shader::CompiledShader;

use super::{Draw, refuse};
use crate::constants::gfx10_draw::INDEX_TYPE;
use crate::model::Error;
use crate::model::gfx10::DrawSource;
use crate::services::renderer::request::Bound;
use crate::services::renderer::stages::{read, words_at};

/// The type's two bits, and bit 10, which the title sets. Both references read only the first
/// two (rps5e `render/mod.rs:194-200`, AnyPS5 `Execution/src/Pm4.cpp:158`).
const INDEX_TYPE_BITS: u32 = 0x403;

/// The stage's descriptor set, by binding number.
pub(super) fn bound(
    program: &CompiledShader,
    user_data: &[u32],
    memory: &dyn GuestAccess,
) -> Result<Vec<(u32, Bound)>, Error> {
    let plan = &program.resources;
    let kinds = [
        ("buffers", plan.buffers.len()),
        ("textures", plan.images.len()),
        ("samplers", plan.samplers.len()),
        ("formatted loads", plan.fetched.len()),
    ];
    if let Some((kind, count)) = kinds.iter().find(|(_, count)| *count != 0) {
        return refuse(format!("a PS5 program that reads {count} {kind}"));
    }
    let Some(binding) = plan.words_binding else {
        return Ok(Vec::new());
    };
    let mut block = vec![0; plan.words.len()];
    for planned in &plan.words {
        let word = words_at(&planned.location, user_data, memory, 1)?;
        let slot = block.get_mut(planned.index as usize);
        let (Some(slot), [word]) = (slot, word.as_slice()) else {
            return Err(Error::Request("a draw word outside its block".to_owned()));
        };
        *slot = *word;
    }
    let bytes = block.iter().flat_map(|word| word.to_le_bytes()).collect();
    Ok(vec![(binding, Bound::Words(bytes))])
}

/// The draw's index bytes, when it has indices.
pub(super) fn indices(
    draw: Draw<'_>,
    memory: &dyn GuestAccess,
) -> Result<Option<(Vec<u8>, vk::IndexType)>, Error> {
    let DrawSource::Indexed { first } = draw.source else {
        return Ok(None);
    };
    let register = draw.state.user_config(INDEX_TYPE);
    let (size, kind) = match (register & !INDEX_TYPE_BITS, register & 3) {
        (0, 0) => (2, vk::IndexType::UINT16),
        (0, 1) => (4, vk::IndexType::UINT32),
        _ => {
            return refuse(format!(
                "an index type: user-config register {INDEX_TYPE:#x} is {register:#x}"
            ));
        }
    };
    let start = draw.state.index_base + u64::from(first) * size;
    let bytes = read(memory, start, u64::from(draw.count) * size)?;
    Ok(Some((bytes, kind)))
}
