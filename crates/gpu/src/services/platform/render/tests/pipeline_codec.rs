//! A kept pipeline key reads back equal to the one kept, every field.

use std::collections::HashMap;

use ash::vk;

use super::super::key_parts::{Color, Stream};
use super::*;
use crate::model::pipeline_state::Raster;

fn key() -> PipelineKey {
    let storage = vk::DescriptorType::STORAGE_BUFFER;
    PipelineKey {
        vertex: (vec![0x0723_0203, 1].into(), vec![(0, storage, 1)]),
        mesh: false,
        geometry: Some(vec![0x0723_0203, 2].into()),
        pixel: Some((
            vec![0x0723_0203, 3].into(),
            vec![(1, vk::DescriptorType::SAMPLED_IMAGE, 1)],
        )),
        tables: vec![(1, 4, vk::DescriptorType::SAMPLER, 64)],
        streams: vec![Stream {
            location: 2,
            format: vk::Format::R32G32B32_SFLOAT,
            stride: 12,
            offset: 4,
            per_instance: true,
        }],
        topology: vk::PrimitiveTopology::TRIANGLE_STRIP,
        viewport: [1, 2, 3, 4, 5, 6],
        raster: Raster {
            cull_front: false,
            cull_back: true,
            front_clockwise: true,
            polygon_mode: 2,
            clip_disabled: false,
            depth_minus_one_to_one: true,
            depth_clamp: Some([7, 8]),
            depth_bias: None,
            conservative: true,
        },
        depth_test: (true, false, 6),
        stencil: Some([
            (
                [vk::StencilOp::REPLACE; 3],
                vk::CompareOp::ALWAYS,
                [255, 191, 59],
            ),
            ([vk::StencilOp::KEEP; 3], vk::CompareOp::EQUAL, [1, 2, 3]),
        ]),
        colors: vec![Color {
            index: 1,
            format: vk::Format::B8G8R8A8_UNORM,
            enabled: true,
            write_mask: 0xf,
            factors: [
                vk::BlendFactor::ONE,
                vk::BlendFactor::SRC1_ALPHA,
                vk::BlendFactor::ZERO,
                vk::BlendFactor::ONE,
            ],
            functions: [vk::BlendOp::ADD, vk::BlendOp::MAX],
        }],
        depth: Some(vk::Format::D32_SFLOAT_S8_UINT),
        has_stencil: true,
        feedback: (false, true),
    }
}

#[test]
fn a_kept_key_reads_back_equal_with_its_modules() {
    let mut kept: HashMap<[u8; 32], Vec<u32>> = HashMap::new();
    let mut name = |words: &[u32]| {
        let name = key_of(&[&words_bytes(words)]);
        kept.insert(name, words.to_vec());
        name
    };
    let bytes = pipeline_codec::encode(42, &key(), &mut name);
    assert_eq!(kept.len(), 3, "each module's words once");
    let mut load = |name: [u8; 32]| {
        let words = kept.get(&name).ok_or("missing")?;
        Ok::<_, String>(Shared::from(words.clone()))
    };
    let (order, read) = pipeline_codec::decode(&bytes, &mut load).unwrap();
    assert_eq!(order, 42);
    assert!(read == key(), "the key read back differs");
    for cut in [8, bytes.len() / 2, bytes.len() - 4] {
        assert!(pipeline_codec::decode(&bytes[..cut], &mut load).is_err());
    }
}

#[test]
fn a_key_whose_module_is_gone_is_not_built() {
    let bytes = pipeline_codec::encode(1, &key(), &mut |words| key_of(&[&words_bytes(words)]));
    let mut load = |_| Err::<Shared<u32>, _>("a module's words are gone".to_owned());
    let error = pipeline_codec::decode(&bytes, &mut load).err().unwrap();
    assert_eq!(error, "a module's words are gone");
}
