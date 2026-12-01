//! What each register and stack slot holds while a function is followed.

use std::collections::BTreeMap;

use iced_x86::{
    Instruction, InstructionInfoFactory, InstructionInfoOptions, Mnemonic, OpAccess, OpKind,
};

use crate::program::whole;

pub const RSP: usize = 4;
/// rbx, rbp and r12 to r15.
pub const PRESERVED: [usize; 6] = [3, 5, 12, 13, 14, 15];
/// The slot's value at entry that stands for the return address.
pub const RETURN_ADDRESS: usize = 16;
const JOINED: u64 = 1 << 63;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Value {
    /// What this register held at entry.
    Entry(usize),
    /// An offset from `rsp` at entry (region 0), or from where the stack was realigned, grown by
    /// a variable amount, or joined.
    Stack(u64, i64),
    /// Something else, and the instruction that made it.
    Other(u64),
}

use Value::{Entry, Other, Stack};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    pub registers: [Value; 16],
    slots: BTreeMap<(u64, i64), Value>,
}

impl State {
    pub fn entry() -> Self {
        let mut registers = std::array::from_fn(Entry);
        registers[RSP] = Stack(0, 0);
        Self {
            registers,
            slots: BTreeMap::from([((0, 0), Entry(RETURN_ADDRESS))]),
        }
    }

    pub fn changed(&self) -> Vec<(usize, Value)> {
        let registers = PRESERVED.into_iter().map(|r| (r, self.registers[r]));
        registers.filter(|(r, value)| *value != Entry(*r)).collect()
    }

    pub fn return_address(&self) -> Value {
        self.slots.get(&(0, 0)).copied().unwrap_or(Other(0))
    }

    pub fn return_address_kept(&self) -> bool {
        self.return_address() == Entry(RETURN_ADDRESS)
    }

    /// Everything a caller relies on is as it was at entry.
    pub fn is_clean(&self) -> bool {
        self.registers[RSP] == Stack(0, 0)
            && self.return_address_kept()
            && self.changed().is_empty()
    }

    /// Takes in another path's state at `ip`. Returns whether anything changed.
    pub fn join(&mut self, other: &Self, ip: u64) -> bool {
        let before = self.clone();
        for (register, (mine, theirs)) in self.registers.iter_mut().zip(other.registers).enumerate()
        {
            *mine = match (*mine, theirs) {
                (mine, theirs) if mine == theirs => mine,
                (Other(made), _) => Other(made),
                (Stack(..), Stack(..)) if register == RSP => Stack(ip | JOINED, 0),
                _ => Other(ip),
            };
        }
        self.slots.retain(|at, value| {
            let theirs = other.slots.get(at).copied();
            if let (Entry(_) | Stack(..), Some(theirs)) = (*value, theirs)
                && theirs != *value
            {
                *value = if matches!(theirs, Other(_)) {
                    theirs
                } else {
                    Other(ip)
                };
            }
            theirs.is_some() && at.0 != ip | JOINED
        });
        *self != before
    }

    pub fn push(&mut self, value: Value, size: i64, ip: u64) {
        if let Stack(region, offset) = self.registers[RSP] {
            self.registers[RSP] = Stack(region, offset - size);
            self.store(Some((region, offset - size)), size, value, ip);
        }
    }

    fn pop(&mut self, ip: u64) -> Value {
        let Stack(region, offset) = self.registers[RSP] else {
            return Other(ip);
        };
        self.registers[RSP] = Stack(region, offset + 8);
        self.load(Some((region, offset)), ip)
    }

    pub fn load(&self, at: Option<(u64, i64)>, ip: u64) -> Value {
        let value = at.and_then(|at| self.slots.get(&at));
        value.copied().unwrap_or(Other(ip))
    }

