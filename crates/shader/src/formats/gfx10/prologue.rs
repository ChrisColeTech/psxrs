//! The start of a primitive-shader (NGG) vertex program that passes its primitives through:
//! it asks for output space, exports the wave's primitives as the hardware gave them, and
//! turns on the vertex lanes. Vulkan's vertex stage does all of that, so it is removed; what
//! is left is an ordinary vertex program, whose every lane is a vertex.
//!
//! There are two shapes (docs/waves/RDNA.md). Each step is compared as a whole decoded
//! record, so another register, constant, modifier or flag makes it another prologue.

use super::lower::refuse;
use crate::constants::gfx10::FIELD_PROLOGUE;
use crate::constants::gfx10_opcodes::{exp, sop1, sop2, sopp, vop3};
use crate::model::gfx10::{Control, Encoding, ExportTarget, Instruction, Operand, Register as R};
use crate::model::{Error, Generation};

/// One step: its opcode, what it writes, what it reads, and its control.
type Step = (Encoding, u16, Option<(R, u8)>, Vec<(R, u8)>, Control);

/// The wave's counts: vertices in bits 0-7, primitives in bits 8-15.
const COUNTS: R = R::Sgpr(3);
/// `s_bfe_u32`'s field for the primitive count: eight bits from bit 8.
const PRIMITIVES: R = R::Literal(0x0008_0008);
const VERTICES: R = R::Literal(0xff);
const SEND_ALLOCATION: Control = Control::Message {
    id: 9,
    operation: 0,
    stream: 0,
};
const WAIT_EXPORTS: Control = Control::Wait {
    vector_memory: 63,
    export: 0,
    scalar_memory: 63,
};
const EXPORT_PRIMITIVE: Control = Control::Export {
    target: ExportTarget::Primitive,
    enable: 1,
    compressed: false,
    done: true,
    valid_mask: false,
};
/// The instruction-prefetch hints the programs start with.
const PREFETCH: [Control; 3] = [
    Control::Immediate(1),
    Control::Immediate(2),
    Control::Immediate(3),
];

fn two(opcode: u16, result: R, left: R, right: R) -> Step {
    let sources = vec![(left, 1), (right, 1)];
    (
        Encoding::Sop2,
        opcode,
        Some((result, 1)),
        sources,
        Control::None,
    )
}

/// `exec` = the lowest `64 - VCC_LO` lanes.
fn lanes() -> Step {
    let sources = vec![(R::Integer(-1), 2), (R::VccLo, 1)];
    let exec = Some((R::ExecLo, 2));
    (
        Encoding::Sop2,
        sop2::S_LSHR_B64,
        exec,
        sources,
        Control::None,
    )
}

/// `result` = `result` + user word. The distance from 0 is the word itself.
fn add_user_word(word: R, result: R) -> Step {
    let sources = vec![(word, 1), (R::Integer(0), 1), (result, 1)];
    let none = Control::Output {
        output: 0,
        clamp: false,
        halves: 0,
    };
    (
        Encoding::Vop3,
        vop3::V_SAD_U32,
        Some((result, 1)),
        sources,
        none,
    )
}

/// The steps after the hint, and the positions of those that stay. The two shapes hold the
/// counts in different registers, and the game shape also adds the draw's first vertex and
/// first instance to the indices.
fn shape(game: bool) -> (Vec<Step>, &'static [usize]) {
    let (primitives, vertices) = match game {
        true => (R::Sgpr(0), R::VccHi),
        false => (R::VccHi, R::Sgpr(0)),
    };
    let count_primitives = two(sop2::S_BFE_U32, primitives, COUNTS, PRIMITIVES);
    let count_vertices = two(sop2::S_AND_B32, vertices, COUNTS, VERTICES);
    let shift = two(sop2::S_LSHL_B32, R::VccLo, primitives, R::Integer(12));
    let mut steps = if game {
        let all = vec![(R::Integer(-1), 2)];
        let exec = Some((R::ExecLo, 2));
        let turn_on = (Encoding::Sop1, sop1::S_MOV_B64, exec, all, Control::None);
        let vertex = add_user_word(R::Sgpr(16), R::Vgpr(5));
        let instance = add_user_word(R::Sgpr(17), R::Vgpr(8));
        vec![
            count_primitives,
            turn_on,
            shift,
            vertex,
            instance,
            count_vertices,
        ]
    } else {
        vec![count_primitives, count_vertices, shift]
    };
    let hint = |opcode, control| (Encoding::Sopp, opcode, None, Vec::new(), control);
    let export = (0..4).map(|_| (R::Vgpr(0), 1)).collect();
    steps.extend([
        two(sop2::S_OR_B32, R::M0, vertices, R::VccLo),
        hint(sopp::S_NOP, Control::Immediate(0)),
        hint(sopp::S_SENDMSG, SEND_ALLOCATION),
        two(sop2::S_SUB_I32, R::VccLo, R::Integer(64), primitives),
        lanes(),
        (Encoding::Exp, exp::EXP, None, export, EXPORT_PRIMITIVE),
        two(sop2::S_SUB_I32, R::VccLo, R::Integer(64), vertices),
        hint(sopp::S_WAITCNT, WAIT_EXPORTS),
        lanes(),
    ]);
    (steps, if game { &[3, 4] } else { &[] })
}

fn matches(instruction: &Instruction, step: &Step) -> bool {
    let (encoding, opcode, destination, sources, control) = step;
    let operand = |(register, dwords): (R, u8)| Operand::new(register, dwords);
    let sources: Vec<Operand> = sources.iter().copied().map(operand).collect();
    (
        instruction.encoding,
        instruction.opcode,
        instruction.control,
    ) == (*encoding, *opcode, *control)
        && instruction.destination == destination.map(operand)
        && instruction.carry.is_none()
        && instruction.sources == sources
}

/// The program without its prologue. A prologue of neither shape is refused, naming the
/// first instruction that differs from the shape it follows for longer.
pub(super) fn remove(instructions: &[Instruction]) -> Result<Vec<Instruction>, Error> {
    let (first, rest) = instructions.split_first().ok_or_else(|| {
        Error::decode(Generation::Gfx10, 0, FIELD_PROLOGUE, "the program is empty")
    })?;
    let hint = (first.encoding, first.opcode) == (Encoding::Sopp, sopp::S_INST_PREFETCH);
    if !hint || !PREFETCH.contains(&first.control) {
        return Err(refuse(
            first,
            FIELD_PROLOGUE,
            "is not how a known one starts",
        ));
    }
    let mut furthest = 0;
    for game in [false, true] {
        let (steps, kept) = shape(game);
        let pairs = rest.iter().zip(&steps);
        let same = pairs
            .take_while(|(found, step)| matches(found, step))
            .count();
        if same == steps.len() {
            let stays = kept.iter().filter_map(|index| rest.get(*index));
            return Ok(stays.chain(&rest[same..]).cloned().collect());
        }
        furthest = furthest.max(same);
    }
    Err(match rest.get(furthest) {
        Some(found) => refuse(found, FIELD_PROLOGUE, "differs from both known shapes"),
        None => refuse(first, FIELD_PROLOGUE, "the program ends inside it"),
    })
}
