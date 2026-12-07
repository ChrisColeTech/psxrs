//! The waterfall loops' other shapes (`waterfall.rs` has the first and the argument).

use super::waterfall::Waterfall;
use crate::constants::gfx10::{VCC_HI, VCC_LO};
use crate::model::{Class, Instruction, Operand};

/// The most registers a scalar load writes (`s_load_dwordx16`).
const SCALAR_LOAD_MOST: u32 = 16;
/// The most registers another memory instruction's scalar source covers: a T#.
const DESCRIPTOR_MOST: u32 = 8;
/// A V#.
const BUFFER_DESCRIPTOR_DWORDS: u32 = 4;
/// An image instruction's sources after its T#: an S# (`formats/gfx10/lower/image.rs`).
const SAMPLER_DWORDS: u32 = 4;

/// The instruction at `index` when its name is one of `names`.
pub(super) fn named<'a>(
    instructions: &'a [Instruction],
    index: usize,
    names: &[&str],
) -> Option<&'a Instruction> {
    let instruction = instructions.get(index)?;
    names
        .contains(&instruction.mnemonic().as_str())
        .then_some(instruction)
}

/// The scalar register an operand names (VCC as 106 and 107).
fn number(operand: Operand) -> Option<u32> {
    match operand {
        Operand::Sgpr(number) => Some(u32::from(number)),
        Operand::VccLo => Some(VCC_LO),
        Operand::VccHi => Some(VCC_HI),
        _ => None,
    }
}

/// How many scalar registers an instruction's operand (`source` index, `None` for the
/// destination) may cover: a scalar load's dwords (`s_buffer_load_dwordx8`: 8) as its
/// destination, its V# (4) or address (2) as its first source and one register as its offset;
/// in a wave of 32 (`wide` false), where a lane mask is one register, one for an ALU
/// instruction with no 64-bit operand in its name; a pair for anything else ALU. Another
/// memory instruction's lowered record doesn't say which source is a V# (4), a T# (8) or an
/// S# (4), so each of its scalar sources counts as a T#, but a buffer instruction's third
/// (its offset register, `formats/gfx10/lower/memory.rs`; its second is a V#, 4 registers) and
/// an image instruction's after
/// the first (its S#): no descriptor overlapping a mask goes unseen.
fn covered(instruction: &Instruction, source: Option<usize>, wide: bool) -> u32 {
    let name = instruction.mnemonic();
    let scalar_load = instruction.class == Class::Smrd;
    let alu = !scalar_load && (name.starts_with("s_") || name.starts_with("v_"));
    let buffer = name.starts_with("buffer_") || name.starts_with("tbuffer_");
    match (source, name.split_once("load_dword")) {
        (None, Some((_, ""))) => 1,
        (None, Some((_, count))) => count
            .strip_prefix('x')
            .and_then(|count| count.parse().ok())
            .unwrap_or(SCALAR_LOAD_MOST),
        (Some(0), _) if scalar_load && name.starts_with("s_buffer") => 4,
        (Some(0), _) if scalar_load => 2,
        (Some(_), _) if scalar_load => 1,
        (Some(2), _) if buffer => 1,
        // A buffer instruction's record is the address, the V# and the offset
        // (`formats/gfx10/lower/memory.rs`, every form): a V# is four registers.
        (Some(1), _) if buffer => BUFFER_DESCRIPTOR_DWORDS,
        (Some(1..), _) if name.starts_with("image_") => SAMPLER_DWORDS,
        (Some(_), _) if !alu => DESCRIPTOR_MOST,
        _ if !wide && !name.contains("64") => 1,
        _ => 2,
    }
}

/// Whether `instruction` may read or write the mask register (a pair when `wide`) at `mask`:
/// an operand that may run into it.
fn touches(instruction: &Instruction, mask: Operand, wide: bool) -> bool {
    let Some(mask) = number(mask) else {
        return true;
    };
    let last = mask + u32::from(wide);
    let near = |operand: Operand, count: u32| {
        number(operand).is_some_and(|it| it + count > mask && it <= last)
    };
    let mut sources = instruction.sources.iter().enumerate();
    near(instruction.destination, covered(instruction, None, wide))
        || sources.any(|(index, it)| near(*it, covered(instruction, Some(index), wide)))
}

/// Whether no instruction of `body` names any of `masks`.
fn alone(body: &[Instruction], masks: &[Operand], wide: bool) -> bool {
    let named = |instruction: &Instruction| masks.iter().any(|it| touches(instruction, *it, wide));
    !body.iter().any(named)
}

