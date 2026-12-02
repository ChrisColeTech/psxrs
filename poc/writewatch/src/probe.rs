//! F3, F4 and F5, one case at a time with no writer running: which writers set the flag, whether
//! the host can ask about another process, and whether a 256 GB reservation can carry it.

use std::time::Instant;

use crate::host::{Guest, Settings};
use crate::probe_pages::{protect_cases, recommit, trim_cases};
use crate::shared::COMMAND_STORE;
use crate::sys::PAGE;

pub const GUEST_WINDOW: u64 = 0x40_0000_0000;

pub fn page(guest: &Guest, index: u64) -> u64 {
    guest.base + index * PAGE as u64
}

/// The pages of the area the host is told were written (and reset, with `reset`).
pub fn written(guest: &Guest, reset: bool) -> Result<Vec<u64>, String> {
    let mut out = Vec::new();
    guest
        .process
        .watch(guest.base, guest.size as usize, reset, &mut out)
        .map_err(|status| format!("NtGetWriteWatch: NTSTATUS {status:#010x}"))?;
    Ok(out
        .iter()
        .map(|address| (address - guest.base) / PAGE as u64)
        .collect())
}

pub fn line(name: &str, got: &[u64], want: &[u64]) -> bool {
    let pass = got == want;
    println!(
        "{:<4} {name}: reported {got:?}, expected {want:?}",
        if pass { "pass" } else { "FAIL" }
    );
    pass
}

pub fn run() -> Result<bool, String> {
    let settings = Settings {
        reserve: GUEST_WINDOW,
        area: 64 * PAGE as u64,
        writers: 0,
        kind: 0,
        jitter: 0,
    };
    let guest = Guest::start(&settings)?;
    let reserve_ms = guest
        .control
        .reserve_ns
        .load(std::sync::atomic::Ordering::SeqCst) as f64
        / 1e6;
    println!("F5: a 256 GB reservation with MEM_WRITE_WATCH: made in {reserve_ms:.3} ms");
    let process = guest.process;
    let mut pass = true;
    // F4: asked from the host, on the guest's handle.
    let first = written(&guest, true)?;
    println!(
        "F4: NtGetWriteWatch on the guest's handle works; {} pages written at start",
        first.len()
    );
    pass &= line("clean after a reset", &written(&guest, false)?, &[]);
    pass &= process.write(page(&guest, 3) + 8, &[1, 2, 3]);
    pass &= line("host NtWriteVirtualMemory", &written(&guest, true)?, &[3]);
    guest.control.run(COMMAND_STORE, page(&guest, 5) + 64);
    pass &= line("guest store", &written(&guest, true)?, &[5]);
    pass &= process.write(page(&guest, 6) + PAGE as u64 - 4, &[9; 8]);
    pass &= line(
        "host write across two pages",
        &written(&guest, true)?,
        &[6, 7],
    );
    pass &= process.write(page(&guest, 40) + 100, &vec![3u8; 16 * PAGE]);
    let large: Vec<u64> = (40..57).collect();
    pass &= line(
        "host write of 64 KB over 17 pages",
        &written(&guest, true)?,
        &large,
    );
    pass &= process.write(page(&guest, 9), &[7; 16]);
    pass &= process.trim();
    pass &= process.trim();
    pass &= line(
        "host write, then working set emptied twice",
        &written(&guest, true)?,
        &[9],
    );
    guest.control.run(COMMAND_STORE, page(&guest, 10));
    pass &= process.trim();
    guest.control.run(COMMAND_STORE, page(&guest, 11));
    pass &= line(
        "guest stores around an emptied working set",
        &written(&guest, true)?,
        &[10, 11],
    );
    let mut bytes = [0u8; 4];
    pass &= process.read(page(&guest, 12), &mut bytes);
    let fresh = written(&guest, true)?;
    println!("info a host read of a page never touched: reported {fresh:?} (made on first use)");
    pass &= process.read(page(&guest, 3), &mut bytes) && process.read(page(&guest, 12), &mut bytes);
    pass &= line(
        "host reads of pages already made",
        &written(&guest, true)?,
        &[],
    );
    // UNMAP then MAP, as the runner's MEM_DECOMMIT then MEM_COMMIT.
    let pages: Vec<u64> = (20..28).collect();
    for &index in &pages {
        pass &= process.write(page(&guest, index), &[0xab; 64]);
    }
    written(&guest, true)?;
    for &index in &pages {
        recommit(&guest, index)?;
    }
    let after = written(&guest, true)?;
    println!(
        "info decommit then commit, no store: {} of 8 pages reported {after:?}",
        after.len()
    );
    let mut zero = [0xffu8; 64];
    pass &= process.read(page(&guest, 20), &mut zero);
    println!("info   their bytes afterwards: {:?}", &zero[..4]);
    for &index in &pages {
        guest.control.run(COMMAND_STORE, page(&guest, index) + 128);
    }
    pass &= line(
        "guest stores after decommit then commit",
        &written(&guest, true)?,
        &pages,
    );
    for &index in &pages {
        recommit(&guest, index)?;
        pass &= process.write(page(&guest, index) + 256, &[1; 8]);
    }
    pass &= line(
        "host writes after decommit then commit",
        &written(&guest, true)?,
        &pages,
    );
    pass &= protect_cases(&guest)?;
    pass &= trim_cases(&guest)?;
    let plain = Guest::start_plain(&settings)?;
    let mut out = Vec::new();
    let answer = plain
        .process
        .watch(plain.base, plain.size as usize, true, &mut out);
    println!("F4: the same call on a reservation without write watch (an old image): {answer:x?}");
    pass &= answer.is_err();
    drop(plain);
    let started = Instant::now();
    let mut out = Vec::new();
    let whole = guest
        .process
        .watch(guest.base, GUEST_WINDOW as usize, true, &mut out);
    println!(
        "F5: a reset of the whole 256 GB: {:?} in {:.3} ms",
        whole.map(|_| out.len()),
        started.elapsed().as_secs_f64() * 1e3
    );
    Ok(pass)
}
