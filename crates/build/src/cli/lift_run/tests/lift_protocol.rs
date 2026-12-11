use super::imports::Bound;

/// The runner's thread-finish request (`LX_KEY_NEXT`) names the runtime's own call; any other
/// index names a host import of the title, and one past them is refused. Each is bound to the
/// registry once: the startup registry has the runtime call, and not the made-up imports.
#[test]
fn the_key_destructor_request_names_the_runtime_call() {
    let hosts = [("libkernel", "aaa"), ("libkernel", "bbb")];
    let mut registry = os::Registry::default();
    os::register_startup(&mut registry, 1 << 30).expect("startup");
    let bound = Bound::new(&registry, &hosts);
    let names = |index| {
        bound
            .get(index)
            .map(|import| (import.module(), import.nid(), import.registered()))
    };
    let next = (os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT, true);
    assert_eq!(names(0xffff_ffff), Ok(next));
    assert_eq!(names(1), Ok(("libkernel", "bbb", false)));
    assert!(bound.get(2).is_err());
}