/// The second shape, LLVM's: `v_readfirstlane_b32 s, v`, `v_cmp_eq_u32 c, s, v`,
/// `s_and_saveexec saved, c`, the body, `s_andn2 exec, saved, c` (or `s_xor exec, exec,
/// saved`), `s_cbranch_execnz` back. EXEC is what remains: the lanes on at the turn's start
/// less those that ran it. The same argument holds, provided the body leaves `c` and `saved`
/// alone, so that the lane's EXEC after its turn is off: no instruction of the body may name
/// them. After the loop `c` and `saved` hold the last turn's masks, which aren't the lane's.
pub(super) fn saveexec_shape(
    instructions: &[Instruction],
    (head, latch): (usize, usize),
    compares: impl Fn(&Instruction) -> bool,
) -> Option<Waterfall> {
    let first = instructions.get(head)?;
    let same = named(instructions, head + 1, &["v_cmp_eq_u32"])?;
    let mask = same.destination;
    let saves = ["s_and_saveexec_b32", "s_and_saveexec_b64"];
    let save = named(instructions, head + 2, &saves)?;
    let saved = save.destination;
    let back = named(instructions, latch, &["s_cbranch_execnz"])?;
    let wide = save.mnemonic().ends_with("64");
    let removes = match wide {
        true => ["s_andn2_b64", "s_xor_b64"],
        false => ["s_andn2_b32", "s_xor_b32"],
    };
    let remove = named(instructions, latch.checked_sub(1)?, &removes)?;
    let pair = [remove.sources[0], remove.sources[1]];
    let removed = match remove.mnemonic().starts_with("s_andn2") {
        true => pair == [saved, mask],
        false => pair == [Operand::ExecLo, saved] || pair == [saved, Operand::ExecLo],
    };
    let shaped = compares(same) && save.sources[0] == mask && remove.destination == Operand::ExecLo;
    let body = instructions.get(head + 3..latch - 1)?;
    (shaped && removed && alone(body, &[mask, saved], wide)).then_some(Waterfall {
        offset: first.offset,
        start: first.offset,
        end: back.offset,
        remaining: Operand::ExecLo,
        wide,
        entry: None,
    })
}

/// The third shape, GTA VI's pixel programs': what remains is a copy of EXEC, `r`, taken
/// before the loop. `s_ff1_i32_b64 i, r` (the first lane that remains), `v_readlane_b32 s, v,
/// i`, `v_cmp_eq_u32 c, s, v`, `s_and_saveexec saved, c`, the body, `s_andn2 r, r, c`,
/// `s_mov exec, saved`, `s_cbranch_scc1` back. The followed lane is in `r` at the start (the
/// translator checks `r` holds EXEC there: `entry`), and leaves it in the turn whose first
/// lane holds its value, as before: the body is translated once, with `s` the lane's `v`
/// (`start`). The body may not name `r`, `c` or `saved`; `i` is the lane number of a lane the
/// followed one can't know, so it holds nothing readable.
pub(super) fn first_remaining_shape(
    instructions: &[Instruction],
    head: usize,
    latch: usize,
) -> Option<Waterfall> {
    let named = |index: usize, names: &[&str]| named(instructions, index, names);
    let first = named(head, &["s_ff1_i32_b64", "s_ff1_i32_b32"])?;
    let (lane, remaining) = (first.destination, first.sources[0]);
    let read = named(head + 1, &["v_readlane_b32"])?;
    let (scalar, vector) = (read.destination, read.sources[0]);
    let same = named(head + 2, &["v_cmp_eq_u32"])?;
    let pair = [same.sources[0], same.sources[1]];
    let compares = pair == [scalar, vector] || pair == [vector, scalar];
    let mask = same.destination;
    let wide = first.mnemonic().ends_with("64");
    let save = named(
        head + 3,
        &[["s_and_saveexec_b32", "s_and_saveexec_b64"][usize::from(wide)]],
    )?;
    let saved = save.destination;
    let back = named(latch, &["s_cbranch_scc1"])?;
    let restore = named(latch.checked_sub(1)?, &["s_mov_b32", "s_mov_b64"])?;
    let remove = named(latch.checked_sub(2)?, &["s_andn2_b32", "s_andn2_b64"])?;
    let shaped = read.sources[1] == lane
        && matches!(vector, Operand::Vgpr(_))
        && matches!(remaining, Operand::Sgpr(_))
        && compares
        && save.sources[0] == mask
        && remove.destination == remaining
        && remove.sources[..2] == [remaining, mask]
        && restore.destination == Operand::ExecLo
        && restore.sources[0] == saved;
    let body = instructions.get(head + 4..latch - 2)?;
    (shaped && alone(body, &[remaining, mask, saved], wide)).then_some(Waterfall {
        offset: first.offset,
        start: read.offset,
        end: back.offset,
        remaining,
        wide,
        entry: Some(remaining),
    })
}
