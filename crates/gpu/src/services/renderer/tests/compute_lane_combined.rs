//! One program consumes both the changing image and the changing constant buffer.

use super::super::{Source, TEXTURE, checks, program};
use super::{
    COMPILES, DefaultHasher, GROUP, Hash, Hasher, Memory, ShaderBinary, TABLE, Walk, buffer,
};
use crate::services::renderer::compute_codes::Codes;

fn combined(
    source: Source,
    kind: u32,
    offset: usize,
    stride: u32,
    records: u32,
) -> (ShaderBinary, Memory) {
    let (mut binary, mut memory) = program(source, kind, TEXTURE);
    binary.registers.user_sgprs[12] = TABLE as u32 + offset as u32;
    let mut input = buffer(0x4000_0000, records);
    input[1] = stride << 16;
    memory.0.resize(offset, 0);
    memory
        .0
        .extend(input.into_iter().flat_map(u32::to_le_bytes));
    let code = [
        0xc08c_0d00u32, // s_load_dwordx4 s[24:27], s[12:13], 0
        0xbf8c_007f,    // s_waitcnt lgkmcnt(0)
        0xe030_00f4,    // buffer_load_dword v8, off, s[24:27], 0 offset:244
        0x8006_0800,
        0xbf8c_0f70, // s_waitcnt vmcnt(0)
        0x4a08_0908, // v_add_i32 v4, vcc, v8, v4
    ];
    let store = binary.code.len() - 16;
    binary
        .code
        .splice(store..store, code.into_iter().flat_map(u32::to_le_bytes));
    (binary, memory)
}

#[test]
fn changed_types_and_structured_ranges_share_only_the_correct_variant() {
    let mut codes = Codes::default();
    let mut walk = Walk::default();
    let mut digest = DefaultHasher::new();
    let mut visits = 0;
    for source in [Source::S0, Source::S4, Source::Short, Source::Table] {
        let mut original = None;
        let mut prior = None;
        for (kind, offset, stride, records, bytes) in [
            (9, 64, 1, 246, 246),
            (8, 64, 2, 123, 248),
            (9, 64, 2, 123, 248),
            (9, 96, 2, 123, 248),
            (9, 96, 2, 122, 244),
            (9, 96, 1, 122, 122),
            (8, 64, 0, 0, 0),
            (9, 64, 1, 246, 246),
        ] {
            let (bin, mem) = combined(source, kind, offset, stride, records);
            let key = (codes.number(&bin.code), GROUP, super::super::RESOURCES);
            let fresh = Walk::default().select(key, &bin, &mem).unwrap();
            let found = walk.select(key, &bin, &mem).unwrap();
            assert_eq!(found, fresh);
            let ranges = &found.data.bindings;
            let input = ranges
                .iter()
                .find(|b| b.range.address == 0x4000_0000)
                .unwrap();
            assert_eq!(input.range.bytes, bytes);
            let cap = (bytes / 4).min(62) as u32;
            assert_eq!(found.variant.lengths, [(input.binding, cap)]);
            assert_eq!(found.data.images[0].1[3] >> 28, kind);
            let end = TABLE + offset as u64;
            for reads in &walk.reads {
                assert!(
                    reads
                        .windows(3)
                        .any(|w| w == [(end, 4), (end + 4, 4), (end + 8, 4)])
                );
            }
            if offset == 96 && records == 123 {
                assert_eq!(prior, Some(found.key), "new address, same type and cap");
                assert_eq!(walk.attempts.len(), 1);
            }
            if stride == 1 && records == 246 {
                assert_eq!(*original.get_or_insert(found.key), found.key);
            }
            prior = Some(found.key);
            checks::validate(&found.spirv);
            visits += walk.reads.len();
            walk.attempts.hash(&mut digest);
            walk.reads.hash(&mut digest);
            found.key.hash(&mut digest);
            found.spirv.hash(&mut digest);
            found.data.images.hash(&mut digest);
            found.data.words.hash(&mut digest);
            for b in ranges {
                (b.binding, b.range.address, b.range.bytes).hash(&mut digest);
            }
        }
        walk.check_keys();
    }
    assert_eq!(walk.state.direct.len(), 4);
    let entries = &walk.state.modules;
    println!(
        "reach-mix {:016x} selections=32 visits={visits} entries={} capacity={}",
        digest.finish(),
        entries.len(),
        entries.capacity()
    );
}

