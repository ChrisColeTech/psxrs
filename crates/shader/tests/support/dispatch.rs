//! Runs the one dispatch a test makes, through the check that every dispatch needs.
#![allow(dead_code, clippy::panic)]

use shader::{
    BoundMemory, DispatchInputs, DispatchMemory, DispatchModule, DispatchSize, Error, MemoryRange,
    OtherWork, Work,
};

/// Each buffer's bytes.
pub const BUFFER_BYTES: u32 = 0x1000;

/// No other work at all. These tests run nothing else.
pub fn nothing_else() -> OtherWork {
    let none = || Work::Known(Vec::new());
    OtherWork {
        same_queue: none(),
        other_queues: none(),
        gpu_copies: none(),
        cpu: none(),
    }
}

/// The address of the module's buffer `index`.
pub fn address(index: usize) -> u64 {
    0x10_0000 * (index as u64 + 1)
}

/// Checks a dispatch whose buffers are raw ones of `BUFFER_BYTES` each, all apart, with their
/// V#s written over `user_data`. Then it lends the dispatch's inputs to `record`.
pub fn run<T>(
    module: &DispatchModule,
    size: DispatchSize,
    user_data: &[u32],
    record: impl FnOnce(&DispatchInputs<'_>) -> T,
) -> Result<T, Error> {
    run_shaped(module, size, user_data, (0, 3, BUFFER_BYTES), record)
}

/// As `run`, with every buffer's V# given a stride, a range check and a record count.
pub fn run_shaped<T>(
    module: &DispatchModule,
    size: DispatchSize,
    user_data: &[u32],
    shaped: (u32, u32, u32),
    record: impl FnOnce(&DispatchInputs<'_>) -> T,
) -> Result<T, Error> {
    let (user_data, bindings) = descriptors(module, user_data, shaped);
    let others = nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size,
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    let approved = module.check(&dispatch, &mut |_| None)?;
    Ok(approved.run(record))
}

/// Whether the check accepts `module`'s dispatch and kept a raw, runtime-indexed load that
/// needs the device's robust access (`DispatchModule::check`, `CheckedDispatch::needs_robust`).
pub fn needs_robust(
    module: &DispatchModule,
    size: DispatchSize,
    user_data: &[u32],
) -> Result<bool, Error> {
    needs_robust_shaped(module, size, user_data, (0, 3, BUFFER_BYTES))
}

/// As `needs_robust`, with each buffer's V# given a stride, a range check and a record count.
pub fn needs_robust_shaped(
    module: &DispatchModule,
    size: DispatchSize,
    user_data: &[u32],
    shaped: (u32, u32, u32),
) -> Result<bool, Error> {
    let (user_data, bindings) = descriptors(module, user_data, shaped);
    let others = nothing_else();
    let dispatch = DispatchMemory {
        first_group: [0; 3],
        size,
        user_data: &user_data,
        bindings: &bindings,
        others: &others,
    };
    Ok(module.check(&dispatch, &mut |_| None)?.needs_robust())
}

/// The user data and bindings for `module`'s buffers and images.
fn descriptors(
    module: &DispatchModule,
    user_data: &[u32],
    (stride, check, records): (u32, u32, u32),
) -> (Vec<u32>, Vec<BoundMemory>) {
    let mut user_data = user_data.to_vec();
    let mut bindings = Vec::new();
    for (index, buffer) in module.resources().buffers.iter().enumerate() {
        assert!(buffer.location.hops.is_empty(), "{}", buffer.location);
        let range = MemoryRange {
            address: address(index),
            bytes: BUFFER_BYTES.into(),
        };
        let first = usize::from(buffer.location.register);
        let descriptor = [range.address as u32, stride << 16, records, check << 28];
        user_data[first..first + 4].copy_from_slice(&descriptor);
        bindings.push(BoundMemory {
            binding: buffer.binding,
            range,
        });
    }
    // Each image takes memory apart from the buffers' and the others'.
    for (index, image) in module.resources().images.iter().enumerate() {
        let range = MemoryRange {
            address: address(64 + index),
            bytes: BUFFER_BYTES.into(),
        };
        bindings.push(BoundMemory {
            binding: image.binding,
            range,
        });
    }
    (user_data, bindings)
}

/// The module's words, for a dispatch of one group.
pub fn spirv(module: &DispatchModule, user_data: &[u32]) -> Vec<u32> {
    let size = match module.resources().thread_limits {
        Some(_) => DispatchSize::Threads([1; 3]),
        None => DispatchSize::Groups([1; 3]),
    };
    let words = run(module, size, user_data, |inputs| inputs.spirv.to_vec());
    words.unwrap_or_else(|error| panic!("{error}"))
}
