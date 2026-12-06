//! Typed buffer loads (`tbuffer_load_format_*`, MTBUF): every channel of each form against
//! the interpreter in 64 worlds, at byte addresses of any alignment; the forms refused; a
//! dispatch's check of the bytes they read. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::pixel::{agree, refused};

/// v1 = the pixel's x times 3; s[8:11] a raw V# at 0x1000 (range check 3), s[12:15] one with
/// a stride of 12 and 256 records at 0x2000 (range check 1).
const SETUP: [u32; 18] = [
    0x7e02_0f02, // v_cvt_u32_f32 v1, v2
    0x1602_0283, // v_mul_u32_u24 v1, 3, v1
    0xbe88_03ff, // s_mov_b32 s8, 0x1000
    0x0000_1000,
    0xbe89_0380, // s_mov_b32 s9, 0
    0xbe8a_03c1, // s_mov_b32 s10, -1
    0xbe8b_03ff, // s_mov_b32 s11, 0x30000000
    0x3000_0000,
    0xbe8c_03ff, // s_mov_b32 s12, 0x2000
    0x0000_2000,
    0xbe8d_03ff, // s_mov_b32 s13, 0xc0000
    0x000c_0000,
    0xbe8e_03ff, // s_mov_b32 s14, 0x100
    0x0000_0100,
    0xbe8f_03ff, // s_mov_b32 s15, 0x10000000
    0x1000_0000,
    0xbf80_0000, // s_nop 0
    0xbf80_0000, // s_nop 0
];

/// Each load (two words) and the channels it writes, from v4 on.
const LOADS: [([u32; 2], usize); 10] = [
    // tbuffer_load_format_xy v[4:5], v1, s[8:11], 5 format:[BUF_FMT_16_16_SNORM] offen
    // offset:7
    ([0xe8c1_1007, 0x8502_0401], 2),
    // tbuffer_load_format_xyzw v[4:7], v1, s[8:11], 0 format:[BUF_FMT_8_8_8_8_UNORM] offen
    // offset:1
    ([0xe9c3_1001, 0x8002_0401], 4),
    // tbuffer_load_format_xyz v[4:6], v1, s[8:11], s4 format:[BUF_FMT_2_10_10_10_UNORM] offen
    ([0xe992_1000, 0x0402_0401], 3),
    // tbuffer_load_format_xyzw v[4:7], v1, s[8:11], 0 format:[BUF_FMT_8_UNORM] offen
    // offset:2: three channels past the format's one
    ([0xe80b_1002, 0x8002_0401], 4),
    // tbuffer_load_format_xy v[4:5], v1, s[8:11], 0 format:[BUF_FMT_8_8_SINT] offen offset:3
    ([0xe899_1003, 0x8002_0401], 2),
    // tbuffer_load_format_xyzw v[4:7], v1, s[8:11], 0 format:[BUF_FMT_16_16_16_16_FLOAT]
    // offen offset:6
    ([0xea3b_1006, 0x8002_0401], 4),
    // tbuffer_load_format_xyz v[4:6], v1, s[8:11], 0 format:[BUF_FMT_32_32_32_FLOAT] offen
    // offset:9
    ([0xea52_1009, 0x8002_0401], 3),
    // tbuffer_load_format_xyz v[4:6], v1, s[8:11], 0 format:[BUF_FMT_11_11_10_FLOAT] offen
    // offset:2
    ([0xe95a_1002, 0x8002_0401], 3),
    // tbuffer_load_format_xy v[4:5], v1, s[12:15], 0 format:[BUF_FMT_16_16_USCALED] idxen
    // offset:4
    ([0xe8c9_2004, 0x8003_0401], 2),
    // tbuffer_load_format_x v4, off, s[8:11], 0 format:[BUF_FMT_16_SNORM] offset:10 glc slc
    // dlc
    ([0xe840_c00a, 0x8042_0400], 1),
];

/// `v_mov_b32 v0, v4` and on.
fn move_from(channel: usize) -> u32 {
    0x7e00_0304 + channel as u32
}

#[test]
fn every_channel_reads_what_the_interpreter_reads() {
    for (load, channels) in LOADS {
        for channel in 0..4 {
            let body = [&SETUP[..], &load, &[move_from(channel.min(channels - 1))]].concat();
            agree(&body);
        }
    }
}

/// `buffer_load_ubyte`, `_sbyte`, `_ushort` and `_sshort` (MUBUF): a byte or two at any byte,
/// zero- or sign-extended.
const SMALL: [[u32; 2]; 6] = [
    [0xe020_1005, 0x8002_0401], // buffer_load_ubyte v4, v1, s[8:11], 0 offen offset:5
    [0xe024_1002, 0x8002_0401], // buffer_load_sbyte v4, v1, s[8:11], 0 offen offset:2
    [0xe028_1003, 0x8002_0401], // buffer_load_ushort v4, v1, s[8:11], 0 offen offset:3
    [0xe02c_2004, 0x8003_0401], // buffer_load_sshort v4, v1, s[12:15], 0 idxen offset:4
    [0xe028_c00a, 0x8042_0400], // buffer_load_ushort v4, off, s[8:11], 0 offset:10 glc slc dlc
    [0xe02c_1001, 0x0402_0401], // buffer_load_sshort v4, v1, s[8:11], s4 offen offset:1
];

