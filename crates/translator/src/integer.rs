use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::flags::{CF, OF, ZF};
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn multiply(i: &Instruction) -> Result<Lowered, TranslateError> {
    let operands = i.op_count();
    if operands >= 2 {
        let w = width(i, 0);
        let left = if operands == 2 {
            read(i, 0)?
        } else {
            read(i, 1)?
        };
        let right = read(i, operands - 1)?;
        let store = write(i, 0, "r", w)?;
        return Ok(Lowered::Code(format!(
            "{{ uint64_t a={left},b={right}; __int128 p=(__int128)(int64_t)lx_sx(a,{w})*(int64_t)lx_sx(b,{w}); uint64_t r=(uint64_t)p&lx_mask({w}); {store} uint64_t q=(p!=(__int128)(int64_t)lx_sx(r,{w}))?(LX_CF|LX_OF):0; lx_flags(&F,LX_MUL,{w},a,q,r,{}); }}",
            CF | OF
        )));
    }
    let w = width(i, 0);
    let value = read(i, 0)?;
    let signed = i.mnemonic() == Mnemonic::Imul;
    let product = if signed {
        format!("(__int128)(int64_t)lx_sx(r0,{w})*(int64_t)lx_sx({value},{w})")
    } else {
        format!("(__uint128_t)(r0&lx_mask({w}))*({value}&lx_mask({w}))")
    };
    Ok(Lowered::Code(format!(
        "{{ __uint128_t p=(__uint128_t)({product}); uint64_t lo=(uint64_t)p&lx_mask({w}),hi=(uint64_t)(p>>{w})&lx_mask({w}); r0=(r0&~lx_mask({w}))|lo; r2=(r2&~lx_mask({w}))|hi; uint64_t q=hi?(LX_CF|LX_OF):0; lx_flags(&F,LX_MUL,{w},0,q,lo,{}); }}",
        CF | OF
    )))
}

pub fn divide(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let divisor = read(i, 0)?;
    let signed = i.mnemonic() == Mnemonic::Idiv;
    if w == 8 {
        return Ok(Lowered::Code(divide_byte(&divisor, signed, i.ip())));
    }
    let operation = if signed {
        format!(
            "__int128 d=((__int128)(int64_t)lx_sx(r2,{w})<<{w})|(r0&lx_mask({w})); int64_t s=(int64_t)lx_sx(v,{w}); q=(uint64_t)(d/s); rem=(uint64_t)(d%s);"
        )
    } else {
        format!(
            "__uint128_t d=((__uint128_t)(r2&lx_mask({w}))<<{w})|(r0&lx_mask({w})); q=(uint64_t)(d/v); rem=(uint64_t)(d%v);"
        )
    };
    Ok(Lowered::Code(format!(
        "{{ uint64_t v={divisor}&lx_mask({w}),q=0,rem=0; if(!v){{lx_unsupported(c,0x{:x}ull,4);return;}} {operation} r0=(r0&~lx_mask({w}))|(q&lx_mask({w})); r2=(r2&~lx_mask({w}))|(rem&lx_mask({w})); }}",
        i.ip()
    )))
}

/// The byte forms divide AX: the quotient goes to AL and the remainder to AH, and rDX takes no
/// part (the wider forms divide rDX:rAX and leave the remainder in rDX). A quotient that does
/// not fit AL is the same divide error as a zero divisor, so it stops the run the same way.
fn divide_byte(divisor: &str, signed: bool, ip: u64) -> String {
    let operation = if signed {
        "int64_t d=(int64_t)lx_sx(r0,16),s=(int64_t)lx_sx(v,8),t=d/s; over=t>127||t<-128; \
         q=(uint64_t)t; rem=(uint64_t)(d%s);"
    } else {
        "uint64_t d=r0&lx_mask(16); q=d/v; rem=d%v; over=q>lx_mask(8);"
    };
    format!(
        "{{ uint64_t v={divisor}&lx_mask(8),q=0,rem=0; int over=0; \
         if(!v){{lx_unsupported(c,0x{ip:x}ull,4);return;}} {operation} \
         if(over){{lx_unsupported(c,0x{ip:x}ull,4);return;}} \
         r0=(r0&~lx_mask(16))|(q&lx_mask(8))|((rem&lx_mask(8))<<8); }}"
    )
}

