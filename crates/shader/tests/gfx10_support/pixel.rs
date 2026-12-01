//! Short pixel programs: some words, then an export of v0.

use shader::{Error, Generation, ShaderBinary, ShaderRegisters, ShaderStage, compile};

use super::compare::Program;
use super::world::World;

pub const S_ENDPGM: u32 = 0xbf81_0000;
/// exp mrt0, v0, off, off, off done vm
pub const EXPORT_ONE: [u32; 2] = [0xf800_1801, 0x0000_0000];
/// `SPI_SHADER_COL_FORMAT`: 32-bit channels.
const ALL_32: u32 = 9;
/// `SPI_PS_INPUT_ENA`: the perspective-center weights, then position x, y and z.
const INPUTS: u32 = 0x702;
const WORLDS: u64 = 64;
const USER_WORDS: usize = 16;

/// A whole program. No T# is checked against the shape an instruction addresses.
pub fn pixel(words: &[u32], user_data: usize) -> ShaderBinary {
    let mut registers = ShaderRegisters::graphics(vec![0; user_data], INPUTS);
    registers.color_formats = ALL_32;
    registers.assume_2d_images = true;
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Pixel,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The program that runs `body` and exports v0.
pub fn exporting(body: &[u32]) -> ShaderBinary {
    let words = [body, &EXPORT_ONE, &[S_ENDPGM]].concat();
    pixel(&words, USER_WORDS)
}

/// Compares the program that runs `body` and exports v0 with the interpreter, in many worlds.
pub fn agree(body: &[u32]) -> Program {
    let program = Program::new(exporting(body));
    for seed in 0..WORLDS {
        let compared = program.compare(&World::new(seed, USER_WORDS));
        compared.unwrap_or_else(|text| panic!("{body:08x?}, seed {seed}: {text}"));
    }
    program
}

/// The field and text of the refusal of `words`, which come after one `s_nop`.
pub fn refused(words: &[u32]) -> (&'static str, String) {
    match compile(&exporting(&[&[0xbf80_0000], words].concat())) {
        Err(Error::Decode { field, reason, .. }) => {
            assert!(reason.ends_with("(word 0x1)"), "{reason}");
            (field, reason)
        }
        other => panic!("{words:08x?}: {other:?}"),
    }
}
