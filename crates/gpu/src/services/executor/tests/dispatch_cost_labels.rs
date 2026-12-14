use super::{Arc, Completion, Done, Error, GuestAccess, Memory, Mutex, Ordered};
use crate::constants::opcodes::DISPATCH_DIRECT;
use crate::services::measured::dispatch_cost::resolve::{Lane, Step};
use crate::services::measured::dispatch_cost::{Part, Path, path, program, scope, tests::mode};
use crate::services::measured::{packet, submit, take_measures};

#[derive(Default)]
struct Proof(Mutex<Vec<u64>>);

impl Completion for Proof {
    fn wait(&self, _: u64) -> Result<(), Error> {
        panic!("submission proof must not wait for completion");
    }

    fn sent(&self, serial: u64) -> Result<(), Error> {
        self.0.lock().unwrap().push(serial);
        if serial == 2 {
            return Err(Error::Driver("submission failed".into()));
        }
        Ok(())
    }
}

fn exercise(enabled: bool) -> Vec<String> {
    let _mode = mode(enabled);
    let memory = Memory::default();
    let ordered = Ordered::new(&memory);
    let proof = Arc::new(Proof::default());
    for serial in 1..=3 {
        let done = Done::new(proof.clone(), serial);
        let body = [0x504, serial as u32 * 256, 2 << 29, 7, 11];
        ordered.push(body, Some(done)).unwrap();
    }
    let mut words = Vec::new();
    let mut queue = |at, word| {
        words.push((at, word));
        true
    };
    let submission = submit();
    packet(DISPATCH_DIRECT, &[1; 3], || {
        program(0xcfe61c5c);
        path(Path::Lane);
        let _scope = scope(Part::Resolve);
        let mut lane = Lane::start();
        assert!(ordered.queue_pending(0x300, 8, &mut queue), "outside land");
        lane.next(Step::Land);
        assert!(ordered.queue_pending(0x100, 8, &mut queue));
        assert!(
            ordered.queue_pending(0x100, 8, &mut queue),
            "already queued"
        );
        assert!(!ordered.queue_pending(0x200, 8, &mut queue), "failed proof");
        Ok::<_, ()>(())
    })
    .unwrap();
    drop(submission);
    assert_eq!(*proof.0.lock().unwrap(), [3, 1, 2]);
    assert_eq!(words, [(768, 7), (772, 11), (256, 7), (260, 11)]);
    assert!(memory.0.lock().unwrap().is_empty());
    take_measures()
}

#[test]
fn real_pending_words_count_only_sent_inside_land_even_on_failure() {
    assert!(!exercise(false).iter().any(|s| s.starts_with("dispatch-")));
    let lines = exercise(true);
    let row = lines
        .iter()
        .find(|s| s.starts_with("dispatch-resolve v=1 path=Lane program=00000000cfe61c5c "))
        .unwrap();
    assert!(row.contains("land_other_calls=1 "));
    assert!(row.contains("sent_calls=2 "));
    assert!(row.contains("sent_errors=1 "));
    assert!(row.ends_with("invalid=0"));
}

#[test]
fn recorder_cost_missing_and_composed_non_recorder_proofs_keep_short_circuits() {
    let _mode = crate::services::measured::dispatch_cost::recorder_cost::mode();
    let memory = Memory::default();
    let ordered = Ordered::new(&memory);
    let proof = Arc::new(Proof::default());
    let done = |serial| Done::new(proof.clone(), serial);
    struct Block;
    impl Completion for Block {
        fn wait(&self, _: u64) -> Result<(), Error> {
            Err(Error::Driver("cannot settle".into()))
        }
    }
    ordered
        .push(
            [0x504, 64, 1 << 29, 0, 0],
            Some(Done::new(Arc::new(Block), 0)),
        )
        .unwrap();
    let composed = done(3).after(done(2));
    ordered
        .push([0x504, 128, 1 << 29, 9, 0], Some(composed))
        .unwrap();
    // The failed earlier settle leaves this proofless entry pending.
    assert!(ordered.push([0x504, 256, 1 << 29, 8, 0], None).is_err());
    let submission = submit();
    packet(DISPATCH_DIRECT, &[1; 3], || {
        let _scope = scope(Part::Resolve);
        let mut lane = Lane::start();
        lane.next(Step::Land);
        let mut queue = |_, _| panic!("neither entry can publish");
        assert!(!ordered.queue_pending(128, 4, &mut queue));
        assert!(!ordered.queue_pending(256, 4, &mut queue));
        Ok::<_, ()>(())
    })
    .unwrap();
    drop(submission);
    assert_eq!(*proof.0.lock().unwrap(), [2]);
    assert!(memory.0.lock().unwrap().is_empty());
    let lines = take_measures();
    let row = lines
        .iter()
        .find(|s| s.starts_with("recorder-cost v=1 source=sent total"))
        .unwrap();
    for word in [
        "parents=1",
        "calls=0",
        "composed=1",
        "no_recorder=1",
        "missing_done=1",
    ] {
        assert!(row.split_whitespace().any(|part| part == word), "{row}");
    }
    assert!(
        lines
            .iter()
            .any(|s| s.starts_with("dispatch-resolve v=1 total") && s.contains("sent_errors=1 "))
    );
}
