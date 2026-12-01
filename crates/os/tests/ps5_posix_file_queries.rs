#![allow(clippy::expect_used)]

//! The POSIX file names (`_open`, `_read`, `_close`, `lseek`, `stat`) and `_nanosleep` run the
//! registered `sceKernel*` work and fail the POSIX way: -1 with the thread's errno set.

mod support;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use os::{Args, Backend, Call, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, vec_memory};

const OPEN: &str = "6c3rCVE-fTU";
const READ: &str = "DRuBt2pvICk";
const CLOSE: &str = "NNtFaKJbPt0";
const SEEK: &str = "Oy6IpwgtYOk";
const STAT: &str = "E6ao34wPw+U";
const NANOSLEEP: &str = "NhpspxdjEKU";
const PATH: u64 = 0x1100;
const BUFFER: u64 = 0x1200;

/// Guest memory at 0x1000 with the thread pointer there too, so errno is at 0x1030.
struct ThreadArgs {
    integers: Vec<u64>,
    memory: Arc<Mutex<Vec<u8>>>,
}

impl Args for ThreadArgs {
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
        vec_memory::read(&self.memory, address, output)
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.memory, address, input)
    }

    fn thread_pointer(&self) -> Option<u64> {
        Some(0x1000)
    }
}

fn call(
    registry: &Registry,
    memory: &Arc<Mutex<Vec<u8>>>,
    module: &str,
    nid: &str,
    integers: Vec<u64>,
) -> u64 {
    let args = ThreadArgs {
        integers,
        memory: Arc::clone(memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module,
        nid,
        caller: 0x4000,
        args: &args,
    };
    match registry.call(call).expect("call") {
        Value::Integer(value) => value,
        Value::Float(value) => value.to_bits(),
    }
}

fn errno(memory: &Mutex<Vec<u8>>) -> u32 {
    u32::from_le_bytes(
        memory.lock().expect("memory")[0x30..0x34]
            .try_into()
            .expect("errno"),
    )
}

fn put(memory: &Mutex<Vec<u8>>, at: u64, bytes: &[u8]) {
    let start = (at - 0x1000) as usize;
    memory.lock().expect("memory")[start..start + bytes.len()].copy_from_slice(bytes);
}

fn app0(test: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("psxrs-ps5-posix-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).expect("app0");
    std::fs::write(root.join("data.bin"), b"0123456789").expect("file");
    root
}

#[test]
fn the_posix_names_read_a_file_and_fail_with_errno() {
    let root = app0("read");
    let mut registry = fixture_registry();
    os::register_files(&mut registry, os::Vfs::new(root.clone())).expect("files");
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    let memory = fixture_memory(0x400);
    put(&memory, PATH, b"/app0/data.bin\0");
    for library in ["libkernel", "libScePosix"] {
        let fd = call(&registry, &memory, library, OPEN, vec![PATH, 0, 0]);
        assert!((3..16).contains(&fd), "{library}: {fd:#x}");
        assert_eq!(call(&registry, &memory, library, SEEK, vec![fd, 6, 0]), 6);
        assert_eq!(
            call(&registry, &memory, library, READ, vec![fd, BUFFER, 16]),
            4
        );
        assert_eq!(&memory.lock().expect("memory")[0x200..0x204], b"6789");
        assert_eq!(call(&registry, &memory, library, CLOSE, vec![fd]), 0);
        // A closed descriptor: -1 and errno EBADF (9), not the 0x80020009 of the sce form.
        assert_eq!(call(&registry, &memory, library, CLOSE, vec![fd]), u64::MAX);
        assert_eq!(errno(&memory), 9);
        assert_eq!(
            call(&registry, &memory, library, STAT, vec![PATH, BUFFER]),
            0
        );
        assert_eq!(memory.lock().expect("memory")[0x200 + 72], 10);
    }
    put(&memory, PATH, b"/app0/missing.bin\0");
    assert_eq!(
        call(&registry, &memory, "libkernel", OPEN, vec![PATH, 0, 0]),
        u64::MAX
    );
    assert_eq!(errno(&memory), 2);
    assert_eq!(
        call(&registry, &memory, "libScePosix", STAT, vec![PATH, BUFFER]),
        u64::MAX
    );
    assert_eq!(errno(&memory), 2);
    std::fs::remove_dir_all(root).expect("remove");
}

/// The names without an underscore, and the two calls that take a descriptor.
#[test]
fn the_plain_names_open_stat_and_close_a_file() {
    let root = app0("plain");
    let mut registry = fixture_registry();
    os::register_files(&mut registry, os::Vfs::new(root.clone())).expect("files");
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    let memory = fixture_memory(0x400);
    put(&memory, PATH, b"/app0/data.bin\0");
    let posix = |nid, arguments| call(&registry, &memory, "libScePosix", nid, arguments);
    let fd = posix("wuCroIGjt2g", vec![PATH, 0, 0]);
    assert!((3..16).contains(&fd), "{fd:#x}");
    assert_eq!(posix("mqQMh1zPPT8", vec![fd, BUFFER]), 0);
    assert_eq!(memory.lock().expect("memory")[0x200 + 72], 10);
    // `/app0` takes no writes: the file keeps its size.
    assert_eq!(posix("ih4CD9-gghM", vec![fd, 4]), u64::MAX);
    assert_ne!(errno(&memory), 0);
    let size = std::fs::metadata(root.join("data.bin"))
        .expect("file")
        .len();
    assert_eq!(size, 10);
    assert_eq!(posix("bY-PO6JhzhQ", vec![fd]), 0);
    for (nid, arguments) in [
        ("bY-PO6JhzhQ", vec![fd]),
        ("mqQMh1zPPT8", vec![fd, BUFFER]),
        ("ih4CD9-gghM", vec![fd, 4]),
    ] {
        put(&memory, 0x1030, &[0; 4]);
        assert_eq!(posix(nid, arguments), u64::MAX, "{nid}");
        assert_eq!(errno(&memory), 9, "{nid}");
    }
    std::fs::remove_dir_all(root).expect("remove");
}

/// A path that is not text stops the run, and the stop shows its bytes.
#[test]
fn a_refused_path_is_shown() {
    let root = app0("refused");
    let mut registry = fixture_registry();
    os::register_files(&mut registry, os::Vfs::new(root.clone())).expect("files");
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    let memory = fixture_memory(0x400);
    put(&memory, PATH, b"/app0/a\xe9b.bin\0after");
    let args = ThreadArgs {
        integers: vec![PATH, 0, 0],
        memory: Arc::clone(&memory),
    };
    let call = Call {
        backend: Backend::Native,
        thread: 1,
        module: "libkernel",
        nid: OPEN,
        caller: 0x4000,
        args: &args,
    };
    let error = registry.call(call).expect_err("not text");
    let expected = "from index 7: \"/app0/a\\xe9b.bin\"";
    assert!(error.detail.ends_with(expected), "{error}");
    std::fs::remove_dir_all(root).expect("remove");
}

#[test]
fn nanosleep_keeps_its_posix_result_under_the_underscore_name() {
    let mut registry = fixture_registry();
    os::register_ps5(&mut registry, Vec::new()).expect("ps5");
    let memory = fixture_memory(0x400);
    // One millisecond: {0 s, 1_000_000 ns}.
    put(&memory, BUFFER, &0u64.to_le_bytes());
    put(&memory, BUFFER + 8, &1_000_000u64.to_le_bytes());
    assert_eq!(
        support::query(&registry, "libkernel", NANOSLEEP, vec![BUFFER, 0], &memory),
        0
    );
    assert_eq!(
        call(&registry, &memory, "libkernel", NANOSLEEP, vec![0, 0]),
        u64::MAX
    );
    assert_eq!(errno(&memory), 22);
    // Without the file family no file alias is registered: the names stay unknown imports.
    assert!(!registry.contains("libkernel", OPEN));
}
