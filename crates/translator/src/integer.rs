use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::flags::{CF, OF};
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
        } else if w == 64 {
            // RDX:RAX as a signed 128-bit value: built unsigned (a signed value left-shifted is
            // undefined in C), then reinterpreted as two's complement.
            format!("(__int128)(((__uint128_t)(r2&lx_mask({w}))<<{w})|(r0&lx_mask({w})))")
        } else {
            // The 2w-bit value (w 16 or 32) fits a positive `__int128`, so it must be converted
            // through a *signed* 2w-bit integer to sign-extend it: a negative dividend divided as
            // unsigned would overflow spuriously.
            let signed = if w == 16 { "int32_t" } else { "int64_t" };
            format!("(__int128)({signed})(((__uint128_t)(r2&lx_mask({w}))<<{w})|(r0&lx_mask({w})))")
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

/// The operand is read with rsp as it was before the push, whether it is rsp or addressed by it.
pub fn push(i: &Instruction) -> Result<Lowered, TranslateError> {
    let value = read(i, 0)?;
    let bytes = if width(i, 0) == 16 { 2 } else { 8 };
    Ok(Lowered::Code(format!(
        "{{uint64_t v={value}; r4-={bytes}; lx_store(c,r4,{bytes},v);}}"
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
    let mask = crate::lower_alu::count_mask(w);
    let zero = crate::lower_alu::shift_by_zero(i, &destination)?;
    // A count past a 16-bit operand's width has no defined result. OF, the sign's change, is
    // defined for a count of one.
    Ok(Lowered::Code(format!(
        "{{uint32_t w={w},n=({count})&{mask};if(n>w)n%=w;if(n){{uint64_t a={destination},b={source},r=({expression})&lx_mask(w);{store}uint64_t q=((({carry})&1)?LX_CF:0)|(((a^r)>>(w-1)&1)?LX_OF:0);lx_flags(&F,LX_SHIFT,w,a,q,r,{}|(n==1?LX_OF:0));}}{zero}}}",
        crate::flags::CF | crate::flags::PF | crate::flags::ZF | crate::flags::SF
    )))
}
