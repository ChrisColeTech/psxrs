//! What a draw would use, in words: for the report of a refused submit. Nothing is run, and no
//! format or tiling is interpreted beyond its number, except that each target is compared with
//! the display buffers.
//!
//! reference-matched: rps5e `ps5gpu/src/render/{regs,mod}.rs` (register names and fields; the
//! vertex program is the ES address when it is set, with the GS resources and user data; a
//! user-data count is bits 1-5 of the second resource word, and bit 27 is its sixth bit) and
//! AnyPS5 `Graphics/src/State.cpp` `DecodeColorBuffer`. An address is bits 8 to 39 in its
//! register and bits 40 to 47 in the register's `EXT` or `HI` one.

mod targets;

use std::fmt::Write;

use super::state::State;
use crate::constants::gfx10::UNSETTLED;
use crate::model::gfx10::DrawSource;

/// The display buffers: each one's index and address.
pub(super) type Displays = [(usize, u64)];

/// A stage has at most 32 user-data registers.
const USER_LIMIT: u32 = 32;

fn address(low: u32, high: u32) -> u64 {
    u64::from(low) << 8 | u64::from(high & 0xff) << 40
}

/// The draw's lines.
pub(super) fn draw(
    state: &State,
    source: DrawSource,
    count: u32,
    initiator: u32,
    displays: &Displays,
) -> String {
    let mut text = String::new();
    let config = |register| state.user_config(register);
    let index = match source {
        DrawSource::Generated => "generated indices".to_owned(),
        DrawSource::Indexed { first } => {
            let (base, kind) = (state.index_base, config(0x243));
            format!("indices from {first} at {base:#x} (index type register {kind:#x})")
        }
    };
    let (primitive, offset) = (config(0x242), config(0x24a));
    let instances = state.instances;
    let _ = writeln!(
        text,
        "  {count} {index}, {instances} instance(s), initiator {initiator:#x}, primitive type \
         {primitive}, first vertex {offset}"
    );
    programs(state, &mut text);
    targets::colors(state, displays, &mut text);
    targets::depth(state, displays, &mut text);
    fixed(state, &mut text);
    let unknown = UNSETTLED.iter().filter(|at| state.context(**at).is_none());
    let unknown: Vec<String> = unknown.map(|at| format!("{at:#x}")).collect();
    if !unknown.is_empty() {
        let list = unknown.join(" ");
        let _ = writeln!(text, "  no settled value after the clear: {list}");
    }
    text
}

fn program(state: &State, text: &mut String, name: &str, at: [usize; 5]) {
    let [low, hash, first, second, data] = at;
    let code = address(state.shader(low), state.shader(low + 1));
    if code == 0 {
        let _ = writeln!(text, "  {name}: none bound");
        return;
    }
    let (first, second) = (state.shader(first), state.shader(second));
    let words = (second >> 1 & 0x1f | (second >> 27 & 1) << 5).min(USER_LIMIT) as usize;
    let user: Vec<String> = (0..words)
        .map(|word| format!("{:08x}", state.shader(data + word)))
        .collect();
    let _ = writeln!(
        text,
        "  {name}: {code:#x}, hash {:08x}, resources {first:08x} {second:08x}, {words} user \
         words: {}",
        state.shader(hash),
        user.join(" ")
    );
}

/// The programs live in the shader bank, which no context operation changes.
fn programs(state: &State, text: &mut String) {
    let bound = address(state.shader(0xc8), state.shader(0xc9)) != 0;
    let vertex = if bound { 0xc8 } else { 0x88 };
    let name = "vertex program";
    program(state, text, name, [vertex, 0x80, 0x8a, 0x8b, 0x8c]);
    let name = "pixel program in the shader bank";
    program(state, text, name, [8, 6, 0xa, 0xb, 0xc]);
    let cx = |register| state.context(register).unwrap_or(0);
    let _ = writeln!(
        text,
        "  pixel exports: colour formats {:#x}, depth format {:#x}, inputs {:#x} of {:#x}, \
         shader mask {:#x}, depth control {:#x}; stages {:#x}",
        cx(0x1c5),
        cx(0x1c4),
        cx(0x1b3),
        cx(0x1b4),
        cx(0x8f),
        cx(0x203),
        cx(0x2d5)
    );
}

fn fixed(state: &State, text: &mut String) {
    let cx = |register| state.context(register).unwrap_or(0);
    let float = |register| f32::from_bits(cx(register));
    let _ = writeln!(
        text,
        "  viewport: x {} + {}, y {} + {}, z {} + {} (control {:#x}); scissors: viewport {:#x} \
         {:#x}, screen {:#x} {:#x}, window {:#x} {:#x}, generic {:#x} {:#x}",
        float(0x10f),
        float(0x110),
        float(0x111),
        float(0x112),
        float(0x113),
        float(0x114),
        cx(0x206),
        cx(0x94),
        cx(0x95),
        cx(0xc),
        cx(0xd),
        cx(0x81),
        cx(0x82),
        cx(0x90),
        cx(0x91)
    );
    let _ = writeln!(
        text,
        "  raster: mode {:#x}, clip {:#x}, output primitive {:#x}",
        cx(0x205),
        cx(0x204),
        cx(0x29b)
    );
}
