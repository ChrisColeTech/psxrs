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
