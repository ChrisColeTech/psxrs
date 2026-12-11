//! The wave model's software binary64 as a module (`wave/emit/binary64*.rs`): every
//! instruction it has compiles, the module validates, and no extended instruction is given a
//! 64-bit operand. `FindUMsb` of a `u64` validated nowhere and killed the NVIDIA compiler
//! inside `vkCreateComputePipelines` (docs/waves/FLWIN.md A3); the device test is
//! `crates/gpu/tests/wave_f64.rs`.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashSet;

use rspirv::dr::Operand;
use rspirv::spirv::Op;
use shader::compile_wave;
use support::wave_binary64::{BINARY64, BINARY64_RESOURCES};
use support::wave_programs::{buffer, program};

fn module() -> Vec<u32> {
    let mut user = buffer(0x1000_0000, 0x8000);
    user.extend(buffer(0x1000_8000, 0x8000));
    user.extend(buffer(0x1000_c000, 0x8000));
    let binary = program(&BINARY64, user);
    let module = compile_wave(&binary, BINARY64_RESOURCES).expect("compiles");
    module.spirv
}

#[test]
fn the_binary64_module_validates() {
    assert!(
        support::spirv_val(&module()) || std::env::var_os("PSXRS_REQUIRE_SPIRV_VAL").is_none(),
        "no validator"
    );
}

/// Checked without a validator: the ids typed as 64-bit integers, then every `OpExtInst`'s
/// operands against them.
#[test]
fn no_extended_instruction_takes_a_64_bit_operand() {
    let words = module();
    let module = rspirv::dr::load_words(&words).expect("a module");
    let wide_types: HashSet<u32> = module
        .types_global_values
        .iter()
        .filter(|it| it.class.opcode == Op::TypeInt && it.operands[0] == Operand::LiteralBit32(64))
        .filter_map(|it| it.result_id)
        .collect();
    assert!(!wide_types.is_empty(), "the model's binary64 is over u64");
    let mut wide: HashSet<u32> = HashSet::new();
    let globals = module.types_global_values.iter();
    let functions = module.functions.iter();
    let bodies = functions.flat_map(|function| {
        let blocks = function.blocks.iter().flat_map(|it| it.instructions.iter());
        function.parameters.iter().chain(blocks)
    });
    let instructions: Vec<_> = globals.chain(bodies).collect();
    for it in &instructions {
        if let (Some(ty), Some(id)) = (it.result_type, it.result_id)
            && wide_types.contains(&ty)
        {
            wide.insert(id);
        }
    }
    let mut extended = 0;
    for it in instructions
        .iter()
        .filter(|it| it.class.opcode == Op::ExtInst)
    {
        extended += 1;
        for operand in &it.operands[2..] {
            if let Operand::IdRef(id) = operand {
                assert!(!wide.contains(id), "a 64-bit operand in {it:?}");
            }
        }
    }
    assert!(extended > 0, "the module finds its highest bits somewhere");
}
