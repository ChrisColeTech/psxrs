use shader::*;

use super::*;

fn path(register: u8, hops: &[u32]) -> WordPath {
    WordPath {
        register,
        hops: hops.to_vec(),
    }
}

/// A plan with every list and option filled, each value distinct.
fn plan() -> ResourcePlan {
    let ids = |first: u32| [0, 1, 2, 3].map(|it| ValueId(first + it));
    ResourcePlan {
        buffers: vec![BufferResource {
            value: ValueId(1),
            location: path(2, &[4, 8]),
            stored: true,
            descriptor: Some([1, 2, 3, 4]),
            descriptor_set: 1,
            binding: 0,
        }],
        images: vec![ImageResource {
            value: ValueId(2),
            location: path(4, &[]),
            short_descriptor: true,
            shape: ImageShape::Layers,
            stored: false,
            own_pixel: true,
            descriptor: None,
            descriptor_set: 1,
            binding: 1,
        }],
        samplers: vec![SamplerResource {
            value: ValueId(3),
            location: path(12, &[0]),
            descriptor: Some([9, 8, 7, 6]),
            descriptor_set: 1,
            binding: 2,
        }],
        fetched: vec![FetchedResource {
            value: ValueId(4),
            load: 3,
            descriptor_set: 1,
            binding: 3,
            first_word: 5,
        }],
        built: vec![BuiltResource {
            value: ValueId(5),
            sampler: true,
            descriptor: ids(10),
            descriptor_set: 1,
            binding: 4,
        }],
        built_images: vec![BuiltImageResource {
            value: ValueId(6),
            descriptor: [0, 1, 2, 3, 4, 5, 6, 7].map(|it| ValueId(20 + it)),
            shape: ImageShape::Volume,
            descriptor_set: 1,
            binding: 5,
        }],
        table_images: vec![TableImageResource {
            value: ValueId(7),
            table: ids(30),
            shape: ImageShape::LineLayers,
            descriptor_set: 1,
            binding: 6,
        }],
        table_samplers: vec![TableSamplerResource {
            value: ValueId(8),
            table: ids(40),
            descriptor_set: 1,
            binding: 7,
        }],
        words: vec![DrawWord {
            location: path(6, &[16]),
            index: 2,
        }],
        words_binding: Some(8),
        guest_map: None,
        thread_limits: Some(3),
        offsets: Some(6),
        vertex_inputs: vec![VertexInput {
            location: 1,
            fetch_index: 2,
        }],
        untyped: vec![path(8, &[0, 4])],
    }
}

#[test]
fn a_draw_module_reads_back_whole() {
    let module = DrawModule {
        resources: plan(),
        gds: Some(9),
        writes_color: true,
        spirv: vec![0x0723_0203, 1, 2, 3],
        inputs: vec![0, 2],
    };
    let bytes = encode_draw(&module);
    assert_eq!(decode_draw(&bytes).unwrap(), module);
    for cut in [0, 4, bytes.len() / 2, bytes.len() - 4] {
        assert!(
            decode_draw(&bytes[..cut]).is_err(),
            "a cut at {cut} decoded"
        );
    }
    let mut longer = bytes;
    longer.extend_from_slice(&[0; 4]);
    assert!(decode_draw(&longer).is_err());
}

#[test]
fn a_wave_module_reads_back_whole() {
    let module = WaveModule {
        spirv: vec![0x0723_0203, 5, 6],
        entry: WaveEntry {
            user_sgprs: 12,
            group_ids: [true, false, true],
            thread_ids: 2,
            lds_bytes: 4096,
            group: [16, 16, 1],
        },
        uses_gds: true,
        shared_bytes: 8192,
        images: vec![
            WaveImage {
                binding: 3,
                texture: path(4, &[32]),
                short: false,
                shape: ImageShape::Plane,
                sampler: Some(path(8, &[])),
                stored: false,
                number: TexelNumber::Unsigned,
            },
            WaveImage {
                binding: 5,
                texture: path(0, &[]),
                short: true,
                shape: ImageShape::Line,
                sampler: None,
                stored: true,
                number: TexelNumber::Signed,
            },
        ],
        writes_memory: true,
    };
    let bytes = encode_wave(&module);
    let decoded = decode_wave(&bytes).unwrap();
    assert_eq!(format!("{decoded:?}"), format!("{module:?}"));
    assert!(decode_wave(&bytes[..bytes.len() - 4]).is_err());
}
