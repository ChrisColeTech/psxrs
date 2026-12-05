//! Codec modules registered on a context.

use super::{Ajm, DECODED, INVALID_CONTEXT, INVALID_PARAMETER, arg, codec_name};
use crate::{Args, RegistryError};

impl Ajm {
    /// `ModuleRegister(context, codec, reserved)`: an unknown context, then an unknown codec;
    /// a codec psxrs does not decode stops the run by name.
    pub(super) fn module_register(&self, args: &dyn Args) -> Result<u64, RegistryError> {
        const NAME: &str = "sceAjmModuleRegister";
        let (context, codec) = (arg(args, 0) as u32, arg(args, 1) as u32);
        let mut state = self.lock(NAME)?;
        if !state.contexts.contains(&context) {
            return Ok(INVALID_CONTEXT);
        }
        let Some(name) = codec_name(codec) else {
            return Ok(INVALID_PARAMETER);
        };
        if !DECODED.contains(&codec) {
            let detail = format!("codec {codec} ({name}): psxrs has no decoder for it");
            return Err(RegistryError::new("Unimplemented", NAME, detail));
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
