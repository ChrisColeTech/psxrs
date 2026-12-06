use super::super::Module;
use super::{Modules, S_NOP, pixel};
use crate::model::gfx10::surfaces::Rendered;
use crate::services::renderer::{
    gfx10::resources::{self, Guest},
    request::Bound,
};
use os::{GuestAccess, RegistryError};
use shader::{BuiltResource, SamplerResource, Value, ValueId, ValueKind, ValueType, WordPath};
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

/// A V# the program built from user word 0 and constants binds the bytes it describes.
#[test]
fn a_built_v_sharp_binds_the_memory_it_describes() {
    let mut program = shader::compile(&pixel(&[S_NOP])).expect("real shader");
    let first = program.ir.values.len() as u32;
    let kinds = [
        ValueKind::UserData(0),
        ValueKind::Constant(0x0001_0000),
        ValueKind::Constant(0x20),
        ValueKind::Constant(0x3000_5004),
    ];
    let values = kinds.into_iter().map(|kind| Value {
        ty: ValueType::U32,
        kind,
    });
    program.ir.values.extend(values);
    let descriptor = [0, 1, 2, 3].map(|index| ValueId(first + index));
    program.resources.built = vec![BuiltResource {
        value: ValueId(first + 4),
        sampler: false,
        descriptor,
        descriptor_set: 0,
        binding: 3,
    }];
    let module = Module::new(program);
    let (modules, rendered) = (Modules::default(), Rendered::default());
    let memory = Memory {
        mode: AtomicU32::new(7),
        reads: Mutex::default(),
    };
    let user = [0x4000_0000, 0];
    let (tables, table_images) = (Default::default(), Default::default());
    let guest = Guest {
        rendered: &rendered,
        memory: &memory,
        modules: &modules,
        textures: &|_| None,
        tables: &tables,
        table_images: &table_images,
    };
    let bound = resources::bound(&module, guest.with(&user), None).expect("bound");
    // Stride 1, 0x20 records: 32 bytes from 0x4000_0000.
    assert_eq!(*memory.reads.lock().expect("reads"), [(0x4000_0000, 0x20)]);
    let [(3, Bound::Storage(bytes))] = bound.as_slice() else {
        panic!("one storage binding, not {}", bound.len())
    };
    assert_eq!(bytes.len(), 0x20);
    assert_eq!(bytes[..4], 7_u32.to_le_bytes());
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
    let module = Module::new(program);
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
        let (tables, table_images) = (Default::default(), Default::default());
        let sources = Guest {
            rendered: &rendered,
            memory: &memory,
            modules: &modules,
            textures: &|_| None,
            tables: &tables,
            table_images: &table_images,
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
