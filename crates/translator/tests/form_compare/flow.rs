//! Conditional jumps against the host CPU (W-LIFT4). After each instruction form the titles use
//! that writes status flags, one function has every jump whose flags that form defines, once with
//! 8-bit and once with 32-bit displacements. A jump that is not taken adds its own bit to r15, so
//! r15 says which way each one went; the harness compares it with the rest of the state. `jrcxz`,
//! the loops and backward jumps have functions of their own.

use std::path::Path;

use iced_x86::{Code, Decoder, DecoderOptions, RflagsBits};

use crate::cases::{BASE, Case, Form, Rule};

const STRIDE: u64 = 256;
const STATUS: u32 = RflagsBits::OF
    | RflagsBits::SF
    | RflagsBits::ZF
    | RflagsBits::AF
    | RflagsBits::CF
    | RflagsBits::PF;

/// Every input changes the flags. `Loop*` counts rcx down, so a random rcx only jumps forward;
/// the backward ones first reduce it to 1..=255.
#[rustfmt::skip]
const OTHERS: &[(&str, &[u8])] = &[
    ("jrcxz", &[0xe3, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    ("movzx ecx,cl; jrcxz", &[0x0f, 0xb6, 0xc9, 0xe3, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    ("loop", &[0xe2, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    ("loope", &[0xe1, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    ("loopne", &[0xe0, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    // movzx ecx,cl; lea ecx,[rcx+1]; L: lea r15,[r15+1]; loop/loope/loopne L
    ("loop back", &[0x0f, 0xb6, 0xc9, 0x8d, 0x49, 1, 0x4d, 0x8d, 0x7f, 1, 0xe2, 0xfa]),
    ("loope back", &[0x0f, 0xb6, 0xc9, 0x8d, 0x49, 1, 0x4d, 0x8d, 0x7f, 1, 0xe1, 0xfa]),
    ("loopne back", &[0x0f, 0xb6, 0xc9, 0x8d, 0x49, 1, 0x4d, 0x8d, 0x7f, 1, 0xe0, 0xfa]),
    // movzx ecx,cl; L: lea r15,[r15+1]; sub ecx,3; jns L, short and near
    ("jns back", &[0x0f, 0xb6, 0xc9, 0x4d, 0x8d, 0x7f, 1, 0x83, 0xe9, 3, 0x79, 0xf7]),
    ("jns back near", &[0x0f, 0xb6, 0xc9, 0x4d, 0x8d, 0x7f, 1, 0x83, 0xe9, 3, 0x0f, 0x89, 0xf3,
        0xff, 0xff, 0xff]),
    // jmp over an add, short and near
    ("jmp short", &[0xeb, 7, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
    ("jmp near", &[0xe9, 7, 0, 0, 0, 0x4d, 0x8d, 0xbf, 1, 0, 0, 0]),
];

/// The flags `case` may leave undefined, whatever its inputs; `None` when it can leave the whole
/// result so. The harness works out a shift's exactly, from its count.
fn undefined(case: &Case) -> Option<u32> {
    let i = &case.instruction;
    let name = format!("{:?}", i.mnemonic()).to_lowercase();
    let width = match i.op0_register().size() {
        0 => i.memory_size().size(),
        size => size,
    };
    if case.rule != Rule::Shift {
        return Some(i.rflags_undefined());
    }
    match name.as_str() {
        "shld" | "shrd" if width < 4 => None,
        "shl" | "sal" | "shr" if width < 4 => {
            Some(RflagsBits::OF | RflagsBits::AF | RflagsBits::CF)
        }
        "rol" | "ror" | "rcl" | "rcr" => Some(RflagsBits::OF),
        _ => Some(RflagsBits::OF | RflagsBits::AF),
    }
}

/// The jumps that read no flag in `undefined`, and how many there are.
fn jumps(near: bool, undefined: u32) -> (Vec<u8>, usize) {
    let (mut bytes, mut count) = (Vec::new(), 0);
    for condition in 0..16_u8 {
        let code = [0x70 + condition, 0];
        let jump = Decoder::with_ip(64, &code, 0, DecoderOptions::NONE).decode();
        if jump.rflags_read() & undefined != 0 {
            continue;
        }
        if near {
            bytes.extend([0x0f, 0x80 + condition, 7, 0, 0, 0]);
        } else {
            bytes.extend([0x70 + condition, 7]);
        }
        bytes.extend([0x4d, 0x8d, 0xbf]); // lea r15,[r15+bit]
        bytes.extend((1_u32 << condition).to_le_bytes());
        count += 1;
    }
    bytes.push(0x90); // the last jump's target
    (bytes, count)
}

/// The functions, and how many conditional jumps follow a flag-writing form.
fn functions(forms: &[Form], all: Vec<Case>) -> (Vec<Case>, usize) {
    let (mut out, mut total, mut last) = (Vec::new(), 0, usize::MAX);
    let nop = Decoder::with_ip(64, &[0x90], BASE, DecoderOptions::NONE).decode();
    for mut case in all {
        // Immediates change a shift's flags, so every one of its cases is kept.
        let another = case.form == last && case.rule != Rule::Shift;
        let writes = case.instruction.rflags_modified() & STATUS != 0;
        let Some(undefined) = undefined(&case).filter(|_| writes && !another) else {
            continue;
        };
        last = case.form;
        assert!(forms[case.form].total > 0);
        let setter = std::mem::take(&mut case.bytes);
        for near in [false, true] {
            let (tail, count) = jumps(near, undefined);
            total += count;
            out.push(Case {
                name: format!("{} near={near}", case.name),
                address: BASE + out.len() as u64 * STRIDE,
                bytes: [setter.clone(), tail].concat(),
                ..case
            });
        }
    }
    for (name, bytes) in OTHERS {
        out.push(Case {
            form: forms.len(),
            name: (*name).to_owned(),
            address: BASE + out.len() as u64 * STRIDE,
            bytes: [*bytes, &[0x90]].concat(),
            instruction: nop,
            rule: Rule::Plain,
            base: 14,
        });
    }
    (out, total)
}

#[test]
fn every_jump_follows_a_flag_form() {
    let forms = crate::cases::forms(crate::TABLE);
    let (all, _) = crate::generate(&forms);
    let (cases, total) = functions(&forms, all);
    assert!(cases.len() > 500 && total > 5000, "{} {total}", cases.len());
    assert!(
        cases
            .iter()
            .all(|case| case.bytes.len() as u64 <= STRIDE - 14)
    );
    // The censused jumps are the 16 conditions in both lengths.
    let used = Code::values().filter(|code| code.is_jcc_short_or_near());
    let named = used.filter(|code| forms.iter().any(|form| form.name == format!("{code:?}")));
    assert_eq!(named.count(), 32);
}

#[test]
fn the_jumps_match_the_host() {
    if std::env::var_os("PSXRS_LIFT_PROBE").is_none() {
        return;
    }
    let forms = crate::cases::forms(crate::TABLE);
    let (all, _) = crate::generate(&forms);
    let (cases, total) = functions(&forms, all);
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/flow-compare");
    let report = crate::harness::run(&folder, &cases, STRIDE);
    let wrong: Vec<_> = report
        .lines()
        .filter(|line| line.split('\t').nth(3) != Some("0"))
        .collect();
    let summary = format!(
        "functions={} jumps={total} wrong={}",
        cases.len(),
        wrong.len()
    );
    println!("{summary}");
    assert!(wrong.is_empty(), "{summary}\n{}", wrong.join("\n"));
}
