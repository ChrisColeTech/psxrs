#![allow(clippy::unwrap_used)]

use super::{
    HASHES, IMAGES, LaneDispatch, Proof, ROWS, lookup, pipelines, recorded, refused, taken,
};

fn lane(key: u64) -> LaneDispatch<'static> {
    LaneDispatch {
        key,
        spirv: &[],
        groups: [1; 3],
        ranges: &[],
        words: None,
        gds: None,
        group: None,
    }
}

#[test]
fn selection_is_exact_and_invalid_lists_disable_the_entire_trace() {
    for bad in ["", "0", "1,", "+1", "xyz", "a,0xA", "1,10000000000000000"] {
        assert!(Proof::parse(bad).is_none(), "{bad}");
    }
    let many: Vec<_> = (0..=HASHES).map(|i| format!("{i:x}")).collect();
    assert!(Proof::parse(&many.join(",")).is_none());
    let proof = Proof::parse("abc, 0xFFFFFFFFFFFFFFFF").unwrap();
    assert!(proof.begin(0xab).is_none());
    assert!(proof.begin(0xabc).is_some());
    assert!(proof.begin(u64::MAX).is_some());
    let off = Proof(Vec::new());
    assert!(off.begin(0xabc).is_none());
    assert_eq!(off.summary(), "");
}

#[test]
fn only_recorded_keys_without_a_bank_take_prove_local_reuse() {
    let proof = Proof::parse("aa").unwrap();
    for action in [Some(false), None, None, Some(true)] {
        let _scope = proof.begin(0xaa).unwrap();
        pipelines(&[lane(17)]);
        if let Some(built) = action {
            taken(&[0xab; 32], built);
        }
        recorded();
    }
    let text = proof.summary();
    assert!(text.contains("dropped=0 rows=3"));
    for origin in ["preloaded", "built"] {
        assert!(text.contains(&format!("(\"{origin}\", {})", "ab".repeat(32))));
    }
    let local = text.lines().find(|l| l.contains("count=2 ")).unwrap();
    assert!(local.contains("keys: [17], takes: [], local: 1"));
    {
        let _scope = proof.begin(0xaa).unwrap();
        pipelines(&[lane(18)]);
        refused();
    }
    {
        let _scope = proof.begin(0xaa).unwrap();
        pipelines(&[lane(19)]);
        // A propagated driver error never reaches recorded().
    }
    let text = proof.summary();
    for outcome in ["Refused", "Error"] {
        let line = text.lines().find(|l| l.contains(outcome)).unwrap();
        assert!(line.contains("local: 0"));
    }
}

#[test]
fn cuts_and_other_threads_do_not_invent_builds() {
    let proof = Proof::parse("ab").unwrap();
    {
        let _scope = proof.begin(0xab).unwrap();
        pipelines(&[lane(10), lane(20)]);
        std::thread::spawn(|| taken(&[1; 32], true)).join().unwrap();
        taken(&[2; 32], false);
        recorded();
    }
    taken(&[1; 32], true);
    let text = proof.summary();
    assert!(text.contains("keys: [10, 20]"));
    assert!(text.contains("preloaded") && text.contains("local: 1"));
    assert!(!text.contains("built"));
}

#[test]
fn contention_and_capacity_are_visible_and_do_not_block() {
    let proof = Proof::parse("ab").unwrap();
    {
        let _held = proof.0[0].1.rows.lock().unwrap();
        let _scope = proof.begin(0xab).unwrap();
        assert!(proof.summary().contains("unavailable"));
    }
    for index in 0..=ROWS {
        let _scope = proof.begin(0xab).unwrap();
        lookup(Some(&[(0, 4); IMAGES + 1]), &[0; 3]);
        pipelines(&[lane(index as u64)]);
        recorded();
    }
    let text = proof.summary();
    assert!(text.contains(&format!("dropped=2 rows={ROWS}")));
    assert_eq!(text.matches("truncated: true").count(), ROWS);
    assert_eq!(text.matches("(0, None)").count(), IMAGES * ROWS);
}
