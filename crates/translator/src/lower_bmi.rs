use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::flags::{CF, OF, SF, ZF};
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let m = i.mnemonic();
    if m == Mnemonic::Andn {
        let left = read(i, 1)?;
        let right = read(i, 2)?;
        let store = write(i, 0, "r", w)?;
        return Ok(Lowered::Code(format!(
            "{{uint64_t r=(~({left})&({right}))&lx_mask({w});{store}lx_flags(&F,LX_LOGIC,{w},0,0,r,{});}}",
            CF | ZF | SF | OF
        )));
    }
    if m == Mnemonic::Bextr {
        let value = read(i, 1)?;
        let control = read(i, 2)?;
        let store = write(i, 0, "r", w)?;
        return Ok(Lowered::Code(format!(
            "{{uint64_t v={value},q={control};uint32_t s=q&255,n=(q>>8)&255;uint64_t r=(s>={w}?0:v>>s)&(n>={w}?lx_mask({w}):lx_mask(n));{store}lx_flags(&F,LX_LOGIC,{w},0,0,r,{});}}",
            CF | ZF | OF
        )));
    }
    let value = read(i, 1)?;
    let expression = if m == Mnemonic::Blsi {
        "v&-v"
    } else {
        "v&(v-1)"
    };
    let carry = if m == Mnemonic::Blsi { "v!=0" } else { "v==0" };
    let store = write(i, 0, "r", w)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t v={value}&lx_mask({w}),r=({expression})&lx_mask({w});{store}uint64_t q=({carry})?LX_CF:0;lx_flags(&F,LX_BIT,{w},v,q,r,{});}}",
        CF | ZF | SF | OF
    )))
}
