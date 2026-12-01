//! Single-bit tests and changes (`bt`, `btc`, `btr`, `bts`) and bit counts and scans.

use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags::{AF, CF, OF, SF, ZF};
use crate::lower::{Lowered, read, write};
use crate::operand::{effective_address, width};

/// Code that sets the bit's number `n`, and the address of the operand that holds it. A register
/// index into memory is signed and reaches any bit of the string at `address`; an immediate
/// stays inside the operand.
pub fn bit_address(i: &Instruction, address: &str) -> Result<(String, String), TranslateError> {
    let (w, bit) = (width(i, 0), read(i, 1)?);
    let number = w - 1;
    if i.op1_kind() != OpKind::Register {
        return Ok((
            format!("uint32_t n=(uint32_t)({bit})&{number};"),
            address.to_owned(),
        ));
    }
    Ok((
        format!("int64_t s=(int64_t)lx_sx({bit},{w});uint32_t n=(uint32_t)s&{number};"),
        format!(
            "{address}+(uint64_t)((s>>{})*{})",
            w.trailing_zeros(),
            w / 8
        ),
    ))
}

pub fn bit(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let bit = read(i, 1)?;
    let changed = match i.mnemonic() {
        Mnemonic::Btc => Some("a^(1ull<<n)"),
        Mnemonic::Btr => Some("a&~(1ull<<n)"),
        Mnemonic::Bts => Some("a|(1ull<<n)"),
        _ => None,
    };
    let flags = format!("uint64_t q=((a>>n)&1)?LX_CF:0; lx_flags(&F,LX_BIT,{w},a,q,a,{CF});");
    if i.op0_kind() == OpKind::Memory {
        let bytes = w / 8;
        let (start, address) = bit_address(i, &effective_address(i)?)?;
        let store = changed.map_or(String::new(), |expression| {
            format!("lx_store(c,at,{bytes},{expression});")
        });
        return Ok(Lowered::Code(format!(
            "{{ {start} uint64_t at={address},a=lx_load(c,at,{bytes}); {store} {flags} }}"
        )));
    }
    let value = read(i, 0)?;
    let store = match changed {
        Some(expression) => write(i, 0, expression, w)?,
        None => String::new(),
    };
    Ok(Lowered::Code(format!(
        "{{ uint64_t a={value}; uint32_t n=({bit})%{w}; {store} {flags} }}"
    )))
}

pub fn scan(i: &Instruction) -> Result<Lowered, TranslateError> {
    let w = width(i, 0);
    let value = read(i, 1)?;
    let m = i.mnemonic();
    let store = write(i, 0, "r", w)?;
    let expression = match m {
        // Every flag but ZF is cleared, PF too, whatever the count's parity.
        Mnemonic::Popcnt => {
            return Ok(Lowered::Code(format!(
                "{{ uint64_t v={value}&lx_mask({w}),r=__builtin_popcountll(v); {store} lx_flags(&F,LX_LOGIC,{w},0,0,r,{}); F.old&=~(uint64_t)LX_PF; }}",
                CF | AF | ZF | SF | OF
            )));
        }
        // A zero source counts every bit and sets CF; ZF says the count is zero.
        Mnemonic::Tzcnt | Mnemonic::Lzcnt => {
            let count = if m == Mnemonic::Tzcnt {
                "__builtin_ctzll(v)".to_owned()
            } else {
                format!("__builtin_clzll(v)-64+{w}")
            };
            return Ok(Lowered::Code(format!(
                "{{ uint64_t v={value}&lx_mask({w}),r=v?(uint64_t)({count}):{w}; {store} lx_flags(&F,LX_COUNT,{w},v,v?0:LX_CF,r,{}); }}",
                CF | ZF
            )));
        }
        Mnemonic::Bsf => "__builtin_ctzll(v)",
        _ => "63-__builtin_clzll(v)",
    };
    // `bsf` and `bsr` of zero leave the destination as it was.
    Ok(Lowered::Code(format!(
        "{{ uint64_t v={value}&lx_mask({w}); if(v){{uint64_t r={expression};{store}}} lx_flags(&F,LX_SCAN,{w},v,0,v,{ZF}); }}"
    )))
}