    /// A store through a pointer that is not a known stack address is taken not to reach a saved
    /// register, and so is an indexed one.
    /// An overwritten slot holds `Other` with the store's address, so a report can name it.
    fn store(&mut self, at: Option<(u64, i64)>, size: i64, value: Value, ip: u64) {
        let Some((region, offset)) = at else { return };
        for ((other, start), kept) in &mut self.slots {
            if *other == region && offset < start + 8 && *start < offset + size {
                *kept = Other(ip);
            }
        }
        if size == 8 && !matches!(value, Other(_)) {
            self.slots.insert((region, offset), value);
        }
    }

    /// The callee keeps the six registers and may write anything below `rsp`.
    pub fn after_call(&mut self, ip: u64, popped: i64) {
        for register in [0, 1, 2, 6, 7, 8, 9, 10, 11] {
            self.registers[register] = Other(ip);
        }
        if let Stack(region, offset) = self.registers[RSP] {
            self.registers[RSP] = Stack(region, offset + popped);
        }
        self.forget_below();
    }

    fn forget_below(&mut self) {
        if let Stack(region, offset) = self.registers[RSP] {
            self.slots.retain(|at, _| at.0 != region || at.1 >= offset);
        }
    }

    fn set(&mut self, register: usize, value: Value) {
        if register == RSP {
            self.forget_below();
            if let Stack(region, 0) = value
                && region != 0
                && self.registers[RSP] != value
            {
                self.slots.retain(|at, _| at.0 != region);
            }
        }
        self.registers[register] = value;
    }

    /// Follows one instruction that is not a call, a jump or a return.
    pub fn step(&mut self, i: &Instruction, info: &mut InstructionInfoFactory) {
        let ip = i.ip();
        let wide = whole(i.op0_register());
        let stack_step = i64::from(i.stack_pointer_increment());
        match i.mnemonic() {
            Mnemonic::Push | Mnemonic::Pushfq => {
                let value = match i.op0_kind() {
                    _ if i.op_count() == 0 => Other(ip),
                    OpKind::Register => wide.map_or(Other(ip), |r| self.registers[r]),
                    OpKind::Memory => self.load(self.address(i), ip),
                    _ => Other(ip),
                };
                return self.push(value, -stack_step, ip);
            }
            Mnemonic::Pop if stack_step == 8 && i.op0_kind() == OpKind::Register => {
                let value = self.pop(ip);
                return self.set(wide.unwrap_or_default(), value);
            }
            Mnemonic::Leave => {
                self.set(RSP, self.registers[5]);
                let value = self.pop(ip);
                return self.set(5, value);
            }
            Mnemonic::Xchg if i.op1_kind() == OpKind::Register => {
                if let (Some(a), Some(b)) = (wide, whole(i.op1_register())) {
                    let (first, second) = (self.registers[a], self.registers[b]);
                    self.set(a, second);
                    return self.set(b, first);
                }
            }
            Mnemonic::Mov if i.op0_kind() == OpKind::Memory => {
                let value = whole(i.op1_register()).map_or(Other(ip), |r| self.registers[r]);
                let size = i.memory_size().size() as i64;
                return self.store(self.address(i), size, value, ip);
            }
            _ => {
                if let (Some(register), Some(value)) = (wide, self.followed(i)) {
                    return self.set(register, value);
                }
            }
        }
        let written = [OpAccess::Write, OpAccess::ReadWrite, OpAccess::CondWrite];
        let used = info.info_options(i, InstructionInfoOptions::NONE);
        if i.op0_kind() == OpKind::Memory && used.op0_access() != OpAccess::Read {
            let size = i.memory_size().size() as i64;
            self.store(self.address(i), size, Other(ip), ip);
        }
        for register in used.used_registers() {
            let full = register.register().full_register();
            let write = written.contains(&register.access())
                || register.access() == OpAccess::ReadCondWrite;
            if let (true, Some(register)) = (write, whole(full)) {
                if register == RSP && stack_step != 0 {
                    if let Stack(region, offset) = self.registers[RSP] {
                        self.registers[RSP] = Stack(region, offset + stack_step);
                    }
                } else {
                    self.set(register, Other(ip));
                }
            }
        }
    }
}
