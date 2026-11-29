use super::{emit_slice, reject_trailing, word};
use crate::model::{Error, Generation, Program};

const GENERATION: Generation = Generation::Gfx10;

pub(crate) fn decode(code: &[u8]) -> Result<Program, Error> {
    let vop2 = word(code, 0, GENERATION)?;
    let opcode = (vop2 >> 25) & 0x3f;
    if opcode != 0x1a {
        return Err(Error::decode(
            GENERATION,
            0,
            "VOP2 opcode",
            format!("unsupported opcode 0x{opcode:x}"),
        ));
    }
    if vop2 & 0x01ff_ffff != 0x0002_0082 {
        return Err(Error::decode(
            GENERATION,
            0,
            "v_lshlrev_b32 operands",
            format!("unsupported operand word 0x{vop2:08x}"),
        ));
    }

    let mubuf0 = word(code, 4, GENERATION)?;
    let mubuf1 = word(code, 8, GENERATION)?;
    let memory_opcode = ((mubuf0 >> 18) & 0x7f) | (((mubuf0 >> 25) & 1) << 7);
    if memory_opcode != 0x1c {
        return Err(Error::decode(
            GENERATION,
            4,
            "MUBUF opcode",
            format!("unsupported opcode 0x{memory_opcode:x}"),
        ));
    }
    if mubuf0 != 0xe070_1000 || mubuf1 != 0x8000_0001 {
        return Err(Error::decode(
            GENERATION,
            4,
            "buffer_store_dword operands",
            format!("unsupported words 0x{mubuf0:08x} 0x{mubuf1:08x}"),
        ));
    }

    let sopp = word(code, 12, GENERATION)?;
    if sopp != 0xbf81_0000 {
        return Err(Error::decode(
            GENERATION,
            12,
            "SOPP opcode",
            format!("expected s_endpgm, found 0x{sopp:08x}"),
        ));
    }
    reject_trailing(code, 16, GENERATION)?;
    emit_slice()
}
