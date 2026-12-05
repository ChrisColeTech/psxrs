//! Contexts (one a user and service label, at most 8, registered once by reading the label's
//! trophy package) and handles (counted from 1; every operation finishes within its call, so
//! destroying or aborting one has nothing to stop).

use std::sync::Arc;

use super::package::{Package, parse_package};
use super::{
    ALREADY_REGISTERED, CONTEXT_EXISTS, Context, INVALID_ARGUMENT, INVALID_CONTEXT, LOCALE,
    MOST_CONTEXTS, MOST_PACKAGE_BYTES, NOT_INSTALLED, TOO_MANY_CONTEXTS, Trophies, arg,
};
use crate::{Args, RegistryError};

impl Trophies {
    /// The package of service label `label`, or none when the title has none or it is not one.
    fn package(&self, label: u32) -> Result<Option<Package>, RegistryError> {
        let path = format!("/app0/sce_sys/trophy2/trophy{label:02}.ucp");
        let failed =
            |error: String| RegistryError::new("sceNpTrophy2RegisterContext", path.clone(), error);
        let Some(mut file) = self.vfs.open(&path)? else {
            return Ok(None);
        };
        let size = file.size().map_err(failed)?;
        if size > MOST_PACKAGE_BYTES {
            return Ok(None);
        }
        let mut bytes = vec![0; size as usize];
        let read = file.read_at(0, &mut bytes).map_err(failed)?;
        bytes.truncate(read);
        Ok(parse_package(&bytes, LOCALE))
    }

    /// `CreateContext(*context, user, label, options)`.
    pub(super) fn create_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (out, user, label, options) = (arg(args, 0), arg(args, 1), arg(args, 2), arg(args, 3));
        let (user, label) = (user as u32, label as u32);
        if out == 0 || options != 0 || (user as i32) < 0 {
            return Ok(INVALID_ARGUMENT);
        }
        let mut state = self.lock("sceNpTrophy2CreateContext")?;
        let mut kept = state.contexts.values();
        if kept.any(|kept| (kept.user, kept.label) == (user, label)) {
            return Ok(CONTEXT_EXISTS);
        }
        if state.contexts.len() == MOST_CONTEXTS {
            return Ok(TOO_MANY_CONTEXTS);
        }
        let id = state.next_context.max(1);
        if args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        state.next_context = id + 1;
        let package = None;
        state.contexts.insert(
            id,
            Context {
                user,
                label,
                package,
            },
        );
        Ok(0)
    }

    /// `RegisterContext(context, handle, options)`: reads the label's trophy package.
    pub(super) fn register_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (id, options) = (arg(args, 0) as u32, arg(args, 2));
        let mut state = self.lock("sceNpTrophy2RegisterContext")?;
        let Some(context) = state.contexts.get_mut(&id) else {
            return Ok(INVALID_CONTEXT);
        };
        if options != 0 {
            return Ok(INVALID_ARGUMENT);
        }
        if context.package.is_some() {
            return Ok(ALREADY_REGISTERED);
        }
        let Some(package) = self.package(context.label)? else {
            return Ok(NOT_INSTALLED);
        };
        context.package = Some(Arc::new(package));
        Ok(0)
    }

    pub(super) fn destroy_context(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let mut state = self.lock("sceNpTrophy2DestroyContext")?;
        let gone = state.contexts.remove(&(arg(args, 0) as u32)).is_some();
        Ok(if gone { 0 } else { INVALID_CONTEXT })
    }

    /// `CreateHandle(*handle)`: handles count from 1.
    pub(super) fn create_handle(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let out = arg(args, 0);
        let mut state = self.lock("sceNpTrophy2CreateHandle")?;
        let id = state.next_handle.max(1);
        if out == 0 || args.write_memory(out, &id.to_le_bytes()).is_err() {
            return Ok(INVALID_ARGUMENT);
        }
        state.next_handle = id + 1;
        Ok(0)
    }

    /// `DestroyHandle(handle)`, `AbortHandle(handle)`: no operation outlives its call.
    pub(super) fn handle_done(&self, _: &dyn Args) -> Result<u64, RegistryError> {
        Ok(0)
    }
}
