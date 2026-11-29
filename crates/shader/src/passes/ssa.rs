use crate::model::{Error, Operation, Program, ValueId, ValueKind, ValueType};

fn require_type(program: &Program, id: ValueId, expected: ValueType) -> Result<(), Error> {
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

pub(crate) fn validate(program: &Program) -> Result<(), Error> {
    for (index, value) in program.values.iter().enumerate() {
        match value.kind {
            ValueKind::InvocationId | ValueKind::Constant(_) => {
                if value.ty != ValueType::U32 {
                    return Err(Error::InvalidIr(format!("value {index} is not u32")));
                }
            }
            ValueKind::ShiftLeft { value, shift } => {
                if value.0 as usize >= index || shift.0 as usize >= index {
                    return Err(Error::InvalidIr(format!(
                        "value {index} is not in topological SSA order"
                    )));
                }
                require_type(program, value, ValueType::U32)?;
                require_type(program, shift, ValueType::U32)?;
                if program.values[index].ty != ValueType::U32 {
                    return Err(Error::InvalidIr(format!("shift value {index} is not u32")));
                }
            }
            ValueKind::UserBuffer { .. } if value.ty == ValueType::Buffer => {}
            ValueKind::UserBuffer { .. } => {
                return Err(Error::InvalidIr(format!(
                    "resource value {index} is not a buffer"
                )));
            }
        }
    }
    for operation in &program.block {
        if let Operation::StoreDword {
            resource,
            byte_offset,
            value,
        } = operation
        {
            require_type(program, *resource, ValueType::Buffer)?;
            require_type(program, *byte_offset, ValueType::U32)?;
            require_type(program, *value, ValueType::U32)?;
        }
    }
    Ok(())
}
