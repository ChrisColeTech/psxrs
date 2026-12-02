//! A connection or sign-in callback may register and unregister callbacks itself: the check
//! holds no table lock while the title's code runs.
#![allow(clippy::expect_used)]

#[allow(dead_code)]
mod support;

use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use os::{Args, Backend, Call, GuestCall, GuestCallResult, Registry, RegistryError, Value};
use support::{fixture_memory, fixture_registry, vec_memory};

/// A library, its register, unregister and check, and the arguments of each callback call
/// after the callback's own argument is put in.
struct Library {
    module: &'static str,
    register: &'static str,
    unregister: &'static str,
    check: &'static str,
    /// The register call's arguments for a function and its argument.
    adds: fn(u64, u64) -> Vec<u64>,
    /// The id the first registration gets.
    first: u64,
    /// What a register call answers while a slot is free: NetCtl writes the id and answers 0,
    /// NP answers the id itself.
    registered: u64,
    told: fn(u64) -> [u64; 4],
}

const NET_CTL: Library = Library {
    module: "libSceNetCtl",
    register: "UJ+Z7Q+4ck0",
    unregister: "Rqm2OnZMCz0",
    check: "iQw3iQPhvUQ",
    adds: |function, argument| vec![function, argument, 0x1000],
    first: 0,
    registered: 0,
    told: |argument| [1, argument, 0, 0],
};

const NP: Library = Library {
    module: "libSceNpManager",
    register: "qQJfO8HAiaY",
    unregister: "M3wFXbYQtAA",
    check: "3Zl8BePTh9Y",
    adds: |function, argument| vec![function, argument],
    first: 1,
    registered: 1,
    told: |argument| [0x1000_0000, 1, argument, 0],
};

/// The title: each callback it is called with unregisters itself and registers the next.
struct Title {
    registry: Registry,
    library: &'static Library,
    memory: Arc<Mutex<Vec<u8>>>,
    called: Mutex<Vec<(u64, [u64; 4])>>,
}

struct Caller<'a>(&'a Title, Vec<u64>);

impl Args for Caller<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.1.get(index).copied()
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn write_memory(&self, address: u64, input: &[u8]) -> Result<(), RegistryError> {
        vec_memory::write(&self.0.memory, address, input)
    }

    fn guest_call(&self, call: GuestCall) -> Result<GuestCallResult, RegistryError> {
        let GuestCall::Function { entry, arguments } = call else {
            return Err(RegistryError::new("test", "guest call", "not a function"));
        };
        let title = self.0;
        title
            .called
            .lock()
            .expect("called")
            .push((entry, arguments));
        if entry == 0x5000 {
            let library = title.library;
            assert_eq!(title.call(library.unregister, vec![library.first]), 0);
            let added = title.call(library.register, (library.adds)(0x6000, 8));
            assert_eq!(added, library.registered);
        }
        Ok(GuestCallResult::default())
    }
}

impl Title {
    fn call(&self, nid: &str, integers: Vec<u64>) -> u64 {
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module: self.library.module,
            nid,
            caller: 0x4000,
            args: &Caller(self, integers),
        };
        match self.registry.call(call).expect("call") {
            Value::Integer(value) => value,
            Value::Float(_) => u64::MAX,
        }
    }

    fn called(&self) -> Vec<(u64, [u64; 4])> {
        std::mem::take(&mut *self.called.lock().expect("called"))
    }
}

fn check_registers_from_a_callback(library: &'static Library) {
    let title = Title {
        registry: fixture_registry(),
        library,
        memory: fixture_memory(64),
        called: Mutex::default(),
    };
    let (send, done) = channel();
    // a lock held across the callback deadlocks, so the check runs where it can be given up on
    std::thread::spawn(move || {
        let added = title.call(library.register, (library.adds)(0x5000, 7));
        assert_eq!(added, library.registered);
        assert_eq!(title.call(library.check, Vec::new()), 0);
        let first = title.called();
        assert_eq!(title.call(library.check, Vec::new()), 0);
        send.send((first, title.called())).expect("send");
    });
    let (first, second) = done
        .recv_timeout(Duration::from_secs(20))
        .expect("the check came back");
    assert_eq!(first, vec![(0x5000, (library.told)(7))]);
    assert_eq!(second, vec![(0x6000, (library.told)(8))]);
}

#[test]
fn a_net_ctl_callback_can_register_and_unregister() {
    check_registers_from_a_callback(&NET_CTL);
}

#[test]
fn a_sign_in_callback_can_register_and_unregister() {
    check_registers_from_a_callback(&NP);
}
