//! Formatted stores of an element under a dword (`part_program.rs`: 8_UINT and 16_UINT, one per
//! thread of a group of 128, neighbours in one dword). The IR is evaluated (`group_effects.rs`,
//! the masked updates in thread order over the device's poison) and the binding's dwords compared
//! with the elements' definition; the module passes the dispatch's check and `spirv-val`. The
//! check refuses what the updates can't take: two threads storing the same byte, an element that
//! straddles dwords, and a whole-dword store through the binding.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::group_effects::evaluate;
use gfx10_support::part_program::{self as part, BASE, BYTES, GROUP};
use shader::{
    BoundMemory, DispatchMemory, DispatchModule, DispatchSize, MemoryRange, compile_dispatch,
};

/// The words the dispatch's check approves, or the message it refuses with.
fn checked(module: &DispatchModule, user_data: &[u32]) -> Result<Vec<u32>, String> {
    let [buffer] = module.resources().buffers.as_slice() else {
        panic!("{:?}", module.resources().buffers);
    };
    let range = MemoryRange {
        address: u64::from(BASE),
        bytes: u64::from(BYTES),
    };
    let bindings = [BoundMemory {
        binding: buffer.binding,
        range,
    }];
    let others = support::dispatch::nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data,
        bindings: &bindings,
        others: &others,
    };
    let approved = module
        .check(&dispatch, &mut |_| None)
        .map_err(|error| error.to_string())?;
    Ok(approved.run(|inputs| inputs.spirv.to_vec()))
}

fn run(words: &[u32], format: u32, (width, stride): (u32, u32), value: impl Fn(u32) -> u32) {
    let module = compile_dispatch(&part::binary(words, format)).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let approved = checked(&module, &part::user(format)).unwrap_or_else(|e| panic!("{e}"));
    if let Some(Err(message)) = support::validate(&approved) {
        panic!("{message}");
    }
    let found = evaluate(
        module.program(),
        (GROUP as usize, &part::user(format), 64),
        0,
    );
    assert!(
        found.stores.iter().all(|own| own.is_empty()),
        "no plain stores"
    );
    let wanted = part::expected(width, stride, value);
    for (index, word) in wanted.iter().enumerate() {
        let place = 4 * index as u32;
        let have = found.words.get(&place).copied();
        // A dword nothing stores to stays the device's poison.
        let stored = place < stride * GROUP;
        assert_eq!(have, stored.then_some(*word), "dword at byte {place}");
    }
}

#[test]
fn bytes_of_neighbouring_threads_in_one_dword_all_land() {
    // 3 t clamped to 255: threads from 85 on store 255.
    run(&part::BYTE_AT_THREAD, part::UINT8, (1, 1), |t| 3 * t);
}

#[test]
fn halves_of_neighbouring_threads_in_one_dword_all_land() {
    // 600 t clamped to 65535: threads from 110 on store 65535.
    run(&part::HALF_AT_TWICE_THREAD, part::UINT16, (2, 2), |t| {
        600 * t
    });
}

#[test]
fn the_bytes_between_the_elements_keep_what_they_held() {
    // Every other byte: the poison between them survives the masked updates.
    run(&part::BYTE_AT_TWICE_THREAD, part::UINT8, (1, 2), |t| 3 * t);
}

#[test]
fn what_the_masked_updates_can_not_take_is_refused_by_the_check() {
    let user = |format| part::user(format);
    let refused = |words: &[u32], format: u32, text: &str| {
        let module =
            compile_dispatch(&part::binary(words, format)).unwrap_or_else(|e| panic!("{e}"));
        let error = checked(&module, &user(format)).expect_err("refused");
        assert!(error.contains(text), "{error}");
    };
    // Every thread's byte is byte 0.
    refused(&part::SAME_BYTE, part::UINT8, "same byte");
    // 16-bit elements at byte `t`: odd threads straddle two dwords.
    refused(&part::BYTE_AT_THREAD, part::UINT16, "straddles dwords");
    // A whole-dword store through the binding the updates read-modify-write.
    refused(&part::WITH_DWORD_STORE, part::UINT8, "part of a dword");
}
