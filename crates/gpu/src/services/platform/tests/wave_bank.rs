use super::*;

#[test]
fn a_kept_wave_pipeline_reads_back_and_a_cut_one_is_refused() {
    let key = (
        key_of(&[b"words"]),
        vec![
            (0, vk::DescriptorType::UNIFORM_BUFFER_DYNAMIC, 1),
            (4, vk::DescriptorType::STORAGE_IMAGE, 1),
            (5, vk::DescriptorType::SAMPLER, 1),
        ],
    );
    let bytes = encode(&key);
    assert_eq!(decode(&bytes).unwrap(), key);
    assert!(decode(&bytes[..bytes.len() - 4]).is_err());
    assert!(decode(&bytes[..12]).is_err());
}
