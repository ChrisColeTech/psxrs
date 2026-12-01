//! Where a memory operand points, and the moves and additions whose result is followed.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::program::whole;
use crate::state::{State, Value};

impl State {
    /// The operand's stack address, when it has one and no index or segment.
    pub fn address(&self, i: &Instruction) -> Option<(u64, i64)> {
        let base = whole(i.memory_base())?;
        if i.memory_index() != Register::None || i.segment_prefix() != Register::None {
            return None;
        }
        match self.registers[base] {
            Value::Stack(region, offset) => {
                Some((region, offset + i.memory_displacement64() as i64))
            }
            _ => None,
        }
    }

    /// The value a 64-bit move, `lea` or addition makes, when it is one the search follows. A
    /// stack address moved by an unknown amount starts a region of its own.
    pub fn followed(&self, i: &Instruction) -> Option<Value> {
        let ip = i.ip();
        let first = whole(i.op0_register()).map(|r| self.registers[r]);
        let second = whole(i.op1_register()).map(|r| self.registers[r]);
        let constant = match i.op1_kind() {
            OpKind::Immediate8to64 | OpKind::Immediate32to64 => Some(i.immediate(1) as i64),
            _ => None,
        };
        match (i.mnemonic(), first?) {
            (Mnemonic::Mov, _) if i.op1_kind() == OpKind::Memory => {
                Some(self.load(self.address(i), ip))
            }
            (Mnemonic::Mov, _) => second,
            (Mnemonic::Lea, _) if i.memory_index() == Register::None => {
                let (region, offset) = self.address(i)?;
                Some(Value::Stack(region, offset))
            }
            (Mnemonic::Lea, _) => {
                let base = self.registers[whole(i.memory_base())?];
                matches!(base, Value::Stack(..)).then_some(Value::Stack(ip, 0))
            }
            (Mnemonic::Add, Value::Stack(region, offset)) if constant.is_some() => {
                Some(Value::Stack(region, offset + constant?))
            }
            (Mnemonic::Sub, Value::Stack(region, offset)) if constant.is_some() => {
                Some(Value::Stack(region, offset - constant?))
            }
            (Mnemonic::Add | Mnemonic::Sub | Mnemonic::And, Value::Stack(..)) => {
                Some(Value::Stack(ip, 0))
            }
            _ => None,
        }
    }
}
