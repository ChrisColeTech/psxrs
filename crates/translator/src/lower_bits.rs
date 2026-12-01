//! Single-bit tests and changes (`bt`, `btc`, `btr`, `bts`) and bit counts and scans.

use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags::{AF, CF, OF, SF, ZF};
use crate::lower::{Lowered, read, write};
use crate::operand::{effective_address, width};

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
    // A register index into memory is signed and reaches any bit of the string at the address.
    // An immediate, or a register operand, stays inside the operand.
    if i.op0_kind() == OpKind::Memory && i.op1_kind() == OpKind::Register {
        let (bytes, address) = (w / 8, effective_address(i)?);
        let store = changed.map_or(String::new(), |expression| {
            format!("lx_store(c,at,{bytes},{expression});")
        });
        return Ok(Lowered::Code(format!(
            "{{ int64_t s=(int64_t)lx_sx({bit},{w}); uint64_t at={address}+(uint64_t)((s>>{})*{bytes}),a=lx_load(c,at,{bytes}); uint32_t n=(uint32_t)s&{}; {store} {flags} }}",
            w.trailing_zeros(),
            w - 1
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
