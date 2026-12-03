use super::execution_guest_calls::GuestCalls;
use super::execution_tls::Slot;
use crate::package::ThreadLocal;

extern "sysv64" fn return_argument(value: u64) -> u64 {
    value + 1
}

fn calls() -> (GuestCalls, Slot) {
    let slot = Slot::new().expect("TLS slot");
    let calls = GuestCalls::new(
        ThreadLocal {
            bytes: vec![0; 0x40],
            tcb_offset: 0,
            dtv: vec![0],
            dtv_present: vec![false],
        },
        slot.index(),
        os::Registry::default(),
    );
    (calls, slot)
}

#[test]
fn guest_calls_spawn_join_invoke_and_reject_detached_join() {
    let (calls, _slot) = calls();
    calls.bind_current(1, 0x1000);
    let context = os::GuestThreadContext {
        entry: return_argument as *const () as u64,
        argument: 41,
        stack_size: 1 << 20,
        detached: false,
        priority: 700,
        name: "native-fixture".to_owned(),
    };
    let spawned = calls
        .call(os::GuestCall::Spawn(context.clone()))
        .expect("spawn");
    let joined = calls
        .call(os::GuestCall::Join {
            thread: spawned.thread,
        })
        .expect("join");
    assert_eq!(joined.value, 42);
    let invoked = calls
        .call(os::GuestCall::Invoke {
            entry: context.entry,
            argument: 9,
        })
        .expect("invoke");
    assert_eq!(invoked.value, 10);

    let detached = calls
        .call(os::GuestCall::Spawn(os::GuestThreadContext {
            detached: true,
            ..context
        }))
        .expect("detached spawn");
    assert!(
        calls
            .call(os::GuestCall::Join {
                thread: detached.thread,
            })
            .is_err()
    );
    calls.shutdown();
}