#[test]
fn failure_order_and_retry_exhaustion_leave_last_success_intact() {
    let key = (1, GROUP, super::super::RESOURCES);
    let make = |kind, bytes| combined(Source::S4, kind, 64, 1, bytes);
    let (bin, valid) = make(9, 248);
    let mut walk = Walk::default();
    let first = walk.select(key, &bin, &valid).unwrap();
    let (invalid, _) = make(14, 248);
    let mut short = make(9, 248).0;
    short.registers.user_sgprs.truncate(11);
    for bad in [&invalid, &short] {
        let error = walk.select(key, bad, &valid).unwrap_err();
        let count = walk.state.modules.len();
        assert_eq!(walk.select(key, bad, &valid).unwrap_err(), error);
        assert_eq!(walk.state.modules.len(), count);
        assert_eq!(walk.state.last[&key], first.variant);
        assert_eq!(walk.select(key, &bin, &valid).unwrap(), first);
    }
    let mut missing = Memory(valid.0.clone());
    missing.0.truncate(68);
    let at = TABLE + 64;
    for _ in 0..2 {
        assert!(walk.select(key, &bin, &missing).is_err());
        assert_eq!(walk.reads, [vec![(at, 4), (at + 4, 4)]]);
    }
    let (_, smaller) = make(9, 247);
    let alternating = |i| if i % 2 == 0 { &smaller } else { &valid };
    let error = walk.changing(key, &bin, alternating).unwrap_err();
    assert_eq!(error, "planning exhausted");
    assert_eq!(walk.attempts.len(), COMPILES + 1);
    let caps: Vec<_> = walk.attempts.iter().map(|v| v.lengths[0].1).collect();
    assert_eq!(caps, [62, 61, 62, 61]);
    assert_eq!(walk.state.last[&key], first.variant);
    assert_eq!(walk.select(key, &bin, &valid).unwrap(), first);
    assert_eq!(walk.attempts.len(), 1);
}

#[test]
fn integer_image_retry_keeps_the_new_buffer_proof() {
    let key = (1, GROUP, super::super::RESOURCES);
    let (mut bin, mem) = combined(Source::S4, 9, 64, 1, 248);
    let mut walk = Walk::default();
    let first = walk.select(key, &bin, &mem).unwrap();
    assert!(first.variant.numbers.is_empty());
    bin.registers.user_sgprs[5] |= 4 << 26; // uint
    let (_, short) = combined(Source::S4, 9, 64, 1, 247);
    let changed = walk.select(key, &bin, &short).unwrap();
    assert_eq!(walk.attempts.len(), 3);
    assert_eq!(walk.attempts[1].lengths[0].1, 61);
    assert_eq!(changed.variant.numbers.len(), 1);
    assert_eq!(changed.variant.lengths, walk.attempts[1].lengths);
    assert_ne!(first.key, changed.key);
    checks::validate(&changed.spirv);
    bin.registers.user_sgprs[5] &= !(4 << 26);
    assert_eq!(walk.select(key, &bin, &mem).unwrap(), first);
}

#[test]
fn store_order_and_sampler_retries_return_to_the_original_empty_reach() {
    use super::super::images;
    use super::lane;

    let mut walk = Walk::default();
    for stored in [true, false] {
        let key = (u32::from(stored), GROUP, images::IMAGE_RESOURCES);
        let code = if stored {
            images::STORE_TEXEL.to_vec()
        } else {
            images::image_program(&images::SAMPLE_LZ)
        };
        let mut user = buffer(0x1000, 4096).to_vec();
        user.extend(images::texture(TEXTURE));
        user.extend(images::sampler());
        let original = lane::binary(&code, user, key.2, GROUP);
        let mut changed = original.clone();
        let words = &mut changed.registers.user_sgprs;
        if stored {
            words[7] ^= 2 | 2 << 6; // swap red and blue
        } else {
            words[12] |= 1 << 20; // FORCE_DEGAMMA
        }
        let memory = Memory(Vec::new());
        let first = walk.select(key, &original, &memory).unwrap();
        assert!(first.variant.lengths.is_empty());
        let second = walk.select(key, &changed, &memory).unwrap();
        assert_eq!(walk.attempts.len(), 2);
        assert_ne!(first.key, second.key);
        assert_eq!(second.variant.orders.len(), usize::from(stored));
        assert_eq!(second.variant.degamma.len(), usize::from(!stored));
        checks::validate(&second.spirv);
        assert_eq!(walk.select(key, &original, &memory).unwrap(), first);
    }
}
