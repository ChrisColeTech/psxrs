//! Buffer atomics whose outcome depends on the order threads run them in: swap, compare-swap,
//! increment and decrement with a limit, float minimum and maximum. Each stays atomic on the
//! device, and any order of a dispatch's atomics is one the console may run (the lead's
//! decision, 2026-12-05). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use shader::{
    DispatchEntry, DispatchSize, Error, Generation, Operation, ShaderBinary, ShaderRegisters,
    ShaderStage, TexelAtomic, compile_dispatch,
};

const S_ENDPGM: u32 = 0xbf81_0000;
/// v_lshlrev_b32 v3, 2, v0: each thread's own dword.
const OFFSET: u32 = 0x3406_0082;
/// Eight user words, the group numbers and the thread numbers.
const RESOURCES_8: u32 = 0x1390;

fn compiled(words: &[u32]) -> Result<shader::DispatchModule, Error> {
    let words = [&[OFFSET], words, &[S_ENDPGM]].concat();
    let mut registers = ShaderRegisters::compute(vec![0; 8]);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES_8).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    compile_dispatch(&ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    })
}

#[test]
fn every_32_bit_update_passes_the_check() {
    for (words, op) in [
        // buffer_atomic_swap v0, v3, s[0:3], 0 offen glc
        ([0xe0c0_5000, 0x8000_0003], Some(TexelAtomic::Swap)),
        // buffer_atomic_cmpswap v[0:1], v3, s[0:3], 0 offen glc
        ([0xe0c4_5000, 0x8000_0003], None),
        // buffer_atomic_inc v0, v3, s[0:3], 0 offen glc
        ([0xe0f0_5000, 0x8000_0003], Some(TexelAtomic::Increment)),
        // buffer_atomic_dec v0, v3, s[0:3], 0 offen
        ([0xe0f4_1000, 0x8000_0003], Some(TexelAtomic::Decrement)),
        // buffer_atomic_fmin v0, v3, s[0:3], 0 offen glc
        ([0xe0fc_5000, 0x8000_0003], Some(TexelAtomic::FloatMin)),
        // buffer_atomic_fmax v0, v3, s[0:3], 0 offen
        ([0xe100_1000, 0x8000_0003], Some(TexelAtomic::FloatMax)),
    ] {
        let module = compiled(&words).expect("compiles");
        let found = (module.program().block.iter()).find_map(|effect| match effect {
            Operation::StoreDword {
                update: Some(update),
                ..
            } => Some(update.op),
            _ => None,
        });
        match (found.expect("an update"), op) {
            (TexelAtomic::CompareSwap { .. }, None) => {}
            (found, op) => assert_eq!(Some(found), op),
        }
        let size = DispatchSize::Groups([1, 1, 1]);
        let spirv = support::dispatch::run(&module, size, &[0; 8], |it| it.spirv.to_vec());
        let spirv = spirv.unwrap_or_else(|error| panic!("{words:x?}: {error}"));
        assert!(support::spirv_val(&spirv), "spirv-val");
    }
}
