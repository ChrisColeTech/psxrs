use std::collections::BTreeSet;

use iced_x86::{
    BlockEncoder, BlockEncoderOptions, Decoder, DecoderOptions, FlowControl, Instruction,
    InstructionBlock,
};

use crate::constants::NEAR_JUMP_BYTES;
use crate::{ModuleInput, RelinkError};

pub fn decode(input: &ModuleInput) -> Result<Vec<Instruction>, RelinkError> {
    let mut instructions = Vec::with_capacity(input.code_extents.len());
    for extent in &input.code_extents {
        let bytes = loader::formats::address::virtual_bytes(
            &input.image,
            &input.bytes,
            extent.address,
            extent.size as u64,
            "code extent",
        )?;
        let mut decoder = Decoder::with_ip(64, bytes, extent.address, DecoderOptions::NONE);
        let instruction = decoder.decode();
        if instruction.is_invalid() || instruction.len() != extent.size || decoder.can_decode() {
            return Err(RelinkError::new(
                &input.path,
                extent.address,
                "code extent",
                "does not contain exactly one instruction",
            ));
        }
        instructions.push(instruction);
    }
    instructions.sort_by_key(Instruction::ip);
    Ok(instructions)
}

pub fn targets(input: &ModuleInput, instructions: &[Instruction]) -> BTreeSet<u64> {
    let mut targets: BTreeSet<u64> = input.protected_targets.iter().copied().collect();
    for instruction in instructions {
        if matches!(
            instruction.flow_control(),
            FlowControl::Call | FlowControl::ConditionalBranch | FlowControl::UnconditionalBranch
        ) {
            targets.insert(instruction.near_branch_target());
        }
    }
    targets
}

pub fn window(
    file: &str,
    address: u64,
    instructions: &[Instruction],
    targets: &BTreeSet<u64>,
) -> Result<Vec<Instruction>, RelinkError> {
    let index = instructions
        .binary_search_by_key(&address, Instruction::ip)
        .map_err(|_| RelinkError::new(file, address, "patch window", "site is not decoded code"))?;
    let mut window = vec![instructions[index]];
    let mut size = instructions[index].len();
    let mut cursor = index;
    while size < NEAR_JUMP_BYTES {
        let Some(next) = instructions.get(cursor + 1).copied() else {
            break;
        };
        let previous = instructions[cursor];
        if previous.next_ip() != next.ip()
            || targets.contains(&next.ip())
            || previous.flow_control() != FlowControl::Next
        {
            break;
        }
        size += next.len();
        window.push(next);
        cursor += 1;
    }
    if size >= NEAR_JUMP_BYTES {
        return Ok(window);
    }
    window.clear();
    window.push(instructions[index]);
    size = instructions[index].len();
    cursor = index;
    while size < NEAR_JUMP_BYTES && cursor > 0 {
        let previous = instructions[cursor - 1];
        let first = instructions[cursor];
        if previous.next_ip() != first.ip()
            || targets.contains(&first.ip())
            || previous.flow_control() != FlowControl::Next
        {
            break;
        }
        size += previous.len();
        window.insert(0, previous);
        cursor -= 1;
    }
    if size < NEAR_JUMP_BYTES {
        return Err(RelinkError::new(
            file,
            address,
            "patch window",
            "no protected-target-safe five-byte enclosing block",
        ));
    }
    Ok(window)
}

pub fn relocate(instruction: Instruction, ip: u64, file: &str) -> Result<Vec<u8>, RelinkError> {
    let result = BlockEncoder::encode(
        64,
        InstructionBlock::new(&[instruction], ip),
        BlockEncoderOptions::NONE,
    )
    .map_err(|error| RelinkError::new(file, instruction.ip(), "block copy", error.to_string()))?;
    Ok(result.code_buffer)
}

pub fn near_jump(from: u64, to: u64, file: &str) -> Result<[u8; 5], RelinkError> {
    let displacement = i32::try_from(to as i128 - (from + 5) as i128).map_err(|_| {
        RelinkError::new(
            file,
            from,
            "near jump",
            format!("target {to:#x} outside rel32 range"),
        )
    })?;
    let mut bytes = [0xE9, 0, 0, 0, 0];
    bytes[1..].copy_from_slice(&displacement.to_le_bytes());
    Ok(bytes)
}
