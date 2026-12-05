//! Formatted loads: what a draw works out for them, and what they read, against the
//! interpreter. The programs are this test's own. `llvm-mc -mcpu=gfx1013` assembled them.
#![allow(clippy::expect_used, clippy::panic)]

mod gfx10_support;

use std::collections::BTreeSet;

use gfx10_support::compare::Program;
use gfx10_support::fetch::{self, Tables};
use gfx10_support::interpreter::layout;
use gfx10_support::pixel::pixel;
use gfx10_support::vertex::{EXPORT, INSTANCE_LOAD, OFFSET_LOAD, SIMPLE_LOAD, binary, descriptor};
use gfx10_support::world::{ANY_BITS, World};
use shader::{Error, FetchPlan, IndexSource, Input, ShaderBinary, fetch_plan};

fn tables(descriptor: [u32; 4], scalar: u32) -> Tables {
    let mut user_data = descriptor.to_vec();
    user_data.push(scalar);
    Tables {
        user_data,
        memory: std::collections::BTreeMap::new(),
    }
}

/// Compares one draw's vertices and returns how many results differ from each other.
fn compare(plan: &FetchPlan, binary: &ShaderBinary, tables: &Tables, vertices: &[u32]) -> usize {
    let buffers = fetch::evaluate(plan, tables);
    let program = fetch::program(binary, &buffers);
    let mut seen = BTreeSet::new();
    for (seed, vertex) in (0..).zip(vertices) {
        let world = fetch::world(seed, tables, &buffers, [*vertex, 3]).expect("a small reach");
        match program.compare(&world) {
            Ok(agreement) => seen.insert(format!("{:?}", agreement.exports)),
            Err(text) => panic!("{:08x?}, vertex {vertex}: {text}", tables.user_data),
        };
    }
    seen.len()
}

#[test]
fn every_format_agrees_with_the_interpreter() {
    let binary = binary(&[&SIMPLE_LOAD, &EXPORT], 5);
    let plan = fetch_plan(&binary).expect("a plan");
    let vertices: Vec<u32> = (0..300).collect();
    let mut formats = 0;
    for format in (1..128).filter(|format| layout(*format).is_some()) {
        formats += 1;
        // Strides that make every element start at another byte of its dword.
        for (stride, selects) in [(17, 0xfac), (3, 0x977), (36, 0x249)] {
            let word = 1 << 28 | format << 12 | selects;
            let tables = tables(descriptor(stride, 290, word), 1);
            let distinct = compare(&plan, &binary, &tables, &vertices);
            // 0x249 selects only ones, which an index out of range does not change.
            let expected = if selects == 0x249 { 1..2 } else { 3..300 };
            assert!(expected.contains(&distinct), "format {format}: {distinct}");
        }
    }
    assert_eq!(formats, 63);
}

/// Each check at its limit: 8 bytes at offset 5, so what an element needs ends at byte 13.
#[test]
fn every_range_check_stops_where_it_should() {
    let binary = binary(&[&OFFSET_LOAD, &EXPORT], 5);
    let plan = fetch_plan(&binary).expect("a plan");
    // 32_32_FLOAT as x, y, x and 1.
    let word = |check: u32| check << 28 | 64 << 12 | 0x32c;
    let vertex = 6;
    // The check, stride, records and scalar offset; how far a draw of vertex 6 can reach; and
    // whether that vertex is in range. A reach that is not 0 can be another record's.
    for (check, stride, records, scalar, reach, inside) in [
        (0, 13, 7, 9, 100, true),
        (0, 12, 7, 9, 0, false),
        (0, 13, 6, 9, 87, false),
        (0, 0, 7, 9, 0, false),
        (1, 2, 7, 9, 34, true),
        (1, 13, 6, 0, 78, false),
        (2, 13, 1, 9, 100, true),
        (2, 13, 0, 9, 0, false),
        (3, 13, 22, 9, 100, true),
        (3, 13, 21, 9, 0, false),
        (3, 13, 8, 9, 0, false),
        (3, 13, 13, 0, 91, true),
    ] {
        let tables = tables(descriptor(stride, records, word(check)), scalar);
        compare(&plan, &binary, &tables, &[vertex, 0, 7]);
        let [buffer] = &fetch::evaluate(&plan, &tables)[..] else {
            panic!("one load");
        };
        let name = format!("check {check}, stride {stride}, {records} records, {scalar}");
        let found = buffer.reach(&(vertex..=vertex), &(0..=0));
        assert_eq!(found, Ok(reach), "{name}");
        // The channels that come from memory are not 0 there, and the last one is always 1.
        let program = fetch::program(&binary, std::slice::from_ref(buffer));
        let world = fetch::world(1, &tables, std::slice::from_ref(buffer), [vertex, 0]);
        let found = program.compare(&world.expect("small")).expect("agrees");
        let channels = found.exports[0]
            .1
            .map(|channel| channel.expect("a channel"));
        assert_eq!(channels[3], 1.0_f32.to_bits(), "{name}");
        assert_eq!(channels[..3] != [0; 3], inside, "{name}: {channels:x?}");
    }
}

