use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS,
    SAMPLER_DESCRIPTOR_DWORDS, STORAGE_DESCRIPTOR_SET,
};
use crate::model::{
    BufferResource, Error, ImageResource, Program, ResourcePlan, SamplerResource, ShaderRegisters,
    ValueId, ValueKind,
};

pub(crate) struct Discovery {
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
}

/// `count` descriptor words from user data at `base`, zero-extended to `N`.
fn descriptor<const N: usize>(
    registers: &ShaderRegisters,
    base: u8,
    count: usize,
) -> Result<[u32; N], Error> {
    let start = usize::from(base);
    let words = registers
        .user_sgprs
        .get(start..start + count)
        .ok_or(Error::MissingUserSgpr {
            base,
            available: registers.user_sgprs.len().saturating_sub(start),
        })?;
    let mut descriptor = [0; N];
    for (slot, word) in descriptor.iter_mut().zip(words) {
        *slot = *word;
    }
    Ok(descriptor)
}

/// Finds the live constants and resources and gives every resource its binding.
pub(crate) fn discover(
    program: &Program,
    registers: &ShaderRegisters,
    live: &[bool],
) -> Result<Discovery, Error> {
    let mut constants = Vec::new();
    let mut plan = ResourcePlan::default();
    let (descriptor_set, binding) = (STORAGE_DESCRIPTOR_SET, 0);
    for (index, value) in program.values.iter().enumerate() {
        if !live.get(index).copied().unwrap_or(false) {
            continue;
        }
        let id = ValueId(index as u32);
        match value.kind {
            ValueKind::Constant(constant) => constants.push((id, constant)),
            ValueKind::UserBuffer { sgpr_base } => plan.buffers.push(BufferResource {
                value: id,
                user_sgpr_base: sgpr_base,
                descriptor: descriptor(registers, sgpr_base, BUFFER_DESCRIPTOR_DWORDS)?,
                descriptor_set,
                binding,
            }),
            ValueKind::UserImage {
                sgpr_base,
                short_descriptor,
            } => {
                let count = if short_descriptor {
                    IMAGE_DESCRIPTOR_SHORT_DWORDS
                } else {
                    IMAGE_DESCRIPTOR_DWORDS
                };
                plan.images.push(ImageResource {
                    value: id,
                    user_sgpr_base: sgpr_base,
                    descriptor: descriptor(registers, sgpr_base, count)?,
                    descriptor_set,
                    binding,
                });
            }
            ValueKind::UserSampler { sgpr_base } => plan.samplers.push(SamplerResource {
                value: id,
                user_sgpr_base: sgpr_base,
                descriptor: descriptor(registers, sgpr_base, SAMPLER_DESCRIPTOR_DWORDS)?,
                descriptor_set,
                binding,
            }),
            _ => {}
        }
    }
    plan.buffers.sort_by_key(|resource| resource.user_sgpr_base);
    plan.images.sort_by_key(|resource| resource.user_sgpr_base);
    plan.samplers
        .sort_by_key(|resource| resource.user_sgpr_base);
    let bindings = plan
        .buffers
        .iter_mut()
        .map(|resource| &mut resource.binding)
        .chain(plan.images.iter_mut().map(|resource| &mut resource.binding))
        .chain(plan.samplers.iter_mut().map(|r| &mut r.binding));
    for (next, binding) in bindings.enumerate() {
        *binding = u32::try_from(next)
            .map_err(|_| Error::InvalidIr("resource bindings exceed u32".into()))?;
    }
    Ok(Discovery {
        constants,
        resources: plan,
    })
}
