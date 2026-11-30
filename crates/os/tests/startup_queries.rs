#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};

struct QueryArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for QueryArgs {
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
        let memory = self.memory.lock().expect("query memory");
        let source = memory
            .get(start..start + output.len())
            .ok_or_else(|| RegistryError::new("test memory", "read", "outside fixture"))?;
        output.copy_from_slice(source);
        Ok(())
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        let start = (address - 0x1000) as usize;
        let mut memory = self.memory.lock().expect("query memory");
        let output = memory
            .get_mut(start..start + input.len())
            .ok_or_else(|| RegistryError::new("test memory", "write", "outside fixture"))?;
        output.copy_from_slice(input);
        Ok(())
    }
}

#[test]
fn startup_queries_validate_inputs_and_write_sourced_values() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let memory = Arc::new(Mutex::new(vec![0; 256]));

    assert_eq!(
        call(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![4, 0x1000],
            &memory
        ),
        0
    );
    let first = timespec(&memory, 0);
    assert!(first.1 < 1_000_000_000);
    assert_eq!(
        call(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![4, 0x1010],
            &memory
        ),
        0
    );
    assert!(timespec(&memory, 16) >= first);
    assert_eq!(
        call(
            &registry,
            "libkernel",
            "QBi7HCK03hw",
            vec![u64::MAX, 0x1000],
            &memory
        ),
        0x8002_0016
    );
    assert_eq!(
        call(&registry, "libkernel", "QBi7HCK03hw", vec![4, 0], &memory),
        0x8002_000e
    );
    assert_eq!(
        call(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0, 0x1050],
            &memory
        ),
        0x8055_0003
    );
    assert_eq!(
        call(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0x1040, 0x1050],
            &memory
        ),
        0
    );
    assert_eq!(
        call(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![1, 0x1000],
            &memory
        ),
        0
    );
    assert_eq!(
        &memory.lock().expect("language memory")[..4],
        &1u32.to_le_bytes()
    );
    assert_eq!(
        call(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![999, 0x1000],
            &memory
        ),
        0x80a1_0003
    );
}

#[test]
fn system_name_query_refuses_unsourced_ps4_output_without_writing() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let memory = Arc::new(Mutex::new(vec![0xa5; 128]));
    let args = QueryArgs {
        integers: vec![6, 0x1000, 65],
        memory: Arc::clone(&memory),
    };

    let error = registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module: "libSceSystemService",
            nid: "SsC-m-S9JTA",
            caller: 0x5225d7,
            args: &args,
        })
        .expect_err("unsourced PS4 system name must fail loudly");

    assert_eq!(error.kind, "Unimplemented");
    assert_eq!(
        error.import,
        "libSceSystemService:SsC-m-S9JTA:sceSystemServiceParamGetString"
    );
    assert!(error.detail.contains("not console-sourced"));
    assert!(
        memory
            .lock()
            .expect("system name memory")
            .iter()
            .all(|byte| *byte == 0xa5)
    );
    let trace = registry.trace().expect("system name trace");
    assert_eq!(
        trace[0].name.as_deref(),
        Some("sceSystemServiceParamGetString")
    );
    assert_eq!(trace[0].args, "i0=0x6,i1=0x1000,i2=0x41");
}

fn call(
    registry: &Registry,
    module: &str,
    nid: &str,
    integers: Vec<u64>,
    memory: &Arc<Mutex<Vec<u8>>>,
) -> u64 {
    let args = QueryArgs {
        integers,
        memory: Arc::clone(memory),
    };
    match registry
        .call(Call {
            backend: Backend::Native,
            thread: 1,
            module,
            nid,
            caller: 0x4000,
            args: &args,
        })
        .expect("query call")
    {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn timespec(memory: &Mutex<Vec<u8>>, offset: usize) -> (u64, u64) {
    let bytes = memory.lock().expect("timespec memory");
    let seconds = u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("seconds"));
    let nanos = u64::from_le_bytes(bytes[offset + 8..offset + 16].try_into().expect("nanos"));
    (seconds, nanos)
}
