use std::sync::OnceLock;

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

use crate::formats::xinput::Gamepad;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct State {
    packet: u32,
    gamepad: Gamepad,
}

#[repr(C)]
struct Vibration {
    low: u16,
    high: u16,
}

type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;
type SetState = unsafe extern "system" fn(u32, *mut Vibration) -> u32;

struct Api {
    get_state: GetState,
    set_state: Option<SetState>,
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
        // SAFETY: module is live; a library without the export leaves the motors unreachable.
        let set_state = unsafe { GetProcAddress(module, c"XInputSetState".as_ptr().cast()) }.map(
            // SAFETY: the symbol was looked up by the exact XInputSetState export name.
            |symbol| unsafe {
                std::mem::transmute::<unsafe extern "system" fn() -> isize, SetState>(symbol)
            },
        );
        return Some(Api {
            get_state,
            set_state,
            dll,
        });
    }
    None
}

/// Sets a pad's motors (0 off, 65535 full): the low-frequency one, then the high. False: the
/// pad is gone or the library has no motor call.
pub fn vibrate(user: u32, low: u16, high: u16) -> bool {
    let Some(set_state) = api().and_then(|api| api.set_state) else {
        return false;
    };
    let mut motors = Vibration { low, high };
    // SAFETY: motors points to the documented XINPUT_VIBRATION-compatible representation.
    unsafe { set_state(user, &mut motors) == 0 }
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
