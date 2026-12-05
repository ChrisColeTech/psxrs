//! A dispatch whose T# is loaded from a bindless table at an offset in user data: its words are
//! read as the tables are, checked against the module's shape, and a store over them is an
//! overlap. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod support;

use std::collections::HashMap;

use shader::{
    BoundMemory, DispatchEntry, DispatchMemory, DispatchSize, Generation, MemoryRange,
    ShaderBinary, ShaderRegisters, ShaderStage, compile_dispatch,
};

/// v_mov_b32 v4, v0; v5, v1; v6, v2; v3, v0; `s_buffer_load_dwordx8 s[0:7], s[8:11], s12`;
/// `image_store v[0:3], v[4:5], s[0:7] dmask:0xf dim:SQ_RSRC_IMG_2D`; s_endpgm.
const WORDS: [u32; 10] = [
    0x7e08_0300,
    0x7e0a_0301,
    0x7e0c_0302,
    0x7e06_0300,
    0xf42c_0004,
    0x1800_0000,
    0xbf8c_c07f,
    0xf020_0f08,
    0x0000_0004,
    0xbf81_0000,
];
/// RSRC2 with 16 user words, the group numbers and the thread numbers.
const RESOURCES: u32 = 0x13a0;
const TABLE: u64 = 0x8_0000;
const IMAGE: u64 = 0x10_0000;

fn binary(user_data: Vec<u32>) -> ShaderBinary {
    let mut registers = ShaderRegisters::compute(user_data);
    registers.dispatch = Some(DispatchEntry::of(Generation::Gfx10, RESOURCES).expect("entry"));
    registers.workgroup_size = [8, 8, 1];
    ShaderBinary {
        generation: Generation::Gfx10,
        stage: ShaderStage::Compute,
        code: WORDS.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    }
}

/// The table's V# in s[8:11], the T#'s byte in s12, and the table's words.
fn draw(kind: u32) -> (Vec<u32>, HashMap<u64, u32>) {
    let mut user_data = vec![0; 16];
    user_data[8..12].copy_from_slice(&[TABLE as u32, 0, 0x100, 0x3000_5004]);
    user_data[12] = 0x40;
    let t_sharp = [IMAGE as u32, 0, 0, kind << 28, 0, 0, 0, 0];
    let memory = (0..)
        .zip(t_sharp)
        .map(|(index, word)| (TABLE + 0x40 + 4 * index, word));
    (user_data, memory.collect())
}

fn check(kind: u32, image: MemoryRange) -> Result<Vec<(u32, [u32; 8])>, shader::Error> {
    let (user_data, memory) = draw(kind);
    let module = compile_dispatch(&binary(user_data.clone())).expect("compiles");
    let plan = module.resources();
    assert!(
        plan.images.is_empty() && plan.built_images.len() == 1,
        "{plan:?}"
    );
    let binding = plan.built_images[0].binding;
    let mut read = |address: u64| memory.get(&address).copied();
    let words = module.image_words(&user_data, &mut read)?;
    assert_eq!(
        words,
        [(binding, [IMAGE as u32, 0, 0, kind << 28, 0, 0, 0, 0])]
    );
    let bindings = [BoundMemory {
        binding,
        range: image,
    }];
    let others = support::dispatch::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1, 1, 1]),
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    let mut read = |address: u64| memory.get(&address).copied();
    let approved = module.check(&dispatch, &mut read)?;
    let (spirv, images) = approved.run(|inputs| (inputs.spirv.to_vec(), inputs.images.clone()));
    assert!(support::spirv_val(&spirv), "spirv-val is installed");
    Ok(images)
}

#[test]
fn a_store_through_a_t_sharp_from_a_bindless_table_is_checked() {
    let image = MemoryRange {
        address: IMAGE,
        bytes: 0x1000,
    };
    let images = check(9, image).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(images.len(), 1);
    // A T# of another type than the instruction's: refused by name.
    let error = check(10, image).expect_err("a 3D T#").to_string();
    assert!(error.contains("has type 10"), "{error}");
    // An image over the table its T# was read from: the store could change its own T#.
    let over = MemoryRange {
        address: TABLE,
        bytes: 0x1000,
    };
    let error = check(9, over).expect_err("an overlap");
    assert!(
        error
            .to_string()
            .contains("stores to the dispatch's tables"),
        "{error}"
    );
}
