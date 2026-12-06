//! Build all owning infos first. Pointer-bearing writes borrow a sealed vector only at apply.
use ash::vk;

enum Info {
    Buffer(vk::DescriptorBufferInfo),
    Image(vk::DescriptorImageInfo),
    /// An array binding's descriptors, from element 0.
    Images(Vec<vk::DescriptorImageInfo>),
}
pub(super) struct Writes {
    entries: Vec<(u32, vk::DescriptorType, Info)>,
}
impl Writes {
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: Vec::with_capacity(capacity),
        }
    }
    pub fn buffer(
        &mut self,
        binding: u32,
        kind: vk::DescriptorType,
        info: vk::DescriptorBufferInfo,
    ) {
        self.entries.push((binding, kind, Info::Buffer(info)));
    }
    pub fn image(&mut self, binding: u32, kind: vk::DescriptorType, info: vk::DescriptorImageInfo) {
        self.entries.push((binding, kind, Info::Image(info)));
    }
    pub fn images(
        &mut self,
        binding: u32,
        kind: vk::DescriptorType,
        infos: Vec<vk::DescriptorImageInfo>,
    ) {
        self.entries.push((binding, kind, Info::Images(infos)));
    }
    /// No mutable borrow/Vec growth is possible while the callback sees these pointers.
    pub fn apply(
        &self,
        set: vk::DescriptorSet,
        update: impl FnOnce(&[vk::WriteDescriptorSet<'_>]),
    ) -> bool {
        if self.entries.is_empty() {
            return false;
        }
        let writes: Vec<_> = self
            .entries
            .iter()
            .map(|(binding, kind, info)| {
                let write = vk::WriteDescriptorSet::default()
                    .dst_set(set)
                    .dst_binding(*binding)
                    .descriptor_type(*kind);
                match info {
                    Info::Buffer(info) => write.buffer_info(std::slice::from_ref(info)),
                    Info::Image(info) => write.image_info(std::slice::from_ref(info)),
                    Info::Images(infos) => write.image_info(infos),
                }
            })
            .collect();
        update(&writes);
        true
    }
}

#[cfg(test)]
#[path = "tests/descriptor_writes.rs"]
mod tests;
