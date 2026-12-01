//! The colour targets, and the depth and stencil surface, of a described draw.

use std::fmt::Write;

use super::{Displays, State, address};

fn shown(address: u64, displays: &Displays) -> String {
    match displays.iter().find(|display| display.1 == address) {
        Some((index, _)) => format!("{address:#x} (display buffer {index})"),
        None => format!("{address:#x} (not a display buffer)"),
    }
}

pub(super) fn colors(state: &State, displays: &Displays, text: &mut String) {
    let cx = |register| state.context(register).unwrap_or(0);
    let (targets, shaders) = (cx(0x8e), cx(0x8f));
    let _ = writeln!(text, "  target mask {targets:#x}, shader mask {shaders:#x}");
    for slot in 0..8 {
        let block = slot * 0xf;
        let base = address(cx(0x318 + block), cx(0x390 + slot));
        if base == 0 {
            continue;
        }
        let (info, size, third) = (cx(0x31c + block), cx(0x3b0 + slot), cx(0x3b8 + slot));
        let (width, height) = ((size >> 14 & 0x3fff) + 1, (size & 0x3fff) + 1);
        let metadata = |low, high| address(cx(low + block), cx(high + slot));
        let masked = (targets & shaders) >> (slot * 4) & 0xf;
        let _ = writeln!(
            text,
            "  colour {slot}: {}, {width} x {height}, format {} number type {} order {}, \
             swizzle mode {}, info {info:#x}, view {:#x}, attributes {:#x} {third:#x}, writes \
             {masked:#x}",
            shown(base, displays),
            info >> 2 & 0x1f,
            info >> 8 & 7,
            info >> 11 & 3,
            third >> 14 & 0x1f,
            cx(0x31b + block),
            cx(0x31d + block),
        );
        let _ = writeln!(
            text,
            "    DCC {} at {:#x} (control {:#x}), fast clear {}, CMASK {:#x}, FMASK {:#x}, clear \
             words {:#x} {:#x}; blend {:#x}",
            info >> 28 & 1,
            metadata(0x325, 0x3a8),
            cx(0x31e + block),
            info >> 13 & 1,
            metadata(0x31f, 0x398),
            metadata(0x321, 0x3a0),
            cx(0x323 + block),
            cx(0x324 + block),
            cx(0x1e0 + slot),
        );
    }
    let _ = writeln!(text, "  colour control {:#x}", cx(0x202));
}

pub(super) fn depth(state: &State, displays: &Displays, text: &mut String) {
    let cx = |register| state.context(register).unwrap_or(0);
    let (z, stencil, size) = (cx(0x10), cx(0x11), cx(7));
    let _ = writeln!(
        text,
        "  depth: control {:#x}, render control {:#x}, override {:#x}, stencil control {:#x}, \
         stencil masks {:#x} {:#x}",
        cx(0x200),
        cx(0),
        cx(3),
        cx(0x10b),
        cx(0x10c),
        cx(0x10d)
    );
    if z & 3 == 0 && stencil & 1 == 0 {
        let _ = writeln!(text, "    no depth or stencil surface");
        return;
    }
    let base = |low, high| shown(address(cx(low), cx(high)), displays);
    let _ = writeln!(
        text,
        "    {} x {}, depth info {z:#x} (format {}, swizzle mode {}), stencil info \
         {stencil:#x}; depth {} read, {} written; stencil {} read, {} written",
        (size & 0x3fff) + 1,
        (size >> 16 & 0x3fff) + 1,
        z & 3,
        z >> 4 & 0x1f,
        base(0x12, 0x1a),
        base(0x14, 0x1c),
        base(0x13, 0x1b),
        base(0x15, 0x1d)
    );
    let _ = writeln!(
        text,
        "    view {:#x}, HTILE {:#x} (surface {:#x}), clears to depth {} and stencil {:#x}",
        cx(2),
        address(cx(5), cx(0x1e)),
        cx(0x2af),
        f32::from_bits(cx(0xb)),
        cx(0xa)
    );
}
