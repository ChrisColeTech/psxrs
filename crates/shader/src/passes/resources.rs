use crate::constants::{
    BUFFER_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS,
    SAMPLER_DESCRIPTOR_DWORDS, STORAGE_DESCRIPTOR_SET,
};
use crate::model::{
    BufferResource, BuiltImageResource, BuiltResource, DrawWord, Error, FetchedResource,
    FetchedWord, ImageResource, Program, ResourcePlan, SamplerResource, ShaderRegisters,
    TableImageResource, TableSamplerResource, ValueId, ValueKind, VertexInput, WordPath,
};

pub(crate) struct Discovery {
    pub constants: Vec<(ValueId, u32)>,
    pub resources: ResourcePlan,
}

/// `count` descriptor words at `location` when the caller supplied them, zero-extended to `N`.
fn descriptor<const N: usize>(
    registers: &ShaderRegisters,
    location: &WordPath,
    count: usize,
) -> Option<[u32; N]> {
    let words = registers.words(location, count)?;
    let mut descriptor = [0; N];
    for (slot, word) in descriptor.iter_mut().zip(words) {
        *slot = *word;
    }
    Some(descriptor)
}

fn number<'a>(bindings: impl Iterator<Item = (usize, &'a mut u32)>) -> Result<(), Error> {
    for (next, binding) in bindings {
        *binding = u32::try_from(next)
            .map_err(|_| Error::InvalidIr("resource bindings exceed u32".into()))?;
    }
    Ok(())
}

