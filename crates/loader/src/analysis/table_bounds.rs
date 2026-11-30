//! The entry count of an indexed jump table, proven by a `cmp reg, imm` in the block that indexes
//! it: on the selector itself, or on the register the selector was copied from
//! (`mov ecx,esi; cmp esi,N; ja ...; movsxd rcx,[rax+rcx*4]`) when that register is not written
//! after the copy. `history` ends at the instruction that indexes the table.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::constants::MAX_JUMP_TABLE_ENTRIES;

pub fn bound(history: &[Instruction], selector: Register) -> Option<usize> {
    compared(history, selector.full_register()).or_else(|| copied_bound(history, selector))
}

fn compared(history: &[Instruction], register: Register) -> Option<usize> {
    history.iter().rev().skip(1).find_map(|instruction| {
        if instruction.mnemonic() != Mnemonic::Cmp
            || instruction.op0_kind() != OpKind::Register
            || instruction.op0_register().full_register() != register
        {
            return None;
        }
        immediate(instruction, 1)
            .map(|value| value as usize + 1)
            .filter(|count| *count <= MAX_JUMP_TABLE_ENTRIES)
    })
}

fn copied_bound(history: &[Instruction], selector: Register) -> Option<usize> {
    let selector = selector.full_register();
    let (_, before) = history.split_last()?;
    let copy = before.iter().rposition(|value| writes(value, selector))?;
    let mov = &before[copy];
    if mov.mnemonic() != Mnemonic::Mov
        || mov.op1_kind() != OpKind::Register
        || mov.op0_register().size() < 4
        || mov.op0_register().size() != mov.op1_register().size()
    {
        return None;
    }
    let source = mov.op1_register().full_register();
    let after = &before[copy + 1..];
    if after.iter().any(|value| writes(value, source)) {
        return None;
    }
    after.iter().rev().find_map(|instruction| {
        let names = instruction.mnemonic() == Mnemonic::Cmp
            && instruction.op0_kind() == OpKind::Register
            && instruction.op0_register().full_register() == source;
        names
            .then(|| immediate(instruction, 1))
            .flatten()
            .map(|value| value as usize + 1)
            .filter(|count| *count <= MAX_JUMP_TABLE_ENTRIES)
    })
}

fn writes(instruction: &Instruction, register: Register) -> bool {
    instruction.op0_kind() == OpKind::Register
        && instruction.op0_register().full_register() == register
        && !matches!(instruction.mnemonic(), Mnemonic::Cmp | Mnemonic::Test)
}

fn immediate(instruction: &Instruction, operand: u32) -> Option<u64> {
    match instruction.op_kind(operand) {
        OpKind::Immediate8 => Some(instruction.immediate8().into()),
        OpKind::Immediate8to32 => Some(instruction.immediate8to32() as u32 as u64),
        OpKind::Immediate32 => Some(instruction.immediate32().into()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use iced_x86::{Decoder, DecoderOptions, Register};

    fn history(bytes: &[u8]) -> Vec<iced_x86::Instruction> {
        let mut decoder = Decoder::with_ip(64, bytes, 0x1000, DecoderOptions::NONE);
        let mut out = Vec::new();
        while decoder.can_decode() {
            out.push(decoder.decode());
        }
        out
    }

    // movsxd rcx,[rax+rcx*4]
    const LOAD: [u8; 4] = [0x48, 0x63, 0x0c, 0x88];

    #[test]
    fn a_compare_on_the_copied_source_bounds_the_selector() {
        // mov ecx,esi ; cmp esi,0x10 ; ja +0 ; lea rax,[rip] ; movsxd
        let mut code = vec![0x89, 0xf1, 0x83, 0xfe, 0x10, 0x77, 0x00];
        code.extend([0x48, 0x8d, 0x05, 0, 0, 0, 0]);
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), Some(17));
    }

    #[test]
    fn a_source_written_after_the_copy_bounds_nothing() {
        // mov ecx,esi ; add esi,1 ; cmp esi,0x10 ; movsxd
        let mut code = vec![0x89, 0xf1, 0x83, 0xc6, 0x01, 0x83, 0xfe, 0x10];
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), None);
    }

    #[test]
    fn a_selector_set_by_something_other_than_a_copy_bounds_nothing() {
        // movzx ecx,sil ; cmp esi,0x10 ; movsxd
        let mut code = vec![0x40, 0x0f, 0xb6, 0xce, 0x83, 0xfe, 0x10];
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), None);
    }
}
