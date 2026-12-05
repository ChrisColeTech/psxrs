//! The address words of an IR image read, put back in the order the hardware names them
//! (offset, bias, reference, derivatives, coordinates, level), then a gather's channel: what
//! the interpreter hashes from the instruction's registers (`interpreter/image.rs`). So the
//! world gives both sides the same texel only when the translation read the right registers.

use shader::{SampleLevel, SampleOp, ValueId, ValueKind};

/// `word` gives a value's word. A texel offset is repacked as six bits per axis, a byte
/// apart, which is how the tests write it.
pub fn read_address(kind: &ValueKind, word: impl Fn(ValueId) -> u32) -> Vec<u32> {
    let words = |ids: &[ValueId]| ids.iter().map(|id| word(*id)).collect::<Vec<u32>>();
    match kind {
        ValueKind::Texel {
            coordinates, lod, ..
        } => {
            let mut found = words(coordinates);
            found.extend(lod.map(&word));
            found
        }
        ValueKind::Sample {
            op,
            coordinates,
            level,
            compare,
            offset,
            clamp,
            ..
        } => {
            let mut found = Vec::new();
            if let Some(offset) = offset {
                let field = |axis: usize| u32::from(offset[axis] as u8 & 0x3f) << (8 * axis);
                found.push(field(0) | field(1) | field(2));
            }
            if let SampleLevel::Bias(bias) = level {
                found.push(word(*bias));
            }
            found.extend(compare.map(&word));
            if let SampleLevel::Gradient {
                horizontal,
                vertical,
            } = level
            {
                found.extend(words(horizontal));
                found.extend(words(vertical));
            }
            found.extend(words(coordinates));
            if let SampleLevel::Lod(lod) = level {
                found.push(word(*lod));
            }
            found.extend(clamp.map(&word));
            if let SampleOp::Gather(channel) = op {
                found.push(u32::from(*channel));
            }
            found
        }
        other => panic!("{other:?} is not a read"),
    }
}
