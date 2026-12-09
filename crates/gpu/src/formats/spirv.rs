//! Fitting separately compiled shader modules into one pipeline. `shader::compile` gives every
//! module descriptor set 0 and numbers a pixel program's inputs by its own attribute index;
//! the pipeline needs one set per stage, and each pixel input at the location of the vertex
//! output the registers route to it. Both are literal operands of `OpDecorate`, rewritten here.
//! SPIR-V facts used (Khronos SPIR-V 1.x, sections 2.3 and 3): a module is a five-word header
//! and instructions whose first word holds the word count (high 16 bits) and the opcode;
//! `OpVariable` is 59 (result type, result id, storage class; Input is 1); `OpDecorate` is 71
//! (target, decoration, literals; Location is 30, DescriptorSet is 34).

use crate::constants::SPIRV_MAGIC;
use crate::model::Error;

const HEADER_WORDS: usize = 5;
const OP_VARIABLE: u32 = 59;
const OP_DECORATE: u32 = 71;
const STORAGE_INPUT: u32 = 1;
const DECORATION_LOCATION: u32 = 30;
const DECORATION_DESCRIPTOR_SET: u32 = 34;
const OP_EXECUTION_MODE: u32 = 16;
/// An `OpExecutionMode` with no literals: its opcode word, entry point and mode.
const MODE_WORDS: usize = 3;
const ORIGIN_UPPER_LEFT: u32 = 7;
const EARLY_FRAGMENT_TESTS: u32 = 9;
const DEPTH_REPLACING: u32 = 12;

fn malformed(offset: usize) -> Error {
    Error::Shader(format!("a malformed instruction at word {offset}"))
}

/// An instruction: its word offset, opcode and operands.
type Instruction<'a> = (usize, u32, &'a [u32]);

fn instructions(words: &[u32]) -> Result<Vec<Instruction<'_>>, Error> {
    if words.first().copied() != Some(SPIRV_MAGIC) || words.len() < HEADER_WORDS {
        return Err(Error::Shader("the module has no SPIR-V header".to_owned()));
    }
    let mut found = Vec::new();
    let mut at = HEADER_WORDS;
    while at < words.len() {
        let count = (words[at] >> 16) as usize;
        let operands = words.get(at + 1..at + count).ok_or_else(|| malformed(at))?;
        if count == 0 {
            return Err(malformed(at));
        }
        found.push((at, words[at] & 0xffff, operands));
        at += count;
    }
    Ok(found)
}

/// When `early`, the pixel module with `EarlyFragmentTests` beside its `OriginUpperLeft`:
/// depth and stencil are tested and written before it runs. A module that replaces depth, or
/// has the mode, is given back as it is. `OpExecutionMode` is 16 (entry point, mode);
/// `OriginUpperLeft` is 7, `EarlyFragmentTests` 9, `DepthReplacing` 12.
pub fn early_tests(words: Vec<u32>, early: bool) -> Result<Vec<u32>, Error> {
    if !early {
        return Ok(words);
    }
    let modes: Vec<(usize, u32, u32)> = instructions(&words)?
        .into_iter()
        .filter(|(_, opcode, _)| *opcode == OP_EXECUTION_MODE)
        .filter_map(|(at, _, operands)| Some((at, *operands.first()?, *operands.get(1)?)))
        .collect();
    let has = |wanted: u32| modes.iter().any(|(_, _, mode)| *mode == wanted);
    let origin = modes.iter().find(|(_, _, mode)| *mode == ORIGIN_UPPER_LEFT);
    let kept = !has(EARLY_FRAGMENT_TESTS) && !has(DEPTH_REPLACING);
    let Some((at, entry, _)) = origin.filter(|_| kept) else {
        return Ok(words);
    };
    let (mut early, after) = (words, at + MODE_WORDS);
    let head = (MODE_WORDS as u32) << 16 | OP_EXECUTION_MODE;
    early.splice(after..after, [head, *entry, EARLY_FRAGMENT_TESTS]);
    Ok(early)
}

/// The module with every resource in `descriptor_set` and each input variable's location
/// passed through `input_location` (`None` refuses the module, naming the location).
pub fn relink(
    words: &[u32],
    descriptor_set: u32,
    input_location: &dyn Fn(u32) -> Option<u32>,
) -> Result<Vec<u32>, Error> {
    let instructions = instructions(words)?;
    let inputs: Vec<u32> = instructions
        .iter()
        .filter(|(_, opcode, operands)| {
            *opcode == OP_VARIABLE && operands.get(2) == Some(&STORAGE_INPUT)
        })
        .filter_map(|(_, _, operands)| operands.get(1).copied())
        .collect();
    let mut linked = words.to_vec();
    for (offset, opcode, operands) in instructions {
        let [target, decoration, literal] = operands else {
            continue;
        };
        if opcode != OP_DECORATE {
            continue;
        }
        let value = match *decoration {
            DECORATION_DESCRIPTOR_SET => descriptor_set,
            DECORATION_LOCATION if inputs.contains(target) => input_location(*literal)
                .ok_or_else(|| Error::Shader(format!("input location {literal} has no source")))?,
            _ => continue,
        };
        linked[offset + 3] = value;
    }
    Ok(linked)
}
