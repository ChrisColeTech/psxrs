//! Codec modules registered on a context.

use super::{Ajm, INVALID_CONTEXT, INVALID_PARAMETER, arg, codec_name};
use crate::{Args, RegistryError};

impl Ajm {
    /// `ModuleRegister(context, codec, reserved)`: an unknown context, then an unknown codec.
    /// A known codec is recorded whether or not psxrs owns a decoder for it — the module's
    /// registration is real, and only a codec *instance* needs the decoder (shadPS4
    /// `audio/ajm.cpp` registers by id).
    pub(super) fn module_register(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAjmModuleRegister";
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        if codec_name(codec).is_none() {
            return Ok(INVALID_PARAMETER);
        }
        if !state.modules.contains(&(context, codec)) {
            state.modules.push((context, codec));
        }
        Ok(0)
    }

    /// `ModuleUnregister(context, codec)`.
    pub(super) fn module_unregister(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock("sceAjmModuleUnregister")?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        state.modules.retain(|module| *module != (context, codec));
        Ok(0)
    }
}
