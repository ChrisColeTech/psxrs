//! Binary64 on the lane path (docs/waves/FLWIN-STALL.md item 1): First Light's `a8b68717`
//! converts, multiplies, fuses and takes reciprocals in binary64. On a device with
//! `shaderFloat64` the lane module computes them as SPIR-V doubles; every word it stores must
//! equal the wave model's (whose software binary64 `wave_f64.rs` checks against the host) and
//! the host's own `f64`. Without the feature the lane path refuses the program by name.
//! Opt-in: `PSXRS_VULKAN=1`. The words are `llvm-mc -mcpu=bonaire` encodings.
#![allow(dead_code, clippy::expect_used, clippy::panic)]

#[path = "../../shader/tests/support/wave_programs.rs"]
mod wave_programs;

#[path = "../../shader/tests/support/wave_binary64.rs"]
mod wave_binary64;

#[path = "support/wave_memory.rs"]
mod wave_memory;

use wave_binary64::{BINARY64 as PROGRAM, BINARY64_RESOURCES};
use wave_memory::{GUEST, Memory, enabled};
use wave_programs::{buffer, program};

/// The output buffer, clear of the inputs; each lane's results take 128 bytes.
const OUT: u64 = GUEST + 0x8000;
const STRIDE: u64 = 128;
/// The words the program stores: the outputs and the copies of b at `OUT + 0x4000`.
const OUTPUT_WORDS: usize = 0x8000 / 4;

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
        0x4008_0000_0000_0000,
        0xc1e0_0000_0000_0000,
    ];
    let l = u64::from(lane);
    let a = specials[(lane % 10) as usize] ^ if lane.is_multiple_of(3) { 0 } else { l << 9 };
    let b = specials[((lane + 3) % 10) as usize].wrapping_add(l.wrapping_mul(0x9e37_79b9_7f4a));
    let c = specials[((lane + 5) % 10) as usize] ^ (l << 21);
    [a, b, c]
}

fn memory() -> Memory {
    let mut memory = Memory::new();
    for lane in 0..64u32 {
        let at = GUEST + u64::from(lane) * STRIDE;
        for (index, value) in inputs(lane).into_iter().enumerate() {
            put(&mut memory, at + 8 * index as u64, value);
        }
    }
    memory
}

fn binary() -> shader::ShaderBinary {
    let mut user = buffer(GUEST, 0x8000);
    user.extend(buffer(OUT, 0x8000));
    user.extend(buffer(OUT + 0x4000, 0x8000));
    program(&PROGRAM, user)
}

/// Where each result is in a lane's 128 bytes: add, multiply, fma, reciprocal, the float
/// (one word), from the signed and the unsigned lane number, from the float with the lane
/// number's bits.
const RESULTS: [u64; 8] = [0, 8, 16, 24, 32, 40, 48, 56];

/// What the host's `f64` gives for lane `lane`'s results (the float as a word). The float
/// with the lane number's bits is subnormal: GCN's default float mode (and the device's)
/// flushes a 32-bit subnormal operand to zero, keeping its sign; 64-bit subnormals are kept.
fn host(lane: u32) -> [u64; 8] {
    let [a, b, c] = inputs(lane).map(f64::from_bits);
    let float = f32::from_bits(lane);
    let float = if float.is_subnormal() { 0.0 } else { float };
    let words = [a + b, a * b, a.mul_add(b, c), 1.0 / a].map(f64::to_bits);
    let to_float = u64::from((a as f32).to_bits());
    let from = [
        f64::from(lane.cast_signed()),
        f64::from(lane),
        f64::from(float),
    ];
    let [signed, unsigned, widened] = from.map(f64::to_bits);
    let [add, mul, fma, rcp] = words;
    [add, mul, fma, rcp, to_float, signed, unsigned, widened]
}

/// The same bits, or both NaN (the device keeps an operand NaN's payload where the wave
/// model gives the default NaN; the console's payload is not a value any program reads).
fn same(want: u64, found: u64, word: bool) -> bool {
    let nan = match word {
        true => f32::from_bits(want as u32).is_nan() && f32::from_bits(found as u32).is_nan(),
        false => f64::from_bits(want).is_nan() && f64::from_bits(found).is_nan(),
    };
    want == found || nan
}

/// Result `index` at `at`: two words, or one for the float.
fn result(memory: &Memory, at: u64, index: usize) -> u64 {
    match index == 4 {
        true => u64::from(memory.read_at(at, 1)[0]),
        false => get(memory, at),
    }
}

#[test]
fn the_lane_path_computes_binary64_as_the_wave_model_and_the_host() {
    if !enabled() {
        return;
    }
    let (lanes, waves) = (memory(), memory());
    let bound = gpu::execute_lane(&binary(), [1, 1, 1], &lanes);
    let Ok(bound) = bound else {
        let text = format!("{bound:?}");
        assert!(
            text.contains("shaderFloat64"),
            "refused for another reason: {text}"
        );
        eprintln!("no shaderFloat64 on this device: the lane path refuses by name");
        return;
    };
    eprintln!("lane binary64 dispatch: {bound:?}");
    let groups = [1, 1, 1];
    gpu::execute_wave(&binary(), BINARY64_RESOURCES, groups, &waves).expect("the f64 wave");
    let (mut wrong, mut wave_off) = (Vec::new(), Vec::new());
    for lane in 0..64u32 {
        let at = OUT + u64::from(lane) * STRIDE;
        for (index, want) in host(lane).into_iter().enumerate() {
            let place = at + RESULTS[index];
            let (found, wave) = (result(&lanes, place, index), result(&waves, place, index));
            if !same(want, found, index == 4) {
                wrong.push(format!(
                    "lane {lane} result {index}: {found:x}, want {want:x}"
                ));
            }
            // Where the wave model gives the reference's value, the lane path gives the same.
            match same(want, wave, index == 4) {
                true if !same(wave, found, index == 4) => {
                    wrong.push(format!(
                        "lane {lane} result {index}: {found:x}, wave {wave:x}"
                    ));
                }
                true => {}
                false => wave_off.push(format!("lane {lane} result {index}: wave {wave:x}")),
            }
        }
    }
    // The loads the program copies out are the same on both paths.
    let copies = |memory: &Memory| -> Vec<u64> {
        (0..64u64)
            .map(|lane| get(memory, OUT + lane * STRIDE + 64))
            .collect()
    };
    if copies(&lanes) != copies(&waves) {
        wrong.push("the copied c words differ".into());
    }
    eprintln!(
        "the wave model differs from the reference in {}: {wave_off:?}",
        wave_off.len()
    );
    assert!(
        wrong.is_empty(),
        "{} wrong:\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}
