use super::{Error, ValueId, ValueKind, ValueType};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Value {
    pub ty: ValueType,
    pub kind: ValueKind,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum ExportTarget {
    RenderTarget(u8),
    /// The pixel's depth, in channel x.
    Depth,
    Position(u8),
    Parameter(u8),
}

/// An effect. A `guard` is the lane's predicate at that point of the program: the effect
/// happens only when it is true. `None` means always.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Operation {
    StoreDword {
        resource: ValueId,
        byte_offset: ValueId,
        value: ValueId,
        guard: Option<ValueId>,
    },
    /// Channels the instruction's enable mask leaves out are `None`.
    Export {
        target: ExportTarget,
        values: [Option<ValueId>; 4],
        guard: Option<ValueId>,
    },
    /// A pixel whose lane is off at an export that carries the valid mask is not written.
    Discard {
        unless: ValueId,
    },
    End,
}

impl Operation {
    pub fn operands(&self) -> Vec<ValueId> {
        match self {
            Self::StoreDword {
                resource,
                byte_offset,
                value,
                guard,
            } => [Some(*resource), Some(*byte_offset), Some(*value), *guard]
                .into_iter()
                .flatten()
                .collect(),
            Self::Export { values, guard, .. } => {
                values.iter().chain([guard]).flatten().copied().collect()
            }
            Self::Discard { unless } => vec![*unless],
            Self::End => Vec::new(),
        }
    }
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
