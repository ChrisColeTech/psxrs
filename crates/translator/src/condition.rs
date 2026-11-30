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

/// `SETcc` and `CMOVcc` write their destination whatever the condition: `SETcc` stores 1 or 0, and
/// a 32-bit `CMOVcc` zero-extends its register even when the condition is false (Intel SDM Vol. 2,
/// SETcc and CMOVcc). A source operand in memory is read in both cases, as the processor does.
pub fn conditional_write(i: &Instruction, is_set: bool) -> Result<Lowered, TranslateError> {
    let cc = if is_set {
        set(i.mnemonic())
    } else {
        cmov(i.mnemonic())
    }
    .unwrap_or("LX_E");
    let value = if is_set {
        format!("(lx_cond(&F,{cc})?1ull:0ull)")
    } else {
        format!("(lx_cond(&F,{cc})?({}):({}))", read(i, 1)?, read(i, 0)?)
    };
    Ok(Lowered::Code(write(i, 0, &value, width(i, 0))?))
}
