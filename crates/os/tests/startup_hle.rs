#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};

#[derive(Clone)]
struct MemoryArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for MemoryArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let offset = usize::try_from(address - 0x1000).map_err(|_| memory_error(address))?;
        let memory = self.memory.lock().map_err(|_| memory_error(address))?;
        let source = memory
            .get(offset..offset + bytes.len())
            .ok_or_else(|| memory_error(address))?;
        bytes.copy_from_slice(source);
        Ok(())
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let offset = usize::try_from(address - 0x1000).map_err(|_| memory_error(address))?;
        let mut memory = self.memory.lock().map_err(|_| memory_error(address))?;
        let output = memory
            .get_mut(offset..offset + bytes.len())
            .ok_or_else(|| memory_error(address))?;
        output.copy_from_slice(bytes);
        Ok(())
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(0x1234_5000)
    }
}

#[test]
fn sourced_startup_mutex_sequence_and_named_trap() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let memory = Arc::new(Mutex::new(vec![0; 64]));
    assert_eq!(call(&registry, "F8bUHwAG284", vec![0x1000], &memory), 0);
    assert_eq!(call(&registry, "iMp8QpE+XO4", vec![0x1000, 2], &memory), 0);
    assert_eq!(
        call(&registry, "cmo1RIYva9o", vec![0x1008, 0x1000, 0], &memory,),
        0
    );
    assert_eq!(call(&registry, "9UK1vLZQft4", vec![0x1008], &memory), 0);
    assert_eq!(call(&registry, "tn3VlD0hG60", vec![0x1008], &memory), 0);
    assert_eq!(
        call(&registry, "aI+OeCz8xrQ", Vec::new(), &memory),
        0x1234_5000
    );

    registry
        .register_unimplemented("libkernel", "unknown", "sceUnknown")
        .expect("register trap");
    let args = MemoryArgs {
        integers: Vec::new(),
        memory,
    };
    let error = registry
        .call(Call {
            backend: Backend::Native,
            thread: 0,
            module: "libkernel",
            nid: "unknown",
            caller: 0,
            args: &args,
        })
        .expect_err("unimplemented trap");
    assert!(error.to_string().contains("Unimplemented"));
    assert!(error.to_string().contains("sceUnknown"));
}

fn call(registry: &Registry, nid: &str, integers: Vec<u64>, memory: &Arc<Mutex<Vec<u8>>>) -> u64 {
    let args = MemoryArgs {
        integers,
        memory: Arc::clone(memory),
    };
    let result = registry
        .call(Call {
            backend: Backend::Native,
            thread: 0,
            module: "libkernel",
            nid,
            caller: 0x4000,
            args: &args,
        })
        .expect("startup call");
    assert!(matches!(result, Value::Integer(_)));
    match result {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn memory_error(address: u64) -> RegistryError {
    RegistryError::new("test memory", format!("{address:#x}"), "outside fixture")
}
