#![allow(clippy::expect_used)]

//! gfx10 packets word by word: what each one in Tetris Forever's first frame becomes, and that
//! everything else is refused by name.

use gpu::formats::gfx10::decode;
use gpu::model::gfx10::{Bank, Command, ContextOperation, DrawSource};

fn header(opcode: u32, body: usize, flags: u32) -> u32 {
    3 << 30 | (body as u32 - 1) << 16 | opcode << 8 | flags
}

fn packet(opcode: u32, body: &[u32]) -> Vec<u32> {
    [&[header(opcode, body.len(), 0)], body].concat()
}

fn nop(subtype: u32, body: &[u32]) -> Vec<u32> {
    [&[header(0x10, body.len(), subtype << 2)], body].concat()
}

fn becomes(words: &[u32], expected: Command<'_>) {
    assert_eq!(decode(words, 0), Ok((expected, words.len())), "{words:x?}");
}

fn refused(words: &[u32], named: &str) {
    let reason = decode(words, 0).expect_err(named);
    assert!(reason.contains(named), "{named}: {reason}");
}

#[test]
fn the_first_frames_packets_are_read() {
    let clear = Command::ContextState(ContextOperation::Clear);
    becomes(&packet(0x12, &[0]), clear);
    for (opcode, bank) in [
        (0x9f, Bank::Context),
        (0x63, Bank::Shader),
        (0x64, Bank::UserConfig),
    ] {
        let table = Command::Table {
            bank,
            address: 0x8_807f_f540,
            count: 0x43,
        };
        becomes(&packet(opcode, &[0x807f_f540, 8, 0x8000_0000, 0x43]), table);
    }
    for (opcode, bank) in [
        (0x69, Bank::Context),
        (0x76, Bank::Shader),
        (0x79, Bank::UserConfig),
    ] {
        let (first, values) = (0xc, &[1, 2][..]);
        let set = Command::Registers {
            bank,
            first,
            values,
        };
        becomes(&packet(opcode, &[0xc, 1, 2]), set);
    }
    let set = Command::Registers {
        bank: Bank::UserConfig,
        first: 0x243,
        values: &[0x400],
    };
    becomes(&packet(0x7a, &[0x2000_0243, 0x400]), set);
    let base = Command::IndexBase(0x8_8597_0220);
    becomes(&packet(0x26, &[0x8597_0220, 8]), base);
    becomes(&packet(0x2f, &[1]), Command::Instances(1));
    let draw = |source, count, initiator| Command::Draw {
        source,
        count,
        initiator,
    };
    becomes(&packet(0x2d, &[3, 2]), draw(DrawSource::Generated, 3, 2));
    let indexed = DrawSource::Indexed { first: 4 };
    becomes(&packet(0x35, &[6, 4, 6, 0]), draw(indexed, 6, 0));
    becomes(&packet(0x46, &[0x410]), Command::Ordering);
    // Cache flushes (GTA VI's first frame flushes the colour metadata, 0x2e); the same event
    // with another index is not one.
    for event in [0x06, 0x16, 0x2a, 0x2c, 0x2e, 0x31] {
        becomes(&packet(0x46, &[event]), Command::Ordering);
    }
    refused(&packet(0x46, &[0x12e]), "0x46");
    // the parser waiting for the engine (sceAgcDcbStallCommandBufferParser)
    becomes(&packet(0x42, &[0]), Command::Ordering);
    let all = [0x200_7fc0, 0xffff_fffe, 0xff, 1, 0, 0x19, 0x300];
    becomes(&packet(0x58, &all), Command::Ordering);
    let one = [0x8000_0000, 1, 0, 0x881_0005, 0, 0x19, 0x9000];
    becomes(&packet(0x58, &one), Command::Ordering);
}

#[test]
fn a_releases_fields_are_checked() {
    let title = [0x620_0514, 0x4001_0000, 0x8100_05a0, 8, 2, 0, 0];
    let release = |address, value, bytes| Command::Release {
        address,
        value,
        bytes,
        clock: false,
    };
    becomes(&packet(0x49, &title), release(0x8_8100_05a0, 2, 8));
    let with = |at: usize, value: u32| {
        let mut body = title;
        body[at] = value;
        packet(0x49, &body)
    };
    becomes(&with(1, 0x2000_0000), release(0x8_8100_05a0, 2, 4));
    becomes(&with(1, 0), release(0x8_8100_05a0, 0, 0));
    refused(&with(1, 0x4201_0000), "interrupt 2");
    // kinds 3 and 4 write the reference clock (GTA VI's frame timing), 64 bits
    for kind in [3, 4] {
        let clock = Command::Release {
            address: 0x8_8100_05a0,
            value: 2,
            bytes: 8,
            clock: true,
        };
        becomes(&with(1, kind << 29 | 0x1_0000), clock);
    }
    for kind in 5..8 {
        refused(&with(1, kind << 29), &format!("data kind {kind}"));
    }
    for (at, value) in [
        (0, 0x620_0614),
        (0, 0x620_0554),
        (1, 0x4002_0000),
        (1, 0x4001_0001),
        (2, 0x8100_05a4),
        (3, 0x1_0000),
    ] {
        refused(&with(at, value), "RELEASE_MEM with words");
    }
}

