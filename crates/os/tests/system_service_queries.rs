#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};

struct NameArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for NameArgs {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, _address: u64, _output: &mut [u8]) -> Result<(), RegistryError> {
        Err(RegistryError::new("test memory", "read", "unused"))
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        let mut memory = self.memory.lock().expect("name memory");
        let output = memory
            .get_mut(start..start + input.len())
            .ok_or_else(|| RegistryError::new("test memory", "write", "outside fixture"))?;
        output.copy_from_slice(input);
        Ok(())
    }
}

fn registry_with_startup() -> Registry {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    registry
}

fn call(registry: &Registry, integers: Vec<u64>, memory: &Arc<Mutex<Vec<u8>>>) -> u64 {
    call_nid(registry, "SsC-m-S9JTA", integers, memory)
}

fn call_nid(
    registry: &Registry,
    nid: &str,
    integers: Vec<u64>,
    memory: &Arc<Mutex<Vec<u8>>>,
) -> u64 {
    let args = NameArgs {
        integers,
        memory: Arc::clone(memory),
    };
    match registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: "libSceSystemService",
            nid,
            caller: 0x5225d7,
            args: &args,
        })
        .expect("system name call")
    {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

#[test]
fn system_name_writes_reference_matched_values_and_pads_the_buffer() {
    let registry = registry_with_startup();
    let memory = Arc::new(Mutex::new(vec![0xa5; 128]));

    assert_eq!(call(&registry, vec![6, 0x1000, 65], &memory), 0);
    {
        let bytes = memory.lock().expect("system name memory");
        assert_eq!(&bytes[..4], b"PS4\0");
        assert!(bytes[4..65].iter().all(|byte| *byte == 0));
        assert!(bytes[65..].iter().all(|byte| *byte == 0xa5));
    }

    assert_eq!(call(&registry, vec![7, 0x1000, 65], &memory), 0);
    {
        let bytes = memory.lock().expect("fallback name memory");
        assert_eq!(&bytes[..8], b"PS4User\0");
        assert!(bytes[8..65].iter().all(|byte| *byte == 0));
    }

    let trace = registry.trace().expect("system name trace");
    assert_eq!(
        trace[trace.len() - 1].name.as_deref(),
        Some("sceSystemServiceParamGetString")
    );
}

/// Cross confirms (1), the language is still English, and an unknown parameter or a null
/// output is refused and writes nothing.
#[test]
fn the_enter_button_is_cross() {
    let registry = registry_with_startup();
    let memory = Arc::new(Mutex::new(vec![0xa5; 8]));
    let get = |id, output| call_nid(&registry, "fZo48un7LK4", vec![id, output], &memory);
    let written = || memory.lock().expect("memory").clone();
    assert_eq!(get(999, 0x1000), 0x80a1_0003);
    assert_eq!(get(1000, 0), 0x80a1_0003);
    assert_eq!(written(), [0xa5; 8]);
    assert_eq!(get(1000, 0x1000), 0);
    assert_eq!(get(1, 0x1004), 0);
    assert_eq!(written(), [1, 0, 0, 0, 1, 0, 0, 0]);
}

/// The formats, four bytes each (the zone's ids are tested beside their code, with zones that
/// are not this PC's). Ids that the references differ on, or that do not exist, are refused; so
/// is a null or unwritable output.
#[test]
fn the_date_and_time_formats_are_answered() {
    let registry = registry_with_startup();
    let memory = Arc::new(Mutex::new(vec![0xa5; 8]));
    let get = |id, output| call_nid(&registry, "fZo48un7LK4", vec![id, output], &memory);
    let value = |id: u64| {
        memory.lock().expect("memory").fill(0xa5);
        assert_eq!(get(id, 0x1000), 0, "id {id}");
        let bytes = memory.lock().expect("memory").clone();
        assert_eq!(bytes[4..], [0xa5; 4], "id {id}");
        i32::from_le_bytes(bytes[..4].try_into().expect("value"))
    };
    assert_eq!((value(2), value(3)), (1, 1), "day first, 24 hours");
    assert_eq!(value(0xffff_ffff_0000_0003), 1, "the id is an int");
    memory.lock().expect("memory").fill(0xa5);
    for id in [0, 6, 7, 8, 100, 213, 300, 401, u64::from(u32::MAX)] {
        assert_eq!(get(id, 0x1000), 0x80a1_0003, "id {id}");
    }
    for id in 1..=3 {
        assert_eq!(get(id, 0), 0x80a1_0003, "id {id}");
        assert_eq!(get(id, 0x9000), 0x80a1_0003, "id {id}");
    }
    assert_eq!(*memory.lock().expect("memory"), [0xa5; 8]);
}

#[test]
fn system_name_refuses_null_and_unfittable_buffers_without_writing() {
    let registry = registry_with_startup();
    let memory = Arc::new(Mutex::new(vec![0xa5; 128]));

    assert_eq!(call(&registry, vec![6, 0, 65], &memory), 0x80a1_0003);
    assert_eq!(call(&registry, vec![6, 0x1000, 0], &memory), 0x80a1_0003);
    assert_eq!(call(&registry, vec![6, 0x1000, 3], &memory), 0x80a1_0003);
    assert!(
        memory
            .lock()
            .expect("system name memory")
            .iter()
            .all(|byte| *byte == 0xa5)
    );
}