#[test]
fn a_byte_or_a_short_reads_what_the_interpreter_reads() {
    for load in SMALL {
        let program = agree(&[&SETUP[..], &load, &[move_from(0)]].concat());
        assert!(!program.compiled.ir.byte_reads.is_empty());
    }
}

#[test]
fn a_channel_past_the_format_is_zero_whatever_the_selects() {
    // Format 8_UNORM read as xyzw: the IR writes the constant 0 to v5 to v7.
    for channel in 1..4 {
        let body = [&SETUP[..], &LOADS[3].0, &[move_from(channel)]].concat();
        let program = agree(&body);
        let ir = &program.compiled.ir;
        assert!(!ir.byte_reads.is_empty());
    }
}

#[test]
fn every_dword_is_read_for_its_bytes() {
    // 16_16_16_16 at an odd byte: two parts of four bytes, each read from two dwords.
    let body = [&SETUP[..], &LOADS[5].0, &[move_from(3)]].concat();
    let program = agree(&body);
    let reads = &program.compiled.ir.byte_reads;
    assert_eq!(reads.len(), 4);
    assert!(reads.iter().all(|read| read.count == 4));
}

/// A dispatch: thread x loads `8_8_8_8_UNORM` at byte 3x of the raw V# in s[0:3] and stores
/// its green to dword x of the one in s[4:7].
const COPY: [u32; 10] = [
    0xd746_0001, // v_lshl_add_u32 v1, v0, 1, v0
    0x0401_0300,
    0xe9c3_1000, // tbuffer_load_format_xyzw v[2:5], v1, s[0:3], 0
    0x8000_0201, //   format:[BUF_FMT_8_8_8_8_UNORM] offen
    0x340c_0082, // v_lshlrev_b32 v6, 2, v0
    0xbf8c_3f70, // s_waitcnt vmcnt(0)
    0xe070_1000, // buffer_store_dword v3, v6, s[4:7], 0 offen
    0x8001_0306,
    0xbf81_0000, // s_endpgm
    0xbf9f_0000, // s_code_end
];

/// The check of one group of 64 with `records` bytes behind the loaded V#.
fn check_copy(records: u32) -> Result<(), shader::Error> {
    use shader::{BoundMemory, DispatchEntry, DispatchMemory, DispatchSize, MemoryRange};
    let raw = 3 << 28;
    let user = vec![0x1000, 0, records, raw, 0x4000, 0, 256, raw];
    let mut registers = shader::ShaderRegisters::compute(user.clone());
    let entry = DispatchEntry::of(shader::Generation::Gfx10, 8 << 1).expect("entry");
    registers.dispatch = Some(entry);
    let binary = shader::ShaderBinary {
        generation: shader::Generation::Gfx10,
        stage: shader::ShaderStage::Compute,
        code: COPY.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers,
    };
    let module = shader::compile_dispatch(&binary).expect("compiles");
    let buffers = &module.resources().buffers;
    let bindings: Vec<BoundMemory> = buffers
        .iter()
        .map(|buffer| {
            let address = match buffer.location.register {
                0 => 0x1000,
                _ => 0x4000,
            };
            let range = MemoryRange {
                address,
                bytes: 256,
            };
            BoundMemory {
                binding: buffer.binding,
                range,
            }
        })
        .collect();
    let none = || shader::Work::Known(Vec::new());
    let others = shader::OtherWork {
        same_queue: none(),
        other_queues: none(),
        gpu_copies: none(),
        cpu: none(),
    };
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size: DispatchSize::Groups([1; 3]),
        user_data: &user,
        bindings: &bindings,
        others: &others,
    };
    module.check(&dispatch, &mut |_| None).map(|_| ())
}

/// The last thread reads bytes 189 to 192, from the dwords at 188 and 192: 196 bytes are
/// enough, 195 are not. A dword place (`byte >> 2`) wouldn't be known at all.
#[test]
fn a_dispatch_checks_the_bytes_a_typed_load_reads() {
    check_copy(196).unwrap_or_else(|error| panic!("{error}"));
    let error = check_copy(195).expect_err("refused").to_string();
    assert!(error.contains("may be out of range"), "{error}");
}

#[test]
fn a_typed_load_of_a_format_with_no_layout_is_refused_by_number() {
    // tbuffer_load_format_x v4, off, s[8:11], 0 format:127 (no layout), after s_nop.
    let (field, reason) = refused(&[0xebf8_0000, 0x8002_0400]);
    assert_eq!(field, "buffer descriptor");
    assert!(
        reason.contains("format 127 has no buffer layout"),
        "{reason}"
    );
}

#[test]
fn tfe_and_the_stores_are_refused() {
    // tbuffer_load_format_x v4, off, s[8:11], 0 tfe; tbuffer_store_format_x v4, off,
    // s[8:11], 0.
    let (_, reason) = refused(&[0xe808_0000, 0x8082_0400]);
    assert!(reason.contains("tfe"), "{reason}");
    let (field, reason) = refused(&[0xe80c_0000, 0x8002_0400]);
    assert_eq!(field, "MTBUF opcode");
    assert!(reason.contains("unsupported opcode 0x4"), "{reason}");
}
