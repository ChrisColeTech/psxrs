#![allow(clippy::expect_used)]

//! Whether a held stage load still holds (`stage_reuse_kept.rs`): only the user data the load
//! read is compared; a read whose bytes changed, another program or other inputs is a load.

use std::sync::Arc;

use shader::ShaderStage;

use super::super::check::{Used, kept};
use super::super::{Held, Inputs};
use super::{Memory, PIXEL, memory, registers};
use crate::constants::registers::*;
use crate::services::renderer::modules::{Module, Modules};

/// Where a descriptor the "load" read lives.
const TABLE: u64 = 0x2800;

/// The user data a load depended on: a T# in user data at s[4:11], an S# behind the pointer
/// at s[0:1], the fetch shader's pair at s[14:15], and every word's shape bits. A word the
/// load never read whole (s[12], s[13]) may differ below its shape bits.
#[test]
fn only_the_user_data_a_load_read_is_compared() {
    use shader::{ImageResource, ImageShape, ResourcePlan, SamplerResource, ValueId, WordPath};
    let mut resources = ResourcePlan::default();
    resources.images.push(ImageResource {
        value: ValueId(0),
        location: WordPath::user_data(4),
        short_descriptor: false,
        shape: ImageShape::Plane,
        stored: false,
        descriptor: None,
        descriptor_set: 0,
        binding: 0,
    });
    resources.samplers.push(SamplerResource {
        value: ValueId(1),
        location: WordPath::user_data(0).behind(4),
        descriptor: None,
        descriptor_set: 0,
        binding: 1,
    });
    let module = Module::binding(resources);
    let user: Vec<u32> = (0..16).collect();
    let used = Used::of(&module, Some(14), &user);
    assert!(used.matches(&user));
    let with = |at: usize, word: u32| {
        let mut other = user.clone();
        other[at] = word;
        used.matches(&other)
    };
    for read in [0, 1, 4, 11, 14, 15] {
        assert!(!with(read, 0x77), "s{read} was read");
    }
    assert!(with(12, 0x0777_0000) && with(13, 5), "never read whole");
    assert!(
        !with(13, 0x1000_0000),
        "its shape bits are in the module's key"
    );
    assert!(!used.matches(&user[..15]), "fewer words");
    // A reuse has the draw's own user data (`equal_inputs_give_what_a_fresh_load_gives`).
}

/// A held load for the pixel program, whose load read the 16 bytes at `TABLE`.
fn held(modules: &mut Modules, memory: &Memory) -> Held {
    let program = modules.program(PIXEL, memory).expect("the program");
    let module = Arc::new(Module::binding(Default::default()));
    let bytes = memory.bytes.lock().expect("bytes")[TABLE as usize..][..16].to_vec();
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    Held {
        used: Used::of(&module, None, &inputs.user_data),
        inputs,
        program,
        fetch: None,
        stage: (module, 9),
        words: vec![1u32, 2].into(),
        reads: vec![(TABLE, bytes, None)],
    }
}

#[test]
fn a_read_that_changed_is_a_load_and_one_unchanged_is_not_read_again() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    // No stamp yet: read and compared, then stamped.
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 1);
    assert!(held.reads[0].2.is_some(), "stamped once found equal");
    // Unchanged since that stamp: not read again.
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 1);
    // Written (by the guest or the device), with other bytes: a load.
    memory.wrote(TABLE + 3, 0x7f);
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_eq!(memory.reads_at(TABLE), 2);
}

/// A write that leaves the same bytes: compared equal, still kept, and stamped again.
#[test]
fn a_write_of_the_same_bytes_compares_equal() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    let stamp = held.reads[0].2;
    memory.wrote(TABLE + 3, 0);
    assert!(kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    assert_ne!(held.reads[0].2, stamp);
}

#[test]
fn another_program_or_other_inputs_is_a_load() {
    let (memory, mut modules) = (memory(), Modules::new(true));
    let mut held = held(&mut modules, &memory);
    let mut other = registers();
    other.write(BLEND_CONTROL_0, &[1]).expect("a register");
    let inputs = Inputs::of(&other, (PIXEL_PROGRAM, ShaderStage::Pixel));
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
    let inputs = Inputs::of(&registers(), (PIXEL_PROGRAM, ShaderStage::Pixel));
    // A byte of the program's code changes: the kept program is not the one memory holds.
    memory.wrote(PIXEL + 8, 0x01);
    assert!(!kept(&mut held, &inputs, &mut modules, &memory).expect("checked"));
}
