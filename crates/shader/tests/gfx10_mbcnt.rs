//! `v_mbcnt_lo/hi_u32_b32` over a mask inside a block whose EXEC is that mask joined another way
//! (`translate/gfx10/lanes/uniform.rs`): the IR is evaluated for every thread of two waves of 64
//! as the device runs it (`group_ir.rs`) and each stored dword is compared with the ISA's.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;
mod support;

use gfx10_support::group_ir;
use gfx10_support::mbcnt_program::{self, GROUP, STRIDE};
use shader::compile_dispatch;

#[test]
fn a_mask_read_inside_a_block_with_its_own_exec_counts_the_lanes_below() {
    let module = compile_dispatch(&mbcnt_program::binary()).unwrap_or_else(|e| panic!("{e}"));
    assert!(support::spirv_val(module.words_to_validate()), "spirv-val");
    let stored = group_ir::stores_in_waves(module.program(), GROUP as usize, &[0; 4], 64);
    for thread in 0..GROUP {
        for index in 0..2 {
            let at = 4 * (STRIDE * thread + index);
            let found = stored[thread as usize].get(&at).copied();
            let wanted = mbcnt_program::expected(thread);
            assert_eq!(found, Some(wanted), "thread {thread}, dword {index}");
        }
    }
}
