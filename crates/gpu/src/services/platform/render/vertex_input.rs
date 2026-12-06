//! A pipeline's vertex input: one binding for each stream, with its one attribute. A mesh
//! pipeline has none (`pipeline.rs`).

use ash::vk;

use super::key_parts::Stream;

/// The bindings and attributes of `streams`, binding `n` for stream `n`.
pub(super) fn descriptions(
    streams: &[Stream],
) -> (
    Vec<vk::VertexInputBindingDescription>,
    Vec<vk::VertexInputAttributeDescription>,
) {
    let (mut bindings, mut attributes) = (Vec::new(), Vec::new());
    for (binding, stream) in (0..).zip(streams) {
        let Stream {
            location,
            format,
            stride,
            offset,
            per_instance,
        } = *stream;
        let rate = match per_instance {
            true => vk::VertexInputRate::INSTANCE,
            false => vk::VertexInputRate::VERTEX,
        };
        let buffer = vk::VertexInputBindingDescription::default().binding(binding);
        bindings.push(buffer.stride(stride).input_rate(rate));
        let attribute = vk::VertexInputAttributeDescription::default().binding(binding);
        attributes.push(attribute.location(location).format(format).offset(offset));
    }
    (bindings, attributes)
}
