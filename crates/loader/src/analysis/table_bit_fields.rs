//! The entry count of a jump table whose selector is a bit field taken with `bextr`, bounded by
//! a compare on a second copy of the same field:
//! `mov edx,ecx; shr edx,8; and dl,0xf; cmp dl,9; ja out; mov edx,0x408; ...;
//! bextr ecx,ecx,edx; movsxd rcx,[rdi+rcx*4]` (Burst Re:Newal `0x14032c90b`, a switch over a
//! format word's bits 8-11). The compare proves the count when the compared register holds
//! `(source >> start) & mask(length)` for the `start` and `length` of the `bextr` control word,
//! and the source is not written between that copy and the `bextr`.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use super::table_bounds::immediate;
use super::table_compare::{entries, excludes_equal, writes};

/// The entry count of a selector that is the low bits of a register:
/// `mov eax,ecx; and al,7; cmp al,7; je out; mov eax,ecx; and eax,7; movsxd rax,[r8+rax*4]`
/// (libc, Burst Re:Newal `0x14147465b`: seven entries, 28 bytes from table to table). A compare
/// of the same bits proves the count: one that bounds them, or one with the mask itself whose
/// equal edge the path did not take. The bits are copied from the register the selector was
/// copied from, or from the selector before its `and` (libc `0x14149fdc9`: `mov r9d,eax;
/// and r9b,0xf; cmp r9b,0xc; ja out; and eax,0xf`). The mask alone proves nothing: a table may
/// end before it.
pub(super) fn masked_bound(history: &[Instruction], selector: Register) -> Option<usize> {
    let (_, before) = history.split_last()?;
    let selector = selector.full_register();
    let last = before.iter().rposition(|step| writes(step, selector))?;
    let and = &before[last];
    if and.mnemonic() != Mnemonic::And || and.op0_register().size() < 4 {
        return None;
    }
    let mask = immediate(and, 1)?;
    if mask == 0 || mask > 0xfff || !(mask + 1).is_power_of_two() {
        return None;
    }
    let copy = before[..last]
        .iter()
        .rposition(|step| writes(step, selector));
    let source = copy
        .map(|at| &before[at])
        .filter(|step| step.mnemonic() == Mnemonic::Mov && step.op1_kind() == OpKind::Register)
        .map(|step| step.op1_register().full_register());
    let proves = |source: Register, position: usize| {
        let step = &before[position];
        if step.mnemonic() != Mnemonic::Cmp
            || step.op0_kind() != OpKind::Register
            || before[position..last].iter().any(|at| writes(at, source))
        {
            return None;
        }
        let field = step.op0_register().full_register();
        holds_field(&before[..position], field, source, 0, mask)?;
        let value = immediate(step, 1)?;
        entries(history, position, value)
            .filter(|count| *count as u64 <= mask + 1)
            .or_else(|| {
                (value == mask && excludes_equal(history, position)).then_some(mask as usize)
            })
    };
    source.into_iter().chain([selector]).find_map(|source| {
        (0..last)
            .rev()
            .find_map(|position| proves(source, position))
    })
}

/// `before` is the path into the instruction that indexes the table, oldest first.
pub fn bit_field_bound(before: &[Instruction], selector: Register) -> Option<usize> {
    let selector = selector.full_register();
    let take = before.iter().rposition(|step| writes(step, selector))?;
    let bextr = &before[take];
    if bextr.mnemonic() != Mnemonic::Bextr
        || bextr.op1_kind() != OpKind::Register
        || bextr.op2_kind() != OpKind::Register
    {
        return None;
    }
    let source = bextr.op1_register().full_register();
    let control = bextr.op2_register().full_register();
    let set = before[..take]
        .iter()
        .rposition(|step| writes(step, control))?;
    if before[set].mnemonic() != Mnemonic::Mov {
        return None;
    }
    let word = immediate(&before[set], 1)?;
    let (start, length) = (word & 0xff, (word >> 8) & 0xff);
    if length == 0 || length > 12 {
        return None;
    }
    let mask = (1u64 << length) - 1;
    // The compare sits before the control word is loaded when both use one register.
    before[..take]
        .iter()
        .enumerate()
        .rev()
        .find_map(|(position, step)| {
            if step.mnemonic() != Mnemonic::Cmp || step.op0_kind() != OpKind::Register {
                return None;
            }
            let field = step.op0_register().full_register();
            holds_field(&before[..position], field, source, start, mask)?;
            let kept = !before[position..take]
                .iter()
                .any(|later| writes(later, source));
            let count = entries(before, position, immediate(step, 1)?)?;
            (kept && count as u64 <= mask + 1).then_some(count)
        })
}

