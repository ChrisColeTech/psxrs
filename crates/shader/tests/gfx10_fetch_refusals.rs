//! What formatted loads refuse, and V#s the draw loads from its tables. The programs are this
//! test's own. `llvm-mc -mcpu=gfx1013` assembled the words.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use gfx10_support::vertex::{EXPORT, FIRST_WORD, SIMPLE_LOAD, binary, descriptor};
use shader::{BufferShape, Error, IndexSource, Input, compile, fetch_plan};

/// One record of four floats, read by index: check 1, format 77, x to w.
const FLOATS: u32 = 1 << 28 | 77 << 12 | 0xfac;

#[test]
fn a_v_sharp_without_a_rule_is_refused_by_its_words() {
    let refused = |words: [u32; 4]| BufferShape::of(words).expect_err("refused").to_string();
    for (word, part) in [
        (1 << 30 | FLOATS, "its type is not a buffer's"),
        (1 << 23 | FLOATS, "adding the lane number"),
        (FLOATS & !0x7f000, "format 0 has no rule"),
        // Numbers that LLVM names and both references leave out or never use.
        (30 << 12, "format 30 has no rule"),
        (42 << 12, "format 42 has no rule"),
        (46 << 12, "format 46 has no rule"),
        (78 << 12, "format 78 has no rule"),
        (77 << 12 | 0xf94, "component select 2 is reserved"),
        (77 << 12 | 0x7ac, "component select 3 is reserved"),
    ] {
        let text = refused(descriptor(16, 1, word));
        assert!(text.contains(part), "{text}");
        assert!(text.contains(&format!("{word:08x}]")), "{text}");
    }
    let [low, high, records, word] = descriptor(16, 1, FLOATS);
    let text = refused([low, high | 1 << 31, records, word]);
    assert!(text.contains("swizzled"), "{text}");
    assert!(BufferShape::of([low, high, records, word]).is_ok());
}

#[test]
fn a_load_without_a_rule_is_refused() {
    // buffer_load_format_x v0, v5, s[8:11], s12 with offen; idxen glc; idxen dlc; and
    // v[5:6] with both idxen and offen.
    for (words, field, part) in [
        ([0xe000_1000, 0x0c02_0005], "buffer flags", "an index"),
        ([0xe000_6000, 0x0c02_0005], "buffer flags", "glc"),
        ([0xe000_a000, 0x0c02_0005], "buffer flags", "glc"),
        ([0xe000_3000, 0x0c02_0005], "buffer flags", "an index"),
        // A supported load, whose shape nothing supplied.
        (SIMPLE_LOAD, "buffer shape", "formatted load 0"),
    ] {
        let error = compile(&binary(&[&words, &EXPORT], 5)).expect_err("refused");
        let text = error.to_string();
        assert!(text.contains(&format!("field {field}")), "{text}");
        assert!(text.contains(part), "{text}");
        assert!(
            text.ends_with(&format!("(word 0x{FIRST_WORD:x})")),
            "{text}"
        );
    }
}

/// The V# and the scalar offset come from a table at offsets in registers. Each part of an
/// address drops its low two bits, not their sum.
#[test]
fn table_loads_at_a_register_offset_are_evaluated() {
    // s_load_dwordx4 s[0:3], s[8:9], s10; s_load_dword s4, s[8:9], s11;
    // buffer_load_format_xyzw v[0:3], v5, s[0:3], s4 idxen
    let loads = [
        0xf408_0004,
        0x1400_0000,
        0xf400_0104,
        0x1600_0000,
        0xe00c_2000,
        0x0400_0005,
    ];
    let mut binary = binary(&[&loads, &EXPORT], 4);
    let plan = fetch_plan(&binary).expect("a plan");
    let wanted = descriptor(16, 1, FLOATS);
    let mut addresses = Vec::new();
    let mut read = |address| {
        addresses.push(address);
        match address {
            0x5_0000_2020..0x5_0000_2030 => Some(wanted[(address - 0x5_0000_2020) as usize / 4]),
            0x5_0000_2010 => Some(20),
            _ => None,
        }
    };
    // The pointer is 0x500002003 with bits above its 48, and the offsets 0x23 and 0x12.
    let user_data = [0x2003, 0xabcd_0005, 0x23, 0x12];
    let buffers = plan.evaluate(&user_data, &mut read).expect("the V#");
    assert_eq!(buffers[0].descriptor, wanted);
    assert_eq!(buffers[0].scalar_offset, 20);
    let input = Input::VertexId;
    assert_eq!(buffers[0].index, Some(IndexSource { input, base: 0 }));
    addresses.sort_unstable();
    let expected = [0x10, 0x20, 0x24, 0x28, 0x2c].map(|offset| 0x5_0000_2000 + offset);
    assert_eq!(addresses, expected);

    // Nothing is mapped there.
    let error = plan
        .evaluate(&user_data, &mut |_| None)
        .expect_err("refused");
    assert!(matches!(error, Error::UnmappedAddress(_)), "{error}");
    // Too little user data.
    let error = plan.evaluate(&[0], &mut |_| Some(0)).expect_err("refused");
    assert!(matches!(error, Error::MissingUserSgpr { .. }), "{error}");

    // The module also uses the scalar offset, which is no draw word that it can load.
    binary.registers.buffer_shapes = vec![buffers[0].shape];
    let error = compile(&binary).expect_err("refused").to_string();
    assert!(error.contains("PointerWord"), "{error}");
}

/// A V# loaded from a constant buffer whose V# is user data: the draw reads it as the scalar
/// load does, 0 past the buffer's records.
#[test]
fn a_v_sharp_from_a_constant_buffer_is_read_by_the_draw() {
    // s_buffer_load_dwordx4 s[0:3], s[8:11], null; buffer_load_format_x v0, v5, s[0:3], s12
    // idxen; then v0 to v3 are exported as one register.
    let loads = [0xf428_0004, 0xfa00_0000, 0xe000_2000, 0x0c00_0005];
    let export = [0xf800_08cf, 0, 0xbf81_0000];
    let plan = fetch_plan(&binary(&[&loads, &export], 5)).expect("a plan");
    let wanted = descriptor(16, 1, FLOATS);
    let mut read = |address: u64| {
        let index = usize::try_from(address.checked_sub(0x1000)? / 4).ok()?;
        wanted.get(index).copied()
    };
    let buffers = plan.evaluate(&[0x1000, 0, 0x10, 0, 0], &mut read);
    assert_eq!(buffers.expect("the V#")[0].descriptor, wanted);
    // Eight bytes of records: its last two words read 0, a format with no rule.
    let error = plan.evaluate(&[0x1000, 0, 8, 0, 0], &mut read);
    let text = error.expect_err("refused").to_string();
    assert!(text.contains("format 0 has no rule"), "{text}");
}
