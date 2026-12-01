use os::RegistryError;

use super::{import_of, is_fault};

/// The runner's thread-finish request (`LX_KEY_NEXT`) names the runtime's own call; any other
/// index names a host import of the title, and one past them is refused.
#[test]
fn the_key_destructor_request_names_the_runtime_call() {
    let hosts = [("libkernel", "aaa"), ("libkernel", "bbb")];
    assert_eq!(
        import_of(&hosts, 0xffff_ffff),
        Ok((os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT))
    );
    assert_eq!(import_of(&hosts, 1), Ok(("libkernel", "bbb")));
    assert!(import_of(&hosts, 2).is_err());
    let mut registry = os::Registry::default();
    os::register_startup(&mut registry, 1 << 30).expect("startup");
    assert!(registry.contains(os::RUNTIME_LIBRARY, os::THREAD_SPECIFIC_NEXT));
}

#[test]
fn a_released_wait_is_not_the_stop() {
    let released = RegistryError::new(os::LIFECYCLE_STOP, "scePthreadCondWait", "released");
    assert!(!is_fault(&released));
    let missing = RegistryError::new("Unimplemented", "libSceVideoOut:Up36PTk687E", "none");
    assert!(is_fault(&missing));
}
