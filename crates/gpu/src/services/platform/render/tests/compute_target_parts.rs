//! A normalized compute sample must use the T#'s logical size, not render-target padding.
use std::sync::Arc;

use os::{GuestAccess, RegistryError};
use shader::{
    DispatchMemory, DispatchSize, Generation, OtherWork, ShaderBinary, ShaderRegisters,
    ShaderStage, Work,
};

use super::render::requests;
use super::{Binding, Compute, Context, DispatchImage, DispatchRun, Kind, RenderDevice};
use crate::services::renderer::compute_lane_images::lane_images;
use crate::services::renderer::wave_texels::TexelCache;

const SOURCE: u64 = 0x1000;
const OUTPUT: u64 = 0x2000;
const SIDE: u32 = 8;

#[path = "compute_target_scene.rs"]
mod scene;

struct NoGuestTexels;
impl GuestAccess for NoGuestTexels {
    fn read(&self, _: u64, _: &mut [u8]) -> Result<(), RegistryError> {
        panic!("both textures must resolve to device targets")
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("no guest writeback for drawn targets")
    }
}

fn texture(address: u64, width: u32, depth: bool) -> [u32; 8] {
    [
        (address >> 8) as u32,
        if depth { 4 << 20 | 7 << 26 } else { 10 << 20 },
        (width - 1) | (SIDE - 1) << 14,
        0xfac | 9 << 28,
        (SIDE - 1) << 13,
        0,
        0,
        0,
    ]
}

const SAMPLE: [u32; 10] = [
    0x7e08_02ff,
    0x3f40_0000, // v4 = 0.75
    0x7e0a_02f0, // v5 = 0.5
    0xf09c_0f00,
    0x0061_0004, // sample_lz v[0:3], v[4:5], s[4:11], s[12:15]
    0xbf8c_0f70,
    0x7e08_0280,
    0xe078_1000, // buffer_store_dwordx4 v[0:3], v4, s[0:3], 0 offen
    0x8000_0004,
    0xbf81_0000,
];

fn check_target(depth: bool, stored: bool) {
    let mut user = vec![OUTPUT as u32, 0, 16, 0x0002_4fac];
    user.extend(texture(SOURCE, 4, depth));
    user.extend([2 | 2 << 3 | 2 << 6, 0, 0, 0]); // point, clamp-to-edge
    let mut registers = ShaderRegisters::compute(user.clone());
    registers.workgroup_size = [1; 3];
    if stored {
        registers.tables.push((
            shader::WordPath {
                register: 0,
                hops: vec![64],
            },
            texture(SOURCE, 4, depth).to_vec(),
        ));
    }
    let module = shader::compile_lane(&ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: scene::program(stored),
        registers,
    })
    .expect("lane program");
    let others = OtherWork {
        same_queue: Work::Known(Vec::new()),
        other_queues: Work::Known(Vec::new()),
        gpu_copies: Work::Known(Vec::new()),
        cpu: Work::Known(Vec::new()),
    };
    let memory = module
        .buffer_memory(&user, &mut |_| None)
        .expect("output binding");
    let mut descriptor = |address: u64| {
        let offset = address.checked_sub(OUTPUT + 0x100)?;
        texture(SOURCE, 4, depth)
            .get((offset / 4) as usize)
            .copied()
    };
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &memory,
        others: &others,
    };
    let inputs = module
        .lane_inputs(&dispatch, &mut descriptor)
        .expect("inputs");
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut device = RenderDevice::create(&context).expect("renderer");
    let back = if depth {
        [0.75, 0.0, 0.0, 1.0]
    } else {
        [0.0, 0.0, 1.0, 1.0]
    };
    let front = if depth {
        [[0.25, 0.0, 0.0, 1.0], [0.5, 0.0, 0.0, 1.0]]
    } else {
        [[1.0, 0.0, 0.0, 1.0], [0.0, 1.0, 0.0, 1.0]]
    };
    scene::paint(&mut device, depth, SIDE, back);
    let mut cache = TexelCache::default();
    let words: Vec<u8> = inputs
        .words
        .iter()
        .flat_map(|it| it.to_le_bytes())
        .collect();
    let mut bindings = vec![Binding {
        binding: memory[0].binding,
        kind: Kind::Storage,
        memory: 0,
        offset: 0,
        bytes: 16,
    }];
    bindings.extend(
        inputs
            .resources
            .words_binding
            .into_iter()
            .map(|binding| Binding {
                binding,
                kind: Kind::Uniform,
                memory: 1,
                offset: 0,
                bytes: words.len() as u64,
            }),
    );
    let memories = [vec![0; 16], words];
    let mut compute = Compute::create(context).expect("compute");
    for expected in front {
        scene::paint(&mut device, depth, 4, expected);
        let found = lane_images(
            &module,
            &inputs,
            (&NoGuestTexels, Some(&device), &mut cache),
        )
        .expect("actual lane resolution");
        let run = DispatchRun {
            spirv: inputs.spirv,
            bindings: &bindings,
            memories: &memories,
            groups: inputs.groups,
            samplers: &found.samplers,
            arrays: &[],
        };
        let output = device
            .dispatch_with(&found.images, &found.samplers, |images, samplers| {
                if stored {
                    assert_eq!(images.len(), 1, "sampled and storage views share one image");
                    assert_eq!(images[0].views.len(), 2);
                }
                compute.run_images(
                    run.spirv,
                    (run.bindings, run.memories),
                    (images, run.arrays, samplers),
                    run.groups,
                )
            })
            .expect("dispatch");
        let pixels: Vec<_> = output[0]
            .as_chunks::<4>()
            .0
            .iter()
            .map(|bytes| f32::from_le_bytes(*bytes))
            .collect();
        assert_eq!(pixels, expected, "logical texel 3, not padded texel 6");
        if stored {
            scene::stored_pixels(&mut device, expected);
        }
        assert_eq!(
            device.sampled_target(SOURCE),
            Some(SOURCE),
            "original owner returned"
        );
        // A cropped read cannot silently become an incoherent snapshot of a storage alias.
        let read = &found.images[0];
        let alias = DispatchImage {
            binding: 99,
            element: 0,
            key: read.key,
            view: read.view,
            stored: true,
            read: false,
            atomic: false,
            target: read.target.map(|mut texture| {
                texture.width = SIDE;
                texture
            }),
            texels: None,
        };
        let mut aliased = found.images;
        aliased.push(alias);
        let refused: Result<(), _> = device.dispatch_with(&aliased, &found.samplers, |_, _| {
            panic!("a storage alias must refuse before dispatch")
        });
        let error = refused.expect_err("storage alias refused");
        assert!(
            error.to_string().contains("aliases storage writes"),
            "{error}"
        );
        assert_eq!(
            device.sampled_target(SOURCE),
            Some(SOURCE),
            "owner returned on refusal"
        );
    }
}

#[test]
fn compute_samples_the_logical_part_instead_of_the_whole_padded_target() {
    check_target(false, false);
}

#[test]
fn compute_depth_parts_keep_the_depth_aspect_and_target_owner() {
    check_target(true, false);
}

#[test]
fn compute_target_parts_share_storage_and_preserve_padding_on_writeback() {
    check_target(false, true);
}