/// Finds the live constants, resources and draw words, and gives every resource its binding.
pub(crate) fn discover(
    program: &Program,
    registers: &ShaderRegisters,
    live: &[bool],
) -> Result<Discovery, Error> {
    let mut constants = Vec::new();
    let mut plan = ResourcePlan::default();
    let mut words = Vec::new();
    let mut sources = Vec::new();
    // The images the program stores texels to: a draw binds each as a storage image.
    let stored: std::collections::HashSet<ValueId> = program
        .block
        .iter()
        .filter_map(|operation| match operation {
            crate::model::Operation::StoreTexel { image, .. } => Some(*image),
            _ => None,
        })
        .collect();
    // The buffers it stores dwords to: a draw binds their guest memory itself.
    let written: std::collections::HashSet<ValueId> = program
        .block
        .iter()
        .filter_map(|operation| match operation {
            crate::model::Operation::StoreDword { resource, .. } => Some(*resource),
            _ => None,
        })
        .collect();
    let (descriptor_set, binding) = (STORAGE_DESCRIPTOR_SET, 0);
    for (index, value) in program.values.iter().enumerate() {
        if !live.get(index).copied().unwrap_or(false) {
            continue;
        }
        let id = ValueId(index as u32);
        match &value.kind {
            ValueKind::Constant(constant) => constants.push((id, *constant)),
            ValueKind::UserData(register) => words.push(WordPath::user_data(*register)),
            ValueKind::TableWord(location) => words.push(location.clone()),
            ValueKind::VertexInput { attribute, .. } => sources.push(*attribute),
            ValueKind::FetchedBuffer { load } => plan.fetched.push(FetchedResource {
                value: id,
                load: *load,
                descriptor_set,
                binding,
                first_word: 0,
            }),
            ValueKind::BuiltBuffer { descriptor } | ValueKind::BuiltSampler { descriptor } => {
                plan.built.push(BuiltResource {
                    value: id,
                    sampler: matches!(value.kind, ValueKind::BuiltSampler { .. }),
                    descriptor: *descriptor,
                    descriptor_set,
                    binding,
                })
            }
            ValueKind::BuiltImage { descriptor, shape } => {
                plan.built_images.push(BuiltImageResource {
                    value: id,
                    descriptor: *descriptor,
                    shape: *shape,
                    descriptor_set,
                    binding,
                })
            }
            ValueKind::TableImage { table, shape, .. } => {
                plan.table_images.push(TableImageResource {
                    value: id,
                    table: *table,
                    shape: *shape,
                    descriptor_set,
                    binding,
                })
            }
            ValueKind::Buffer {
                descriptor: location,
            } => plan.buffers.push(BufferResource {
                value: id,
                stored: written.contains(&id),
                descriptor: descriptor(registers, location, BUFFER_DESCRIPTOR_DWORDS),
                location: location.clone(),
                descriptor_set,
                binding,
            }),
            ValueKind::Image {
                descriptor: location,
                short_descriptor,
                shape,
            } => {
                let counts = [IMAGE_DESCRIPTOR_DWORDS, IMAGE_DESCRIPTOR_SHORT_DWORDS];
                let count = counts[usize::from(*short_descriptor)];
                plan.images.push(ImageResource {
                    value: id,
                    short_descriptor: *short_descriptor,
                    shape: *shape,
                    stored: stored.contains(&id),
                    descriptor: descriptor(registers, location, count),
                    location: location.clone(),
                    descriptor_set,
                    binding,
                });
            }
            ValueKind::Sampler {
                descriptor: location,
            } => plan.samplers.push(SamplerResource {
                value: id,
                descriptor: descriptor(registers, location, SAMPLER_DESCRIPTOR_DWORDS),
                location: location.clone(),
                descriptor_set,
                binding,
            }),
            ValueKind::TableSampler(table, _) => plan.table_samplers.push(TableSamplerResource {
                value: id,
                table: *table,
                descriptor_set,
                binding,
            }),
            _ => {}
        }
    }
    plan.buffers.sort_by(|a, b| a.location.cmp(&b.location));
    plan.images.sort_by(|a, b| a.location.cmp(&b.location));
    plan.samplers.sort_by(|a, b| a.location.cmp(&b.location));
    let bindings = plan
        .buffers
        .iter_mut()
        .map(|r| &mut r.binding)
        .chain(plan.images.iter_mut().map(|r| &mut r.binding))
        .chain(plan.samplers.iter_mut().map(|r| &mut r.binding))
        .chain(plan.fetched.iter_mut().map(|r| &mut r.binding))
        .chain(plan.built.iter_mut().map(|r| &mut r.binding))
        .chain(plan.built_images.iter_mut().map(|r| &mut r.binding))
        .chain(plan.table_images.iter_mut().map(|r| &mut r.binding))
        .chain(plan.table_samplers.iter_mut().map(|r| &mut r.binding));
    number(bindings.enumerate())?;
    let tables = plan.table_images.len() + plan.table_samplers.len();
    words.sort();
    words.dedup();
    let first_words = (words.len()..).step_by(FetchedWord::COUNT);
    number(first_words.zip(plan.fetched.iter_mut().map(|r| &mut r.first_word)))?;
    if registers.dispatch.is_some_and(|d| d.ends_inside_group) {
        let first = words.len() + plan.fetched.len() * FetchedWord::COUNT;
        let mut limits = 0;
        number(std::iter::once((first, &mut limits)))?;
        plan.thread_limits = Some(limits);
    }
    let next = plan.buffers.len() + plan.images.len() + plan.samplers.len();
    let next = next + plan.fetched.len() + plan.built.len() + plan.built_images.len() + tables;
    if !words.is_empty() || !plan.fetched.is_empty() || plan.thread_limits.is_some() {
        let mut binding = 0;
        number(std::iter::once((next, &mut binding)))?;
        plan.words_binding = Some(binding);
    }
    if program.values.iter().any(|value| value.kind.reads_guest()) {
        let next = next + usize::from(plan.words_binding.is_some());
        let mut binding = 0;
        number(std::iter::once((next, &mut binding)))?;
        plan.guest_map = Some(binding);
    }
    for (index, location) in words.into_iter().enumerate() {
        let mut number_of = 0;
        number(std::iter::once((index, &mut number_of)))?;
        plan.words.push(DrawWord {
            location,
            index: number_of,
        });
    }
    // An attribute's location is its position in the fetch shader's table, so the table alone
    // tells the draw what to bind where.
    sources.sort_unstable();
    sources.dedup();
    plan.vertex_inputs = sources
        .into_iter()
        .map(|fetch_index| VertexInput {
            location: fetch_index,
            fetch_index,
        })
        .collect();
    plan.untyped = program.untyped.clone();
    Ok(Discovery {
        constants,
        resources: plan,
    })
}
