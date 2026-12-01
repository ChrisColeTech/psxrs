//! Where a buffer access is, and whether it is in range. Each access has its own binding. The
//! draw or dispatch works out its V#; the module is compiled for its shape, and reads the rest
//! of it at run time.
//!
//! An access that is out of range must not depend on how a device treats one outside a
//! binding. A load then reads dword 0 and drops it, and a store isn't made.

use super::COMPARE_EQUAL;
use crate::constants::gfx10::FIELD_BUFFER_SHAPE;
use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, COMPARE_LESS, COMPARE_NOT_EQUAL, DWORD_BYTES, FIELD_RESOURCE,
};
use crate::model::{
    BinaryOp as Op, BufferAccess, BufferElement, BufferShape, Control, Domain, Error, FetchedWord,
    FormattedLoad, Instruction, Operand, RangeCheck, ValueId, ValueKind, ValueType,
};
use crate::translate::Translator;

pub(super) const AT_MOST: u8 = COMPARE_LESS | COMPARE_EQUAL;

/// An element's address operands, as values.
#[derive(Clone, Copy)]
pub(super) struct Address {
    pub load: u32,
    pub index: ValueId,
    pub scalar: ValueId,
    /// What a vector register adds to the offset.
    pub vector: Option<ValueId>,
    pub offset: u32,
    pub bytes: u32,
}

/// A buffer access whose operands have been read.
pub(super) struct Opened {
    pub address: Address,
    pub buffer: ValueId,
    pub shape: BufferShape,
    /// The first data register.
    pub data: u8,
}

impl Translator<'_> {
    pub(super) fn fetched(&mut self, load: u32, word: FetchedWord) -> Result<ValueId, Error> {
        self.resource(ValueType::U32, ValueKind::FetchedWord { load, word })
    }

    /// Reads an access's operands and records it. Its record's sources are the address
    /// register, the V# and the scalar offset.
    pub(super) fn open_buffer(
        &mut self,
        instruction: &Instruction,
        element: BufferElement,
        stores: bool,
    ) -> Result<Opened, Error> {
        let (
            Control::Buffer(control),
            Operand::Vgpr(data),
            [first, Operand::Sgpr(resource), scalar, _],
        ) = (
            instruction.control,
            instruction.destination,
            instruction.sources,
        )
        else {
            return Err(self.untranslated(instruction));
        };
        // A loop's body is translated more than once, which would number its accesses again.
        if !self.frames.is_empty() {
            let reason = "a buffer access inside a loop has no rule";
            return Err(self.error(instruction, FIELD_RESOURCE, reason));
        }
        let load = u32::try_from(self.program.formatted.len())
            .map_err(|_| Error::InvalidIr("formatted loads exceed u32".into()))?;
        let shape = self.binary.registers.buffer_shapes.get(load as usize);
        let Some(shape) = shape.copied() else {
            let reason = format!("the V# shape of formatted load {load} was not supplied");
            return Err(self.error(instruction, FIELD_BUFFER_SHAPE, reason));
        };
        let mut descriptor = [ValueId(0); BUFFER_DESCRIPTOR_DWORDS];
        for (register, slot) in (resource..).zip(&mut descriptor) {
            *slot = self.read(instruction, Operand::Sgpr(register))?;
        }
        let bytes = match element {
            BufferElement::Formatted => shape.format()?.bytes(),
            BufferElement::Dwords(_) => DWORD_BYTES as u32,
        };
        // With both, the index is in the first register and the offset in the next one.
        let index = match control.index_enable {
            true => self.read(instruction, first)?,
            false => self.constant(0)?,
        };
        let vector = match (control.offset_enable, first) {
            (false, _) => None,
            (true, Operand::Vgpr(first)) => {
                let register = first.wrapping_add(u8::from(control.index_enable));
                Some(self.read(instruction, Operand::Vgpr(register))?)
            }
            _ => return Err(self.untranslated(instruction)),
        };
        let address = Address {
            load,
            index,
            scalar: self.read(instruction, scalar)?,
            vector,
            offset: u32::from(control.offset),
            bytes,
        };
        self.program.formatted.push(FormattedLoad {
            access: BufferAccess {
                element,
                stores,
                indexed: control.index_enable,
                any_offset: control.offset_enable,
            },
            descriptor,
            index: address.index,
            scalar_offset: address.scalar,
            offset: control.offset,
        });
        let kind = ValueKind::FetchedBuffer { load };
        Ok(Opened {
            address,
            buffer: self.program.add_value(ValueType::Buffer, kind)?,
            shape,
            data,
        })
    }

    /// Whether the element's bytes end by `size`, counted from its offset. Nothing here
    /// wraps, whatever a vector register adds.
    fn ends_by(&mut self, address: &Address, size: ValueId) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let end = self.constant(address.offset + address.bytes)?;
        let Some(vector) = address.vector else {
            return self.compare_values(unsigned, AT_MOST, end, size);
        };
        let offset = self.with(Op::Add, vector, address.offset)?;
        let bytes = self.constant(address.bytes)?;
        let has_room = self.compare_values(unsigned, AT_MOST, bytes, size)?;
        let last = self.binary(Op::Subtract, size, bytes)?;
        let starts = self.compare_values(unsigned, AT_MOST, offset, last)?;
        self.and(has_room, starts)
    }

    /// Whether the whole element is in range (`RangeCheck`).
    pub(super) fn in_range(
        &mut self,
        address: &Address,
        range: RangeCheck,
    ) -> Result<ValueId, Error> {
        let unsigned = Domain::Unsigned;
        let zero = self.constant(0)?;
        self.constant(address.offset + address.bytes)?;
        let records = self.fetched(address.load, FetchedWord::Records)?;
        match range {
            RangeCheck::Structured => {
                let stride = self.fetched(address.load, FetchedWord::Stride)?;
                let record = self.compare_values(unsigned, COMPARE_LESS, address.index, records)?;
                let inside = self.ends_by(address, stride)?;
                self.and(record, inside)
            }
            RangeCheck::Index => {
                self.compare_values(unsigned, COMPARE_LESS, address.index, records)
            }
            RangeCheck::NotEmpty => self.compare_values(unsigned, COMPARE_NOT_EQUAL, records, zero),
            RangeCheck::Raw => {
                let starts = self.compare_values(unsigned, AT_MOST, address.scalar, records)?;
                let room = self.binary(Op::Subtract, records, address.scalar)?;
                let fits = self.ends_by(address, room)?;
                self.and(starts, fits)
            }
        }
    }

    /// How many bytes from the V#'s address the element starts.
    pub(super) fn buffer_offset(&mut self, address: &Address) -> Result<ValueId, Error> {
        let stride = self.fetched(address.load, FetchedWord::Stride)?;
        let record = self.binary(Op::Multiply, address.index, stride)?;
        let mut inside = self.with(Op::Add, address.scalar, address.offset)?;
        if let Some(vector) = address.vector {
            inside = self.binary(Op::Add, inside, vector)?;
        }
        self.binary(Op::Add, record, inside)
    }
}
