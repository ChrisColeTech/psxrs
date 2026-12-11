use std::fmt::Write as _;
use std::sync::Arc;

use crate::{Args, Registry, RegistryError, Value};

const AF_INET: u64 = 2;
const AF_INET6: u64 = 28;
const INET_BYTES: usize = 4;
const INET6_BYTES: usize = 16;
const GROUPS: usize = 8;

pub(crate) fn register(registry: &mut Registry) -> Result<(), RegistryError> {
    registry.register(
        "libSceNet",
        "Nlev7Lg8k3A",
        "sceNetInit",
        Arc::new(|_args| {
            // The console's library takes no parameters here and returns 0 once its pools and
            // syncs exist; a disconnected run has those already, so its work is the state change.
            Ok(Value::Integer(0))
        }),
    )?;
    registry.register(
        "libSceNet",
        "cTGkc6-TBlI",
        "sceNetTerm",
        Arc::new(|_args| Ok(Value::Integer(0))),
    )?;
    registry.register(
        "libSceNet",
        "Rbvt+5Y2iEw",
        "sceNetNtohs",
        Arc::new(|args| {
            let host = args.integer(0).unwrap_or(0);
            Ok(Value::Integer(u64::from((host as u16).swap_bytes())))
        }),
    )?;
    registry.register(
        "libSceNet",
        "9vA2aW+CHuA",
        "sceNetInetNtop",
        Arc::new(|args| {
            let family = args.integer(0).unwrap_or(0);
            let source = args.integer(1).unwrap_or(0);
            let output = args.integer(2).unwrap_or(0);
            let size = args.integer(3).unwrap_or(0);
            let width = match family {
                AF_INET => INET_BYTES,
                AF_INET6 => INET6_BYTES,
                _ => 0,
            };
            if source == 0 || output == 0 || size == 0 || width == 0 {
                return Ok(Value::Integer(0));
            }
            let mut raw = [0u8; INET6_BYTES];
            if args.read_memory(source, &mut raw[..width]).is_err() {
                return Ok(Value::Integer(0));
            }
            let text = if width == INET_BYTES {
                inet_text(&raw[..width])
            } else {
                inet6_text(&raw[..width])
            };
            if write_terminated(args, output, size, text).is_err() {
                return Ok(Value::Integer(0));
            }
            Ok(Value::Integer(output))
        }),
    )
}

fn write_terminated(
    args: &dyn Args,
    output: u64,
    size: u64,
    text: String,
) -> Result<(), RegistryError> {
    if text.len() + 1 > size as usize {
        return Err(RegistryError::new(
            "sceNetInetNtop",
            format!("output {output:#x}"),
            format!("size {size} cannot hold the address text"),
        ));
    }
    let mut bytes = text.into_bytes();
    bytes.push(0);
    args.write_memory(output, &bytes)
}

fn inet_text(raw: &[u8]) -> String {
    let mut text = String::new();
    for (index, byte) in raw.iter().enumerate() {
        if index != 0 {
            text.push('.');
        }
        let _ = write!(text, "{byte}");
    }
    text
}

fn inet6_text(raw: &[u8]) -> String {
    let mut groups = [0u16; GROUPS];
    for (index, group) in groups.iter_mut().enumerate() {
        *group = u16::from_be_bytes([raw[index * 2], raw[index * 2 + 1]]);
    }
    let (start, count) = longest_zero_run(&groups);
    if count == GROUPS {
        return "::".to_owned();
    }
    let mut text = String::new();
    let mut index = 0;
    let mut compressed = false;
    while index < GROUPS {
        if index == start && !compressed {
            text.push_str("::");
            index += count;
            compressed = true;
            continue;
        }
        if !text.is_empty() && !text.ends_with("::") {
            text.push(':');
        }
        let _ = write!(text, "{:x}", groups[index]);
        index += 1;
    }
    text
}

fn longest_zero_run(groups: &[u16; GROUPS]) -> (usize, usize) {
    let mut best = (0usize, 0usize);
    let mut index = 0usize;
    while index < GROUPS {
        if groups[index] == 0 {
            let start = index;
            while index < GROUPS && groups[index] == 0 {
                index += 1;
            }
            if index - start > best.1 {
                best = (start, index - start);
            }
        } else {
            index += 1;
        }
    }
    if best.1 < 2 { (0, 0) } else { best }
}
