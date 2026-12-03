use super::super::Module;
use super::{Modules, S_NOP, pixel};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::renderer::{
    gfx10::resources::{self, Guest},
    read_plan::Plan,
    request::Bound,
};
use os::{GuestAccess, RegistryError};
use shader::{SamplerResource, ValueId, WordPath};
use std::sync::{
    Mutex,
    atomic::{AtomicU32, Ordering},
};

struct Memory {
    mode: AtomicU32,
    reads: Mutex<Vec<(u64, usize)>>,
}
impl GuestAccess for Memory {
    fn read(&self, at: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        self.reads.lock().expect("reads").push((at, bytes.len()));
        bytes.fill(0);
        for descriptor in bytes.as_chunks_mut::<16>().0 {
            descriptor[..4].copy_from_slice(&self.mode.load(Ordering::Relaxed).to_le_bytes());
        }
        Ok(())
    }
    fn write(&self, _: u64, _: &[u8]) -> Result<(), RegistryError> {
        unreachable!()
    }
}

#[test]
fn prepare_integrated_ps5_resources_use_shared_plan_and_refresh_each_call() {
    let mut program = shader::compile(&pixel(&[S_NOP])).expect("real shader");
    program.resources.samplers = (0..64)
        .map(|i| SamplerResource {
            value: ValueId(i),
            location: WordPath::user_data(0).behind(i * 4),
            descriptor: None,
            descriptor_set: 0,
            binding: i,
        })
        .collect();
    let module = Module {
        reads: Plan::bindings(&program.resources),
        program,
    };
    let modules = Modules::default();
    let rendered = Rendered::default();
    let memory = Memory {
        mode: AtomicU32::new(0),
        reads: Mutex::default(),
    };
    for (root, mode) in [(0x1000, 0), (0x2000, 2)] {
        memory.mode.store(mode, Ordering::Relaxed);
        memory.reads.lock().expect("reads").clear();
        let user = [root, 0];
        let sources = Guest {
            rendered: &rendered,
            memory: &memory,
            modules: &modules,
            textures: &|_| None,
        }
        .with(&user);
        let bound = resources::bound(&module, sources, None).expect("real PS5 resource binding");
        assert_eq!(
            *memory.reads.lock().expect("reads"),
            [(u64::from(root), 1024)]
        );
        assert_eq!(bound.len(), 64);
        for (_, bound) in bound {
            let Bound::Sampler(sampler) = bound else {
                panic!("sampler")
            };
            assert_eq!(
                sampler.address[0],
                if mode == 0 {
                    ash::vk::SamplerAddressMode::REPEAT
                } else {
                    ash::vk::SamplerAddressMode::CLAMP_TO_EDGE
                }
            );
        }
    }
}
