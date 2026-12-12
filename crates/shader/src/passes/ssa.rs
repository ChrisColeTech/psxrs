use crate::model::{Error, Operation, Program, Value, ValueId, ValueKind, ValueType};

fn require(program: &Program, id: ValueId, expected: ValueType) -> Result<(), Error> {
    let actual = program.value(id)?.ty;
    let text = || format!("value {} has type {actual:?}, expected {expected:?}", id.0);
    (actual == expected)
        .then_some(())
        .ok_or_else(|| Error::InvalidIr(text()))
}

/// The type a value produces and the types it needs from its operands, in operand order.
fn signature(value: &Value) -> (ValueType, Vec<ValueType>) {
    const WORD: ValueType = ValueType::U32;
    const BIT: ValueType = ValueType::Bool;
    match &value.kind {
        ValueKind::Constant(_)
        | ValueKind::Input(_)
        | ValueKind::UserData(_)
        | ValueKind::TableWord(_)
        | ValueKind::FetchedWord { .. }
        | ValueKind::VertexInput { .. }
        | ValueKind::InterpolationSetup { .. }
        | ValueKind::UpdateResult
        | ValueKind::Attribute { .. } => (WORD, vec![]),
        ValueKind::SharedWord { .. } => (WORD, vec![WORD]),
        ValueKind::Flag(_) => (BIT, vec![]),
        ValueKind::Carried => (if value.ty == BIT { BIT } else { WORD }, vec![]),
        ValueKind::Unary { .. }
        | ValueKind::PointerWord { .. }
        | ValueKind::QuadLane { .. }
        | ValueKind::QuadDifference { .. } => (WORD, vec![WORD]),
        ValueKind::Binary { .. } | ValueKind::Shuffle { .. } => (WORD, vec![WORD, WORD]),
        ValueKind::Compare { .. } => (BIT, vec![WORD, WORD]),
        ValueKind::Logic { .. } => (BIT, vec![BIT, BIT]),
        ValueKind::LogicNot { .. } => (BIT, vec![BIT]),
        ValueKind::WaveQuads { .. } => (WORD, vec![BIT]),
        // A select yields what its arms are: words or lane bits.
        ValueKind::Select { .. } => {
            let arm = if value.ty == BIT { BIT } else { WORD };
            (arm, vec![BIT, arm, arm])
        }
        // After the resources every operand is a word: coordinates, level, reference.
        ValueKind::Sample { .. } => {
            let mut operands = vec![ValueType::Image, ValueType::Sampler];
            operands.resize(value.kind.operands().len(), WORD);
            (ValueType::Vector4, operands)
        }
        ValueKind::Texel { .. } => {
            let mut operands = vec![ValueType::Image];
            operands.resize(value.kind.operands().len(), WORD);
            (ValueType::Vector4, operands)
        }
        ValueKind::ImageInfo { .. } => (WORD, vec![ValueType::Image, WORD]),
        ValueKind::Extract { .. } => (WORD, vec![ValueType::Vector4]),
        ValueKind::Ternary { .. } => (WORD, vec![WORD, WORD, WORD]),
        ValueKind::Double(..) => (WORD, vec![WORD; 6]),
        ValueKind::BufferWord { .. } => (WORD, vec![ValueType::Buffer, WORD]),
        ValueKind::GuestWord { .. } => (WORD, vec![WORD, WORD]),
        ValueKind::GuestBufferWord { .. } => (WORD, vec![WORD, WORD, BIT, BIT]),
        ValueKind::FirstOn { .. } => (WORD, vec![ValueType::Bool]),
        ValueKind::FirstLaneWave(..) => (WORD, vec![WORD, BIT]),
        ValueKind::WaveMask(..) => (WORD, vec![BIT]),
        ValueKind::Subgroup(op, _) if op.is_vote() => (BIT, vec![BIT]),
        ValueKind::Subgroup(..) => (WORD, vec![WORD]),
        ValueKind::Buffer { .. }
        | ValueKind::FetchedBuffer { .. }
        | ValueKind::BuiltBuffer { .. } => (ValueType::Buffer, vec![]),
        ValueKind::Image { .. } | ValueKind::BuiltImage { .. } => (ValueType::Image, vec![]),
        ValueKind::TableImage { .. } => (ValueType::Image, vec![WORD]),
        ValueKind::TableSampler(..) => (ValueType::Sampler, vec![WORD]),
        ValueKind::Sampler { .. } | ValueKind::BuiltSampler { .. } => (ValueType::Sampler, vec![]),
    }
}

