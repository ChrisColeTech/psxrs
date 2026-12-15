use super::super::checks::validate;
use super::{GROUP, LaneModule, Memory, Walk, buffer, lane, loads, others};
use shader::{BoundMemory, DispatchMemory, DispatchSize, MemoryRange};

/// Follow complete SPIR-V instructions, not words resembling opcodes. Match the
/// conditional buffer load and the zero from the bypass predecessor at the merge.
fn guards(words: &[u32]) -> usize {
    validate(words);
    assert_eq!(words[0], 0x0723_0203);
    let mut code = &words[5..];
    let mut ops = Vec::new();
    while !code.is_empty() {
        let width = (code[0] >> 16) as usize;
        assert!(width > 0);
        ops.push((code[0] & 0xffff, &code[1..width]));
        code = &code[width..];
    }
    let mut found = 0;
    for (i, window) in ops.windows(7).enumerate() {
        let [
            (250, branch),
            (248, yes),
            (65, ptr),
            (61, load),
            (249, jump),
            (248, end),
            (245, phi),
        ] = window
        else {
            continue;
        };
        let before = ops[..i].iter().rev().find(|op| op.0 == 248).unwrap().1[0];
        assert_eq!(branch[1..], [yes[0], end[0]]);
        assert_eq!(load[2], ptr[1]);
        assert_eq!(jump[0], end[0]);
        assert_eq!(phi[2..4], [load[1], yes[0]]);
        assert_eq!(phi[5], before);
        assert!(
            ops.iter()
                .any(|(op, args)| *op == 43 && args == &[phi[0], phi[4], 0])
        );
        found += 1;
    }
    found
}

#[test]
fn warm_shrink_and_regrowth_change_the_guard_not_the_code_number() {
    let mut walk = Walk::default();
    let mut bin = loads(1);
    let key = (7, GROUP, 24);
    let memory = Memory(Vec::new());
    let mut proven = None;
    for (bytes, cap, attempts) in [(12, 3, 2), (13, 3, 1), (11, 2, 2), (0, 0, 2), (16, 3, 2)] {
        bin.registers.user_sgprs[2] = bytes;
        let ready = walk.select(key, &bin, &memory).unwrap();
        assert_eq!(walk.attempts.len(), attempts);
        assert_eq!(ready.variant.lengths[0].1, cap);
        assert_eq!(guards(&ready.spirv), usize::from(cap < 3));
        if cap == 3 {
            assert_eq!(*proven.get_or_insert(ready.key), ready.key);
        }
    }
    assert_eq!(walk.state.modules.len(), 4);
    assert!(walk.state.modules.keys().any(|k| k.1.tables.is_none()));
    let user = [buffer(4096, 4096), buffer(8192, 4096)].concat();
    let dynamic = lane::binary(&lane::LOAD_ADD, user, lane::RESOURCES, GROUP);
    let other = (8, GROUP, lane::RESOURCES);
    let ready = walk.select(other, &dynamic, &memory).unwrap();
    assert!(ready.variant.lengths.is_empty());
    assert_eq!(guards(&ready.spirv), 1);
    assert_eq!(
        walk.select(key, &bin, &memory).unwrap().key,
        proven.unwrap()
    );
    walk.check_keys();
}

#[test]
fn lengths_are_ordered_and_first_match_does_not_authorize_bad_memory() {
    let mut walk = Walk::default();
    let key = (8, GROUP, 24);
    let bin = loads(4);
    let ready = walk.select(key, &bin, &Memory(Vec::new())).unwrap();
    let entry = walk.state.module(key, &ready.variant, &bin, false).unwrap();
    let reach = entry.shader.constant_reach();
    assert_eq!(reach.len(), 2);
    let (a, b) = (reach[0].0, reach[1].0);
    assert!(a < b);
    assert_eq!(reach, [(a, 5), (b, 6)]);
    let bound = |binding, bytes| BoundMemory {
        binding,
        range: MemoryRange { address: 0, bytes },
    };
    for (bytes, cap) in [
        (0, 0),
        (3, 0),
        (19, 4),
        (20, 5),
        (1 << 34, 5),
        (u64::MAX, 5),
    ] {
        let current = [bound(b, 23), bound(a, bytes), bound(a, 40), bound(b, 24)];
        assert_eq!(entry.known_dwords(&current), [(a, cap), (b, 5)]);
        assert_eq!(
            entry.known_dwords(&current),
            entry.shader.known_dwords(&current)
        );
    }
    let bad = |bindings: &[BoundMemory]| {
        let dispatch = DispatchMemory {
            first_group: [0; 3],
            size: DispatchSize::Groups([1; 3]),
            user_data: &bin.registers.user_sgprs,
            bindings,
            others: &others(),
        };
        entry
            .shader
            .lane_inputs(&dispatch, &mut |_| None)
            .err()
            .unwrap()
            .to_string()
    };
    let mut bindings = ready.data.bindings;
    let pos = bindings.iter().position(|it| it.binding == a).unwrap();
    bindings.push(bindings[pos]);
    assert!(bad(&bindings).contains("given twice"));
    bindings.retain(|it| it.binding != a);
    assert_eq!(entry.known_dwords(&bindings), [(b, 6)]);
    assert!(bad(&bindings).contains("no memory"));
}
