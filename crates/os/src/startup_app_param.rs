//! `sceAppContentAppParamGetInt(id, *value)`: id 0 is the SKU flag (3: the full application, not
//! a trial); ids 1 to 4 are the title's `USER_DEFINED_PARAM_n` integers from
//! `/app0/sce_sys/param.sfo`, read through the VFS, 0 when the title defines none; a PS5 title
//! has `param.json` instead, whose `userDefinedParamN` are read (rps5e
//! `ps5hle/app_content.rs:51-60,116-131`). Any other id or a null output is the parameter error. reference-matched: shadPS4Plus
//! `app_content/app_content.cpp:128-155`, `app_content.h:20-21` (no session check, as there);
//! AnyPS5-ps4 `libSceAppContent/Export.cpp:23,106-119`.

use std::sync::Arc;

use package::formats::{param_json, sfo};

use crate::{Args, Registry, RegistryError, Value, Vfs};

const NAME: &str = "sceAppContentAppParamGetInt";
const PARAM_SFO: &str = "/app0/sce_sys/param.sfo";
pub(crate) const PARAM_JSON: &str = "/app0/sce_sys/param.json";
const PARAMETER: u64 = 0x80d9_0002;
const SKU_FLAG_FULL: u32 = 3;
const USER_PARAMETERS: u64 = 4;
/// Checked before a file is read whole: a real one is a few kilobytes.
const PARAM_LIMIT: u64 = 1 << 20;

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
    let (sfo_key, json_key) = (
        format!("USER_DEFINED_PARAM_{id}"),
        format!("userDefinedParam{id}"),
    );
    title_integer(vfs, NAME, [&sfo_key, &json_key])
}

/// The title's integer `keys[0]` from the PS4's `param.sfo`, or else `keys[1]` from the PS5's
/// `param.json`; 0 when the title does not set it. Errors are named for the call `name`.
pub(crate) fn title_integer(
    vfs: &Vfs,
    name: &'static str,
    keys: [&str; 2],
) -> Result<u32, RegistryError> {
    if let Some(bytes) = whole(vfs, name, PARAM_SFO)? {
        return sfo::integer(PARAM_SFO, 0, &bytes, keys[0])
            .map(|value| value.unwrap_or(0))
            .map_err(|error| RegistryError::new(name, PARAM_SFO, error.to_string()));
    }
    let Some(bytes) = whole(vfs, name, PARAM_JSON)? else {
        let detail = "the title has neither param.sfo nor param.json";
        return Err(RegistryError::new(name, PARAM_JSON, detail));
    };
    param_json::integer(PARAM_JSON, &bytes, keys[1])
        .map(|value| value.unwrap_or(0))
        .map_err(|error| RegistryError::new(name, PARAM_JSON, error.to_string()))
}

/// The file's bytes, or none when the title has no such file.
pub(crate) fn whole(
    vfs: &Vfs,
    name: &'static str,
    path: &'static str,
) -> Result<Option<Vec<u8>>, RegistryError> {
    let failed = |error: String| RegistryError::new(name, path, error);
    let Some(mut file) = vfs.open(path)? else {
        return Ok(None);
    };
    let size = file.size().map_err(failed)?;
    if size > PARAM_LIMIT {
        return Err(failed(format!(
            "{size} bytes is not a title parameter file"
        )));
    }
    let mut bytes = vec![0u8; size as usize];
    let read = file.read_at(0, &mut bytes).map_err(failed)?;
    bytes.truncate(read);
    Ok(Some(bytes))
}