pub fn bit(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let value = read(i, 0)?;
    let bit = read(i, 1)?;
    let changed = match i.mnemonic() {
        Mnemonic::Btc => Some("a^(1ull<<n)"),
        Mnemonic::Btr => Some("a&~(1ull<<n)"),
        Mnemonic::Bts => Some("a|(1ull<<n)"),
        _ => None,
    };
    let store = match changed {
        Some(expr) => write(i, 0, expr, w)?,
        None => String::new(),
    };
    Ok(Lowered::Code(format!(
        "{{ uint64_t a={value}; uint32_t n=({bit})%{w}; {store} uint64_t q=((a>>n)&1)?LX_CF:0; lx_flags(&F,LX_BIT,{w},a,q,a,{CF}); }}"
    )))
}

pub fn scan(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let value = read(i, 1)?;
    let m = i.mnemonic();
    let expr = match m {
        Mnemonic::Bsf | Mnemonic::Tzcnt => "__builtin_ctzll(v)".to_owned(),
        Mnemonic::Bsr => "63-__builtin_clzll(v)".to_owned(),
        Mnemonic::Lzcnt => format!("__builtin_clzll(v)-64+{w}"),
        _ => "__builtin_popcountll(v)".to_owned(),
    };
    let store = write(i, 0, "r", w)?;
    if m == Mnemonic::Popcnt {
        return Ok(Lowered::Code(format!(
            "{{ uint64_t v={value}&lx_mask({w}),r={expr}; {store} lx_flags(&F,LX_LOGIC,{w},0,0,r,{ZF}); }}"
        )));
    }
    let defined = if matches!(m, Mnemonic::Lzcnt | Mnemonic::Tzcnt) {
        CF | ZF
    } else {
        ZF
    };
    Ok(Lowered::Code(format!(
        "{{ uint64_t v={value}&lx_mask({w}); if(v){{uint64_t r={expr};{store}}} uint64_t q=(!v?LX_ZF:0)|((!v&&{})?LX_CF:0); lx_flags(&F,LX_SCAN,{w},v,q,v,{defined}); }}",
        matches!(m, Mnemonic::Lzcnt | Mnemonic::Tzcnt) as u8
    )))
}

pub fn push(i: &Instruction) -> Result<Lowered, TranslateError> {
    let value = read(i, 0)?;
    let bytes = if width(i, 0) == 16 { 2 } else { 8 };
    Ok(Lowered::Code(format!(
        "r4-={bytes}; lx_store(c,r4,{bytes},{value});"
    )))
}

pub fn pop(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let bytes = if w == 16 { 2 } else { 8 };
    let store = write(i, 0, "v", w)?;
    Ok(Lowered::Code(format!(
        "{{uint64_t v=lx_load(c,r4,{bytes});r4+={bytes};{store}}}"
    )))
}

pub fn double_shift(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let destination = read(i, 0)?;
    let source = read(i, 1)?;
    let count = read(i, 2)?;
    let left = i.mnemonic() == Mnemonic::Shld;
    let expression = if left {
        "(a<<n)|(b>>(w-n))"
    } else {
        "(a>>n)|(b<<(w-n))"
    };
    let carry = if left { "a>>(w-n)" } else { "a>>(n-1)" };
    let store = write(i, 0, "r", w)?;
    Ok(Lowered::Code(format!(
        "{{uint32_t w={w},n=({count})&0x3f;if(n>w)n%=w;if(n){{uint64_t a={destination},b={source},r=({expression})&lx_mask(w);{store}uint64_t q=({carry})&1;lx_flags(&F,LX_SHIFT,w,a,q,r,{});}}}}",
        crate::flags::CF | crate::flags::PF | crate::flags::ZF | crate::flags::SF
    )))
}
