//! BMI2 (`mulx`, `rorx`, `sarx`, `shlx`, `shrx`, `bzhi`, `pext`, `pdep`) and ADX (`adcx`,
//! `adox`). A PS5 title is compiled for Zen 2 and uses them throughout (GTA VI: 31,000 sites,
//! half of them `shlx`). Only `bzhi` writes the status flags; the ADX adds read and write one
//! flag each (CF or OF) and leave every other flag as it was. Intel SDM volume 2, each
//! instruction's Operation section.

use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::flags::{CF, OF, SF, ZF};
use crate::lower::{Lowered, read, write};
use crate::operand::width;

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let code = match i.mnemonic() {
        Mnemonic::Mulx => multiply(i, w)?,
        Mnemonic::Rorx => {
            let source = read(i, 1)?;
            let count = u32::from(i.immediate8()) & (w - 1);
            let rotated = if count == 0 {
                "v".to_owned()
            } else {
                format!("(v>>{count})|(v<<{})", w - count)
            };
            let store = write(i, 0, "q", w)?;
            format!("{{uint64_t v=({source})&lx_mask({w}),q={rotated};{store}}}")
        }
        Mnemonic::Sarx | Mnemonic::Shlx | Mnemonic::Shrx => {
            let source = read(i, 1)?;
            let count = read(i, 2)?;
            let shifted = match i.mnemonic() {
                Mnemonic::Shlx => "v<<n".to_owned(),
                Mnemonic::Shrx => "v>>n".to_owned(),
                _ => format!("(uint64_t)((int64_t)lx_sx(v,{w})>>n)"),
            };
            let store = write(i, 0, "q", w)?;
            format!(
                "{{uint64_t v=({source})&lx_mask({w});uint32_t n=(uint32_t)(({count})&{});\
                 uint64_t q={shifted};{store}}}",
                w - 1
            )
        }
        Mnemonic::Bzhi => {
            let source = read(i, 1)?;
            let index = read(i, 2)?;
            let store = write(i, 0, "r", w)?;
            format!(
                "{{uint64_t v=({source})&lx_mask({w});uint32_t n=(uint32_t)(({index})&255);\
                 uint64_t r=n<{w}?v&lx_mask(n):v;{store}uint64_t q=n>{}?LX_CF:0;\
                 lx_flags(&F,LX_BIT,{w},v,q,r,{});}}",
                w - 1,
                CF | ZF | SF | OF
            )
        }
        Mnemonic::Pext | Mnemonic::Pdep => {
            let source = read(i, 1)?;
            let mask = read(i, 2)?;
            // Walk the mask's set bits from the lowest; `k` is the matching contiguous bit.
            let step = if i.mnemonic() == Mnemonic::Pext {
                "if(v&(m&-m))q|=k;"
            } else {
                "if(v&k)q|=m&-m;"
            };
            let store = write(i, 0, "q", w)?;
            format!(
                "{{uint64_t v=({source})&lx_mask({w}),m=({mask})&lx_mask({w}),q=0;\
                 for(uint64_t k=1;m;m&=m-1){{{step}k<<=1;}}{store}}}"
            )
        }
        _ => carry_add(i, w)?,
    };
    Ok(Lowered::Code(code))
}

/// `mulx hi, lo, r/m`: the unsigned product of rdx (edx) and the source, without flags; with one
/// register for both halves it receives the high half (the low half is written first).
fn multiply(i: &Instruction, w: u32) -> Result<String, TranslateError> {
    let source = read(i, 2)?;
    let low = write(i, 1, "lo", w)?;
    let high = write(i, 0, "hi", w)?;
    Ok(format!(
        "{{__uint128_t p=(__uint128_t)(r2&lx_mask({w}))*(({source})&lx_mask({w}));\
         uint64_t lo=(uint64_t)p&lx_mask({w}),hi=(uint64_t)(p>>{w})&lx_mask({w});{low}{high}}}"
    ))
}

/// `adcx` adds with CF and writes only CF; `adox` does the same with OF.
fn carry_add(i: &Instruction, w: u32) -> Result<String, TranslateError> {
    let bit = if i.mnemonic() == Mnemonic::Adox {
        "LX_OF"
    } else {
        "LX_CF"
    };
    let left = read(i, 0)?;
    let right = read(i, 1)?;
    let store = write(i, 0, "(uint64_t)s", w)?;
    Ok(format!(
        "{{uint64_t f=lx_materialize(&F);__uint128_t s=(__uint128_t)(({left})&lx_mask({w}))+\
         (({right})&lx_mask({w}))+((f&{bit})?1:0);{store}\
         F.old=(f&~(uint64_t){bit})|((s>>{w})?{bit}:0);F.defined=0;}}"
    ))
}
