use os::RegistryError;

use super::is_fault;

#[test]
fn a_released_wait_is_not_the_stop() {
    let released = RegistryError::new(os::LIFECYCLE_STOP, "scePthreadCondWait", "released");
    assert!(!is_fault(&released));
    let missing = RegistryError::new("Unimplemented", "libSceVideoOut:Up36PTk687E", "none");
    assert!(is_fault(&missing));
}
