//! Resource registration: names for owners and their memory, which development tools show.
//! A retail console does not have it. `sceAgcDriverRegisterOwner(owner *, name)` and
//! `sceAgcDriverRegisterResource(resource *, owner, memory, size, name, type, user data)`
//! answer that it is unavailable, read no argument and write nothing. A title handles that:
//! Tetris Forever registers no resource once its owner is refused.
//!
//! reference-matched: AnyPS5 `libSceAgcDriver/Resource/src/Registration.cpp` (both calls). Its
//! source for the code is another call of the family: obSCEne measured
//! `sceAgcDriverGetResourceRegistrationMaxNameLength` on a PS5 (system software 12.40), which
//! answered it and wrote nothing. That these two calls answer the same is not measured. rps5e
//! differs (`agc/driver.rs:325-400`): it keeps both and answers 0, though it answers this code
//! for four related calls (`:539-558`). The measured code is used.

use super::Row;

const UNAVAILABLE: u64 = 0x8a6c_9018;

pub(super) const FUNCTIONS: [Row; 2] = [
    ("X-Nm5KLREeg", "sceAgcDriverRegisterOwner", 2, |_| {
        Ok(UNAVAILABLE)
    }),
    ("W5z4eZrjEas", "sceAgcDriverRegisterResource", 7, |_| {
        Ok(UNAVAILABLE)
    }),
];
