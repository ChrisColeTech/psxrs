#![allow(clippy::expect_used)]

use gpu::formats::pm4::{self, Packet};

/// A type-3 header: opcode, body words, and the predicate and compute bits.
fn operation(opcode: u8, words: u32, flags: u32) -> u32 {
    3 << 30 | (words - 1) << 16 | u32::from(opcode) << 8 | flags
}

#[test]
fn a_buffer_decodes_into_its_packets_in_order() {
    let buffer = [
        operation(0x10, 2, 0),
        0xdead,
        0xbeef,
        // type 0: three values for registers from 0x1234
        2 << 16 | 0x1234,
        1,
        2,
        3,
        // type 2 filler
        2 << 30,
        operation(0x69, 3, 0),
        0x10,
        0xaa,
        0xbb,
        operation(0x2d, 2, 3),
        6,
        2,
    ];
    let decoded: Vec<_> = pm4::packets(&buffer)
        .collect::<Result<_, _>>()
        .expect("packets");
    assert_eq!(decoded.len(), 5);
    assert_eq!(
        decoded[0],
        (
            0,
            Packet::Operation {
                opcode: 0x10,
                predicated: false,
                compute: false,
                body: &[0xdead, 0xbeef],
            }
        )
    );
    assert_eq!(
        decoded[1],
        (
            3,
            Packet::Registers {
                register: 0x1234,
                values: &[1, 2, 3],
            }
        )
    );
    assert_eq!(decoded[2], (7, Packet::Filler));
    let (offset, Packet::Operation { opcode, body, .. }) = decoded[3] else {
        unreachable!("the fourth packet is an operation");
    };
    assert_eq!((offset, opcode), (8, pm4::SET_CONTEXT_REGISTER));
    assert_eq!(
        pm4::register_write(opcode, body),
        Some((0xa010, &[0xaa, 0xbb][..])),
        "context registers start at 0xA000"
    );
    assert_eq!(
        decoded[4].1,
        Packet::Operation {
            opcode: 0x2d,
            predicated: true,
            compute: true,
            body: &[6, 2],
        }
    );
}

#[test]
fn malformed_packets_are_named_by_offset_and_end_the_walk() {
    let truncated = [2 << 30, operation(0x10, 4, 0), 1, 2];
    let mut walk = pm4::packets(&truncated);
    assert!(matches!(walk.next(), Some(Ok((0, Packet::Filler)))));
    let error = walk.next().expect("second").expect_err("truncated");
    assert_eq!(
        error.to_string(),
        "PM4 packet at word 1: the packet needs 4 words, 2 follow"
    );
    assert!(walk.next().is_none(), "nothing is decoded after the error");
    let reserved = [1 << 30 | 5, 0];
    let error = pm4::packets(&reserved)
        .next()
        .expect("first")
        .expect_err("type 1");
    assert!(error.to_string().contains("word 0"), "{error}");
    assert!(error.to_string().contains("type 1"), "{error}");
    assert!(pm4::packets(&[]).next().is_none());
}

#[test]
fn bytes_become_words_and_opcodes_have_names() {
    assert_eq!(
        pm4::words(&[0x78, 0x56, 0x34, 0x12, 1, 0, 0, 0xc0]).expect("words"),
        [0x1234_5678, 0xc000_0001]
    );
    let error = pm4::words(&[0; 6]).expect_err("six bytes");
    assert!(error.to_string().contains("6 bytes"), "{error}");
    assert_eq!(pm4::opcode_name(0x10), Some("Nop"));
    assert_eq!(pm4::opcode_name(0x47), Some("EventWriteEop"));
    assert_eq!(pm4::opcode_name(0x69), Some("SetContextReg"));
    assert_eq!(pm4::opcode_name(0x9d), Some("DrawIndexIndirectCountMulti"));
    assert_eq!(pm4::opcode_name(0x01), None);
    for (opcode, base) in [(0x68, 0x2000), (0x76, 0x2c00), (0x79, 0xc000)] {
        assert_eq!(
            pm4::register_write(opcode, &[4, 9]),
            Some((base + 4, &[9][..]))
        );
    }
    assert_eq!(pm4::register_write(0x10, &[4, 9]), None);
    assert_eq!(pm4::register_write(0x69, &[]), None);
}
