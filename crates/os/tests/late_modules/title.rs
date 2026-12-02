use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use os::late_modules::{LoadGate, LoadableModule, register_late_modules};
use os::{
    Args, Backend, Call, GuestCall, GuestCallResult, ModuleRecord, Registry, RegistryError, Value,
};

use crate::vec_memory;

pub const LOAD: &str = "wzvqT4UqKX8";
pub const STOP: &str = "QKd0qM58Qes";
pub const DLSYM: &str = "LwG8g3niqwA";
pub const NO_ENTRY: u64 = 0x8002_0002;
pub const NO_SUCH: u64 = 0x8002_0003;
pub const MAIN: u64 = 1;
/// The handles of the two late modules, whose paths are at `PATH_A` and `PATH_B`.
pub const A: u64 = 2;
pub const B: u64 = 3;
pub const PATH_A: u64 = 0x1200;
pub const PATH_B: u64 = 0x1280;
/// For any other text.
pub const TEXT: u64 = 0x1300;
pub const RESULT: u64 = 0x1400;
pub const OUT: u64 = 0x1408;
/// The slots that import a function and an object from A, and what each holds without it.
pub const SLOTS: [(u64, u64); 2] = [(0x1100, 0x7fff_0000_0000_0007), (0x1108, 0x7_f000_0000)];
/// What the two hold once A is loaded.
pub const BOUND: [u64; 2] = [0xa200, 0xa310];
pub const A_START: u64 = 0xa000;
pub const A_STOP: u64 = 0xa100;
pub const B_START: u64 = 0xb000;

/// What a start or stop routine does, given its thread and its address.
type Routine =
    Box<dyn Fn(&Arc<Title>, u64, u64) -> Result<u64, RegistryError> + Send + Sync + 'static>;

pub struct Title {
    pub registry: Registry,
    memory: Arc<Mutex<Vec<u8>>>,
    routine: Routine,
    threads: AtomicU64,
    /// Each routine that was called, with its arguments.
    pub runs: Mutex<Vec<(u64, [u64; 4])>>,
    root: PathBuf,
}

impl Drop for Title {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn late(path: &str, start: u64, gate: LoadGate) -> LoadableModule {
    LoadableModule {
        path: path.to_owned(),
        late: true,
        start: Some(start),
        stop: Some(start + 0x100),
        gate,
        ..LoadableModule::default()
    }
}

fn list(gate: LoadGate) -> Vec<LoadableModule> {
    let export = |nid: &str, address| (nid.to_owned(), address);
    let main = LoadableModule {
        path: "eboot.bin".to_owned(),
        main: true,
        exports: vec![export("BaOKcng8g88", 0x40_0100)], // module_start
        ..LoadableModule::default()
    };
    let libc = LoadableModule {
        path: "sce_module/libc.prx".to_owned(),
        exports: vec![export("H2e8t5ScQGc", 0x50_0100)], // __cxa_finalize
        ..LoadableModule::default()
    };
    let bound = SLOTS.iter().zip(BOUND);
    let a = LoadableModule {
        // puts; and printf, in two libraries at two addresses
        exports: vec![
            export("YQ0navp+YIc", 0xa200),
            export("hcuQgD53UxM", 0xa210),
            export("hcuQgD53UxM", 0xa220),
        ],
        slots: bound.map(|((slot, _), value)| (*slot, value)).collect(),
        ..late("Media/a.prx", A_START, gate)
    };
    let refused = LoadableModule {
        refused: Some("its init array is not empty".to_owned()),
        ..late("Media/refused.prx", 0xc000, LoadGate::closed())
    };
    let b = late("Media/b.prx", B_START, LoadGate::closed());
    vec![main, libc, a, b, refused]
}

impl Title {
    pub fn new(
        name: &str,
        routine: impl Fn(&Arc<Title>, u64, u64) -> Result<u64, RegistryError> + Send + Sync + 'static,
    ) -> Arc<Self> {
        let root = std::env::temp_dir().join(format!("psxrs-load-{}-{name}", std::process::id()));
        std::fs::create_dir_all(root.join("Media")).expect("folder");
        std::fs::write(root.join("Media/text.prx"), b"a text file").expect("text");
        let mut module = vec![0u8; 0x40];
        module[..5].copy_from_slice(b"\x7fELF\x02");
        module[0x10..0x14].copy_from_slice(&[0x18, 0xfe, 0x3e, 0]);
        std::fs::write(root.join("Media/unbuilt.prx"), module).expect("module");
        let mut registry = Registry::default();
        let kernel = os::register_kernel(&mut registry, 0x1000_0000).expect("kernel");
        let gate = LoadGate::closed();
        let record = ModuleRecord {
            segments: vec![(A_START, 0x1000, 5)],
            gate: gate.clone(),
            ..ModuleRecord::default()
        };
        os::register_modules(&mut registry, vec![record]).expect("queries");
        let vfs = os::Vfs::new(root.clone());
        register_late_modules(&mut registry, &kernel, vfs, list(gate)).expect("calls");
        let title = Arc::new(Self {
            registry,
            memory: Arc::new(Mutex::new(vec![0; 0x1000])),
            routine: Box::new(routine),
            threads: AtomicU64::new(MAIN),
            runs: Mutex::default(),
            root,
        });
        title.text(PATH_A, "/app0/Media/a.prx");
        title.text(PATH_B, "/app0/Media/b.prx");
        for (slot, value) in SLOTS {
            vec_memory::write(&title.memory, slot, &value.to_le_bytes()).expect("slot");
        }
        title
    }

