use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::flags::ALL;
use crate::lower::{Lowered, read, write};
use crate::operand::{effective_address, width};

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    match i.mnemonic() {
        Mnemonic::Xchg => exchange(i),
        Mnemonic::Xadd => add_exchange(i),
        Mnemonic::Cmpxchg => compare_exchange(i),
        Mnemonic::Cmpxchg16b => compare_exchange_16(i),
        _ => Err(TranslateError::new(i.ip(), "atomic", "unknown operation")),
    }
}

fn exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let left = read(i, 0)?;
    let right = read(i, 1)?;
    let store_left = write(i, 0, "b", w)?;
    let store_right = write(i, 1, "a", w)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t a={left},b={right};{store_left}{store_right}}}"
    )))
}

fn add_exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let left = read(i, 0)?;
    let right = read(i, 1)?;
    let store_sum = write(i, 0, "r", w)?;
    let store_old = write(i, 1, "a", w)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t a={left},b={right},r=(a+b)&lx_mask({w});{store_sum}{store_old}lx_flags(&F,LX_ADD,{w},a,b,r,{ALL});}}"
    )))
}

fn compare_exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let destination = read(i, 0)?;
    let source = read(i, 1)?;
    let store = write(i, 0, "s", w)?;
    let failed = if w == 32 {
        "r0=(uint32_t)d;"
    } else {
        "r0=(r0&~lx_mask(w))|d;"
    };
    Ok(Lowered::Code(format!(
        "{{uint32_t w={w};uint64_t a=r0&lx_mask(w),d={destination},s={source},r=(a-d)&lx_mask(w);if(a==d){{{store}}}else{{{failed}}}lx_flags(&F,LX_SUB,w,a,d,r,{ALL});}}"
    )))
}

fn compare_exchange_16(i: &Instruction) -> Result<Lowered, TranslateError> {
    let address = effective_address(i)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t a={address},lo=lx_load(c,a,8),hi=lx_load(c,a+8,8);if(lo==r0&&hi==r2){{lx_store(c,a,8,r3);lx_store(c,a+8,8,r1);F.old=lx_materialize(&F)|LX_ZF;}}else{{r0=lo;r2=hi;F.old=lx_materialize(&F)&~LX_ZF;}}F.defined=0;}}"
    )))
}
