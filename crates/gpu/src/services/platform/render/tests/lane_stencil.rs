//! Exercises the production lane image resolver, not hand-built DispatchImage bindings.
use ash::vk;
use os::{GuestAccess, RegistryError};
use shader::{
    DispatchMemory, DispatchModule, DispatchSize, Generation, OtherWork, ShaderBinary,
    ShaderRegisters, ShaderStage, TexelNumber, Work,
};

#[path = "lane_stencil_program.rs"]
mod program;
use super::render::requests;
use crate::services::platform::Context;
use crate::services::platform::{Binding, Compute, DispatchRun, Kind, RenderDevice};
use crate::services::renderer::compute_lane_images::lane_images;
use crate::services::renderer::request::{DepthSpec, TargetSpec};
use crate::services::renderer::wave_texels::TexelCache;
use program::{load_and_store, square};
use requests::{AT, SIDE, draw};
use std::sync::Arc;

const DEPTH: u64 = 0x10_0000;
const PLANE: u64 = 0x20_0000;
const GUEST_BYTE: u8 = 17;

struct Memory;
impl GuestAccess for Memory {
    fn read(&self, _: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        bytes.fill(GUEST_BYTE);
        Ok(())
    }

    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        panic!("drawn target stores must not write guest memory")
    }
}

fn clear(device: &mut RenderDevice, stencil: u32) {
    let mut request = draw((AT, SIDE), [0.0; 4], SIDE);
    request.depth = Some(DepthSpec {
        clear: Some(0.5),
        stencil_clear: Some(stencil),
        stencil_plane: Some(PLANE),
        ..DepthSpec::new(TargetSpec {
            address: DEPTH,
            width: SIDE,
            height: SIDE,
            format: vk::Format::D32_SFLOAT_S8_UINT,
            levels: 1,
            level: 0,
            layers: 1,
            layer: 0,
        })
    });
    device.draw(&request).expect("clear depth and stencil");
}

fn module(store_plane: bool, both: bool, side: u32) -> (DispatchModule, Vec<u32>) {
    let plane = square(PLANE, (1, 4), side);
    let output = if store_plane {
        plane
    } else {
        square(AT, (10, 0), SIDE)
    };
    let mut user = [plane, output].concat();
    let mut code = load_and_store();
    if both {
        user.extend(square(DEPTH, (4, 7), side));
        // Load depth to v6 from s[16:23], then put it in the output's green channel.
        let depth = [0xf000_0100u32, 0x0004_0604, 0xbf8c_0f70];
        code.splice(20..20, depth.into_iter().flat_map(u32::to_le_bytes));
        let before_store = code.len() - 12;
        code.splice(before_store..before_store, 0x7e02_0306u32.to_le_bytes());
    }
    let mut registers = ShaderRegisters::compute(user.clone());
    let binary = |registers| ShaderBinary {
        generation: Generation::Gfx7,
        stage: ShaderStage::Compute,
        code: code.clone(),
        registers,
    };
    let planned = shader::compile_lane(&binary(registers.clone())).expect("plan lane images");
    registers.texel_numbers = planned
        .resources()
        .images
        .iter()
        .filter(|image| !image.stored || store_plane)
        .take(if store_plane { 2 } else { 1 })
        .map(|image| (image.binding, TexelNumber::Unsigned))
        .collect();
    let module = shader::compile_lane(&binary(registers)).expect("compile lane images");
    (module, user)
}

fn other_work() -> OtherWork {
    OtherWork {
        same_queue: Work::Known(Vec::new()),
        other_queues: Work::Known(Vec::new()),
        gpu_copies: Work::Known(Vec::new()),
        cpu: Work::Known(Vec::new()),
    }
}

fn read_both(side: u32) {
    let (module, user) = module(false, true, side);
    let others = other_work();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &[],
        others: &others,
    };
    let inputs = module
        .lane_inputs(&dispatch, &mut |_| None)
        .expect("lane inputs");
    if std::env::var_os("PSXRS_VULKAN").is_none() {
        eprintln!("lane fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    }
    let context = Arc::new(Context::create_selected().expect("device"));
    let mut device = RenderDevice::create(&context).expect("render device");
    let mut cache = TexelCache::default();
    let mut compute = Compute::create(context).expect("compute");
    // A second draw/dispatch proves that both views returned their shared target.
    for stencil in [59, 91] {
        clear(&mut device, stencil);
        let found = lane_images(&module, &inputs, (&Memory, Some(&device), &mut cache))
            .expect("resolve lane images");
        assert!(found.written.is_empty(), "all stores are to a drawn target");
        let word_bytes: Vec<_> = inputs
            .words
            .iter()
            .flat_map(|it| it.to_le_bytes())
            .collect();
        let bindings: Vec<_> = inputs
            .resources
            .words_binding
            .into_iter()
            .map(|binding| Binding {
                binding,
                kind: Kind::Uniform,
                memory: 0,
                offset: 0,
                bytes: word_bytes.len() as u64,
            })
            .collect();
        let memories = [word_bytes];
        let run = DispatchRun {
            spirv: inputs.spirv,
            bindings: &bindings,
            memories: &memories,
            groups: inputs.groups,
            samplers: &found.samplers,
            arrays: &[],
        };
        device
            .dispatch(&mut compute, run, &found.images)
            .expect("lane images execute");
        let pixels = device
            .read_target(AT, SIDE, SIDE)
            .expect("read")
            .expect("target");
        assert_eq!(
            pixels[0], stencil as u8,
            "must not read guest byte {GUEST_BYTE}"
        );
        assert_eq!(
            pixels[1], 128,
            "depth must remain 0.5 beside the stencil view"
        );
        assert_eq!(device.sampled_target(PLANE), Some(DEPTH));
    }
}

#[test]
fn lane_stencil_reads_device_plane_and_shares_depth_ownership() {
    read_both(SIDE);
}

#[test]
fn lane_stencil_parts_copy_both_planes_and_share_depth_ownership() {
    read_both(SIDE / 2);
}

#[test]
fn lane_stencil_store_is_refused_before_binding_or_writeback() {
    let (module, user) = module(true, false, SIDE);
    let others = other_work();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &[],
        others: &others,
    };
    let inputs = module
        .lane_inputs(&dispatch, &mut |_| None)
        .expect("lane inputs");
    let Some(mut device) = requests::device() else {
        eprintln!("lane fixture compiled; device check skipped (PSXRS_VULKAN unset)");
        return;
    };
    clear(&mut device, 59);
    let mut cache = TexelCache::default();
    let error = lane_images(&module, &inputs, (&Memory, Some(&device), &mut cache))
        .err()
        .expect("stencil store refused");
    assert!(
        error.to_string().contains("store to the stencil plane"),
        "{error}"
    );
    assert_eq!(device.sampled_target(PLANE), Some(DEPTH));
}