fn operation(program: &Program, operation: &Operation) -> Result<(), Error> {
    let guarded = |guard: &Option<ValueId>| match guard {
        Some(guard) => require(program, *guard, ValueType::Bool),
        None => Ok(()),
    };
    // What an update found is defined by that update.
    let found = |result: Option<ValueId>| match result {
        Some(result) if program.value(result)?.kind != ValueKind::UpdateResult => {
            let text = format!("value {} is not an update's result", result.0);
            Err(Error::InvalidIr(text))
        }
        _ => Ok(()),
    };
    match operation {
        Operation::StoreDword {
            resource,
            byte_offset,
            value,
            guard,
            update,
        } => {
            require(program, *resource, ValueType::Buffer)?;
            require(program, *byte_offset, ValueType::U32)?;
            require(program, *value, ValueType::U32)?;
            if let Some(update) = update {
                for word in [Some(update.inside), update.op.compare()].iter().flatten() {
                    require(program, *word, ValueType::U32)?;
                }
                found(update.result)?;
            }
            guarded(guard)
        }
        Operation::StoreTexel {
            image,
            coordinates,
            level,
            values,
            guard,
        } => {
            require(program, *image, ValueType::Image)?;
            for coordinate in coordinates.iter().chain(level) {
                require(program, *coordinate, ValueType::U32)?;
            }
            for value in values {
                require(program, *value, ValueType::U32)?;
            }
            guarded(guard)
        }
        Operation::AtomicTexel {
            image,
            coordinates,
            op,
            value,
            guard,
            result,
        } => {
            require(program, *image, ValueType::Image)?;
            let compare = op.compare();
            for word in coordinates.iter().chain([value]).chain(compare.as_ref()) {
                require(program, *word, ValueType::U32)?;
            }
            found(*result)?;
            guarded(guard)
        }
        Operation::Export { values, guard, .. } => {
            for value in values.iter().flatten() {
                require(program, *value, ValueType::U32)?;
            }
            guarded(guard)
        }
        Operation::Discard { unless } => require(program, *unless, ValueType::Bool),
        Operation::Shared {
            dword,
            value,
            compare,
            guard,
            result,
            ..
        } => {
            require(program, *dword, ValueType::U32)?;
            require(program, *value, ValueType::U32)?;
            compare.map_or(Ok(()), |it| require(program, it, ValueType::U32))?;
            found(*result)?;
            guarded(guard)
        }
        Operation::Barrier { after, .. } if *after as usize > program.values.len() => Err(
            Error::InvalidIr(format!("a barrier after value {after}, past the arena")),
        ),
        Operation::Barrier { .. } | Operation::End => Ok(()),
    }
}

/// Every value is defined before it is used and every operand has the type its user needs.
pub(crate) fn validate(program: &Program) -> Result<(), Error> {
    for (index, value) in program.values.iter().enumerate() {
        let (result, operand_types) = signature(value);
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
            require(program, operand, expected)?;
        }
        if let ValueKind::Extract { component, .. } = value.kind
            && component > 3
        {
            return Err(Error::InvalidIr(format!(
                "value {index} extracts component {component} of a four-component vector"
            )));
        }
    }
    program
        .block
        .iter()
        .try_for_each(|effect| operation(program, effect))
}
