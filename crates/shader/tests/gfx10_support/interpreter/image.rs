//! MIMG for one lane, from AMD's ISA text. The world's texture hashes every address word in
//! the order the instruction names them (offset, bias, reference, derivatives, coordinates,
//! level), then for a gather the channel its data mask picks. A gather writes four texels'
//! channel; anything else the enabled channels; with `d16` two to a register, low half first,
//! each the nearest 16-bit float. A store writes memory a pixel program can't read back here,
//! so it does nothing; `image_get_resinfo` has no texture to ask and is not run.

use shader::gfx10::{Control, Dimension, Instruction, Register};

use super::Machine;
use super::float::{half_nearest, half_to_float};

/// `a16`: the offset, bias, reference and derivatives (`_o`, `_b`, `_c`, `_d` in the name)
/// keep a register each; the coordinates and the level (`_l`) follow two to a register, low
/// half first, 16-bit floats for a sample and 16-bit integers for a texel.
fn halves(name: &str, dimension: Dimension, words: &[u32]) -> Vec<u32> {
    let parts: Vec<&str> = name.split('_').skip(2).collect();
    let derivatives = match dimension {
        Dimension::D1 | Dimension::D1Array => 2,
        Dimension::D3 => 6,
        _ => 4,
    };
    let whole = parts
        .iter()
        .filter(|part| ["o", "b", "c"].contains(part))
        .count();
    let whole = whole + if parts.contains(&"d") { derivatives } else { 0 };
    let coordinates = dimension.coordinates();
    let level = usize::from(parts.contains(&"l") || name.starts_with("image_load_mip"));
    let sample = name.starts_with("image_sample") || name.starts_with("image_gather4");
    let unpacked = words[whole..]
        .iter()
        .flat_map(|word| [word & 0xffff, word >> 16]);
    let unpacked = unpacked.map(|half| match sample {
        true => half_to_float(half).to_bits(),
        false => half,
    });
    let count = usize::from(coordinates) + level;
    words[..whole]
        .iter()
        .copied()
        .chain(unpacked.take(count))
        .collect()
}

impl Machine<'_> {
    pub(super) fn image(&mut self, instruction: &Instruction) {
        let Control::Image(control) = instruction.control else {
            panic!("{instruction:?}");
        };
        let name = instruction.mnemonic();
        assert_ne!(name, "image_get_resinfo", "no texture size in this world");
        if name.starts_with("image_store") {
            return;
        }
        let (addresses, descriptors) = instruction.sources.split_at(usize::from(control.addresses));
        let count = usize::from(control.address_count);
        let mut words: Vec<u32> = if control.non_sequential {
            addresses.iter().map(|address| self.word(address)).collect()
        } else {
            let Register::Vgpr(first) = addresses[0].register else {
                panic!("{instruction:?}");
            };
            self.vector[usize::from(first)..][..count].to_vec()
        };
        assert_eq!(words.len(), count);
        if control.half_addresses {
            words = halves(name, control.dimension, &words);
        }
        let gather = name.starts_with("image_gather4");
        if gather {
            words.push(control.data_mask.trailing_zeros());
        }
        let image = self.word(&descriptors[0]);
        let sampler = descriptors.get(1).map(|sampler| self.word(sampler));
        let texel = self.world.texel(image, sampler, &words);
        let channels: Vec<f32> = (0..4)
            .filter(|channel| gather || control.data_mask >> channel & 1 != 0)
            .map(|channel| texel[channel])
            .collect();
        let destination = instruction.destination.expect("a destination");
        if !control.half_data {
            for (offset, channel) in channels.iter().enumerate() {
                self.set_vector(&destination, offset, channel.to_bits());
            }
            return;
        }
        for (offset, pair) in channels.chunks(2).enumerate() {
            let high = pair.get(1).map_or(0, |high| half_nearest(*high));
            self.set_vector(&destination, offset, half_nearest(pair[0]) | high << 16);
        }
    }
}
