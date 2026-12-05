#![allow(clippy::expect_used)]

//! The saved packet list shows every packet in order, and what it does not know.

use super::list;
use crate::{Args, RegistryError};

const BASE: u64 = 0x1000;

struct Words(Vec<u32>);

impl Args for Words {
    fn integer(&self, _: usize) -> Option<u64> {
        None
    }

    fn xmm(&self, _: usize) -> Option<u128> {
        None
    }

    fn stack(&self, _: usize) -> Option<u64> {
        None
    }

    fn read_memory(&self, address: u64, bytes: &mut [u8]) -> Result<(), RegistryError> {
        let memory: Vec<u8> = self.0.iter().flat_map(|word| word.to_le_bytes()).collect();
        let start = address.wrapping_sub(BASE) as usize;
        let source = memory.get(start..start.saturating_add(bytes.len()));
        let outside = || RegistryError::new("test", "read", "outside");
        bytes.copy_from_slice(source.ok_or_else(outside)?);
        Ok(())
    }
}

#[test]
fn packets_are_listed_in_order_with_their_tables() {
    let table = BASE as u32 + 18 * 4;
    let buffer = [
        0xc000_1200,
        0,
        0xc002_1018,
        1,
        0,
        0,
        0xc003_9f00,
        table,
        0,
        0x8000_0000,
        1,
        0xffff_1000,
        0xc004_105c,
        1,
        0,
        1,
        7,
        0,
    ];
    let memory = Words([&buffer[..], &[0x318, 0xabcd]].concat());
    let listing = list(&memory, BASE, 18).expect("list");
    let expected = [
        "0x0000 0x12 CLEAR_STATE (2) c0001200 00000000",
        "0x0002 NOP subtype 0x06 wait until safe for rendering (4) c0021018 00000001",
        "0x0006 0x9f SET_CONTEXT_REG_INDIRECT (5) c0039f00",
        "         0x0318 = 0000abcd",
        "0x000b NOP subtype 0x00 plain (1) ffff1000",
        "0x000c NOP subtype 0x17 flip (6) c004105c 00000001 00000000 00000001 00000007",
    ];
    let lines: Vec<&str> = listing
        .text
        .lines()
        .take_while(|line| !line.is_empty())
        .collect();
    assert_eq!(lines.len(), expected.len(), "{}", listing.text);
    for (line, start) in lines.iter().zip(expected) {
        assert!(line.starts_with(start), "{line}");
    }
    let summary = listing
        .text
        .split("opcodes in 1 buffers:\n")
        .nth(1)
        .expect("summary");
    assert_eq!(
        summary,
        "0x10 NOP 3\n0x12 CLEAR_STATE 1\n0x9f SET_CONTEXT_REG_INDIRECT 1\n"
    );
    assert_eq!(listing.memory[0], (BASE, buffer.to_vec()));
    assert_eq!(listing.memory[1], (table.into(), vec![0x318, 0xabcd]));
}

/// A jump is followed once, even when the buffer it leads to jumps back; a jump to memory that
/// cannot be read is noted and the rest is kept.
#[test]
fn jumps_are_followed_once_each() {
    let (first, second) = (BASE as u32, BASE as u32 + 6 * 4);
    let words = [
        0xc002_3f00,
        second,
        0,
        8,
        0xc000_4200,
        0,
        0xc002_3f00,
        first,
        0,
        6,
        0xc002_3f00,
        0x8000,
        0,
        2,
    ];
    let listing = list(&Words(words.to_vec()), BASE, 6).expect("list");
    assert!(
        listing.text.contains("jumped to: 0x1018, 8 words"),
        "{}",
        listing.text
    );
    assert!(
        listing
            .text
            .contains("jumped to: 0x8000, 2 words\nnot read"),
        "{}",
        listing.text
    );
    assert!(
        listing
            .text
            .ends_with("0x3f INDIRECT_BUFFER 3\n0x42 PFP_SYNC_ME 1\n")
    );
    assert_eq!(listing.memory.len(), 2, "two buffers were read");
}

#[test]
fn unknown_and_broken_packets_are_visible() {
    let buffer = [
        0xc000_10fc,
        1,
        0xc000_7700,
        2,
        0x8000_0000,
        0xc003_6300,
        0xffff_0000,
        0xff,
        0x8000_0000,
        1,
        0xc010_3700,
        0,
        0,
    ];
    let listing = list(&Words(buffer.to_vec()), BASE, 13).expect("list");
    for line in [
        "0x0000 NOP subtype 0x3f unknown subtype (2)",
        "0x0002 0x77 unknown opcode (2)",
        "0x0004 filler (1)",
        "0x0005 0x63 SET_SH_REG_INDIRECT (5)",
        "         table not read:",
        "0x000a does not fit, so the list ends here: (1) c0103700",
    ] {
        assert!(listing.text.contains(line), "{line}: {}", listing.text);
    }
    let listing = list(&Words(vec![0x1234]), BASE, 1).expect("list");
    assert!(listing.text.starts_with("0x0000 does not fit"));
}
