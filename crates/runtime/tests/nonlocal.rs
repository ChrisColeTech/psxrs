use runtime::{
    Cpu, FrameAction, FrameSite, GuestException, GuestFrame, GuestInvocations, InvocationKind,
    JumpContexts, UnwindStep,
};

#[test]
fn longjmp_restores_guest_state_and_preserves_memory_and_unsaved_mask() {
    let mut gpr = [0; 16];
    gpr[3] = 0x33;
    gpr[4] = 0x8000;
    let mut cpu = Cpu {
        gpr,
        rflags: 0x846,
        rip: 0x1010,
        frame_generation: 7,
        signal_mask: 0x11,
        ..Cpu::default()
    };
    let mut contexts = JumpContexts::default();
    contexts.setjmp(0x9000, 0x1000, 0x1015, &cpu);
    let mut memory = [1u8, 2, 3];
    cpu.gpr[3] = 0;
    cpu.gpr[4] = 0x7000;
    cpu.rflags = 2;
    cpu.signal_mask = 0x22;
    memory[1] = 9;
    contexts.longjmp(0x9000, 0x1000, 0, &mut cpu).unwrap();
    assert_eq!(cpu.gpr[0], 1);
    assert_eq!(cpu.gpr[3], 0x33);
    assert_eq!(cpu.gpr[4], 0x8000);
    assert_eq!(cpu.rflags, 0x846);
    assert_eq!((cpu.resume_owner, cpu.resume_pc), (0x1000, 0x1015));
    assert_eq!(cpu.signal_mask, 0x22);
    assert_eq!(memory, [1, 9, 3]);
}

#[test]
fn nested_sigsetjmp_and_invalid_owners_fail_by_name() {
    let mut cpu = Cpu {
        frame_generation: 4,
        signal_mask: 0xaa,
        ..Cpu::default()
    };
    let mut contexts = JumpContexts::default();
    contexts.sigsetjmp(1, 0x1000, 0x1010, &cpu, true);
    contexts.setjmp(2, 0x2000, 0x2020, &cpu);
    let wrong = contexts.longjmp(2, 0x1000, 2, &mut cpu).unwrap_err();
    assert_eq!(
        wrong.to_string(),
        "wrong_longjmp_owner_expected_0x2000_actual_0x1000"
    );
    cpu.signal_mask = 0x55;
    contexts.siglongjmp(1, 0x1000, 9, &mut cpu).unwrap();
    assert_eq!(cpu.signal_mask, 0xaa);
    assert_eq!(cpu.gpr[0], 9);
    contexts.invalidate_owner(0x1000);
    let stale = contexts.longjmp(1, 0x1000, 1, &mut cpu).unwrap_err();
    assert_eq!(stale.to_string(), "stale_longjmp_context_0x1");
    let invalid = contexts.longjmp(3, 0x1000, 1, &mut cpu).unwrap_err();
    assert_eq!(invalid.to_string(), "invalid_longjmp_context_0x3");
}

#[test]
fn exception_search_cleanup_nested_rethrow_and_uncaught_are_explicit() {
    let frames = vec![
        frame(
            0x1000,
            0x1014,
            0xaaaa,
            vec![FrameAction::Catch {
                type_id: 7,
                landing_pad: 0x1080,
            }],
        ),
        frame(0x2000, 0x2014, 0xbbbb, vec![FrameAction::Cleanup(0x2080)]),
        frame(0x3000, 0x3014, 0xcccc, vec![FrameAction::Cleanup(0x3080)]),
    ];
    let handler = runtime::search(&frames, 7).unwrap();
    assert_eq!(handler.frame, 0);
    assert_eq!(
        runtime::cleanup(&frames, 7, handler),
        vec![
            UnwindStep::Cleanup {
                owner: 0x3000,
                landing_pad: 0x3080
            },
            UnwindStep::Cleanup {
                owner: 0x2000,
                landing_pad: 0x2080
            },
            UnwindStep::Catch {
                owner: 0x1000,
                landing_pad: 0x1080,
                type_id: 7
            },
        ]
    );
    let nested = vec![
        frame(
            0x4000,
            0x4014,
            0xdddd,
            vec![
                FrameAction::Catch {
                    type_id: 8,
                    landing_pad: 0x4080,
                },
                FrameAction::Catch {
                    type_id: 7,
                    landing_pad: 0x4090,
                },
            ],
        ),
        frames[0].clone(),
    ];
    assert_eq!(runtime::search(&nested, 8).unwrap().owner, 0x4000);
    assert_eq!(runtime::rethrow(&nested, 7, 1).unwrap().owner, 0x4000);
    assert_eq!(
        runtime::search(&frames, 99).unwrap_err().to_string(),
        "uncaught_guest_exception_type_0x63"
    );
    assert_eq!(frames[2].return_address, 0xcccc);
    let mut cpu = Cpu::default();
    runtime::transfer(
        &mut cpu,
        GuestException {
            object: 0xdead,
            type_id: 7,
        },
        runtime::cleanup(&frames, 7, handler)[0],
    );
    assert_eq!(
        (cpu.resume_owner, cpu.resume_pc, cpu.unwind_status),
        (0x3000, 0x3080, 1)
    );
    assert_eq!((cpu.gpr[0], cpu.gpr[2]), (0xdead, 7));
}

#[test]
fn callbacks_and_atexit_calls_retain_guest_return_addresses() {
    let mut calls = GuestInvocations::default();
    calls.push(InvocationKind::Callback, 0x5000, 0x1234);
    calls.push(InvocationKind::AtExit, 0x6000, 0x5678);
    assert_eq!(calls.frames()[0].return_address, 0x1234);
    assert_eq!(calls.pop().unwrap().return_address, 0x5678);
}

fn frame(owner: u64, pc: u64, return_address: u64, actions: Vec<FrameAction>) -> GuestFrame {
    GuestFrame {
        owner,
        pc,
        return_address,
        sites: vec![FrameSite {
            start: owner + 0x10,
            end: owner + 0x20,
            actions,
        }],
    }
}
