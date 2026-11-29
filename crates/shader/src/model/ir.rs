use super::Error;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct ValueId(pub u32);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ValueType {
    U32,
    Buffer,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ValueKind {
    InvocationId,
    Constant(u32),
    ShiftLeft { value: ValueId, shift: ValueId },
    UserBuffer { sgpr_base: u8 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Value {
    pub ty: ValueType,
    pub kind: ValueKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    StoreDword {
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
    },
    End,
}

#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Program {
    pub values: Vec<Value>,
    pub block: Vec<Operation>,
}

impl Program {
    pub(crate) fn add_value(&mut self, ty: ValueType, kind: ValueKind) -> Result<ValueId, Error> {
        let index = u32::try_from(self.values.len())
            .map_err(|_| Error::InvalidIr("value arena exceeds u32 indices".into()))?;
        self.values.push(Value { ty, kind });
        Ok(ValueId(index))
    }

    pub fn value(&self, id: ValueId) -> Result<&Value, Error> {
        self.values
            .get(id.0 as usize)
            .ok_or_else(|| Error::InvalidIr(format!("value {} is outside the arena", id.0)))
    }
}
