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
    // CF and OF say the high half carries information: for `mul` it is not zero, for `imul` it
    // is not the sign of the low half.
    let carry = if signed {
        format!("(__int128)p!=(__int128)(int64_t)lx_sx(lo,{w})")
    } else {
        "hi".to_owned()
    };
    Ok(Lowered::Code(format!(
        "{{ __uint128_t p=(__uint128_t)({product}); uint64_t lo=(uint64_t)p&lx_mask({w}),hi=(uint64_t)(p>>{w})&lx_mask({w}); {} uint64_t q=({carry})?(LX_CF|LX_OF):0; lx_flags(&F,LX_MUL,{w},0,q,lo,{}); }}",
        write_pair("lo", "hi", w),
        CF | OF
    )))
}

/// Writes a masked low and high result to the registers a one-operand multiplication or division
/// uses: AL and AH for the byte forms, else rAX and rDX, whose 32-bit forms zero the upper half.
fn write_pair(low: &str, high: &str, w: u32) -> String {
    match w {
        8 => format!("r0=(r0&~lx_mask(16))|{low}|({high}<<8);"),
        32 | 64 => format!("r0={low}; r2={high};"),
        _ => format!("r0=(r0&~lx_mask({w}))|{low}; r2=(r2&~lx_mask({w}))|{high};"),
    }
}

/// The byte forms divide AX (quotient to AL, remainder to AH; rDX takes no part), the wider ones
/// rDX:rAX. A zero divisor and a quotient that does not fit are the same divide error: it stops
/// the run at the instruction, with the registers published as they were before it.
pub fn divide(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let divisor = read(i, 0)?;
    let operation = if i.mnemonic() == Mnemonic::Idiv {
        let dividend = if w == 8 {
            "(__int128)(int64_t)lx_sx(r0,16)".to_owned()
        } else {
            format!("((__int128)(int64_t)lx_sx(r2,{w})<<{w})|(r0&lx_mask({w}))")
        };
        // A divisor of -1 is checked before dividing: -2^127 / -1 does not fit `__int128` either.
        format!(
            "__int128 d={dividend}; int64_t s=(int64_t)lx_sx(v,{w}); fault=!s||(s==-1&&d<-(__int128)lx_mask({})); if(!fault){{__int128 t=d/s; q=(uint64_t)t; rem=(uint64_t)(d%s); fault=t!=(__int128)(int64_t)lx_sx(q,{w});}}",
            w - 1
        )
    } else {
        let dividend = if w == 8 {
            "r0&lx_mask(16)".to_owned()
        } else {
            format!("((__uint128_t)(r2&lx_mask({w}))<<{w})|(r0&lx_mask({w}))")
        };
        // The quotient fits exactly when the dividend's high half is below the divisor, which
        // also refuses a divisor of zero.
        format!(
            "__uint128_t d={dividend}; fault=(uint64_t)(d>>{w})>=v; if(!fault){{q=(uint64_t)(d/v); rem=(uint64_t)(d%v);}}"
        )
    };
    let ip = i.ip();
    Ok(Lowered::Code(format!(
        "{{ uint64_t v={divisor}&lx_mask({w}),q=0,rem=0; int fault; {operation} if(fault){{{}lx_unsupported(c,0x{ip:x}ull,4);return;}} {} }}",
        crate::emit_flow::sync_state(ip),
        write_pair(
            &format!("(q&lx_mask({w}))"),
            &format!("(rem&lx_mask({w}))"),
            w
        )
    )))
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
