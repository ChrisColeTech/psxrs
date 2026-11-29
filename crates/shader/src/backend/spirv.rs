use rspirv::binary::Assemble;
use rspirv::dr::{Builder, Operand};
use rspirv::spirv::{
    AddressingModel, BuiltIn, Capability, Decoration, ExecutionMode, ExecutionModel,
    FunctionControl, MemoryModel, StorageClass, Word,
};

use crate::constants::{ENTRY_POINT, SPIRV_MAJOR, SPIRV_MINOR};
use crate::model::{Error, Operation, Program, ResourcePlan, ValueKind};

fn backend_error(error: impl std::fmt::Debug) -> Error {
    Error::Spirv(format!("builder rejected the normalized IR: {error:?}"))
}

pub(crate) fn emit(program: &Program, resources: &ResourcePlan) -> Result<Vec<u32>, Error> {
    if resources.buffers.len() != 1 {
        return Err(Error::Spirv(format!(
            "slice requires one storage buffer, found {}",
            resources.buffers.len()
        )));
    }
    let resource = &resources.buffers[0];
    let mut builder = Builder::new();
    builder.set_version(SPIRV_MAJOR, SPIRV_MINOR);
    builder.capability(Capability::Shader);
    builder.memory_model(AddressingModel::Logical, MemoryModel::GLSL450);

    let void = builder.type_void();
    let u32_type = builder.type_int(32, 0);
    let u32x3 = builder.type_vector(u32_type, 3);
    let runtime_array = builder.type_runtime_array(u32_type);
    builder.decorate(
        runtime_array,
        Decoration::ArrayStride,
        [Operand::LiteralBit32(4)],
    );
    let buffer_struct = builder.type_struct(vec![runtime_array]);
    builder.decorate(buffer_struct, Decoration::Block, []);
    builder.member_decorate(
        buffer_struct,
        0,
        Decoration::Offset,
        [Operand::LiteralBit32(0)],
    );
    let buffer_pointer = builder.type_pointer(None, StorageClass::StorageBuffer, buffer_struct);
    let element_pointer = builder.type_pointer(None, StorageClass::StorageBuffer, u32_type);
    let input_pointer = builder.type_pointer(None, StorageClass::Input, u32x3);
    let buffer = builder.variable(buffer_pointer, None, StorageClass::StorageBuffer, None);
    builder.decorate(
        buffer,
        Decoration::DescriptorSet,
        [Operand::LiteralBit32(resource.descriptor_set)],
    );
    builder.decorate(
        buffer,
        Decoration::Binding,
        [Operand::LiteralBit32(resource.binding)],
    );
    let global_id = builder.variable(input_pointer, None, StorageClass::Input, None);
    builder.decorate(
        global_id,
        Decoration::BuiltIn,
        [Operand::BuiltIn(BuiltIn::GlobalInvocationId)],
    );
    let function_type = builder.type_function(void, Vec::<Word>::new());
    let function = builder
        .begin_function(void, None, FunctionControl::NONE, function_type)
        .map_err(backend_error)?;
    builder.begin_block(None).map_err(backend_error)?;
    let invocation_vector = builder
        .load(u32x3, None, global_id, None, [])
        .map_err(backend_error)?;
    let invocation = builder
        .composite_extract(u32_type, None, invocation_vector, [0])
        .map_err(backend_error)?;
    let mut values = vec![None; program.values.len()];
    for (index, value) in program.values.iter().enumerate() {
        values[index] = Some(match value.kind {
            ValueKind::InvocationId => invocation,
            ValueKind::Constant(value) => builder.constant_bit32(u32_type, value),
            ValueKind::ShiftLeft { value, shift } => builder
                .shift_left_logical(
                    u32_type,
                    None,
                    values[value.0 as usize]
                        .ok_or_else(|| Error::Spirv("missing SSA shift value".into()))?,
                    values[shift.0 as usize]
                        .ok_or_else(|| Error::Spirv("missing SSA shift amount".into()))?,
                )
                .map_err(backend_error)?,
            ValueKind::UserBuffer { .. } => buffer,
        });
    }
    emit_operations(
        &mut builder,
        program,
        &values,
        u32_type,
        element_pointer,
        buffer,
    )?;
    builder.end_function().map_err(backend_error)?;
    builder.entry_point(
        ExecutionModel::GLCompute,
        function,
        ENTRY_POINT,
        [global_id],
    );
    builder.execution_mode(function, ExecutionMode::LocalSize, [64, 1, 1]);
    Ok(builder.module().assemble())
}

fn emit_operations(
    builder: &mut Builder,
    program: &Program,
    values: &[Option<Word>],
    u32_type: Word,
    element_pointer: Word,
    buffer: Word,
) -> Result<(), Error> {
    let two = builder.constant_bit32(u32_type, 2);
    let zero = builder.constant_bit32(u32_type, 0);
    for operation in &program.block {
        if let Operation::StoreDword {
            byte_offset, value, ..
        } = operation
        {
            let byte_offset = values[byte_offset.0 as usize]
                .ok_or_else(|| Error::Spirv("missing store byte offset".into()))?;
            let index = builder
                .shift_right_logical(u32_type, None, byte_offset, two)
                .map_err(backend_error)?;
            let pointer = builder
                .access_chain(element_pointer, None, buffer, [zero, index])
                .map_err(backend_error)?;
            let stored = values[value.0 as usize]
                .ok_or_else(|| Error::Spirv("missing stored SSA value".into()))?;
            builder
                .store(pointer, stored, None, [])
                .map_err(backend_error)?;
        }
    }
    builder.ret().map_err(backend_error)
}
