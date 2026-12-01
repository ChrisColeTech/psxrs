//! Exchanges, and every instruction that updates memory under a `lock` prefix. Guest threads are
//! host threads that run in parallel, so a locked update is one atomic operation on the host
//! (`lx_cas`): the new value is worked out from the value read and stored only if memory still
//! holds that value. `xchg` with memory is locked with or without the prefix.

use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags::{self, ALL, CF};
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

/// Whether the instruction is a locked update of memory that `locked` lowers.
pub fn is_locked(i: &Instruction) -> bool {
    i.has_lock_prefix() && i.op0_kind() == OpKind::Memory && expression(i.mnemonic()).is_some()
}

fn expression(mnemonic: Mnemonic) -> Option<&'static str> {
    Some(match mnemonic {
        Mnemonic::Add => "a+b",
        Mnemonic::Adc => "a+b+cf",
        Mnemonic::Sub => "a-b",
        Mnemonic::Sbb => "a-b-cf",
        Mnemonic::And => "a&b",
        Mnemonic::Or => "a|b",
        Mnemonic::Xor => "a^b",
        Mnemonic::Inc => "a+1",
        Mnemonic::Dec => "a-1",
        Mnemonic::Neg => "0-a",
        Mnemonic::Not => "~a",
        Mnemonic::Btc => "a^(1ull<<n)",
        Mnemonic::Btr => "a&~(1ull<<n)",
        Mnemonic::Bts => "a|(1ull<<n)",
        _ => return None,
    })
}

/// Reads `at`, works out `r` from the value `a`, and repeats until no other thread came between.
fn update(address: &str, expression: &str, w: u32) -> String {
    let n = w / 8;
    format!(
        "uint64_t at={address},a=lx_load(c,at,{n}),r;do{{r=({expression})&lx_mask({w});}}while(!lx_cas(c,at,{n},&a,r));"
    )
}

pub fn locked(i: &Instruction) -> Result<Lowered, TranslateError> {
    let (w, m) = (width(i, 0), i.mnemonic());
    let expression = expression(m)
        .ok_or_else(|| TranslateError::new(i.ip(), "atomic", "unknown locked operation"))?;
    let address = effective_address(i)?;
    if matches!(m, Mnemonic::Btc | Mnemonic::Btr | Mnemonic::Bts) {
        let (start, address) = crate::lower_bits::bit_address(i, &address)?;
        let update = update(&address, expression, w);
        return Ok(Lowered::Code(format!(
            "{{{start}{update}uint64_t q=((a>>n)&1)?LX_CF:0;lx_flags(&F,LX_BIT,{w},a,q,a,{CF});}}"
        )));
    }
    let update = update(&address, expression, w);
    let right = if i.op_count() > 1 {
        format!("uint64_t b={};", read(i, 1)?)
    } else {
        String::new()
    };
    let carry = if matches!(m, Mnemonic::Adc | Mnemonic::Sbb) {
        "uint64_t cf=(lx_materialize(&F)&LX_CF)!=0;"
    } else {
        ""
    };
    let operands = match m {
        Mnemonic::Not => return Ok(Lowered::Code(format!("{{{update}}}"))),
        Mnemonic::Neg => "0,a".to_owned(),
        Mnemonic::Inc | Mnemonic::Dec => "a,1".to_owned(),
        Mnemonic::Adc => format!("a,lx_carry_bits(0,a,b,r,{w})"),
        Mnemonic::Sbb => format!("a,lx_carry_bits(1,a,b,r,{w})"),
        _ => "a,b".to_owned(),
    };
    let (kind, defined) = flags::definition(m).unwrap_or(("LX_LOGIC", ALL));
    Ok(Lowered::Code(format!(
        "{{{right}{carry}{update}lx_flags(&F,{kind},{w},{operands},r,{defined});}}"
    )))
}

fn exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let right = read(i, 1)?;
    let store_right = write(i, 1, "a", w)?;
    if i.op0_kind() == OpKind::Memory {
        let update = update(&effective_address(i)?, "b", w);
        return Ok(Lowered::Code(format!(
            "{{uint64_t b={right};{update}{store_right}}}"
        )));
    }
    let left = read(i, 0)?;
    let store_left = write(i, 0, "b", w)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t a={left},b={right};{store_left}{store_right}}}"
    )))
}

fn add_exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let right = read(i, 1)?;
    let store_old = write(i, 1, "a", w)?;
    let flags = format!("lx_flags(&F,LX_ADD,{w},a,b,r,{ALL});");
    if i.has_lock_prefix() {
        let update = update(&effective_address(i)?, "a+b", w);
        return Ok(Lowered::Code(format!(
            "{{uint64_t b={right};{update}{store_old}{flags}}}"
        )));
    }
    let left = read(i, 0)?;
    let store_sum = write(i, 0, "r", w)?;
    // With one register for both operands, the sum is what it keeps.
    Ok(Lowered::Code(format!(
        "{{uint64_t a={left},b={right},r=(a+b)&lx_mask({w});{store_old}{store_sum}{flags}}}"
    )))
}

fn compare_exchange(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let source = read(i, 1)?;
    let failed = if w == 32 {
        "r0=(uint32_t)d;"
    } else {
        "r0=(r0&~lx_mask(w))|d;"
    };
    let flags = format!("lx_flags(&F,LX_SUB,w,a,d,(a-d)&lx_mask(w),{ALL});");
    let start = format!("uint32_t w={w};uint64_t a=r0&lx_mask(w),s={source}");
    if i.has_lock_prefix() {
        let address = effective_address(i)?;
        return Ok(Lowered::Code(format!(
            "{{{start},d=a;if(!lx_cas(c,{address},{},&d,s)){{{failed}}}{flags}}}",
            w / 8
        )));
    }
    let destination = read(i, 0)?;
    let store = write(i, 0, "s", w)?;
    Ok(Lowered::Code(format!(
        "{{{start},d={destination};if(a==d){{{store}}}else{{{failed}}}{flags}}}"
    )))
}

/// Without a prefix it is atomic too: the cost of one is small beside the instruction's.
fn compare_exchange_16(i: &Instruction) -> Result<Lowered, TranslateError> {
    let address = effective_address(i)?;
    Ok(Lowered::Code(format!(
        "{{int same=lx_cas16(c,{address},&r0,&r2,r3,r1);F.old=(lx_materialize(&F)&~(uint64_t)LX_ZF)|(same?LX_ZF:0);F.defined=0;}}"
    )))
}
