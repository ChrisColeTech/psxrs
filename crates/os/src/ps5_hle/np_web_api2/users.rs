//! User contexts under a library context: one a user, ids the library's over a 16-bit slot
//! handed out in rotation (AnyPS5 `libSceNpWebApi2/Export.cpp:235-248, 261-267`).

use super::{
    INVALID_ARGUMENT, INVALID_CONTEXT, INVALID_LIB_CONTEXT_ID, LIB_CONTEXTS, USER_CONTEXT_EXISTS,
    USER_CONTEXT_NOT_FOUND, USER_SLOTS, UserContext, WebApi2, arg, rotate,
};
use crate::{Args, RegistryError};

impl WebApi2 {
    /// `CreateUserContext(library, user)`: the user context id.
    pub(super) fn create_user_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (library, user) = (arg(args, 0) as u32, arg(args, 1) as u32);
        if library == 0 || library > LIB_CONTEXTS {
            return Ok(INVALID_LIB_CONTEXT_ID);
        }
        if user == u32::MAX {
            return Ok(INVALID_ARGUMENT);
        }
        let mut state = self.lock("sceNpWebApi2CreateUserContext")?;
        let Some(context) = state.libraries.get_mut(&library) else {
            return Ok(INVALID_CONTEXT);
        };
        if context.users.values().any(|kept| kept.user == user) {
            return Ok(USER_CONTEXT_EXISTS);
        }
        let users = &context.users;
        let taken = |slot| users.contains_key(&(library << 16 | slot));
        let mut next = context.next_user;
        let Some(slot) = rotate(&mut next, USER_SLOTS, taken) else {
            return Ok(INVALID_ARGUMENT);
        };
        context.next_user = next;
        let id = library << 16 | slot;
        let kept = UserContext {
            user,
            ..UserContext::default()
        };
        context.users.insert(id, kept);
        Ok(u64::from(id))
    }

    pub(super) fn delete_user_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let id = arg(args, 0) as u32;
        let mut state = self.lock("sceNpWebApi2DeleteUserContext")?;
        let Some(library) = state.libraries.get_mut(&(id >> 16)) else {
            return Ok(INVALID_CONTEXT);
        };
        let gone = library.users.remove(&id).is_some();
        Ok(if gone { 0 } else { USER_CONTEXT_NOT_FOUND })
    }
}
