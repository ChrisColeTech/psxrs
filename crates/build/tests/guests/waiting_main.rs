//! A guest for `lift_fault.rs`: it speaks the runner's protocol as a lifted game does. Main
//! waits on a semaphore nobody signals, then thread 2 calls a function that is not implemented.
//! Like the runner, it says DONE only when main's wait is answered, and a failed call on
//! thread 2 ends nothing by itself. It ends when lift-run goes away.

use std::io::{BufRead, Write};

fn call(request: u64, thread: u64, index: usize, arguments: [u64; 6]) {
    let integers: String = arguments.iter().map(|value| format!(" {value:x}")).collect();
    // the eight vector registers, the four stack words and the thread pointer
    let rest = " 0".repeat(13);
    println!("REQ {request:x} {thread:x} CALL {index} 140849e89{integers}{rest}");
    std::io::stdout().flush().expect("flush");
}

fn main() {
    let mut semaphore = 0;
    call(1, 1, 0, [0x1000, 0x2000, 0, 0, 1, 0]);
    for line in std::io::stdin().lock().lines() {
        let line = line.expect("line");
        let words: Vec<&str> = line.split(' ').collect();
        match words.as_slice() {
            // like an image linked before BASE existed: its memory is written over the pipe
            ["REQ", request, _, "BASE"] => {
                println!("RES {request} ERROR");
                std::io::stdout().flush().expect("flush");
            }
            ["REQ", request, _, "WRITE", _, _, data] => {
                let byte = |at: usize| u8::from_str_radix(&data[at..at + 2], 16).expect("hex");
                let bytes: Vec<u8> = (0..data.len()).step_by(2).map(byte).collect();
                let mut value = [0; 8];
                value[..bytes.len().min(8)].copy_from_slice(&bytes[..bytes.len().min(8)]);
                semaphore = u64::from_le_bytes(value);
                println!("RES {request} OK");
                std::io::stdout().flush().expect("flush");
            }
            ["RES", "1", ..] => {
                call(2, 1, 1, [semaphore, 1, 0, 0, 0, 0]);
                call(3, 2, 2, [0; 6]);
            }
            ["RES", "2", ..] => {
                println!("DONE 1 0 0 0 0 0 0 0 0");
                std::process::exit(1);
            }
            _ => {}
        }
    }
}
