use crate::constants::{BUFFER_DESCRIPTOR_DWORDS, STORAGE_DESCRIPTOR_SET};
use crate::model::{
    BufferResource, Error, Program, ResourcePlan, ShaderRegisters, ValueId, ValueKind,
};

pub(crate) struct Discovery {
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
}

pub(crate) fn discover(program: &Program, registers: &ShaderRegisters) -> Result<Discovery, Error> {
    let mut constants = Vec::new();
    let mut resources = ResourcePlan::default();
    for (index, value) in program.values.iter().enumerate() {
        let id = ValueId(index as u32);
        match value.kind {
            ValueKind::Constant(constant) => constants.push((id, constant)),
            ValueKind::UserBuffer { sgpr_base } => {
                let base = sgpr_base as usize;
                let words = registers
                    .user_sgprs
                    .get(base..base + BUFFER_DESCRIPTOR_DWORDS)
                    .ok_or(Error::MissingUserSgpr {
                        base: sgpr_base,
                        available: registers.user_sgprs.len().saturating_sub(base),
                    })?;
                let descriptor = <[u32; BUFFER_DESCRIPTOR_DWORDS]>::try_from(words)
                    .map_err(|_| Error::InvalidIr("buffer descriptor width changed".into()))?;
                resources.buffers.push(BufferResource {
                    value: id,
                    user_sgpr_base: sgpr_base,
                    descriptor,
                    descriptor_set: STORAGE_DESCRIPTOR_SET,
                    binding: 0,
                });
            }
            _ => {}
        }
    }
    resources
        .buffers
        .sort_by_key(|resource| resource.user_sgpr_base);
    for (binding, resource) in resources.buffers.iter_mut().enumerate() {
        resource.binding = u32::try_from(binding)
            .map_err(|_| Error::InvalidIr("resource bindings exceed u32".into()))?;
    }
    Ok(Discovery {
        constants,
        resources,
    })
}
