//! A guest for `lift_protect.rs`: its "guest memory" is four host pages of 16 KiB, the first at
//! guest address 0x10000. It answers `BASE` and `PROTECT` as the runner does (the page really
//! changes). Main's calls: protect the second page read-only through an unaligned range, create
//! a semaphore whose handle goes into the first page, and one whose handle goes into the second.

use std::alloc::{Layout, alloc_zeroed};
use std::ffi::c_void;
use std::io::{BufRead, Write};

const PAGE: u64 = 0x4000;
const PAGES_AT: u64 = 0x10000;
const READ_ONLY: u32 = 2;
const READ_WRITE: u32 = 4;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn VirtualProtect(at: *const c_void, size: usize, new: u32, old: *mut u32) -> i32;
}

fn say(line: &str) {
    println!("{line}");
    std::io::stdout().flush().expect("flush");
}

fn call(request: u64, index: usize, arguments: [u64; 6]) {
    let integers: String = arguments.iter().map(|value| format!(" {value:x}")).collect();
    // the eight vector registers, the four stack words and the thread pointer
    let rest = " 0".repeat(13);
    say(&format!("REQ {request:x} 1 CALL {index} 140849e89{integers}{rest}"));
}

fn main() {
    let layout = Layout::from_size_align(4 * PAGE as usize, PAGE as usize).expect("layout");
    // The memory is never freed: the process ends with it protected.
    let pages = unsafe { alloc_zeroed(layout) } as u64;
    let base = pages.wrapping_sub(PAGES_AT);
    let word = |page: u64| unsafe { *((pages + page * PAGE) as *const u64) };
    let create = |request, page| call(request, 0, [PAGES_AT + page * PAGE, 0x18000, 0, 0, 1, 0]);
    call(1, 1, [PAGES_AT + PAGE + 0x10, 0x1000, 0x11, 0, 0, 0]);
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("line");
        let words: Vec<&str> = line.split(' ').collect();
        match words.as_slice() {
            ["REQ", request, _, "BASE"] => say(&format!("RES {request} BASE {base:x}")),
            ["REQ", request, _, "PROTECT", address, size, access] => {
                eprintln!("asked to protect {address} {size} {access}");
                let hex = |text: &str| u64::from_str_radix(text, 16).expect("hex");
                let new = if hex(access) & 2 != 0 { READ_WRITE } else { READ_ONLY };
                let at = base.wrapping_add(hex(address)) as *const c_void;
                let mut old = 0;
                let done = unsafe { VirtualProtect(at, hex(size) as usize, new, &mut old) };
                say(&format!("RES {request} {}", if done != 0 { "OK" } else { "ERROR" }));
            }
            ["REQ", request, _, what, ..] => {
                eprintln!("the guest was asked to {what}");
                say(&format!("RES {request} ERROR"));
            }
            ["RES", "1", answer @ ..] => {
                eprintln!("protect: {answer:?}");
                create(2, 0);
            }
            ["RES", "2", answer @ ..] => {
                eprintln!("create: {answer:?}, handle written: {}", word(0) != 0);
                create(3, 1);
            }
            _ => {}
        }
    }
}
