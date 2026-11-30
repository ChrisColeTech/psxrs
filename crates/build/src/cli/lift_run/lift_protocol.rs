mod context;

use std::path::Path;
use std::process::{Command, Stdio};

use context::{Channel, Context};
use os::{Backend, Call, ImportTrace, RegistryError, Value};

use crate::lift::Manifest;

pub(super) fn execute(
    root: &Path,
    manifest: &Manifest,
    direct_memory: u64,
) -> Result<Vec<ImportTrace>, String> {
    let mut child = Command::new(root.join("lift-image.exe"))
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;
    let stdin = child
        .stdin
        .take()
        .ok_or_else(|| "lift stdin missing".to_owned())?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| "lift stdout missing".to_owned())?;
    let channel = Channel::new(stdin, stdout);
    let registry = super::registry(manifest, direct_memory).map_err(|error| error.to_string())?;
    let hosts = host_imports(manifest);
    loop {
        let line = channel.read()?;
        if line.starts_with("DONE ") {
            if !line.starts_with("DONE 2 1 ") {
                return Err(format!("lift did not reach deliberate boundary: {line}"));
            }
            break;
        }
        let context = Context::parse(&line, channel.clone())?;
        let (library, nid) = hosts
            .get(context.index())
            .ok_or_else(|| format!("import context index {} is invalid", context.index()))?;
        let result = registry.call(Call {
            backend: Backend::Lift,
            thread: 0,
            module: library,
            nid,
            caller: context.caller(),
            args: &context,
        });
        respond(&channel, result)?;
    }
    let status = child.wait().map_err(|error| error.to_string())?;
    if !status.success() {
        return Err(format!("lift-image exited {status}"));
    }
    registry.trace().map_err(|error| error.to_string())
}

fn host_imports(manifest: &Manifest) -> Vec<(&str, &str)> {
    let mut values: Vec<_> = manifest
        .imports
        .iter()
        .filter(|import| import.resolution != relinker::ImportResolution::BundledGuest)
        .filter(|import| import.symbol_kind == 2)
        .map(|import| (import.library.as_str(), import.nid.as_str()))
        .collect();
    values.sort_unstable();
    values.dedup();
    values
}

fn respond(channel: &Channel, result: Result<Value, RegistryError>) -> Result<(), String> {
    let line = match result {
        Ok(Value::Integer(value)) => format!("RETURN I {value:x}"),
        Ok(Value::Float(value)) => format!("RETURN F {:x}", value.to_bits()),
        Err(_) => "ERROR".to_owned(),
    };
    channel.write(&line)
}
