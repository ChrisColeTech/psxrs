//! The messages between the host and the runner, as the runner's C holds them. When one changes,
//! an older host and a newer image (or the other way round) misread each other.

use std::collections::BTreeSet;

use crate::constants::relink::PROTOCOL;
use crate::lift::runner;

/// Protocol 2 keeps the control messages and adds the binary import slots (runner_slots); 3 adds
/// `RESERVE` (address space without memory).
const MESSAGES: [&str; 34] = [
    "BASE",
    "CALL %u %llx",
    "CALL %u 0 %llx 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 %llx",
    "DETACH",
    "DONE %u %u %llx %llx %llx %u %llx %llx %u\\n",
    "DTORS",
    "ERROR",
    "FUNCTION",
    "INVOKE",
    "JOIN",
    "MAP",
    "PROTECT",
    "QUERY",
    "READ",
    "REQ ",
    "REQ %llx %llx %15s",
    "REQ %llx %llx %s\\n",
    "RES ",
    "RES %llx ",
    "RES %llx %n",
    "RES %llx BASE %llx\\n",
    "RES %llx CALL %llx %llx\\n",
    "RES %llx CALL %llx 0\\n",
    "RES %llx CALL 0 %llx\\n",
    "RES %llx CALL 0 0\\n",
    "RES %llx ERROR\\n",
    "RES %llx MAPPED %d\\n",
    "RES %llx MAPPED %llx\\n",
    "RES %llx OK\\n",
    "RESERVE",
    "RETURN %c %llx",
    "SPAWN",
    "UNMAP",
    "WRITE",
];

/// The C string literals that are a message, part of one, or a request's name.
fn messages(source: &str) -> BTreeSet<&str> {
    let words = ["REQ", "RES", "CALL", "RETURN", "DONE", "ERROR"];
    let literals = source.split('"').skip(1).step_by(2);
    let is_request = |text: &str| source.contains(&format!("strcmp(op,\"{text}\")"));
    literals
        .filter(|text| words.iter().any(|word| text.starts_with(word)) || is_request(text))
        .collect()
}

#[test]
fn a_changed_message_needs_a_new_protocol_version() {
    let source = runner::source(&super::package::native(), 0x40_0000).expect("source");
    let found: Vec<&str> = messages(&source).into_iter().collect();
    assert_eq!(
        (PROTOCOL, found.as_slice()),
        (3, MESSAGES.as_slice()),
        "a message changed: raise constants::relink::PROTOCOL, and list its messages here"
    );
}
