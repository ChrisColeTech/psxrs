#![allow(clippy::expect_used)]

use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};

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
        Some(0x1020)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        match call {
            GuestCall::Current => Ok(GuestCallResult {
                thread: 0x1020,
                value: 0,
            }),
            _ => Err(RegistryError::new(
                "test guest call",
                "operation",
                "invalid",
            )),
        }
    }
}

#[test]
fn sourced_startup_mutex_sequence_and_named_trap() {
    let mut registry = Registry::default();
    os::register_startup(&mut registry, 0x0001_2000_0000).expect("register startup");
    let memory = Arc::new(Mutex::new(vec![0; 256]));
    assert_eq!(call(&registry, "F8bUHwAG284", vec![0x1000], &memory), 0);
    assert_eq!(call(&registry, "iMp8QpE+XO4", vec![0x1000, 2], &memory), 0);
    assert_eq!(call(&registry, "1FGvU0i9saQ", vec![0x1000, 1], &memory), 0);
    assert_eq!(
        call(&registry, "cmo1RIYva9o", vec![0x1008, 0x1000, 0], &memory,),
        0
    );
    assert_eq!(call(&registry, "9UK1vLZQft4", vec![0x1008], &memory), 0);
    assert_eq!(call(&registry, "tn3VlD0hG60", vec![0x1008], &memory), 0);
    assert_eq!(call(&registry, "aI+OeCz8xrQ", Vec::new(), &memory), 0x1020);
    assert_eq!(call(&registry, "9BcDykPmo1I", Vec::new(), &memory), 0x1050);
    assert_eq!(call(&registry, "QBi7HCK03hw", vec![4, 0x1010], &memory), 0);
    let first_clock = read_timespec(&memory, 16);
    assert!(first_clock.1 < 1_000_000_000);
    assert_eq!(call(&registry, "QBi7HCK03hw", vec![4, 0x1020], &memory), 0);
    assert!(read_timespec(&memory, 32) >= first_clock);
    assert_eq!(
        call(&registry, "QBi7HCK03hw", vec![u64::MAX, 0x1010], &memory),
        0x8002_0016
    );
    assert_eq!(
        call(&registry, "QBi7HCK03hw", vec![4, 0], &memory),
        0x8002_000e
    );

    let tls_memory = Arc::new(Mutex::new(vec![0; 64]));
    {
        let mut bytes = tls_memory.lock().expect("TLS memory");
        bytes[0..8].copy_from_slice(&1u64.to_le_bytes());
        bytes[8..16].copy_from_slice(&0x18u64.to_le_bytes());
        bytes[0x28..0x30].copy_from_slice(&0x1030u64.to_le_bytes());
        bytes[0x38..0x40].copy_from_slice(&0x1080u64.to_le_bytes());
    }
    assert_eq!(
        call(&registry, "vNe1w4diLCs", vec![0x1000], &tls_memory),
        0x1098
    );
    {
        let mut bytes = tls_memory.lock().expect("TLS memory");
        bytes[0..8].copy_from_slice(&0u64.to_le_bytes());
    }
    assert_eq!(
        call(&registry, "vNe1w4diLCs", vec![0x1000], &tls_memory),
        0x1038
    );
    assert_eq!(call_sysmodule(&registry, "g8cM39EUZ6o", 0xa4, &memory), 0);
    assert_eq!(call_sysmodule(&registry, "eR2bZFAAU0Q", 0xa4, &memory), 0);
    assert_eq!(
        call_sysmodule(&registry, "eR2bZFAAU0Q", 0xa4, &memory),
        0x805a_1001
    );
    assert_eq!(
        call_sysmodule(&registry, "g8cM39EUZ6o", 0, &memory),
        0x805a_1000
    );
    assert_eq!(
        call_module(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0, 0x1050],
            &memory,
        ),
        0x8055_0003
    );
    assert_eq!(
        call_module(
            &registry,
            "libSceNpManager",
            "Ec63y59l9tw",
            vec![0x1040, 0x1050],
            &memory,
        ),
        0
    );
    assert_eq!(
        call_module(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![1, 0x1000],
            &memory,
        ),
        0
    );
    assert_eq!(
        &memory.lock().expect("language memory")[..4],
        &1u32.to_le_bytes()
    );
    assert_eq!(
        call_module(
            &registry,
            "libSceSystemService",
            "fZo48un7LK4",
            vec![999, 0x1000],
            &memory,
        ),
        0x80a1_0003
    );
    {
        let mut bytes = memory.lock().expect("copy memory");
        bytes[32..36].copy_from_slice(b"copy");
    }
    assert_eq!(
        call_module(
            &registry,
            "libSceLibcInternal",
            "Q3VBxCXhUHs",
            vec![0x1010, 0x1020, 4],
            &memory,
        ),
        0x1010
    );
    assert_eq!(&memory.lock().expect("copied memory")[16..20], b"copy");
    assert_eq!(
        call_module(
            &registry,
            "libSceLibcInternal",
            "8zTFvBIAIN8",
            vec![0x1018, 0x5a, 4],
            &memory,
        ),
        0x1018
    );
    assert_eq!(&memory.lock().expect("filled memory")[24..28], b"ZZZZ");

    let rw_memory = Arc::new(Mutex::new(vec![0; 16]));
    assert_eq!(
        call(&registry, "6ULAa0fq4jA", vec![0x1000, 0], &rw_memory),
        0
    );
    assert_eq!(call(&registry, "Ox9i0c7L5w0", vec![0x1000], &rw_memory), 0);
    assert_eq!(
        call(&registry, "bIHoZCTomsI", vec![0x1000], &rw_memory),
        0x8002_0010
    );
    assert_eq!(call(&registry, "+L98PIbGttk", vec![0x1000], &rw_memory), 0);
    assert_eq!(call(&registry, "mqdNorrB+gI", vec![0x1000], &rw_memory), 0);
    assert_eq!(
        call(&registry, "XD3mDeybCnk", vec![0x1000], &rw_memory),
        0x8002_0010
    );
    assert_eq!(call(&registry, "+L98PIbGttk", vec![0x1000], &rw_memory), 0);
    assert_eq!(call(&registry, "BB+kb08Tl9A", vec![0x1000], &rw_memory), 0);

    let attr_memory = Arc::new(Mutex::new(vec![0; 32]));
    assert_eq!(
        call(&registry, "nsYoNRywwNg", vec![0x1000], &attr_memory),
        0
    );
    assert_eq!(
        call(&registry, "-Wreprtu0Qs", vec![0x1000, 1], &attr_memory),
        0
    );
    assert_eq!(
        call(&registry, "eXbUSpEaTsA", vec![0x1000, 0], &attr_memory),
        0
    );
    attr_memory.lock().expect("schedule memory")[16..20].copy_from_slice(&256i32.to_le_bytes());
    assert_eq!(
        call(&registry, "DzES9hQF4f4", vec![0x1000, 0x1010], &attr_memory),
        0
    );
    assert_eq!(
        call(&registry, "UTXzJbWhhTE", vec![0x1000, 0x4000], &attr_memory),
        0
    );
    assert_eq!(
        call(&registry, "62KCwEMmzcM", vec![0x1000], &attr_memory),
        0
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
    call_module(registry, "libkernel", nid, integers, memory)
}

fn call_module(
    registry: &Registry,
    module: &str,
    nid: &str,
    integers: Vec<u64>,
    memory: &Arc<Mutex<Vec<u8>>>,
) -> u64 {
    let args = MemoryArgs {
        integers,
        memory: Arc::clone(memory),
    };
    let result = registry
        .call(Call {
            backend: Backend::Native,
            thread: 0,
            module,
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

fn call_sysmodule(registry: &Registry, nid: &str, id: u64, memory: &Arc<Mutex<Vec<u8>>>) -> u64 {
    call_module(registry, "libSceSysmodule", nid, vec![id], memory)
}

fn memory_error(address: u64) -> RegistryError {
    RegistryError::new("test memory", format!("{address:#x}"), "outside fixture")
}

fn read_timespec(memory: &Mutex<Vec<u8>>, offset: usize) -> (u64, u64) {
    let bytes = memory.lock().expect("timespec memory");
    let seconds = u64::from_le_bytes(bytes[offset..offset + 8].try_into().expect("seconds"));
    let nanos = u64::from_le_bytes(bytes[offset + 8..offset + 16].try_into().expect("nanos"));
    (seconds, nanos)
}
