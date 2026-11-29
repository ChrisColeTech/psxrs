//! SysV64 guest call and generated SysV64-to-Win64 callback thunk probe.

use super::memory::Executable;
use crate::{AbiReport, ProbeError};

type Callback = extern "sysv64" fn(u64, u64, u64, u64, u64, u64, u64, u64) -> u64;

extern "C" fn host_callback(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64, h: u64) -> u64 {
    let result = a
        .wrapping_mul(3)
        .wrapping_add(b.wrapping_mul(5))
        .wrapping_add(c.wrapping_mul(7))
        .wrapping_add(d.wrapping_mul(11))
        .wrapping_add(e.wrapping_mul(13))
        .wrapping_add(f.wrapping_mul(17))
        .wrapping_add(g.wrapping_mul(19))
        .wrapping_add(h.wrapping_mul(23));
    // SAFETY: Win64 makes RDI and RSI volatile; clobbering them proves the thunk preserves SysV's
    // callee-saved view before returning to guest code.
    unsafe {
        std::arch::asm!(
            "mov rdi, 0x11112222",
            "mov rsi, 0x33334444",
            out("rdi") _,
            out("rsi") _,
            options(nostack, preserves_flags)
        );
    }
    result
}

#[allow(clippy::too_many_arguments)]
extern "sysv64" fn guest_round_trip(
    callback: Callback,
    a: u64,
    b: u64,
    c: u64,
    d: u64,
    e: u64,
    f: u64,
    g: u64,
    h: u64,
    x0: f64,
    x1: f64,
    x2: f64,
    x3: f64,
    x4: f64,
    x5: f64,
    x6: f64,
    x7: f64,
    x8: f64,
    x9: f64,
) -> u64 {
    let floats = [x0, x1, x2, x3, x4, x5, x6, x7, x8, x9];
    let expected = [1.25f64, 2.5, 3.75, 5.0, 6.25, 7.5, 8.75, 10.0, 11.25, 12.5];
    if floats
        .iter()
        .zip(expected)
        .any(|(actual, wanted)| actual.to_bits() != wanted.to_bits())
    {
        return 0;
    }
    callback(a, b, c, d, e, f, g, h)
        .wrapping_add(a)
        .wrapping_add(b)
}

fn thunk_code(callback: u64) -> Vec<u8> {
    #[rustfmt::skip]
    let mut code = vec![
        0x57, 0x56,                                     // save SysV rdi, rsi
        0x48, 0x81, 0xEC, 0x98, 0, 0, 0,                // shadow + stack, align
        0x4C, 0x89, 0x44, 0x24, 0x20,                   // arg 5
        0x4C, 0x89, 0x4C, 0x24, 0x28,                   // arg 6
        0x48, 0x8B, 0x84, 0x24, 0xB0, 0, 0, 0,          // SysV stack arg 7
        0x48, 0x89, 0x44, 0x24, 0x30,
        0x48, 0x8B, 0x84, 0x24, 0xB8, 0, 0, 0,          // SysV stack arg 8
        0x48, 0x89, 0x44, 0x24, 0x38,
        0x49, 0x89, 0xD2,                               // save arg 3
        0x49, 0x89, 0xCB,                               // save arg 4
        0x48, 0x89, 0xF9, 0x48, 0x89, 0xF2,             // args 1, 2
        0x4D, 0x89, 0xD0, 0x4D, 0x89, 0xD9,             // args 3, 4
        0x48, 0xB8,                                     // mov rax, callback
    ];
    code.extend_from_slice(&callback.to_le_bytes());
    code.extend_from_slice(&[
        0xFF, 0xD0, 0x48, 0x81, 0xC4, 0x98, 0, 0, 0, 0x5E, 0x5F, 0xC3,
    ]);
    code
}

pub fn probe() -> Result<AbiReport, ProbeError> {
    let executable = Executable::new(&thunk_code(host_callback as *const () as usize as u64))?;
    // SAFETY: executable contains the generated thunk with exactly Callback's SysV64 signature.
    let callback: Callback = unsafe { std::mem::transmute(executable.pointer()) };
    let integers = [2u64, 3, 5, 7, 11, 13, 17, 19];
    let callback_expected = host_callback(
        integers[0],
        integers[1],
        integers[2],
        integers[3],
        integers[4],
        integers[5],
        integers[6],
        integers[7],
    );
    let expected_result = callback_expected + integers[0] + integers[1];
    let guest_result = guest_round_trip(
        callback, 2, 3, 5, 7, 11, 13, 17, 19, 1.25, 2.5, 3.75, 5.0, 6.25, 7.5, 8.75, 10.0, 11.25,
        12.5,
    );
    Ok(AbiReport {
        guest_result,
        expected_result,
        thunk_address: executable.address(),
        integer_arguments: 8,
        xmm_arguments: 10,
        stack_arguments: 7,
        shadow_space_bytes: 32,
        sysv_callee_saved_preserved: guest_result == expected_result,
    })
}