#[test]
fn the_index_and_its_base_come_from_where_the_program_takes_them() {
    let word = 1 << 28 | 77 << 12 | 0xfac;
    for (load, input) in [
        (SIMPLE_LOAD, Input::VertexId),
        (INSTANCE_LOAD, Input::InstanceId),
    ] {
        let binary = binary(&[&load, &EXPORT], 5);
        let plan = fetch_plan(&binary).expect("a plan");
        let buffers = fetch::evaluate(&plan, &tables(descriptor(16, 100, word), 4));
        let index = IndexSource { input, base: 0 };
        assert_eq!(buffers[0].index, Some(index));
        assert_eq!(buffers[0].address(), ANY_BITS + 0x1003);
        assert_eq!(buffers[0].words(3).expect("words"), [3, 16, 100]);
        assert!(buffers[0].words(256).is_err());
        // Only the input the index comes from counts, and only up to the last record.
        let reach = buffers[0].reach(&(0..=9), &(0..=19)).expect("small");
        let last = if input == Input::VertexId { 9 } else { 19 };
        assert_eq!(reach, last * 16 + 4 + 16);
        let reach = buffers[0].reach(&(0..=1000), &(0..=1000)).expect("small");
        assert_eq!(reach, 99 * 16 + 4 + 16);
    }
}

/// A check that does not look at the index reads wherever the index goes.
#[test]
fn a_reach_that_does_not_fit_is_refused() {
    let binary = binary(&[&SIMPLE_LOAD, &EXPORT], 5);
    let plan = fetch_plan(&binary).expect("a plan");
    let word = 2 << 28 | 77 << 12 | 0xfac;
    let buffers = fetch::evaluate(&plan, &tables(descriptor(16, 1, word), 0));
    let reach = buffers[0].reach(&(0..=u32::MAX), &(0..=0));
    assert!(matches!(reach, Err(Error::FetchReach { .. })), "{reach:?}");
}

/// `s_lshl_b64` (GTA VI's vertex fetch) for every amount, with stray bits above the six it
/// reads.
#[test]
fn every_64_bit_left_shift_agrees_with_the_interpreter() {
    // s_lshl_b64 s[4:5] or vcc, s[0:1], s2; s6 = scc ? s2 : 5; then v0 to v2 as below.
    let sgprs = [0x8f84_0200, 0x8506_8502, 0x7e00_0204, 0x7e02_0205];
    let vcc = [0x8fea_0200, 0x8506_8502, 0x7e00_026a, 0x7e02_026b];
    let rest = [0x7e04_0206, 0xf800_180f, 0x0002_0100, 0xbf81_0000];
    for start in [sgprs, vcc] {
        let mut program = pixel(&[&start[..], &rest].concat(), 3);
        program.registers.color_formats = 9;
        let program = Program::new(program);
        let mut world = World::new(0, 3);
        for amount in 0..64 {
            for [low, high] in [[0x89ab_cdef, 0x8123_4567], [0x8000_0000, 1], [0, 0]] {
                world.user_data = vec![low, high, amount | 0xffff_ffc0 & low];
                let error = program.compare(&world).err();
                assert_eq!(error, None, "{high:08x}{low:08x} << {amount}");
            }
        }
    }
}

/// `s_bfe_u64` for every first bit and width, over bits that make each result different.
#[test]
fn every_64_bit_field_agrees_with_the_interpreter() {
    // s_bfe_u64 s[4:5], s[0:1], s2, or into vcc; s6 = scc ? s2 : 5; then v0 to v2.
    let sgprs = [0x9484_0200, 0x8506_8502, 0x7e00_0204, 0x7e02_0205];
    let vcc = [0x94ea_0200, 0x8506_8502, 0x7e00_026a, 0x7e02_026b];
    // v2 = s6; exp mrt0, v0, v1, v2, v0 done vm; s_endpgm
    let rest = [0x7e04_0206, 0xf800_180f, 0x0002_0100, 0xbf81_0000];
    for start in [sgprs, vcc] {
        let mut program = pixel(&[&start[..], &rest].concat(), 3);
        program.registers.color_formats = 9;
        let program = Program::new(program);
        let mut world = World::new(0, 3);
        for field in (0..64).flat_map(|first| (0..128).map(move |width| first | width << 16)) {
            for [low, high] in [[0x89ab_cdef, 0x8123_4567], [0x8000_0000, 1]] {
                world.user_data = vec![low, high, field | 0xff00_ffc0 & low];
                let compared = program.compare(&world);
                let error = compared.err();
                assert_eq!(error, None, "{field:08x} of {high:08x}{low:08x}");
            }
        }
    }
}
