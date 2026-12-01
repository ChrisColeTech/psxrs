//! `sceAppContentAppParamGetInt(id, *value)`: id 0 is the SKU flag (3: the full application, not
//! a trial); ids 1 to 4 are the title's `USER_DEFINED_PARAM_n` integers from
//! `/app0/sce_sys/param.sfo`, read through the VFS, 0 when the title defines none; any other id
//! or a null output is the parameter error. reference-matched: shadPS4Plus
//! `app_content/app_content.cpp:128-155`, `app_content.h:20-21` (no session check, as there);
//! AnyPS5-ps4 `libSceAppContent/Export.cpp:23,106-119`.

use std::sync::Arc;

use package::formats::sfo;

use crate::{Args, Registry, RegistryError, Value, Vfs};

const NAME: &str = "sceAppContentAppParamGetInt";
const PARAM_SFO: &str = "/app0/sce_sys/param.sfo";
const PARAMETER: u64 = 0x80d9_0002;
const SKU_FLAG_FULL: u32 = 3;
const USER_PARAMETERS: u64 = 4;
/// Checked before the file is read whole: a real `param.sfo` is a few kilobytes.
const PARAM_SFO_LIMIT: u64 = 1 << 20;

/// Registers the application-parameter query over the title's `param.sfo` in `vfs`.
pub fn register_app_parameters(registry: &mut Registry, vfs: Vfs) -> Result<(), RegistryError> {
    registry.register_with_arity(
        "libSceAppContent",
        "99b82IKXpH4",
        NAME,
        2,
        Arc::new(move |args| parameter(args, &vfs)),
    )
}

fn parameter(args: &dyn Args, vfs: &Vfs) -> Result<Value, RegistryError> {
    let (id, output) = (
        args.integer(0).unwrap_or(u64::MAX),
        args.integer(1).unwrap_or(0),
    );
    let id = id & 0xffff_ffff;
    if output == 0 || id > USER_PARAMETERS {
        return Ok(Value::Integer(PARAMETER));
    }
    let value = if id == 0 {
        SKU_FLAG_FULL
    } else {
        user_parameter(vfs, id)?
    };
    args.write_memory(output, &value.to_le_bytes())?;
    Ok(Value::Integer(0))
}

fn user_parameter(vfs: &Vfs, id: u64) -> Result<u32, RegistryError> {
    let failed = |error: String| RegistryError::new(NAME, PARAM_SFO, error);
    let Some(mut file) = vfs.open(PARAM_SFO)? else {
        return Err(failed("the title has no param.sfo".to_owned()));
    };
    let size = file.size().map_err(failed)?;
    if size > PARAM_SFO_LIMIT {
        return Err(failed(format!("{size} bytes is not a param.sfo")));
    }
    let mut bytes = vec![0u8; size as usize];
    let read = file.read_at(0, &mut bytes).map_err(failed)?;
    let key = format!("USER_DEFINED_PARAM_{id}");
    sfo::integer(PARAM_SFO, 0, &bytes[..read], &key)
        .map(|value| value.unwrap_or(0))
        .map_err(|error| failed(error.to_string()))
}
