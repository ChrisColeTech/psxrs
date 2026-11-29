use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn cmov(m: Mnemonic) -> Option<&'static str> {
    use Mnemonic::*;
    Some(match m {
        Cmovo => "LX_O",
        Cmovno => "LX_NO",
        Cmovb => "LX_B",
        Cmovae => "LX_AE",
        Cmove => "LX_E",
        Cmovne => "LX_NE",
        Cmovbe => "LX_BE",
        Cmova => "LX_A",
        Cmovs => "LX_S",
        Cmovns => "LX_NS",
        Cmovp => "LX_P",
        Cmovnp => "LX_NP",
        Cmovl => "LX_L",
        Cmovge => "LX_GE",
        Cmovle => "LX_LE",
        Cmovg => "LX_G",
        _ => return None,
    })
}

pub fn set(m: Mnemonic) -> Option<&'static str> {
    use Mnemonic::*;
    Some(match m {
        Seto => "LX_O",
        Setno => "LX_NO",
        Setb => "LX_B",
        Setae => "LX_AE",
        Sete => "LX_E",
        Setne => "LX_NE",
        Setbe => "LX_BE",
        Seta => "LX_A",
        Sets => "LX_S",
        Setns => "LX_NS",
        Setp => "LX_P",
        Setnp => "LX_NP",
        Setl => "LX_L",
        Setge => "LX_GE",
        Setle => "LX_LE",
        Setg => "LX_G",
        _ => return None,
    })
}

pub fn conditional_write(i: &Instruction, is_set: bool) -> Result<Lowered, TranslateError> {
    let cc = if is_set {
        set(i.mnemonic())
    } else {
        cmov(i.mnemonic())
    }
    .unwrap_or("LX_E");
    let value = if is_set { "1".into() } else { read(i, 1)? };
    let width = width(i, 0);
    let store = write(i, 0, &value, width)?;
    Ok(Lowered::Code(format!("if(lx_cond(&F,{cc})){{{store}}}")))
}
