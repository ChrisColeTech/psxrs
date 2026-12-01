use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags::{self, ALL, CF};
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn binary(i: &Instruction) -> Result<Lowered, TranslateError> {
    let m = i.mnemonic();
    let w = width(i, 0);
    let a = read(i, 0)?;
    let b = read(i, 1)?;
    let carry = if matches!(m, Mnemonic::Adc | Mnemonic::Sbb) {
        " + ((lx_materialize(&F)&LX_CF)!=0)"
    } else {
        ""
    };
    let op = match m {
        Mnemonic::Add | Mnemonic::Adc => "+",
        Mnemonic::Sub | Mnemonic::Sbb | Mnemonic::Cmp => "-",
        Mnemonic::And | Mnemonic::Test => "&",
        Mnemonic::Or => "|",
        _ => "^",
    };
    let expr = if m == Mnemonic::Sbb {
        "a-b-((lx_materialize(&F)&LX_CF)!=0)".to_string()
    } else {
        format!("a{op}b{carry}")
    };
    let (kind, defined) = flags::definition(m).unwrap_or(("LX_LOGIC", ALL));
    let store = if matches!(m, Mnemonic::Cmp | Mnemonic::Test) {
        String::new()
    } else {
        write(i, 0, "r", w)?
    };
    let right = match m {
        Mnemonic::Adc => format!("lx_carry_bits(0,a,b,r,{w})"),
        Mnemonic::Sbb => format!("lx_carry_bits(1,a,b,r,{w})"),
        _ => "b".to_owned(),
    };
    Ok(Lowered::Code(format!(
        "{{uint64_t a={a},b={b},r=({expr})&lx_mask({w});{store}lx_flags(&F,{kind},{w},a,{right},r,{defined});}}"
    )))
}

pub fn unary(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let a = read(i, 0)?;
    let m = i.mnemonic();
    let expr = match m {
        Mnemonic::Not => "~a",
        Mnemonic::Neg => "0-a",
        Mnemonic::Inc => "a+1",
        _ => "a-1",
    };
    let store = write(i, 0, "r", w)?;
    if m == Mnemonic::Not {
        return Ok(Lowered::Code(format!(
            "{{uint64_t a={a},r=({expr})&lx_mask({w});{store}}}"
        )));
    }
    let (kind, defined) = flags::definition(m).unwrap_or(("LX_SUB", ALL));
    // `neg` is 0 - a; `inc` and `dec` are a + 1 and a - 1.
    let operands = if m == Mnemonic::Neg { "0,a" } else { "a,1" };
    Ok(Lowered::Code(format!(
        "{{uint64_t a={a},r=({expr})&lx_mask({w});{store}lx_flags(&F,{kind},{w},{operands},r,{defined});}}"
    )))
}

/// The processor masks a shift count to 6 bits for a 64-bit operand and to 5 for every other.
pub fn count_mask(w: u32) -> u32 {
    if w == 64 { 63 } else { 31 }
}

/// What a shift by zero still does: a 32-bit register is written, which clears its upper half.
pub fn shift_by_zero(i: &Instruction, value: &str) -> Result<String, TranslateError> {
    if width(i, 0) == 32 && i.op0_kind() == OpKind::Register {
        return Ok(format!("else{{{}}}", write(i, 0, value, 32)?));
    }
    Ok(String::new())
}

pub fn shift(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let a = read(i, 0)?;
    let n = read(i, 1)?;
    let mnemonic = i.mnemonic();
    let expr = match mnemonic {
        Mnemonic::Shl | Mnemonic::Sal => "a<<n",
        Mnemonic::Shr => "a>>n",
        Mnemonic::Sar => "(uint64_t)((int64_t)lx_sx(a,w)>>n)",
        Mnemonic::Rol => "lx_rol(a,n,w)",
        Mnemonic::Ror => "lx_ror(a,n,w)",
        Mnemonic::Rcl => "lx_rcl(a,n,w,&cf)",
        _ => "lx_rcr(a,n,w,&cf)",
    };
    let through_carry = matches!(mnemonic, Mnemonic::Rcl | Mnemonic::Rcr);
    let carry_in = if through_carry {
        "uint64_t cf=(lx_materialize(&F)&LX_CF)!=0;"
    } else {
        ""
    };
    let store = write(i, 0, "r", w)?;
    let rotate = matches!(
        mnemonic,
        Mnemonic::Rol | Mnemonic::Ror | Mnemonic::Rcl | Mnemonic::Rcr
    );
    let kind = if rotate { "LX_ROTATE" } else { "LX_SHIFT" };
    let defined = if rotate {
        CF
    } else {
        CF | flags::PF | flags::ZF | flags::SF
    };
    let carry = match mnemonic {
        // A masked count can still pass an 8- or 16-bit operand's width.
        Mnemonic::Shl | Mnemonic::Sal => "n>w?0:a>>(w-n)",
        Mnemonic::Shr => "a>>(n-1)",
        Mnemonic::Sar => "lx_sx(a,w)>>(n-1)",
        Mnemonic::Rol => "r&1",
        Mnemonic::Ror => "r>>(w-1)",
        _ => "cf",
    };
    let overflow = match mnemonic {
        Mnemonic::Shl | Mnemonic::Sal | Mnemonic::Rol | Mnemonic::Rcl => "((r>>(w-1))^cy)&1",
        Mnemonic::Shr => "(a>>(w-1))&1",
        Mnemonic::Sar => "0",
        _ => "((r>>(w-1))^(r>>(w-2)))&1",
    };
    let mask = count_mask(w);
    let zero = shift_by_zero(i, &a)?;
    Ok(Lowered::Code(format!(
        "{{uint32_t w={w},n=({n})&{mask};if(n){{{carry_in}uint64_t a={a},r=({expr})&lx_mask(w),cy=({carry})&1;{store}uint64_t q=(cy?LX_CF:0)|((n==1&&({overflow}))?LX_OF:0);lx_flags(&F,{kind},w,a,q,r,{defined}|(n==1?LX_OF:0));}}{zero}}}"
    )))
}
