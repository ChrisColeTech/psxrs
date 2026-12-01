//! Prints gfx10 operands and their modifiers the way LLVM does.

use shader::gfx10::{Operand, Register, SdwaControl, SdwaSelect, SdwaUnused};

fn range(file: char, first: u8, dwords: u8) -> String {
    match dwords {
        1 => format!("{file}{first}"),
        _ => format!("{file}[{first}:{}]", first + (dwords - 1)),
    }
}

fn register(operand: &Operand) -> String {
    let pair = operand.dwords == 2;
    match operand.register {
        Register::Sgpr(first) => range('s', first, operand.dwords),
        Register::Vgpr(first) => range('v', first, operand.dwords),
        Register::VccLo => (if pair { "vcc" } else { "vcc_lo" }).to_owned(),
        Register::VccHi => "vcc_hi".to_owned(),
        Register::M0 => "m0".to_owned(),
        Register::Null => "null".to_owned(),
        Register::ExecLo => (if pair { "exec" } else { "exec_lo" }).to_owned(),
        Register::ExecHi => "exec_hi".to_owned(),
        Register::Scc => "src_scc".to_owned(),
        Register::Integer(value) => value.to_string(),
        Register::Float(0x3e22_f983) => "0.15915494".to_owned(),
        Register::Float(value) => format!("{:?}", f32::from_bits(value)),
        Register::Literal(value) => format!("0x{value:x}"),
    }
}

pub fn operand(operand: &Operand) -> String {
    let mut text = register(operand);
    if operand.absolute {
        text = format!("|{text}|");
    }
    if operand.negate {
        text = format!("-{text}");
    }
    text
}

/// The clamp and scale of a result.
pub fn result(output: u8, clamp: bool) -> String {
    let scale = ["", " mul:2", " mul:4", " div:2"][usize::from(output)];
    format!("{}{scale}", if clamp { " clamp" } else { "" })
}

fn select(part: SdwaSelect) -> String {
    match part {
        SdwaSelect::Byte(number) => format!("BYTE_{number}"),
        SdwaSelect::Word(number) => format!("WORD_{number}"),
        SdwaSelect::Dword => "DWORD".to_owned(),
    }
}

pub fn sdwa(control: &SdwaControl) -> String {
    let mut text = result(control.output, control.clamp);
    if let Some((part, unused)) = control.destination {
        let unused = match unused {
            SdwaUnused::Pad => "PAD",
            SdwaUnused::SignExtend => "SEXT",
            SdwaUnused::Preserve => "PRESERVE",
        };
        text += &format!(" dst_sel:{} dst_unused:UNUSED_{unused}", select(part));
    }
    for (index, part) in control.sources.iter().enumerate() {
        if let Some(part) = part {
            text += &format!(" src{index}_sel:{}", select(*part));
        }
    }
    text
}
