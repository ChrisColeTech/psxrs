//! The entry count of an indexed jump table, proven by a `cmp reg, imm` in the block that indexes
//! it: on the selector itself, or on the register the selector was copied from
//! (`mov ecx,esi; cmp esi,N; ja ...; movsxd rcx,[rax+rcx*4]`) when that register is not written
//! after the copy. `history` ends at the instruction that indexes the table.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use super::table_compare::{entries, writes};

/// The nearest compare that bounds the value is the table's guard. An older one can hold on this
/// path and not on the others (GTA VI `0x14842f1ba`, where a first switch's `cmp dl,0xb` left
/// one entry of the second one's `cmp cl,0xc` out).
pub fn bound(history: &[Instruction], selector: Register) -> Option<usize> {
    [
        compared(history, selector.full_register()),
        copied_bound(history, selector),
    ]
    .into_iter()
    .flatten()
    .max_by_key(|(position, _)| *position)
    .map(|(_, count)| count)
    .or_else(|| {
        let (_, before) = history.split_last()?;
        super::table_bit_fields::bit_field_bound(before, selector)
    })
    .or_else(|| super::table_bit_fields::masked_bound(history, selector))
}

/// A compare on the selector itself, after its last write: an older one bounded another value
/// (`cmp eax,4; jg out; ...; cmp ebx,3; ja out; mov eax,ebx`: Burst Re:Newal `0x1401e9339`).
/// Returns where it is and the entries it proves.
fn compared(history: &[Instruction], register: Register) -> Option<(usize, usize)> {
    let (_, before) = history.split_last()?;
    let from = before
        .iter()
        .rposition(|value| writes(value, register))
        .map_or(0, |write| write + 1);
    (from..before.len()).rev().find_map(|position| {
        let instruction = &before[position];
        if instruction.mnemonic() != Mnemonic::Cmp
            || instruction.op0_kind() != OpKind::Register
            || instruction.op0_register().full_register() != register
        {
            return None;
        }
        let count = entries(history, position, immediate(instruction, 1)?)?;
        Some((position, count))
    })
}

/// A compare on the register the selector was copied from; returns the same as `compared`.
fn copied_bound(history: &[Instruction], selector: Register) -> Option<(usize, usize)> {
    let selector = selector.full_register();
    let (_, before) = history.split_last()?;
    let copy = before.iter().rposition(|value| writes(value, selector))?;
    let mov = &before[copy];
    let (source, width) = copied_from(mov)?;
    // The compare on the source proves the copy when the source is not written between the two,
    // on either side: `cmp r10d,7; ja; mov ecx,r10d; mov r10d,2` (inFAMOUS libSceFios2
    // `0x14001cd90`) keeps the bounded value in ecx although r10d changes after the copy.
    before
        .iter()
        .enumerate()
        .rev()
        .find_map(|(position, instruction)| {
            // The compare covers every bit the copy reads: `cmp si,N` bounds nothing of esi.
            let names = instruction.mnemonic() == Mnemonic::Cmp
                && instruction.op0_kind() == OpKind::Register
                && instruction.op0_register().full_register() == source
                && instruction.op0_register().size() >= width;
            let (low, high) = (position.min(copy), position.max(copy));
            let kept = || {
                before
                    .get(low + 1..high)
                    .is_some_and(|between| !between.iter().any(|value| writes(value, source)))
            };
            (names && kept())
                .then(|| immediate(instruction, 1))
                .flatten()
                .and_then(|value| entries(history, position, value))
                .map(|count| (position, count))
        })
}

/// The full register a copy reads, and how many of its bytes: a same-width `mov`, a `movzx`
/// from a register (`cmp bx,0x25; ja; movzx ecx,bx`, inFAMOUS libSceFios2 `0x14000f5f4`: zero
/// extension keeps the unsigned bound), or a sign extension of 32 bits (`movsxd`, `cdqe`), which
/// keeps a bound below 2^31.
fn copied_from(copy: &Instruction) -> Option<(Register, usize)> {
    if copy.mnemonic() == Mnemonic::Cdqe {
        return Some((Register::RAX, 4));
    }
    let copies = match copy.mnemonic() {
        Mnemonic::Mov => copy.op0_register().size() == copy.op1_register().size(),
        Mnemonic::Movzx | Mnemonic::Movsxd => true,
        _ => false,
    };
    let kept = copies && copy.op1_kind() == OpKind::Register && copy.op0_register().size() >= 4;
    let source = copy.op1_register();
    kept.then(|| (source.full_register(), source.size()))
}

/// The compared immediate at its comparison width, including a 64-bit `cmp rcx, imm`'s
/// sign-extended forms (Estival `0x1404601e9`: `cmp rcx,0xf`).
pub(super) fn immediate(instruction: &Instruction, operand: u32) -> Option<u64> {
    match instruction.op_kind(operand) {
        OpKind::Immediate8 => Some(instruction.immediate8().into()),
        OpKind::Immediate8to16 => Some(instruction.immediate8to16() as u16 as u64),
        OpKind::Immediate16 => Some(instruction.immediate16().into()),
        OpKind::Immediate8to32 => Some(instruction.immediate8to32() as u32 as u64),
        OpKind::Immediate32 => Some(instruction.immediate32().into()),
        OpKind::Immediate8to64 => Some(instruction.immediate8to64() as u64),
        OpKind::Immediate32to64 => Some(instruction.immediate32to64() as u64),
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
    fn a_source_written_after_its_bounded_copy_still_bounds_the_selector() {
        // cmp esi,0x10 ; ja +0 ; mov ecx,esi ; mov esi,2 ; movsxd (inFAMOUS 0x14001cd90)
        let mut code = vec![0x83, 0xfe, 0x10, 0x77, 0x00, 0x89, 0xf1];
        code.extend([0xbe, 0x02, 0, 0, 0]);
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), Some(17));
    }

    #[test]
    fn a_zero_extending_copy_bounds_the_selector() {
        // cmp bx,0x25 ; ja +0 ; movzx ecx,bx ; movsxd (inFAMOUS 0x14000f5f4)
        let mut code = vec![0x66, 0x83, 0xfb, 0x25, 0x77, 0x00, 0x0f, 0xb7, 0xcb];
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), Some(0x26));
    }

    #[test]
    fn a_below_test_bounds_one_entry_fewer() {
        // cmp rcx,0x11 ; jae +0 ; movsxd  /  cmp rcx,0x11 ; ja +0 ; movsxd
        let mut below = vec![0x48, 0x83, 0xf9, 0x11, 0x73, 0x00];
        below.extend(LOAD);
        assert_eq!(super::bound(&history(&below), Register::RCX), Some(0x11));
        let mut at_most = vec![0x48, 0x83, 0xf9, 0x11, 0x77, 0x00];
        at_most.extend(LOAD);
        assert_eq!(super::bound(&history(&at_most), Register::RCX), Some(0x12));
    }

    #[test]
    fn a_compare_narrower_than_the_copy_bounds_nothing() {
        // cmp si,0x10 ; ja +0 ; mov ecx,esi ; movsxd
        let mut code = vec![0x66, 0x83, 0xfe, 0x10, 0x77, 0x00, 0x89, 0xf1];
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), None);
    }

    #[test]
    fn a_selector_set_by_something_other_than_a_copy_bounds_nothing() {
        // add ecx,esi ; cmp esi,0x10 ; movsxd
        let mut code = vec![0x01, 0xf1, 0x83, 0xfe, 0x10];
        code.extend(LOAD);
        assert_eq!(super::bound(&history(&code), Register::RCX), None);
    }
}