    pub fn text(&self, at: u64, text: &str) -> u64 {
        let bytes = [text.as_bytes(), &[0]].concat();
        vec_memory::write(&self.memory, at, &bytes).expect("text");
        at
    }

    pub fn word(&self, at: u64) -> u64 {
        let mut bytes = [0; 8];
        vec_memory::read(&self.memory, at, &mut bytes).expect("word");
        u64::from_le_bytes(bytes)
    }

    pub fn set(&self, at: u64, value: u64) {
        vec_memory::write(&self.memory, at, &value.to_le_bytes()).expect("set");
    }

    pub fn slots(&self) -> [u64; 2] {
        SLOTS.map(|(slot, _)| self.word(slot))
    }

    /// Whether the module queries report A.
    pub fn reported(self: &Arc<Self>) -> bool {
        let found = self.call(MAIN, "f7KBOafysXo", &[A_START + 8, 0, 0x1600]);
        found.expect("query") == 0
    }

    pub fn call(
        self: &Arc<Self>,
        thread: u64,
        nid: &str,
        integers: &[u64],
    ) -> Result<u64, RegistryError> {
        let args = Caller(Arc::clone(self), thread, integers.to_vec());
        let answer = self.registry.call(Call {
            backend: Backend::Lift,
            thread,
            module: "libkernel",
            nid,
            caller: 0,
            args: &args,
        });
        answer.map(|value| match value {
            Value::Integer(value) => value,
            Value::Float(value) => value.to_bits(),
        })
    }

    /// Loads the module whose path is at `path`, without arguments or a result.
    pub fn load(self: &Arc<Self>, thread: u64, path: u64) -> Result<u64, RegistryError> {
        self.call(thread, LOAD, &[path, 0, 0, 0, 0, 0])
    }

    /// A thread the title makes.
    pub fn create_thread(self: &Arc<Self>) -> u64 {
        let made = self.call(MAIN, "6UgtwV+0zb4", &[OUT, 0, 0x40_0000, 0, 0]);
        assert_eq!(made.expect("create"), 0);
        self.word(OUT)
    }

    pub fn starts(&self) -> Vec<u64> {
        let runs = self.runs.lock().expect("runs");
        runs.iter().map(|(entry, _)| *entry).collect()
    }
}

struct Caller(Arc<Title>, u64, Vec<u64>);

impl Args for Caller {
    fn integer(&self, index: usize) -> Option<u64> {
        self.2.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        vec_memory::read(&self.0.memory, address, bytes)
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0.memory, address, bytes)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let next = || self.0.threads.fetch_add(1, Ordering::SeqCst) + 1;
        let (thread, value) = match call {
            GuestCall::Current => (self.1, 0),
            GuestCall::Spawn(_) => (next(), 0),
            GuestCall::Function { entry, arguments } => {
                let mut runs = self.0.runs.lock().expect("runs");
                runs.push((entry, arguments));
                drop(runs);
                // As from the runner, the answer does not say which thread it was.
                (0, (self.0.routine)(&self.0, next(), entry)?)
            }
            other => {
                let what = format!("{other:?}");
                return Err(RegistryError::new("test", "unexpected guest call", what));
            }
        };
        Ok(GuestCallResult { thread, value })
    }
}