#[test]
fn every_nop_subtype_is_known_or_refused() {
    let wait = Command::WaitSafe { port: 1, buffer: 2 };
    becomes(&nop(0x06, &[1, 2, 0]), wait);
    let flip = Command::Flip {
        port: 1,
        buffer: 2,
        mode: 1,
        argument: 7 | 9 << 32,
    };
    becomes(&nop(0x17, &[1, 2, 1, 7, 9]), flip);
    use ContextOperation::{Clear, Pop, Push, PushClear};
    for (operation, named) in (0..).zip([Clear, Push, Pop, PushClear]) {
        let expected = Command::ContextState(named);
        becomes(&nop(0x1a, &[operation, 0]), expected);
        becomes(&nop(0x1a, &[operation, 0, 0, 0]), expected);
    }
    for size in [1, 4, 8] {
        becomes(&nop(0, &vec![0; size]), Command::Nothing);
    }
    becomes(&[0xffff_1000], Command::Nothing);
    becomes(&[0x8000_0000], Command::Nothing);
    for subtype in (1..0x40).filter(|at| ![0x06, 0x17, 0x1a].contains(at)) {
        let named = format!("unknown NOP subtype {subtype:#04x}");
        refused(&nop(subtype, &[0]), &named);
    }
    // A known subtype whose body is not the one known is refused too, and so is a marker.
    refused(&nop(0x06, &[1, 2, 1]), "NOP subtype 0x06");
    refused(&nop(0x17, &[1, 2, 1, 7]), "NOP subtype 0x17");
    refused(&nop(0x1a, &[4, 0]), "NOP subtype 0x1a");
    refused(&nop(0x1a, &[3, 0, 0]), "NOP subtype 0x1a");
    refused(&nop(0x1a, &[3, 1]), "NOP subtype 0x1a");
    refused(&nop(0, &[0x6875_0777, 0]), "a marker NOP (0x68750777)");
    refused(&[0xc000_1001, 0], "a NOP with header flags 0x1");
    refused(&[0xffff_105c], "a one-word NOP");
}

#[test]
fn waits_and_writes_are_read() {
    let wait = |wide, reference, mask| Command::Wait {
        address: 0x8_8100_05a0,
        function: 3,
        reference,
        mask,
        wide,
    };
    let narrow = [0x13, 0x8100_05a0, 8, 2, 0xff, 0x19];
    becomes(&packet(0x3c, &narrow), wait(false, 2, 0xff));
    let wide = [0x13, 0x8100_05a0, 8, 2, 1, 3, 4, 0x19];
    let expected = wait(true, 2 | 1 << 32, 3 | 4 << 32);
    becomes(&packet(0x93, &wide), expected);
    for note in [[0x342, 0xc801_0008], [0x342, 0xc802_0008]] {
        let words = [&[header(0x79, 3, 4)], &note[..], &[0x8100_05a0]].concat();
        becomes(&words, Command::Nothing);
    }
    becomes(&[header(0x79, 2, 4), 0x342, 0xc800_0000], Command::Nothing);
    refused(&[header(0x79, 2, 4), 0x342, 0xc600_0000], "driver note");
    let write = Command::Write {
        address: 0x8_8100_05a0,
        values: &[5, 6],
    };
    becomes(&packet(0x37, &[0x500, 0x8100_05a0, 8, 5, 6]), write);
    // GTA VI, run p23diag2: the prefetch parser's wait (engine bit 8), `>=`, on a memory word.
    let pfp = [0x115, 0x427_d1c0, 0x10, 0x341a, 0xffff_ffff, 0x19];
    let expected = Command::Wait {
        address: 0x10_0427_d1c0,
        function: 5,
        reference: 0x341a,
        mask: 0xffff_ffff,
        wide: false,
    };
    becomes(&packet(0x3c, &pfp), expected);
    refused(&packet(0x37, &[0x1_0500, 0x10, 0, 5]), "WRITE_DATA");
    refused(&packet(0x3c, &[3, 0x10, 0, 2, 1, 0]), "WAIT_REG_MEM");
    refused(&packet(0x3c, &[0x93, 0x10, 0, 2, 1, 0]), "WAIT_REG_MEM");
}

#[test]
fn anything_else_is_refused_by_name() {
    for (words, named) in [
        (packet(0x77, &[0]), "opcode 0x77"),
        (packet(0x12, &[1]), "opcode 0x12"),
        (packet(0x3f, &[0, 0, 0x8000_0000]), "INDIRECT_BUFFER"),
        (packet(0x9f, &[0, 0, 0x10, 1]), "opcode 0x9f"),
        (packet(0x7a, &[0x1000_0242, 4]), "opcode 0x7a"),
        (packet(0x46, &[0x39]), "opcode 0x46"),
        (packet(0x2d, &[3, 3]), "opcode 0x2d"),
        (packet(0x35, &[5, 0, 6, 0]), "opcode 0x35"),
        (packet(0x58, &[0; 6]), "ACQUIRE_MEM"),
        (packet(0x58, &[0, 0, 0, 0, 0, 0, 0x2000]), "ACQUIRE_MEM"),
        (vec![0xc000_2f01, 1], "header flags 0x1"),
        (vec![0xc010_7600, 0], "needs 18 words, 2 are left"),
        (vec![0x1234], "type 0 packet"),
        (vec![0x4000_0000], "type 1 packet"),
    ] {
        refused(&words, named);
    }
}
