//! What `PSXRS_LIFT_SAMPLE` reads of the runner from outside its process
//! (`cli/lift_run/lift_protocol/sampler/identify.rs`): every guest thread, main included, keeps a
//! pointer to a `ThreadContext` in one TLS slot, and the context starts with its guest id.

#[test]
fn every_guest_thread_keeps_its_id_first_in_its_tls_context() {
    let source = super::source(&super::manifest(&[]), 0x40_0000).expect("source");
    assert!(source.contains("typedef struct{uint64_t id;Cpu*cpu;}ThreadContext;"));
    let main = "ThreadContext main_context={1,&c};if(!TlsSetValue(context_slot,&main_context))";
    assert!(source.contains(main), "main is guest thread 1");
    let spawned = "ThreadContext context={t->id,c};if(!TlsSetValue(context_slot,&context))";
    assert!(source.contains(spawned));
    assert_eq!(
        source.matches("context_slot=TlsAlloc()").count(),
        1,
        "one slot"
    );
    assert!(
        source.contains("#define LX_THREADS 256"),
        "constants::sample::GUEST_THREADS"
    );
}
