use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

use crate::formats::xinput::Gamepad;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    gamepad: Gamepad,
}

type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;

struct Api {
    get_state: GetState,
    dll: &'static str,
}

fn api() -> Option<&'static Api> {
    static API: OnceLock<Option<Api>> = OnceLock::new();
    API.get_or_init(load).as_ref()
}

fn load() -> Option<Api> {
    for (dll, bytes) in [
        ("xinput1_4.dll", b"xinput1_4.dll\0".as_slice()),
        ("xinput1_3.dll", b"xinput1_3.dll\0".as_slice()),
        ("xinput9_1_0.dll", b"xinput9_1_0.dll\0".as_slice()),
    ] {
        // SAFETY: bytes is NUL-terminated and the loaded XInput module remains loaded for process life.
        let module = unsafe { LoadLibraryA(bytes.as_ptr()) };
        if module.is_null() {
            continue;
        }
        // SAFETY: module is live and the symbol has XInputGetState's documented ABI.
        let Some(symbol) = (unsafe { GetProcAddress(module, c"XInputGetState".as_ptr().cast()) })
        else {
            continue;
        };
        // SAFETY: the symbol was looked up by the exact XInputGetState export name.
        let get_state = unsafe {
            std::mem::transmute::<unsafe extern "system" fn() -> isize, GetState>(symbol)
        };
        return Some(Api { get_state, dll });
    }
    None
}

pub fn state(user: u32) -> Option<Gamepad> {
    let api = api()?;
    let mut state = State::default();
    // SAFETY: state points to the documented XINPUT_STATE-compatible representation.
    (unsafe { (api.get_state)(user, &mut state) } == 0).then_some(state.gamepad)
}

pub fn backend() -> Option<&'static str> {
    api().map(|api| api.dll)
}
