//! A module's kept tables moved to their own sets (`tables.rs`): each table variable's
//! `DescriptorSet` and `Binding` decorations rewritten, as `formats::spirv::relink` rewrites a
//! stage's set. SPIR-V facts used (Khronos SPIR-V 1.x, sections 2.3 and 3): a five-word header,
//! then instructions whose first word holds the word count (high 16 bits) and the opcode;
//! `OpDecorate` is 71 (target, decoration, literals; Binding is 33, DescriptorSet is 34).

use crate::model::Error;

const HEADER_WORDS: usize = 5;
const OP_DECORATE: u32 = 71;
const DECORATION_BINDING: u32 = 33;
const DECORATION_DESCRIPTOR_SET: u32 = 34;

/// Each one-literal decoration: its word offset, target, decoration and literal.
fn decorations(words: &[u32]) -> Result<Vec<(usize, u32, u32, u32)>, Error> {
    let mut found = Vec::new();
    let mut at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let malformed = || Error::Shader(format!("a malformed instruction at word {at}"));
        let operands = words.get(at + 1..at + count).ok_or_else(malformed)?;
        if count == 0 {
            return Err(malformed());
        }
        if let ([target, decoration, literal], OP_DECORATE) = (operands, words[at] & 0xffff) {
            found.push((at, *target, *decoration, *literal));
        }
        at += count;
    }
    Ok(found)
}

/// The module with each table's variable (`moves`: its binding, and the set it moves to) in
/// that set at binding 0. A binding no variable has is refused by name.
pub(in crate::services::platform::render) fn moved(
    words: &[u32],
    moves: &[(u32, u32)],
) -> Result<Vec<u32>, Error> {
    if moves.is_empty() {
        return Ok(words.to_vec());
    }
    let decorations = decorations(words)?;
    let mut linked = words.to_vec();
    for (binding, set) in moves {
        let found = (decorations.iter()).find(|(_, _, decoration, literal)| {
            *decoration == DECORATION_BINDING && literal == binding
        });
        let Some((_, variable, ..)) = found else {
            return Err(Error::Shader(format!(
                "no table variable at binding {binding}"
            )));
        };
        for (offset, target, decoration, _) in &decorations {
            match (target == variable, *decoration) {
                (true, DECORATION_DESCRIPTOR_SET) => linked[offset + 3] = *set,
                (true, DECORATION_BINDING) => linked[offset + 3] = 0,
                _ => {}
            }
        }
    }
    Ok(linked)
}

#[cfg(test)]
#[path = "tests/table_spirv.rs"]
mod tests;
