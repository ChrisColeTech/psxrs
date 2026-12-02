//! The guest process: one reservation with `MEM_WRITE_WATCH` (as the runner's `reserve_guest`
//! would make it), the watched area committed at its start, and writer threads storing into it
//! until the host says stop.

use std::ffi::c_void;
use std::sync::atomic::Ordering;
use std::time::Instant;

use crate::kinds::{self, Random};
use crate::shared::{self, COMMAND_RESET, COMMAND_STORE, COMMAND_TOUCH, Control};
use crate::sys;

/// `guest <id> <reservation bytes> <area bytes>`.
pub fn main(arguments: &[String]) -> i32 {
    let number = |at: usize| arguments.get(at).and_then(|text| text.parse::<u64>().ok());
    let (Some(id), Some(reserve), Some(area)) = (number(0), number(1), number(2)) else {
        eprintln!("guest: needs <id> <reservation bytes> <area bytes>");
        return 2;
    };
    let Some(control) = shared::map(id as u32, false) else {
        eprintln!("guest: no section");
        return 3;
    };
    let started = Instant::now();
    // SAFETY: a new reservation anywhere; nothing else uses it.
    let base = unsafe {
        sys::VirtualAlloc(
            std::ptr::null_mut(),
            reserve as usize,
            if control.plain.load(Ordering::SeqCst) == 1 {
                sys::MEM_RESERVE
            } else {
                sys::MEM_RESERVE | sys::MEM_WRITE_WATCH
            },
            sys::PAGE_READWRITE,
        )
    };
    control
        .reserve_ns
        .store(started.elapsed().as_nanos() as u64, Ordering::SeqCst);
    // SAFETY: the area is inside the reservation just made.
    let committed = !base.is_null()
        && unsafe {
            !sys::VirtualAlloc(base, area as usize, sys::MEM_COMMIT, sys::PAGE_READWRITE).is_null()
        };
    if !committed {
        // SAFETY: reads the calling thread's last error.
        eprintln!("guest: reserve or commit failed, error {}", unsafe {
            sys::GetLastError()
        });
        control.area.store(u64::MAX, Ordering::SeqCst);
        return 4;
    }
    let base = base as u64;
    control.area_size.store(area, Ordering::SeqCst);
    let writers = control.writers.load(Ordering::SeqCst) as usize;
    let handles: Vec<_> = (0..writers)
        .map(|index| std::thread::spawn(move || write(control, base, area, index)))
        .collect();
    control.area.store(base, Ordering::SeqCst);
    while control.quit.load(Ordering::SeqCst) == 0 {
        let command = control.command.swap(0, Ordering::SeqCst);
        if command == 0 {
            std::hint::spin_loop();
            continue;
        }
        let argument = control.argument.load(Ordering::SeqCst);
        let faults = sys::page_faults();
        control
            .result
            .store(serve(command, argument, base, area), Ordering::SeqCst);
        control
            .faults
            .store(sys::page_faults() - faults, Ordering::SeqCst);
        control.done.store(1, Ordering::SeqCst);
    }
    for handle in handles {
        let _ = handle.join();
    }
    0
}

/// One command: a store of its own at an address, a store to every page of the area (timed), or
/// a reset by the guest itself.
fn serve(command: u32, argument: u64, base: u64, area: u64) -> u64 {
    match command {
        COMMAND_STORE => {
            // SAFETY: the host gives an address inside the committed area.
            unsafe { (argument as *mut u64).write_volatile(argument ^ 0xdead) };
            0
        }
        COMMAND_TOUCH => {
            let started = Instant::now();
            for page in (0..area).step_by(sys::PAGE) {
                // SAFETY: inside the committed area.
                unsafe { ((base + page) as *mut u8).write_volatile(argument as u8) };
            }
            started.elapsed().as_nanos() as u64
        }
        COMMAND_RESET => {
            let mut out = vec![std::ptr::null_mut::<c_void>(); (area as usize) / sys::PAGE];
            let mut count = out.len();
            let mut granularity = 0u32;
            let started = Instant::now();
            // SAFETY: `out` holds `count` entries; the area is this process's watched memory.
            let status = unsafe {
                sys::GetWriteWatch(
                    sys::WRITE_WATCH_FLAG_RESET,
                    base as *mut c_void,
                    area as usize,
                    out.as_mut_ptr(),
                    &mut count,
                    &mut granularity,
                )
            };
            if status != 0 {
                u64::MAX
            } else {
                started.elapsed().as_nanos() as u64
            }
        }
        _ => u64::MAX,
    }
}

/// A writer: random pages and offsets, the fixed kind or a random one, a random pause between
/// stores, stopping at once when the host asks.
fn write(control: &'static Control, base: u64, area: u64, index: usize) {
    let mut random = Random(0x9e37_79b9_7f4a_7c15 ^ (index as u64 + 1).wrapping_mul(0x1234_5677));
    let pages = area / sys::PAGE as u64;
    let mut counter = 0u64;
    while control.quit.load(Ordering::Relaxed) == 0 {
        let pause = control.pause.load(Ordering::SeqCst);
        if pause & 1 == 1 {
            // SAFETY: a fence; orders the non-temporal stores before the handshake.
            unsafe { std::arch::asm!("sfence", "mfence") };
            control.parked.fetch_add(1, Ordering::SeqCst);
            while control.pause.load(Ordering::SeqCst) == pause
                && control.quit.load(Ordering::Relaxed) == 0
            {
                std::hint::spin_loop();
            }
            continue;
        }
        let fixed = control.kind.load(Ordering::Relaxed);
        let r = random.next();
        let kind = if fixed == kinds::RANDOM {
            (r >> 56) as u32 % kinds::KINDS
        } else {
            fixed
        };
        let mut page = (r >> 16) % pages;
        if kind == 4 && page + 1 == pages {
            page = page.saturating_sub(1);
        }
        if kind == 4 && pages == 1 {
            continue;
        }
        counter += 1;
        let value = (counter << 8) | index as u64;
        let address = kinds::place(kind, base + page * sys::PAGE as u64, random.next());
        // SAFETY: `place` keeps the store inside the committed area, aligned for its kind.
        unsafe { kinds::store(kind, address, value) };
        control.stores[index % shared::MAX_WRITERS].fetch_add(1, Ordering::Relaxed);
        let jitter = control.jitter.load(Ordering::Relaxed) as u64;
        if jitter > 0 {
            for _ in 0..(random.next() % (jitter + 1)) {
                std::hint::spin_loop();
            }
        }
    }
}
