//! Conservative planning for straight-line System V leaf functions that use the red zone.

use crate::constants::RED_ZONE_BYTES;
use iced_x86::{Decoder, DecoderOptions, FlowControl, OpKind, Register};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedZoneAdjustment {
    pub instruction_offset: usize,
    pub original_displacement: i64,
    pub adjusted_displacement: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RedZonePlan {
    pub stack_lowering: u32,
    pub adjustments: Vec<RedZoneAdjustment>,
    pub raises_before_return: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum RedZoneError {
    InvalidInstruction,
    NoRedZoneUse,
    UnsupportedControlFlow,
    UnsupportedRspUse,
    MissingReturn,
}

fn register_rsp_operand(instruction: &iced_x86::Instruction) -> bool {
    (0..instruction.op_count()).any(|operand| {
        instruction.op_kind(operand) == OpKind::Register
            && instruction.op_register(operand).full_register() == Register::RSP
    })
}

/// Plan, but do not apply, an RSP-lowered copy of a straight-line leaf function.
pub fn plan_red_zone(base: u64, code: &[u8]) -> Result<RedZonePlan, RedZoneError> {
    let mut decoder = Decoder::with_ip(64, code, base, DecoderOptions::NONE);
    let mut adjustments = Vec::new();
    let mut returns = 0;
    while decoder.can_decode() {
        let instruction = decoder.decode();
        if instruction.is_invalid() {
            return Err(RedZoneError::InvalidInstruction);
        }
        match instruction.flow_control() {
            FlowControl::Next => {}
            FlowControl::Return => returns += 1,
            _ => return Err(RedZoneError::UnsupportedControlFlow),
        }
        if register_rsp_operand(&instruction) {
            return Err(RedZoneError::UnsupportedRspUse);
        }
        if instruction.op_count() != 0
            && instruction.memory_base() == Register::RSP
            && (0..instruction.op_count()).any(|operand| {
                matches!(
                    instruction.op_kind(operand),
                    OpKind::Memory
                        | OpKind::MemorySegSI
                        | OpKind::MemorySegESI
                        | OpKind::MemorySegRSI
                        | OpKind::MemoryESDI
                        | OpKind::MemoryESEDI
                        | OpKind::MemoryESRDI
                )
            })
        {
            let displacement = instruction.memory_displacement64() as i64;
            if displacement < 0 {
                adjustments.push(RedZoneAdjustment {
                    instruction_offset: (instruction.ip() - base) as usize,
                    original_displacement: displacement,
                    adjusted_displacement: displacement + i64::from(RED_ZONE_BYTES),
                });
            }
        }
    }
    if adjustments.is_empty() {
        return Err(RedZoneError::NoRedZoneUse);
    }
    if returns == 0 {
        return Err(RedZoneError::MissingReturn);
    }
    Ok(RedZonePlan {
        stack_lowering: RED_ZONE_BYTES,
        adjustments,
        raises_before_return: returns,
    })
}
