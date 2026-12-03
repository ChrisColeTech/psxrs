use super::Writes;
use ash::vk::{self, Handle};

#[test]
fn descriptor_writes_one_call_after_growth_keeps_every_info_pointer_valid() {
    let mut writes = Writes::new(0); // Force repeated growth before any pointers are made.
    for index in 0..1000u32 {
        if index % 2 == 0 {
            writes.buffer(
                index,
                vk::DescriptorType::STORAGE_BUFFER,
                vk::DescriptorBufferInfo::default()
                    .buffer(vk::Buffer::from_raw(index as u64 + 1))
                    .offset(u64::from(index) * 16)
                    .range(16),
            );
        } else {
            writes.image(
                index,
                vk::DescriptorType::SAMPLED_IMAGE,
                vk::DescriptorImageInfo::default()
                    .image_view(vk::ImageView::from_raw(index as u64 + 1))
                    .image_layout(vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL),
            );
        }
    }
    let set = vk::DescriptorSet::from_raw(99);
    let mut calls = 0;
    assert!(writes.apply(set, |infos| {
        calls += 1;
        assert_eq!(infos.len(), 1000);
        for (index, info) in infos.iter().enumerate() {
            assert_eq!(info.dst_set, set);
            assert_eq!(info.dst_binding, index as u32);
            assert_eq!((info.dst_array_element, info.descriptor_count), (0, 1));
            if index % 2 == 0 {
                assert!(info.p_image_info.is_null());
                // SAFETY: apply's sealed owning entries remain alive throughout this callback.
                let value = unsafe { *info.p_buffer_info };
                assert_eq!(
                    (value.buffer.as_raw(), value.offset, value.range),
                    (index as u64 + 1, index as u64 * 16, 16)
                );
            } else {
                assert!(info.p_buffer_info.is_null());
                // SAFETY: same as above, with one image info per descriptor.
                let value = unsafe { *info.p_image_info };
                assert_eq!(value.image_view.as_raw(), index as u64 + 1);
                assert_eq!(
                    value.image_layout,
                    vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL
                );
            }
        }
    }));
    assert_eq!(calls, 1);
}

#[test]
fn descriptor_writes_empty_stage_calls_nothing_and_sampler_info_is_retained() {
    let mut writes = Writes::new(0);
    assert!(!writes.apply(vk::DescriptorSet::null(), |_| panic!("empty stage")));
    writes.image(
        7,
        vk::DescriptorType::SAMPLER,
        vk::DescriptorImageInfo::default().sampler(vk::Sampler::from_raw(123)),
    );
    assert!(writes.apply(vk::DescriptorSet::from_raw(8), |infos| {
        assert_eq!(infos.len(), 1);
        assert_eq!(infos[0].dst_binding, 7);
        assert_eq!(infos[0].descriptor_type, vk::DescriptorType::SAMPLER);
        // SAFETY: the one info is borrowed from the live sealed owner.
        assert_eq!(unsafe { (*infos[0].p_image_info).sampler.as_raw() }, 123);
    }));
}
