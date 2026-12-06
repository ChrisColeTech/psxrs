//! Global loads through a pointer in VGPRs (`off`): a dispatch reads them through the guest
//! map (docs/waves/RDNA.md batch 12), a draw is refused. The values are checked on the device
//! (`gpu gfx10_guest_loads`). `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::guest_program;
use gfx10_support::pixel::exporting;
use shader::{Error, ValueKind, compile, compile_dispatch};

/// A V# for the stores, then a base, in user data.
const USER: [u32; 6] = [0x1000, 0, 7 * 4 * 64, 0x3000_0000, 0x10_0000, 0];

#[test]
fn a_dispatch_reads_through_the_guest_map() {
    let module = compile_dispatch(&guest_program::binary(USER)).unwrap_or_else(|e| panic!("{e}"));
    let guest = module.program().values.iter();
    let guest = guest.filter(|value| matches!(value.kind, ValueKind::GuestWord { .. }));
    assert_eq!(guest.count(), 7);
    let plan = module.resources();
    // The stores' buffer, the word block (the base), then the map.
    assert_eq!((plan.buffers.len(), plan.words_binding), (1, Some(1)));
    assert_eq!(plan.guest_map, Some(2));
    // The loads read nothing a binding names: the only access is the stores'.
    assert!(module.accesses().iter().all(|access| access.stores));
    if let Some(Err(message)) = support::validate(module.words_to_validate()) {
        panic!("spirv-val: {message}");
    }
}

#[test]
fn a_module_without_such_a_load_has_no_map() {
    // The program's first three instructions and a scalar-base load: global_load_dword v6,
    // v1, s[4:5]; v_mov_b32 v0, v6.
    let body = [0x3402_0084, 0xdc30_8000, 0x0604_0001, 0x7e00_0306];
    let compiled = compile(&exporting(&body)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(compiled.resources.guest_map, None);
}

#[test]
fn a_draw_with_such_a_load_is_refused_by_name() {
    // v_mov_b32 v3, 0; global_load_dword v0, v[2:3], off.
    let body = [0x7e06_0280, 0xdc30_8000, 0x007d_0002];
    let Err(Error::Decode { reason, .. }) = compile(&exporting(&body)) else {
        panic!("a draw with a pointer load compiled");
    };
    assert!(
        reason.contains("only a dispatch reports what it read"),
        "{reason}"
    );
}
