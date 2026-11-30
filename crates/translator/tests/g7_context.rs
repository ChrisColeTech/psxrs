#![allow(clippy::unwrap_used)]

use std::path::Path;

use translator::{InstructionSupport, instruction_support};

const INFAMOUS: &str = r"P:\Games\PS4\DUMPS\inFAMOUS-Second-Son\CUSA00223";

#[test]
fn report_suspicious_strong_contexts() {
    if std::env::var_os("PSXRS_G7_CONTEXT").is_none() {
        return;
    }
    let program = loader::load_lift_program(Path::new(INFAMOUS)).unwrap();
    for module in &program.modules {
        for function in &module.functions {
            let extents: Vec<(u64, Vec<u8>)> = function
                .instructions
                .iter()
                .map(|instruction| (instruction.address, instruction.bytes.clone()))
                .collect();
            let decoded =
                translator::decode_instruction_extents("context", function.start, &extents, 0)
                    .unwrap();
            for (index, instruction) in decoded.instructions.iter().enumerate() {
                let support = instruction_support(instruction);
                let name = match support {
                    InstructionSupport::Implemented => continue,
                    InstructionSupport::NamedUnsupported(name)
                    | InstructionSupport::Invalid(name) => name,
                };
                if !suspicious(&name) {
                    continue;
                }
                println!(
                    "module={} owner={:#x} end={:#x} site={:#x} name={name}",
                    module.path,
                    function.start,
                    function.end,
                    instruction.ip()
                );
                let first = index.saturating_sub(2);
                let end = (index + 3).min(decoded.instructions.len());
                for nearby in &decoded.instructions[first..end] {
                    let raw = function
                        .instructions
                        .iter()
                        .find(|value| value.address == nearby.ip())
                        .map(|value| hex(&value.bytes))
                        .unwrap_or_default();
                    println!(
                        "  {:#x} bytes={} mnemonic={:?} op0={:?} op1={:?}",
                        nearby.ip(),
                        raw,
                        nearby.mnemonic(),
                        nearby.op0_kind(),
                        nearby.op1_kind()
                    );
                }
            }
        }
    }
}

fn suspicious(name: &str) -> bool {
    [
        "unsupported_in",
        "unsupported_out",
        "unsupported_cli",
        "unsupported_sti",
        "unsupported_hlt",
        "simd_operand",
        "simd_register",
        "register: unsupported_",
    ]
    .iter()
    .any(|value| name.contains(value))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
