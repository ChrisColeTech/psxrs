use crate::constants::{MAX_GUEST_STACK, MAX_GUEST_THREADS, MIN_GUEST_STACK};
use crate::{LoadedPackage, RuntimeError, SyntheticHooks};

pub(crate) fn validate_hooks(
    package: &LoadedPackage,
    hooks: &SyntheticHooks,
) -> Result<(), RuntimeError> {
    if hooks.thread_count == 0 || hooks.thread_count > MAX_GUEST_THREADS {
        return Err(RuntimeError::new(
            "guest threads",
            hooks.thread_count.to_string(),
            format!("outside 1..={MAX_GUEST_THREADS}"),
        ));
    }
    if !(MIN_GUEST_STACK..=MAX_GUEST_STACK).contains(&hooks.stack_size) {
        return Err(RuntimeError::new(
            "guest thread stack",
            hooks.stack_size.to_string(),
            format!("outside {MIN_GUEST_STACK}..={MAX_GUEST_STACK}"),
        ));
    }
    let addresses = hooks
        .initializers
        .iter()
        .chain(&hooks.finalizers)
        .chain(&hooks.tls_callbacks)
        .copied()
        .chain([
            hooks.main,
            hooks.thread_entry,
            hooks.callback,
            hooks.red_zone_leaf,
        ]);
    if let Some(address) = addresses
        .into_iter()
        .find(|address| !package.contains_executable(*address))
    {
        return Err(RuntimeError::new(
            "runtime hook",
            format!("{address:#x}"),
            "outside executable package sections",
        ));
    }
    Ok(())
}