/// Whether `field`'s last writes before the compare are, in order, a 32-bit copy of `source`,
/// a right shift by `start` (absent when `start` is 0) and an `and` with `mask`, with `source`
/// unwritten since the copy.
fn holds_field(
    before: &[Instruction],
    field: Register,
    source: Register,
    start: u64,
    mask: u64,
) -> Option<()> {
    let mut steps = before
        .iter()
        .rev()
        .filter(|step| writes(step, field) || writes(step, source));
    let and = steps.next()?;
    let masked = and.mnemonic() == Mnemonic::And
        && and.op0_register().full_register() == field
        && immediate(and, 1) == Some(mask);
    if !masked {
        return None;
    }
    let mut next = steps.next()?;
    if start != 0 {
        let shifted = next.mnemonic() == Mnemonic::Shr
            && next.op0_register().full_register() == field
            && next.op0_register().size() >= 4
            && immediate(next, 1) == Some(start);
        if !shifted {
            return None;
        }
        next = steps.next()?;
    }
    let copied = next.mnemonic() == Mnemonic::Mov
        && next.op0_register().full_register() == field
        && next.op0_register().size() >= 4
        && next.op1_kind() == OpKind::Register
        && next.op1_register().full_register() == source
        && next.op1_register().size() >= 4;
    copied.then_some(())
}

#[cfg(test)]
mod tests {
    use iced_x86::{Decoder, DecoderOptions, Instruction, Register};

    fn history(bytes: &[u8]) -> Vec<Instruction> {
        let mut decoder = Decoder::with_ip(64, bytes, 0x1000, DecoderOptions::NONE);
        let mut out = Vec::new();
        while decoder.can_decode() {
            out.push(decoder.decode());
        }
        out
    }

    // mov edx,ecx ; shr edx,8 ; and dl,0xf ; cmp dl,9 ; ja +0
    const TEST: [u8; 13] = [
        0x89, 0xca, 0xc1, 0xea, 0x08, 0x80, 0xe2, 0x0f, 0x80, 0xfa, 0x09, 0x77, 0x00,
    ];
    // mov edx,0x408 ; lea rdi,[rip] ; bextr ecx,ecx,edx
    const TAKE: [u8; 17] = [
        0xba, 0x08, 0x04, 0, 0, 0x48, 0x8d, 0x3d, 0, 0, 0, 0, 0xc4, 0xe2, 0x68, 0xf7, 0xc9,
    ];

    #[test]
    fn a_compare_on_the_same_bit_field_bounds_a_bextr_selector() {
        let code = [TEST.as_slice(), TAKE.as_slice()].concat();
        assert_eq!(
            super::bit_field_bound(&history(&code), Register::RCX),
            Some(10)
        );
    }

    #[test]
    fn a_different_field_or_a_rewritten_source_bounds_nothing() {
        // the control word takes bits 4-7 (0x404), not the compared bits 8-11
        let mut other = [TEST.as_slice(), TAKE.as_slice()].concat();
        other[14] = 0x04;
        assert_eq!(
            super::bit_field_bound(&history(&other), Register::RCX),
            None
        );
        // add ecx,1 between the compare and the bextr
        let code = [TEST.as_slice(), &[0x83, 0xc1, 0x01], TAKE.as_slice()].concat();
        assert_eq!(super::bit_field_bound(&history(&code), Register::RCX), None);
        // a compare above the field's range proves nothing (cmp dl,0x20)
        let mut wide = [TEST.as_slice(), TAKE.as_slice()].concat();
        wide[10] = 0x20;
        assert_eq!(super::bit_field_bound(&history(&wide), Register::RCX), None);
    }
}
