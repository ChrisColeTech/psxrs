#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

struct LifecycleArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for LifecycleArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, output: &mut [u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        output.copy_from_slice(&self.memory.lock().expect("memory")[start..start + output.len()]);
        Ok(())
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        self.memory.lock().expect("memory")[start..start + input.len()].copy_from_slice(input);
        Ok(())
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        match call {
            GuestCall::Spawn(context) if context.entry == 0x4000 && context.name == "worker" => {
                Ok(GuestCallResult {
                    thread: 0x2000,
                    value: 0,
                })
            }
            GuestCall::Join { thread: 0x2000 } => Ok(GuestCallResult {
                thread: 0x2000,
                value: 0x55,
            }),
            GuestCall::Detach { thread: 0x2000 } | GuestCall::Invoke { .. } => {
                Ok(GuestCallResult::default())
            }
            GuestCall::Current => Ok(GuestCallResult {
                thread: 1,
                value: 0,
            }),
            _ => Err(RegistryError::new("test lifecycle", "call", "invalid")),
        }
    }
}

#[test]
fn create_join_detach_and_once_use_the_shared_guest_boundary() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("registry");
    let memory = Arc::new(Mutex::new(vec![0; 128]));
    memory.lock().expect("name")[32..39].copy_from_slice(b"worker\0");

    assert_eq!(
        call(
            &registry,
            vec![0x1000, 0, 0x4000, 0x44, 0x1020],
            "6UgtwV+0zb4",
            &memory
        ),
        0
    );
    assert_eq!(read_u64(&memory, 0), 0x2000);
    assert_eq!(
        call(&registry, vec![0x2000, 0x1008], "onNY9Byn-W8", &memory),
        0
    );
    assert_eq!(read_u64(&memory, 8), 0x55);
    assert_eq!(call(&registry, vec![0x2000], "4qGrR6eoP9Y", &memory), 0);
    assert_eq!(
        call(&registry, vec![0x1010, 0x5000], "14bOACANTBo", &memory),
        0
    );
    assert_eq!(
        call(&registry, vec![0x1010, 0x5000], "14bOACANTBo", &memory),
        0
    );
    assert_eq!(call(&registry, vec![2, 2], "3PtV6p3QNX4", &memory), 1);
    assert_eq!(call(&registry, vec![2, 3], "3PtV6p3QNX4", &memory), 0);
}

/// A created thread's attributes are recorded until it is joined; `scePthreadAttrGet` then reports
/// ESRCH for it.
#[test]
fn a_created_thread_has_attributes_until_joined() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("registry");
    let memory = Arc::new(Mutex::new(vec![0; 128]));
    memory.lock().expect("name")[32..39].copy_from_slice(b"worker\0");
    let create = vec![0x1000, 0, 0x4000, 0x44, 0x1020];
    assert_eq!(call(&registry, create, "6UgtwV+0zb4", &memory), 0);
    assert_eq!(call(&registry, vec![0x1040], "nsYoNRywwNg", &memory), 0);
    let get = || call(&registry, vec![0x2000, 0x1040], "x1X76arYMxU", &memory);
    assert_eq!(get(), 0);
    assert_eq!(
        call(&registry, vec![0x2000, 0x1008], "onNY9Byn-W8", &memory),
        0
    );
    assert_eq!(get(), 0x8002_0003);
}

fn call(registry: &Registry, integers: Vec<u64>, nid: &str, memory: &Arc<Mutex<Vec<u8>>>) -> u64 {
    let args = LifecycleArgs {
        integers,
        memory: Arc::clone(memory),
    };
    match registry
        .call(Call {
            backend: Backend::Lift,
            thread: 1,
            module: "libkernel",
            nid,
            caller: 0x3000,
            args: &args,
        })
        .expect("lifecycle call")
    {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn read_u64(memory: &Mutex<Vec<u8>>, offset: usize) -> u64 {
    u64::from_le_bytes(
        memory.lock().expect("memory")[offset..offset + 8]
            .try_into()
            .expect("u64"),
    )
}
