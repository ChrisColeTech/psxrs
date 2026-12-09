//! The wave model's software binary64 on the device (`shader::wave`): add, multiply, the fused
//! multiply-add, reciprocal and the conversions, over 64 lanes, against the host's `f64`. The
//! device has no `shaderFloat64` on either driver here, so these are the model's `u64` paths.
//! Opt-in: `PSXRS_VULKAN=1`. The words are `llvm-mc -mcpu=bonaire` encodings.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use wave_memory::{GUEST, Memory, POISON, enabled};
use wave_programs::{buffer, program};

/// The output buffer, clear of the inputs.
const OUT: u64 = GUEST + 0x8000;
/// One lane's inputs: a, b, c, each a 64-bit word pair.
const INPUT_STRIDE: u64 = 128;
/// One lane's outputs: the results, in the program's order.
const OUTPUT_STRIDE: u64 = 128;

/// `v_lshlrev_b32 v1, 6, v0`; load a, b, c; wait; the five operations; six conversions; store.
const PROGRAM: [u32; 40] = [
    0x3402_0087,
    0xe034_1000,
    0x8000_0201,
    0xe034_1000,
    0x8800_0401,
    0xe034_1000,
    0x9000_0601,
    0xbf8c_007f,
    0xd2c8_0008,
    0x0002_0902,
    0xd2ca_000a,
    0x0002_0902,
    0xd298_000c,
    0x041a_0902,
    0x7e1c_5f02,
    0x7e20_1f02,
    0x7e24_0900,
    0x7e28_2d00,
    0x7e2c_2100,
    0xe074_1000,
    0x8001_0801,
    0xe074_1000,
    0x8801_0a01,
    0xe074_1000,
    0x9001_0c01,
    0xe074_1000,
    0x9801_0e01,
    0xe070_1000,
    0xa001_1001,
    0xe074_1000,
    0xa801_1201,
    0xe074_1000,
    0xb001_1401,
    0xe074_1000,
    0xb801_1601,
    0xe074_1000,
    0xc001_0601,
    0xe074_1000,
    0x8002_0401,
    0xbf81_0000,
];

fn put(memory: &mut Memory, address: u64, value: u64) {
    memory.put(address, value as u32);
    memory.put(address + 4, (value >> 32) as u32);
}

fn get(memory: &Memory, address: u64) -> u64 {
    u64::from(memory.read_at(address, 1)[0]) | u64::from(memory.read_at(address + 4, 1)[0]) << 32
}

fn inputs(lane: u32) -> [u64; 3] {
    let specials = [
        0x3ff0_0000_0000_0000,
        0x8000_0000_0000_0000,
        0x7ff0_0000_0000_0000,
        0x0000_0000_0000_0001,
        0x7fef_ffff_ffff_ffff,
        0x3ff0_0000_0000_0001,
        0xbff0_0000_0000_0000,
        0x0010_0000_0000_0000,
        0x0000_0000_0000_0002,
        0x7ff8_0000_0000_0000,
    ];
    let l = u64::from(lane);
    let a = specials[(lane % 10) as usize] ^ if lane.is_multiple_of(3) { 0 } else { l << 9 };
    let b =
        specials[((lane + 3) % 10) as usize].wrapping_add(l.wrapping_mul(0x9e37_79b9_7f4a_7c15));
    let c = specials[((lane + 5) % 10) as usize] ^ (l << 21);
    [a, b, c]
}

fn same_bits(want: f64, found: u64) -> bool {
    if want.is_nan() {
        f64::from_bits(found).is_nan()
    } else {
        want.to_bits() == found
    }
}

fn same_f32(want: f32, found: u32) -> bool {
    if want.is_nan() {
        f32::from_bits(found).is_nan()
    } else {
        want.to_bits() == found
    }
}

#[test]
fn the_wave_model_computes_binary64_as_the_host_does() {
    if !enabled() {
        return;
    }
    let mut memory = Memory::new();
    for lane in 0..64u32 {
        let [a, b, c] = inputs(lane);
        let at = GUEST + u64::from(lane) * INPUT_STRIDE;
        put(&mut memory, at, a);
        put(&mut memory, at + 8, b);
        put(&mut memory, at + 16, c);
    }
    let mut user = buffer(GUEST, 0x8000);
    user.extend(buffer(OUT, 0x8000));
    user.extend(buffer(OUT + 0x4000, 0x8000));
    let binary = program(&PROGRAM, user);
    gpu::execute_wave(&binary, 12 << 1, [1, 1, 1], &memory).expect("the f64 wave");
    let mut wrong = Vec::new();
    for lane in 0..64u32 {
        let [a, b, c] = inputs(lane);
        let (fa, fb, fc) = (f64::from_bits(a), f64::from_bits(b), f64::from_bits(c));
        let at = OUT + u64::from(lane) * OUTPUT_STRIDE;
        let found: [u64; 5] = [
            get(&memory, at),
            get(&memory, at + 8),
            get(&memory, at + 16),
            get(&memory, at + 24),
            get(&memory, at + 40),
        ];
        let want = [fa + fb, fa * fb, fa.mul_add(fb, fc), 1.0 / fa, 0.0];
        for (index, (want, found)) in want[..4].iter().zip(found[..4].iter()).enumerate() {
            if !same_bits(*want, *found) {
                wrong.push(format!(
                    "lane {lane} op {index}: {fa:?} ({a:016x}) {fb:?} {fc:?} -> {found:016x}, want {:016x}",
                    want.to_bits()
                ));
            }
        }
        let f32_found = memory.read_at(at + 32, 1)[0];
        if !same_f32(fa as f32, f32_found) {
            wrong.push(format!("lane {lane} f32: {fa:?} -> {f32_found:08x}"));
        }
        let i32_want = f64::from(lane as i32).to_bits();
        if found[4] != i32_want {
            wrong.push(format!("lane {lane} i32: {} -> {:016x}", lane, found[4]));
        }
        let u32_want = f64::from(lane).to_bits();
        if get(&memory, at + 48) != u32_want {
            wrong.push(format!(
                "lane {lane} u32: {} -> {:016x}",
                lane,
                get(&memory, at + 48)
            ));
        }
        if get(&memory, OUT + 0x4000 + u64::from(lane) * OUTPUT_STRIDE) != b {
            wrong.push(format!(
                "lane {lane} b loaded {:016x}, want {b:016x}",
                get(&memory, OUT + 0x4000 + u64::from(lane) * OUTPUT_STRIDE)
            ));
        }
        if get(&memory, at + 64) != c {
            wrong.push(format!(
                "lane {lane} c loaded {:016x}, want {c:016x}",
                get(&memory, at + 64)
            ));
        }
        let f32_in = f32::from_bits(lane);
        let f32_want = f64::from(f32_in).to_bits();
        if get(&memory, at + 56) != f32_want {
            wrong.push(format!("lane {lane} f64_f32: {f32_in:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
    assert_ne!(memory.read_at(OUT, 1)[0], POISON);
}
