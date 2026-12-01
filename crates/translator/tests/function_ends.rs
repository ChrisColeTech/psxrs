#![allow(clippy::unwrap_used)]

//! Which last instructions let a function continue at its end (W-LIFT5). One that always ends
//! the function is emitted as it always was, and its end is not counted as a target.
//! `call_compare.rs` runs the ends that do continue.

use std::collections::{BTreeSet, HashSet};

use iced_x86::{Decoder, DecoderOptions};
use translator::{EmitOptions, decode_function, emit_chunks, end_after_call, leaving_targets};

const START: u64 = 0x7000;
/// How a function leaves for another one, without the semicolon.
const TRANSFER: &str = "LX_TAIL return lx_dispatch(c)";

/// Whether the end is a target, and the last instruction's line. The emitted last line must
/// agree: a dispatch to the end, or else exactly the old ending.
fn end_of(name: &str, bytes: &[u8]) -> Option<(bool, String)> {
    let end = START + bytes.len() as u64;
    let function = decode_function(name, bytes, START, end).ok()?;
    let after_call = end_after_call(&function) == Some(end);
    let target = leaving_targets(&function).contains(&end) || after_call;
    let chunks = emit_chunks(&[function], &EmitOptions::default()).ok()?;
    let mut lines = chunks[0].c.trim_end().lines().rev();
    assert_eq!(lines.next(), Some("}"), "{name}");
    let last = lines.next().unwrap();
    let registers: String = (0..16).map(|r| format!("c->gpr[{r}]=r{r};")).collect();
    let flags = "c->rflags=lx_materialize(&F);lx_mxcsr_leave(c,LX_MXCSR);";
    let old = format!("{registers}{flags}c->rip=0x{end:x}ull;return;");
    let dispatch = format!("c->dispatch_kind=4;c->rip=0x{end:x}ull;{TRANSFER};");
    assert_eq!(last == old, !target, "{name}: {last}");
    assert_eq!(last.ends_with(&dispatch), target, "{name}: {last}");
    Some((target, lines.next().unwrap().to_owned()))
}

/// Whether a line of C reaches a `return` whatever its conditions are.
fn always_returns(line: &str) -> bool {
    let mut guarded = vec![false];
    let mut statement = String::new();
    for character in line.chars() {
        match character {
            '{' => {
                let outer = *guarded.last().unwrap();
                guarded.push(outer || !statement.trim().is_empty());
            }
            '}' => drop(guarded.pop()),
            ';' => {
                // A named stop has its name in a comment before the `return`.
                let last = statement.rsplit("*/").next().unwrap().trim();
                if ["return", TRANSFER].contains(&last) && !guarded.last().unwrap() {
                    return true;
                }
            }
            _ => {
                statement.push(character);
                continue;
            }
        }
        statement.clear();
    }
    false
}

#[test]
fn every_kind_of_stop_keeps_its_old_ending() {
    let cases: [(&str, &[u8]); 18] = [
        ("ud2", &[0x0f, 0x0b]),
        ("call; ud2", &[0xe8, 0, 0x10, 0, 0, 0x0f, 0x0b]),
        ("int3", &[0xcc]),
        ("int1", &[0xf1]),
        ("int 0x41", &[0xcd, 0x41]),
        ("hlt", &[0xf4]),
        ("iretq", &[0x48, 0xcf]),
        ("syscall", &[0x0f, 0x05]),
        ("insb", &[0x6c]),
        ("in al,dx", &[0xec]),
        ("lar eax,ecx", &[0x0f, 0x02, 0xc1]),
        ("mov fs,eax", &[0x8e, 0xe0]),
        ("retf", &[0xcb]),
        ("jmp far [rax]", &[0xff, 0x28]),
        ("call far [rax]", &[0xff, 0x18]),
        ("ret 8", &[0xc2, 8, 0]),
        ("jmp", &[0xe9, 0, 0x10, 0, 0]),
        ("jmp rax", &[0xff, 0xe0]),
    ];
    for (name, bytes) in cases {
        let (continues, line) = end_of(name, bytes).unwrap();
        assert!(!continues && always_returns(&line), "{name}: {line}");
    }
    // Division stops only when it faults, and a call may return.
    for (name, bytes) in [("div ecx", [0xf7, 0xf1]), ("call rax", [0xff, 0xd0])] {
        let (continues, line) = end_of(name, &bytes).unwrap();
        assert!(continues && !always_returns(&line), "{name}: {line}");
    }
}

/// A far target has a selector, which the lifted program cannot load: it stops at its address.
#[test]
fn an_indirect_far_jump_or_call_stops() {
    // jmp far [rax]; call far [rax]
    for bytes in [[0xff, 0x28], [0xff, 0x18]] {
        let function = decode_function("far", &bytes, 0x7000, 0x7002).unwrap();
        let text = &emit_chunks(&[function], &EmitOptions::default()).unwrap()[0].c;
        assert!(text.contains("lx_unsupported(c,0x7000ull,4);return;"));
        assert!(!text.contains("lx_load(c,(r0), 6)"));
    }
}

/// The first bytes of the opcode maps: legacy with each prefix, and VEX.
fn maps() -> Vec<Vec<u8>> {
    let mut maps = Vec::new();
    for prefix in [&[][..], &[0x66], &[0xf2], &[0xf3], &[0x48], &[0xf0]] {
        for escape in [&[][..], &[0x0f], &[0x0f, 0x38], &[0x0f, 0x3a]] {
            maps.push([prefix, escape].concat());
        }
    }
    for vex in 0xf0..=0xf7 {
        maps.push(vec![0xc5, vex]);
        for (map, wide) in [(0xe2, 0x70), (0xe2, 0xf0), (0xe3, 0x70), (0xe3, 0xf0)] {
            maps.push(vec![0xc4, map, wide | (vex & 7)]);
        }
    }
    maps
}

#[test]
fn a_lowering_that_always_returns_never_continues() {
    let mut seen = HashSet::new();
    let mut wrong = BTreeSet::new();
    let (mut stops, mut continuing) = (0, 0);
    for map in maps() {
        for (opcode, form) in (0..=255u8).flat_map(|o| (0..16u8).map(move |f| (o, f))) {
            let modrm = (form & 7) << 3 | if form < 8 { 0xc1 } else { 0x01 };
            let mut bytes = map.clone();
            // Not zeros: a jump by zero reaches its own end.
            bytes.extend([opcode, modrm].into_iter().chain([0x11; 9]));
            bytes.truncate(15);
            let i = Decoder::with_ip(64, &bytes, START, DecoderOptions::NONE).decode();
            if i.is_invalid() || !seen.insert((i.code(), form >= 8)) {
                continue;
            }
            let name = format!("{:?}", i.code());
            let Some((continues, line)) = end_of(&name, &bytes[..i.len()]) else {
                continue;
            };
            if continues == always_returns(&line) {
                wrong.insert(format!("{name}: {line}"));
            }
            *(if continues {
                &mut continuing
            } else {
                &mut stops
            }) += 1;
        }
    }
    println!("forms continuing={continuing} ending={stops}");
    assert!(wrong.is_empty(), "{wrong:#?}");
    assert!(continuing > 1000 && stops > 50, "{continuing} {stops}");
}
