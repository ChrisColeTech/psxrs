//! The fetch shader: a short program the title generates for a draw and a vertex program
//! calls first. It loads each vertex buffer's V# from the vertex-buffer table and reads one
//! attribute per V# into registers, then returns with `s_setpc_b64`. Reading its instructions
//! back gives the attribute table the vertex program relies on.

use std::collections::HashMap;

use super::reader::Reader;
use super::{gfx10, next};
use crate::constants::FIELD_FETCH;
use crate::constants::opcodes::{mtbuf, mubuf, smrd, sop1, sopp, vop};
use crate::model::{
    Class, Control, Error, FetchAttribute, FetchShader, Generation, Instruction, Operand,
};

/// The components a typed load opcode reads, in either buffer class.
pub(crate) fn typed_load_components(class: Class, opcode: u16) -> Option<u8> {
    let first = match class {
        Class::Mtbuf => mtbuf::TBUFFER_LOAD_FORMAT_X,
        Class::Mubuf => mubuf::BUFFER_LOAD_FORMAT_X,
        _ => return None,
    };
    u8::try_from(opcode.checked_sub(first)?)
        .ok()
        .filter(|index| *index < 4)
        .map(|index| index + 1)
}

/// Whether a dispatch's bounds rule covers an instruction (`model/dispatch_descriptors.rs`).
/// A buffer access has one unless it is `addr64`: a dword one is checked by its record
/// (`RecordAccess`) or its V#'s bytes, a formatted one is placed at the dwords its elements
/// read (`translate/typed.rs`), and an atomic's own rule is `dispatch_updates.rs`. Everything
/// else that uses memory has its own rule.
pub(crate) fn has_dispatch_rule(instruction: &Instruction) -> bool {
    match (instruction.class, instruction.control) {
        // A dword load, store, formatted load and atomic alike: the check bounds each by its
        // V#'s record (or its bytes), and the translation places a formatted element's reads at
        // whole dwords (`translate/typed.rs`). `addr64` has no such rule.
        (Class::Mubuf | Class::Mtbuf, Control::Buffer(control)) => !control.address64,
        (Class::Mubuf | Class::Mtbuf, _) => false,
        _ => true,
    }
}

fn attribute(
    instruction: &Instruction,
    components: u8,
    loads: &HashMap<u8, (u8, u32)>,
) -> Option<FetchAttribute> {
    let (Operand::Vgpr(register), Operand::Vgpr(index_register), Operand::Sgpr(descriptor)) = (
        instruction.destination,
        instruction.sources[0],
        instruction.sources[1],
    ) else {
        return None;
    };
    let (table_register, table_dword) = *loads.get(&descriptor)?;
    let offset = match instruction.control {
        Control::Buffer(control) => control.offset,
        _ => 0,
    };
    Some(FetchAttribute {
        register,
        components,
        table_register,
        table_dword,
        index_register,
        offset,
    })
}

/// Reads a fetch shader's attribute table from its code, up to its `s_setpc_b64`.
pub(crate) fn parse_fetch_shader(
    generation: Generation,
    code: &[u8],
) -> Result<FetchShader, Error> {
    if generation == Generation::Gfx10 {
        return Err(gfx10::no_fetch_shader());
    }
    let mut reader = Reader::new(code, generation);
    let mut shader = FetchShader::default();
    // The table position each loaded V# came from, by the first SGPR it was loaded into.
    let mut loads = HashMap::new();
    while reader.offset() < code.len() {
        let instruction = next(&mut reader, generation)?;
        let refuse = |reason: &str| {
            let text = format!("{}: {reason}", instruction.mnemonic());
            Error::decode(generation, instruction.offset, FIELD_FETCH, text)
        };
        let (class, opcode) = (instruction.class, instruction.opcode);
        if let Some(components) = typed_load_components(class, opcode) {
            let found = attribute(&instruction, components, &loads)
                .ok_or_else(|| refuse("its V# was not loaded from the vertex-buffer table"))?;
            shader.attributes.push(found);
            continue;
        }
        match (class, opcode, instruction.destination, instruction.sources) {
            (Class::Sop1, sop1::S_SETPC_B64, ..) => {
                shader.code_bytes = reader.offset();
                return Ok(shader);
            }
            (Class::Sopp, sopp::S_WAITCNT | sopp::S_NOP, ..) => {}
            (
                Class::Smrd,
                smrd::S_LOAD_DWORDX4,
                Operand::Sgpr(to),
                [Operand::Sgpr(table), Operand::Constant(dword), ..],
            ) => {
                loads.insert(to, (table, dword));
            }
            // The draw's first vertex or first instance, added to the index register.
            (Class::Vop, vop::V_ADD_I32, Operand::Vgpr(0), [Operand::Sgpr(offset), ..]) => {
                shader.vertex_offset_register = Some(offset);
            }
            (Class::Vop, vop::V_ADD_I32, Operand::Vgpr(_), [Operand::Sgpr(offset), ..]) => {
                shader.instance_offset_register = Some(offset);
            }
            _ => return Err(refuse("not an instruction a fetch shader is made of")),
        }
    }
    Err(Error::decode(
        generation,
        code.len(),
        FIELD_FETCH,
        "the code ends before s_setpc_b64",
    ))
}
