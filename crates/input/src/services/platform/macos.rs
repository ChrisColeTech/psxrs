//! The GameController + IOHID pad adapter's C-ABI table (docs/13 §4.3/§4.5): opaque data and
//! one function-pointer table the adapter defines, consumed here as safe methods. `unsafe` stays
//! here, in `services/platform`; the monitor sources see safe wrappers only.

use std::ffi::{c_char, c_int};

/// The adapter's error codes (`psxrs_input.h`); 0 is success, `ERR_EMPTY` means "read again later".
const OK: c_int = 0;
const ERR_EMPTY: c_int = 2;

/// One controller's buttons, sticks and triggers (`PsxrsGamepadState`), and one Sony raw-report
/// device (`PsxrsHidDevice`), as the adapter fills them.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Gamepad {
    pub buttons: u32,
    pub left_x: f32,
    pub left_y: f32,
    pub right_x: f32,
    pub right_y: f32,
    pub left_trigger: f32,
    pub right_trigger: f32,
    pub name: [c_char; 64],
}

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct HidDevice {
    pub location: u64,
    pub vendor_id: u16,
    pub product_id: u16,
    pub name: [c_char; 64],
}

impl Default for Gamepad {
    fn default() -> Self {
        Self {
            buttons: 0,
            left_x: 0.0,
            left_y: 0.0,
            right_x: 0.0,
            right_y: 0.0,
            left_trigger: 0.0,
            right_trigger: 0.0,
            name: [0; 64],
        }
    }
}

impl Default for HidDevice {
    fn default() -> Self {
        Self {
            location: 0,
            vendor_id: 0,
            product_id: 0,
            name: [0; 64],
        }
    }
}

/// The adapter's whole surface (`PsxrsInputTable`), as function pointers.
#[repr(C)]
pub struct InputTable {
    gc_count: unsafe extern "C" fn(*mut c_int) -> c_int,
    gc_state: unsafe extern "C" fn(c_int, *mut Gamepad) -> c_int,
    gc_generation: unsafe extern "C" fn(*mut c_int) -> c_int,
    iohid_start: unsafe extern "C" fn() -> c_int,
    iohid_count: unsafe extern "C" fn(*mut c_int) -> c_int,
    iohid_device: unsafe extern "C" fn(c_int, *mut HidDevice) -> c_int,
    iohid_read: unsafe extern "C" fn(u64, *mut u8, usize, *mut usize) -> c_int,
    iohid_write: unsafe extern "C" fn(u64, *const u8, usize) -> c_int,
    iohid_stop: unsafe extern "C" fn(),
}

unsafe extern "C" {
    fn psxrs_input_table() -> *const InputTable;
}

/// The adapter's one table, never null.
pub fn table() -> &'static InputTable {
    // SAFETY: psxrs_input_table returns a pointer to the adapter's static table, never null.
    unsafe { &*psxrs_input_table() }
}

impl Gamepad {
    /// The controller's `vendorName`, up to the first NUL byte.
    pub fn name(&self) -> String {
        read_name(&self.name)
    }
}

impl HidDevice {
    /// The device's product string, up to the first NUL byte.
    pub fn name(&self) -> String {
        read_name(&self.name)
    }
}

fn read_name(bytes: &[c_char; 64]) -> String {
    let length = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    bytes[..length]
        .iter()
        .map(|byte| *byte as u8 as char)
        .collect()
}

/// The number of connected GameController controllers.
pub fn gc_count() -> usize {
    let mut count = 0;
    // SAFETY: count points to writable storage the adapter fills with the controller count.
    let result = unsafe { (table().gc_count)(&mut count) };
    if result == OK {
        count.unsigned_abs() as usize
    } else {
        0
    }
}

/// One controller's state, or None for a bad index or a controller without an extended profile.
pub fn gc_state(index: usize) -> Option<Gamepad> {
    let mut state = Gamepad::default();
    // SAFETY: state points to writable storage the adapter fills, sized to match `Gamepad`.
    let result = unsafe { (table().gc_state)(index as c_int, &mut state) };
    (result == OK).then_some(state)
}

/// The connect/disconnect counter; the source compares it to rescan on arrival or removal.
pub fn gc_generation() -> i32 {
    let mut generation = 0;
    // SAFETY: generation points to writable storage the adapter fills with its counter.
    let result = unsafe { (table().gc_generation)(&mut generation) };
    if result == OK { generation } else { 0 }
}

/// Starts the IOHID capture thread. A failure means the pad simply is not read (no stub).
pub fn iohid_start() -> bool {
    // SAFETY: a plain entry; it starts the adapter's own thread and returns an error code.
    unsafe { (table().iohid_start)() == OK }
}

/// The number of Sony (vendor 0x054c) raw-report devices the manager sees.
pub fn iohid_count() -> usize {
    let mut count = 0;
    // SAFETY: count points to writable storage the adapter fills.
    let result = unsafe { (table().iohid_count)(&mut count) };
    if result == OK {
        count.unsigned_abs() as usize
    } else {
        0
    }
}

/// One Sony device, or None for a bad index.
pub fn iohid_device(index: usize) -> Option<HidDevice> {
    let mut device = HidDevice::default();
    // SAFETY: device points to writable storage the adapter fills, sized to match `HidDevice`.
    let result = unsafe { (table().iohid_device)(index as c_int, &mut device) };
    (result == OK).then_some(device)
}

/// The next queued raw input report for `location`, or None when none is queued.
pub fn iohid_read(location: u64, buffer: &mut [u8]) -> Option<usize> {
    let mut length = 0usize;
    // SAFETY: buffer is writable storage of `buffer.len()` bytes; the adapter copies at most that.
    let result =
        unsafe { (table().iohid_read)(location, buffer.as_mut_ptr(), buffer.len(), &mut length) };
    match result {
        OK => Some(length),
        ERR_EMPTY => None,
        _ => None,
    }
}

/// Sends one raw output report (motors/light). False: not sent (the pad is gone or busy).
pub fn iohid_write(location: u64, report: &[u8]) -> bool {
    // SAFETY: report is live for the call and the adapter reads exactly its length.
    unsafe { (table().iohid_write)(location, report.as_ptr(), report.len()) == OK }
}

/// Stops the capture thread; called when the monitor ends.
pub fn iohid_stop() {
    // SAFETY: the adapter joins its own thread on stop.
    unsafe { (table().iohid_stop)() };
}
