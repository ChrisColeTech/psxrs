//! A load after a store. Between two loop boundaries a module computes every value before its
//! first effect, so such a load would come first. `llvm-mc` assembled the words
//! (`-mcpu=bonaire`, and `-mcpu=gfx1013` for gfx10).
#![allow(clippy::expect_used, clippy::panic)]

use shader::{Generation, ShaderBinary, ShaderRegisters, ShaderStage, decode};

const S_ENDPGM: u32 = 0xbf81_0000;
/// buffer_store_dword v0, v1, s[0:3], 0 offen, on both consoles.
const STORE: &[u32] = &[0xe070_1000, 0x8000_0001];
/// buffer_load_dword v0, v1, s[0:3], 0 offen: through the V# the store writes through.
const LOAD: &[u32] = &[0xe030_1000, 0x8000_0001];
/// buffer_load_dword v0, v1, s[4:7], 0 offen: through another V#.
const LOAD_ELSEWHERE: &[u32] = &[0xe030_1000, 0x8001_0001];
/// v_cmp_lt_u32 vcc, v0, v1; s_and_saveexec_b64 s[18:19], vcc; s_cbranch_execz over two words.
const IF: &[u32] = &[0x7d82_0300, 0xbe92_246a, 0xbf88_0002];
/// s_andn2_b64 exec, s[18:19], exec; s_cbranch_execz over two words.
const ELSE: &[u32] = &[0x8afe_7e12, 0xbf88_0002];
/// s_mov_b64 exec, s[18:19]
const END_IF: &[u32] = &[0xbefe_0412];

/// Translates `parts` after `v1 = v2 = v0`, with a 2D image's T# in s[8:15]. A program with
/// a store needs a dispatch's check before its module can run, but not to be translated.
fn result(generation: Generation, parts: &[&[u32]]) -> Result<(), String> {
    let start = [0x7e02_0300, 0x7e04_0300];
    let words = [&start[..], &parts.concat(), &[S_ENDPGM]].concat();
    let mut user_data = vec![0; 16];
    user_data[11] = 9 << 28;
    let binary = ShaderBinary {
        generation,
        stage: ShaderStage::Compute,
        code: words.iter().flat_map(|word| word.to_le_bytes()).collect(),
        registers: ShaderRegisters::compute(user_data),
    };
    decode(&binary)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

/// `s16 = 0; do { body; s16 += 1 } while (s16 < 4)`
fn repeated(body: &[&[u32]]) -> Vec<u32> {
    let body = body.concat();
    let back = 0x1_0000 - (body.len() as u32 + 3);
    let end = [0x8110_8110, 0xbf04_8410, 0xbf85_0000 | back];
    [&[0xb010_0000][..], &body, &end].concat()
}

fn refused(generation: Generation, cases: &[(&str, &[&[u32]])]) {
    let found = cases.iter().filter_map(|(name, parts)| {
        let outcome = result(generation, parts);
        let by_name = matches!(&outcome, Err(error) if error.contains("load after a store"));
        (!by_name).then(|| format!("{name}: {outcome:?}"))
    });
    let found: Vec<String> = found.collect();
    assert!(found.is_empty(), "not refused by name: {found:#?}");
}

#[test]
fn every_kind_of_load_after_a_store_is_refused() {
    let kinds: [(&str, &[u32]); 3] = [
        ("buffer_load_dword", LOAD),
        // tbuffer_load_format_x v0, v1, s[0:3], 0 offen, as one 32-bit float
        ("tbuffer_load_format_x", &[0xeba0_1000, 0x8000_0001]),
        // s_buffer_load_dword s20, s[0:3], 0
        ("s_buffer_load_dword", &[0xc20a_0100]),
    ];
    for (name, load) in kinds {
        let before = result(Generation::Gfx7, &[load, STORE]);
        assert_eq!(before, Ok(()), "{name} before the store");
        refused(Generation::Gfx7, &[(name, &[STORE, load])]);
    }
}

/// A compute program's read of an image it doesn't store to may follow a store: its
/// dispatch's check refuses a store whose memory overlaps anything loaded
/// (`translate/order.rs`). gfx10's image tests have the image it stores (`gfx10_image_order`).
#[test]
fn a_dispatchs_image_read_may_follow_a_store_elsewhere() {
    // image_load v0, v[1:2], s[8:15] dmask:0x1 unorm
    let load: &[u32] = &[0xf000_1100, 0x0002_0001];
    assert_eq!(result(Generation::Gfx7, &[STORE, load]), Ok(()));
}

/// The same holds for a dword load through another V# (W-BUFFERS): if the two are the same
/// memory, the dispatch's check refuses the dispatch (`check_overlaps`).
#[test]
fn a_dispatchs_buffer_load_may_follow_a_store_elsewhere() {
    for generation in [Generation::Gfx7, Generation::Gfx10] {
        let found = result(generation, &[STORE, LOAD_ELSEWHERE]);
        assert_eq!(found, Ok(()), "{generation}");
    }
}

#[test]
fn a_branch_or_a_join_between_them_changes_nothing() {
    let cases: [(&str, &[&[u32]]); 4] = [
        ("the store is in a block", &[IF, STORE, END_IF, LOAD]),
        ("the load is in a block", &[STORE, IF, LOAD, END_IF]),
        (
            "each is in its own block",
            &[IF, STORE, END_IF, IF, LOAD, END_IF],
        ),
        // No lane runs both, but another lane's load can read what this one's store wrote.
        ("if and else", &[IF, STORE, ELSE, LOAD, END_IF]),
    ];
    refused(Generation::Gfx7, &cases);
}

#[test]
fn the_start_and_the_end_of_a_loop_separate_them() {
    let load = repeated(&[LOAD]);
    let store = repeated(&[STORE]);
    let cases: [(&str, &[&[u32]]); 5] = [
        ("a load in a loop after the store", &[STORE, &load]),
        ("a load after the store's loop", &[&store, LOAD]),
        ("a loop for each", &[&store, &load]),
        ("a loop between them", &[STORE, &load, LOAD]),
        // The store has run by the next turn's load.
        ("the next turn", &[&repeated(&[LOAD, STORE])]),
    ];
    for (name, parts) in cases {
        assert_eq!(result(Generation::Gfx7, parts), Ok(()), "{name}");
    }
    let (inside, after) = (repeated(&[STORE, LOAD]), repeated(&[LOAD]));
    let cases: [(&str, &[&[u32]]); 2] = [
        ("both in one turn", &[&inside]),
        ("both after a loop", &[&after, STORE, LOAD]),
    ];
    refused(Generation::Gfx7, &cases);
}

#[test]
fn gfx10_orders_a_load_after_a_store_instead_of_refusing_it() {
    // s_buffer_load_dword s16, s[0:3], 0: the V# the store writes through. A scalar load isn't
    // ordered at all (assumption, ours: the scalar cache isn't coherent with vector stores).
    let scalar: &[u32] = &[0xf420_0400, 0xfa00_0000];
    assert_eq!(result(Generation::Gfx10, &[scalar, STORE]), Ok(()));
    assert_eq!(result(Generation::Gfx10, &[STORE, scalar]), Ok(()));
    // A vector load of the same V# is ordered after the store by a barrier of the thread's own
    // accesses (assumption, ours: a thread reads its own store); the dispatch's check refuses
    // another thread's. gfx7 still refuses both (`every_kind_of_load_after_a_store_is_refused`).
    assert_eq!(result(Generation::Gfx10, &[STORE, LOAD]), Ok(()));
}
