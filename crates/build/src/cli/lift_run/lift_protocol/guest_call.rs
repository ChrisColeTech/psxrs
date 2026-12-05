use os::{GuestCall, GuestCallResult, RegistryError};

pub(super) fn encode(call: GuestCall) -> String {
    match call {
        GuestCall::Current => String::new(),
        GuestCall::Spawn(context) => {
            let name: String = context
                .name
                .bytes()
                .map(|byte| format!("{byte:02x}"))
                .collect();
            format!(
                "SPAWN {:x} {:x} {:x} {} {} {name}",
                context.entry,
                context.argument,
                context.stack_size,
                u8::from(context.detached),
                context.priority
            )
        }
        GuestCall::Join { thread } => format!("JOIN {thread:x}"),
        GuestCall::Detach { thread } => format!("DETACH {thread:x}"),
        GuestCall::Exit { value } => format!("EXIT {value:x}"),
        GuestCall::Invoke { entry, argument } => format!("INVOKE {entry:x} {argument:x}"),
        GuestCall::Function { entry, arguments } => {
            let [first, second, third, fourth] = arguments;
            format!("FUNCTION {entry:x} {first:x} {second:x} {third:x} {fourth:x}")
        }
        GuestCall::ThreadExitHook { entry } => format!("DTORS {entry:x}"),
    }
}

pub(super) fn parse_result(line: &str) -> Result<GuestCallResult, RegistryError> {
    let values: Vec<_> = line.split_ascii_whitespace().collect();
    if values.len() != 3 || values[0] != "CALL" {
        return Err(protocol_error(line));
    }
    Ok(GuestCallResult {
        thread: hex(values[1])?,
        value: hex(values[2])?,
    })
}

fn hex(value: &str) -> Result<u64, RegistryError> {
    u64::from_str_radix(value, 16).map_err(|error| protocol_error(error.to_string()))
}

fn protocol_error(detail: impl Into<String>) -> RegistryError {
    RegistryError::new("lift protocol", "guest call", detail)
}

/// A `READ` answer's hex digits into `output`, which they must fill exactly.
pub(super) fn decode(value: &str, output: &mut [u8]) -> Result<(), RegistryError> {
    let failed = |detail: String| RegistryError::new("lift protocol", "read", detail);
    if value.len() != output.len() * 2 {
        return Err(failed("wrong byte count".to_owned()));
    }
    for (index, byte) in output.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&value[index * 2..index * 2 + 2], 16)
            .map_err(|error| failed(error.to_string()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::parse_result;

    /// The runner answers `ERROR` for a call that has no result.
    #[test]
    fn only_an_answer_with_a_result_is_one() {
        let result = parse_result("CALL 0 77").expect("a result");
        assert_eq!((result.thread, result.value), (0, 0x77));
        for answer in ["ERROR", "ERROR 0 77", "CALL 0", "CALL 0 77 1", ""] {
            assert!(parse_result(answer).is_err(), "{answer}");
        }
    }
}
