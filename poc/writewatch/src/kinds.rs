//! The kinds of store a guest thread makes: each one writes `value` (or something derived from
//! it) at `address`, by the instruction named.

use std::arch::asm;
use std::sync::atomic::{AtomicU64, Ordering};

pub const KINDS: u32 = 9;
pub const RANDOM: u32 = 255;
pub const NAMES: [&str; KINDS as usize] = [
    "mov64",
    "mov8",
    "lock-xadd",
    "lock-cmpxchg",
    "avx-two-pages",
    "movnti",
    "vmovntdq",
    "rep-stosb",
    "cmpxchg16b",
];

/// Where a store of `kind` goes in the page at `page` (of `size` bytes, the last page excluded
/// for the two-page kind), from the random word `r`.
pub fn place(kind: u32, page: u64, r: u64) -> u64 {
    let offset = r % 4096;
    match kind {
        4 => page + 4096 - 16,
        6 => page + (offset & !31),
        7 => page + (offset & !255),
        8 => page + (offset & !15),
        1 => page + offset,
        _ => page + (offset & !7),
    }
}

/// Makes one store.
///
/// # Safety
/// `address` must be writable for the kind's width (32 bytes for `avx-two-pages` and
/// `vmovntdq`, 256 for `rep-stosb`), and aligned as `place` makes it.
pub unsafe fn store(kind: u32, address: u64, value: u64) {
    let p = address as *mut u64;
    // SAFETY: the caller guarantees the range and the alignment.
    unsafe {
        match kind {
            0 => p.write_volatile(value),
            1 => (p as *mut u8).write_volatile(value as u8 | 1),
            2 => {
                (*(p as *const AtomicU64)).fetch_add(value | 1, Ordering::SeqCst);
            }
            3 => {
                let a = &*(p as *const AtomicU64);
                let old = a.load(Ordering::Relaxed);
                let _ =
                    a.compare_exchange(old, old ^ (value | 1), Ordering::SeqCst, Ordering::SeqCst);
            }
            4 | 6 => {
                let lanes = [value, !value, value ^ 0x5555, value.rotate_left(13)];
                let source = lanes.as_ptr();
                if kind == 4 {
                    asm!("vmovdqu ymm0, [{s}]", "vmovdqu [{d}], ymm0", "vzeroupper",
                        s = in(reg) source, d = in(reg) p, out("ymm0") _, options(nostack));
                } else {
                    asm!("vmovdqu ymm0, [{s}]", "vmovntdq [{d}], ymm0", "vzeroupper",
                        s = in(reg) source, d = in(reg) p, out("ymm0") _, options(nostack));
                }
            }
            5 => asm!("movnti [{d}], {v}", d = in(reg) p, v = in(reg) value, options(nostack)),
            7 => {
                let count = 1 + (value as usize >> 8) % 256;
                asm!("rep stosb", inout("rdi") p => _, inout("rcx") count => _,
                    in("al") value as u8 | 1, options(nostack));
            }
            _ => {
                let low = p.read_volatile();
                let high = p.add(1).read_volatile();
                asm!("xchg rbx, {keep}", "lock cmpxchg16b [{d}]", "xchg rbx, {keep}",
                    d = in(reg) p, keep = inout(reg) value => _,
                    inout("rax") low => _, inout("rdx") high => _, in("rcx") !value,
                    options(nostack));
            }
        }
    }
}

/// A small fast random generator (xorshift64*).
pub struct Random(pub u64);

impl Random {
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545_f491_4f6c_dd1d)
    }
}
