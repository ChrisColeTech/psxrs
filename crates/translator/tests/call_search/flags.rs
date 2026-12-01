//! Which code reads a flag that nothing wrote since a call returned, or since a function began.

use std::collections::{BTreeMap, HashMap};

use iced_x86::{Instruction, Mnemonic, OpKind, Register, RflagsBits};

use crate::program::{Code, Next};

/// The status flags. The direction flag is read by every string instruction, so it is searched
/// by its writers instead.
pub const STATUS: u32 = RflagsBits::OF
    | RflagsBits::SF
    | RflagsBits::ZF
    | RflagsBits::AF
    | RflagsBits::CF
    | RflagsBits::PF;

/// The flags an instruction always writes. A shift by `cl` or a repeated compare may write none.
fn always_written(i: &Instruction) -> u32 {
    let last = i.op_count().wrapping_sub(1);
    let by_cl = i.op_count() > 0
        && i.op_kind(last) == OpKind::Register
        && i.op_register(last) == Register::CL
        && matches!(
            i.mnemonic(),
            Mnemonic::Shl
                | Mnemonic::Sal
                | Mnemonic::Shr
                | Mnemonic::Sar
                | Mnemonic::Rol
                | Mnemonic::Ror
                | Mnemonic::Rcl
                | Mnemonic::Rcr
                | Mnemonic::Shld
                | Mnemonic::Shrd
        );
    let repeated = i.is_string_instruction() && (i.has_rep_prefix() || i.has_repne_prefix());
    if by_cl || repeated {
        0
    } else {
        i.rflags_modified()
    }
}

/// The instructions that read a flag not written since `start`, and which flags. Also whether a
/// path left through an indirect jump with flags still unwritten.
pub fn reads(code: &Code, start: u64) -> (BTreeMap<u64, u32>, bool) {
    let mut found = BTreeMap::<u64, u32>::new();
    let mut undecided = false;
    let mut seen = HashMap::<u64, u32>::new();
    let mut pending = vec![(start, STATUS)];
    while let Some((mut ip, mut unwritten)) = pending.pop() {
        loop {
            let known = seen.entry(ip).or_default();
            if unwritten & !*known == 0 {
                break;
            }
            *known |= unwritten;
            let Some(at) = code.index(ip) else { break };
            let i = &code.instructions[at];
            let read = i.rflags_read() & unwritten;
            if read != 0 {
                *found.entry(ip).or_default() |= read;
            }
            unwritten &= !always_written(i);
            if unwritten == 0 {
                break;
            }
            match code.next(i) {
                Next::Fall => {}
                Next::Jump(to) => {
                    ip = to;
                    continue;
                }
                Next::Either(to) => pending.push((to, unwritten)),
                Next::Table(targets) => {
                    pending.extend(targets.into_iter().map(|to| (to, unwritten)));
                    break;
                }
                Next::Indirect(_) => {
                    undecided = true;
                    break;
                }
                // What a callee reads at its entry, and what a caller reads after this function
                // returns, are found from their own starts.
                Next::Call(_) | Next::Return | Next::Stop => break,
            }
            ip = i.next_ip();
        }
    }
    (found, undecided)
}
