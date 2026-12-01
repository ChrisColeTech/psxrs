//! The shell's pad, read the way a title reads it: `scePadInit`, `scePadOpen`, then
//! `scePadReadState` through the registry into a small guest memory of its own, and the result
//! as one line. This is what proves the window's input reaches the guest's pad data without a
//! title running.

use std::sync::Mutex;

use os::{Args, Backend, Call, Registry, RegistryError, Value};

use crate::cli::pad_route::PadRoute;
use crate::constants::pad;

/// Where the view's one buffer sits in its guest memory.
const BUFFER: u64 = 0x1000;

struct ViewArgs<'a> {
    integers: &'a [u64],
    memory: &'a Mutex<Vec<u8>>,
}

impl Args for ViewArgs<'_> {
    fn integer(&self, index: usize) -> Option<u64> {
        self.integers.get(index).copied()
    }

    fn xmm(&self, _index: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _index: usize) -> Option<u64> {
        None
    }

    fn write_memory(&self, address: u64, bytes: &[u8]) -> Result<(), RegistryError> {
        let outside = || RegistryError::new("pad view", "write", format!("{address:#x}"));
        let start = usize::try_from(address.wrapping_sub(BUFFER)).map_err(|_| outside())?;
        let mut memory = self.memory.lock().map_err(|_| outside())?;
        let end = start.saturating_add(bytes.len());
        memory
            .get_mut(start..end)
            .ok_or_else(outside)?
            .copy_from_slice(bytes);
        Ok(())
    }
}

pub struct PadView {
    registry: Registry,
    memory: Mutex<Vec<u8>>,
}

impl PadView {
    /// Registers `libScePad` over the route's pad and opens the standard port.
    pub fn open(route: &PadRoute) -> Result<Self, String> {
        let mut registry = Registry::default();
        os::register_pad(&mut registry, route.pad()).map_err(|error| error.to_string())?;
        let view = Self {
            registry,
            memory: Mutex::new(vec![0; pad::DATA_BYTES]),
        };
        view.call(pad::INIT, &[])?;
        let handle = view.call(pad::OPEN, &[pad::USER, pad::PORT_STANDARD, 0, 0])?;
        if handle != 1 {
            return Err(format!("scePadOpen answered {handle:#x}"));
        }
        Ok(view)
    }

    fn call(&self, nid: &str, integers: &[u64]) -> Result<u64, String> {
        let args = ViewArgs {
            integers,
            memory: &self.memory,
        };
        let call = Call {
            backend: Backend::Lift,
            thread: 1,
            module: pad::LIBRARY,
            nid,
            caller: 0,
            args: &args,
        };
        match self.registry.call(call) {
            Ok(Value::Integer(value)) => Ok(value),
            Ok(Value::Float(value)) => Err(format!("{nid} answered a float {value}")),
            Err(error) => Err(error.to_string()),
        }
    }

    /// `scePadReadState`'s data, in words.
    pub fn line(&self) -> String {
        let read = self.call(pad::READ_STATE, &[1, BUFFER]);
        let data = match (read, self.memory.lock()) {
            (Ok(0), Ok(memory)) => memory.clone(),
            (Ok(code), _) => return format!("{} {code:#x}", pad::UNREADABLE),
            (Err(error), _) => return format!("{} {error}", pad::UNREADABLE),
        };
        let buttons = u32::from_le_bytes([data[0], data[1], data[2], data[3]]);
        let word = |at: usize| u16::from_le_bytes([data[at], data[at + 1]]);
        let touch = if data[pad::TOUCH_COUNT] == 0 {
            pad::NO_TOUCH.to_owned()
        } else {
            format!("{},{}", word(pad::TOUCH_FIRST), word(pad::TOUCH_FIRST + 2))
        };
        pad::LINE
            .replace("{buttons}", &format!("{buttons:08x}"))
            .replace("{lx}", &data[4].to_string())
            .replace("{ly}", &data[5].to_string())
            .replace("{rx}", &data[6].to_string())
            .replace("{ry}", &data[7].to_string())
            .replace("{l2}", &data[8].to_string())
            .replace("{r2}", &data[9].to_string())
            .replace("{touch}", &touch)
    }
}
