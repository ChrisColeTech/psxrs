use crate::model::{Error, Operation, Program, ValueId, ValueKind, ValueType};

fn require(program: &Program, id: ValueId, expected: ValueType) -> Result<(), Error> {
    let actual = program.value(id)?.ty;
    if actual == expected {
        Ok(())
    } else {
        Err(Error::InvalidIr(format!(
            "value {} has type {actual:?}, expected {expected:?}",
            id.0
        )))
    }
}

/// The type a value kind produces and the types it needs from its operands, in operand order.
fn signature(kind: &ValueKind) -> (ValueType, &'static [ValueType]) {
    const WORD: ValueType = ValueType::U32;
    match kind {
        ValueKind::Constant(_)
        | ValueKind::Input(_)
        | ValueKind::UserData(_)
        | ValueKind::InterpolationSetup { .. }
        | ValueKind::Attribute { .. } => (WORD, &[]),
        ValueKind::Unary { .. } => (WORD, &[WORD]),
        ValueKind::Binary { .. } => (WORD, &[WORD, WORD]),
        ValueKind::Sample { .. } => (
            ValueType::Vector4,
            &[ValueType::Image, ValueType::Sampler, WORD, WORD],
        ),
        ValueKind::Extract { .. } => (WORD, &[ValueType::Vector4]),
        ValueKind::UserBuffer { .. } => (ValueType::Buffer, &[]),
        ValueKind::UserImage { .. } => (ValueType::Image, &[]),
        ValueKind::UserSampler { .. } => (ValueType::Sampler, &[]),
    }
}

/// Every value is defined before it is used and every operand has the type its user needs.
pub(crate) fn validate(program: &Program) -> Result<(), Error> {
    for (index, value) in program.values.iter().enumerate() {
        let (result, operand_types) = signature(&value.kind);
        if value.ty != result {
            return Err(Error::InvalidIr(format!(
                "value {index} has type {:?}, its kind produces {result:?}",
                value.ty
            )));
        }
        for (operand, expected) in value.kind.operands().into_iter().zip(operand_types) {
            if operand.0 as usize >= index {
                return Err(Error::InvalidIr(format!(
                    "value {index} is not in topological SSA order"
                )));
            }
            require(program, operand, *expected)?;
        }
        if let ValueKind::Extract { component, .. } = value.kind
            && component > 3
        {
            return Err(Error::InvalidIr(format!(
                "value {index} extracts component {component} of a four-component vector"
            )));
        }
    }
    for operation in &program.block {
        match operation {
            Operation::StoreDword {
                resource,
                byte_offset,
                value,
            } => {
                require(program, *resource, ValueType::Buffer)?;
                require(program, *byte_offset, ValueType::U32)?;
                require(program, *value, ValueType::U32)?;
            }
            Operation::Export { values, .. } => {
                for value in values.iter().flatten() {
                    require(program, *value, ValueType::U32)?;
                }
            }
            Operation::End => {}
        }
    }
    Ok(())
}
