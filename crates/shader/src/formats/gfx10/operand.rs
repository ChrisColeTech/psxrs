use super::Site;
use crate::constants::FIELD_OPERAND;
use crate::constants::gfx10::{
    DPP8, DPP8_FETCH_INACTIVE, DPP16, EXEC_HI, EXEC_LO, FIELD_DPP, FLOAT_FIRST, FLOAT_LAST, FLOATS,
    INTEGER_NEGATIVE_LAST, INTEGER_POSITIVE_LAST, INTEGER_ZERO, LITERAL, M0, NULL, SCC, SGPR_LAST,
    SOURCE_LAST, VCC_HI, VCC_LO, VGPR_FIRST,
};
use crate::formats::operand::byte;
use crate::formats::reader::Reader;
use crate::model::Error;
use crate::model::gfx10::{Operand, Register};

/// The register or inline constant `number` names. A literal needs a reader: see `Sources`.
fn register(site: Site, number: u32) -> Result<Register, Error> {
    Ok(match number {
        0..=SGPR_LAST => Register::Sgpr(number as u8),
        VCC_LO => Register::VccLo,
        VCC_HI => Register::VccHi,
        M0 => Register::M0,
        NULL => Register::Null,
        EXEC_LO => Register::ExecLo,
        EXEC_HI => Register::ExecHi,
        INTEGER_ZERO..=INTEGER_POSITIVE_LAST => Register::Integer((number - INTEGER_ZERO) as i8),
        value if (INTEGER_POSITIVE_LAST + 1..=INTEGER_NEGATIVE_LAST).contains(&value) => {
            Register::Integer(-((value - INTEGER_POSITIVE_LAST) as i8))
        }
        FLOAT_FIRST..=FLOAT_LAST => Register::Float(FLOATS[(number - FLOAT_FIRST) as usize]),
        SCC => Register::Scc,
        DPP8 | DPP8_FETCH_INACTIVE | DPP16 => {
            return Err(site.refuse(FIELD_DPP, format!("operand {number} (DPP) is not read")));
        }
        VGPR_FIRST..=SOURCE_LAST => Register::Vgpr((number - VGPR_FIRST) as u8),
        other => {
            return Err(site.refuse(FIELD_OPERAND, format!("operand {other} is not read")));
        }
    })
}

/// How many registers of its file a register has from itself on.
fn available(register: Register) -> u32 {
    match register {
        Register::Sgpr(first) => SGPR_LAST + 1 - u32::from(first),
        Register::Vgpr(first) => 256 - u32::from(first),
        Register::VccLo | Register::ExecLo => 2,
        Register::VccHi | Register::M0 | Register::ExecHi | Register::Scc => 1,
        Register::Null | Register::Integer(_) | Register::Float(_) | Register::Literal(_) => {
            u32::MAX
        }
    }
}

/// A register or inline constant of `dwords`, whose registers must all exist. Scalar
/// registers of two dwords start at an even one, of four or more at a multiple of four.
pub(super) fn fixed(site: Site, number: u32, dwords: u8) -> Result<Operand, Error> {
    let register = register(site, number)?;
    let aligned = match register {
        Register::Sgpr(first) => first % dwords.clamp(1, 4) == 0,
        _ => true,
    };
    if !aligned || available(register) < u32::from(dwords) {
        let text = format!("operand {number} cannot hold {dwords} dwords");
        return Err(site.refuse(FIELD_OPERAND, text));
    }
    Ok(Operand::new(register, dwords))
}

/// A scalar destination: a register, never a constant.
pub(super) fn scalar_destination(site: Site, number: u32, dwords: u8) -> Result<Operand, Error> {
    if number > EXEC_HI {
        let text = format!("operand {number} is not a scalar destination");
        return Err(site.refuse(FIELD_OPERAND, text));
    }
    fixed(site, number, dwords)
}

/// A vector register field of eight bits.
pub(super) fn vgpr(site: Site, word: u32, shift: u32, dwords: u8) -> Result<Operand, Error> {
    fixed(site, VGPR_FIRST + u32::from(byte(word, shift, 8)), dwords)
}

/// The sources of one instruction. The first operand 255 reads the literal dword that follows
/// the whole instruction, and later ones share it.
pub(super) struct Sources<'r, 'a> {
    reader: &'r mut Reader<'a>,
    site: Site,
    literal: Option<u32>,
}

impl<'r, 'a> Sources<'r, 'a> {
    pub fn new(reader: &'r mut Reader<'a>, site: Site) -> Self {
        Self {
            reader,
            site,
            literal: None,
        }
    }

    pub fn literal(&mut self) -> Result<Operand, Error> {
        let value = match self.literal {
            Some(value) => value,
            None => self.reader.literal()?,
        };
        self.literal = Some(value);
        Ok(Operand::new(Register::Literal(value), 1))
    }

    /// A literal as a 64-bit operand is refused: how it is widened was not checked.
    pub fn operand(&mut self, number: u32, dwords: u8) -> Result<Operand, Error> {
        match (number, dwords) {
            (LITERAL, 1) => self.literal(),
            (LITERAL, _) => Err(self
                .site
                .refuse(FIELD_OPERAND, "a literal as a 64-bit operand is not read")),
            _ => fixed(self.site, number, dwords),
        }
    }

    /// As `operand`, for a scalar instruction (no 64-bit float takes one). A literal as a
    /// 64-bit operand is zero-extended, or sign-extended by the signed 64-bit operations
    /// (AnyPS5 `SubwordPacking.cpp:17`, `IsSigned64BitIntegerOpcode`). Below bit 31 both give
    /// the same, and that is what is read: one whose bit 31 is set is refused.
    pub fn scalar_operand(&mut self, number: u32, dwords: u8) -> Result<Operand, Error> {
        if (number, dwords) != (LITERAL, 2) {
            return self.operand(number, dwords);
        }
        let Register::Literal(value) = self.literal()?.register else {
            return Err(self.site.refuse(FIELD_OPERAND, "a literal that isn't one"));
        };
        if value >> 31 != 0 {
            let text = format!("a 64-bit literal {value:#x} with bit 31 set is not read");
            return Err(self.site.refuse(FIELD_OPERAND, text));
        }
        Ok(Operand::new(Register::Literal(value), 2))
    }
}
