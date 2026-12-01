use iced_x86::{Instruction, Mnemonic, OpKind};

use crate::TranslateError;
use crate::flags::ALL;
use crate::lower::Lowered;

pub fn is_string(i: &Instruction) -> bool {
    // SSE2's scalar `movsd` and `cmpsd` have the string instructions' mnemonics, but a register
    // operand: one operand of the move, the first of the compare.
    let register = i.op0_kind() == OpKind::Register || i.op1_kind() == OpKind::Register;
    if matches!(i.mnemonic(), Mnemonic::Movsd | Mnemonic::Cmpsd) && register {
        return false;
    }
    matches!(
        i.mnemonic(),
        Mnemonic::Movsb
            | Mnemonic::Movsw
            | Mnemonic::Movsd
            | Mnemonic::Movsq
            | Mnemonic::Cmpsb
            | Mnemonic::Cmpsw
            | Mnemonic::Cmpsd
            | Mnemonic::Cmpsq
            | Mnemonic::Scasb
            | Mnemonic::Scasw
            | Mnemonic::Scasd
            | Mnemonic::Scasq
            | Mnemonic::Lodsb
            | Mnemonic::Lodsw
            | Mnemonic::Lodsd
            | Mnemonic::Lodsq
            | Mnemonic::Stosb
            | Mnemonic::Stosw
            | Mnemonic::Stosd
            | Mnemonic::Stosq
            | Mnemonic::Insb
            | Mnemonic::Insw
            | Mnemonic::Insd
            | Mnemonic::Outsb
            | Mnemonic::Outsw
            | Mnemonic::Outsd
    )
}

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    if matches!(
        i.mnemonic(),
        Mnemonic::Insb
            | Mnemonic::Insw
            | Mnemonic::Insd
            | Mnemonic::Outsb
            | Mnemonic::Outsw
            | Mnemonic::Outsd
    ) {
        return Ok(Lowered::Code(format!(
            "lx_unsupported(c,0x{:x}ull,4);return;",
            i.ip()
        )));
    }
    let bytes = element_bytes(i.mnemonic());
    let count = if i.has_rep_prefix() || i.has_repe_prefix() || i.has_repne_prefix() {
        "r1"
    } else {
        "1"
    };
    let body = match i.mnemonic() {
        Mnemonic::Movsb | Mnemonic::Movsw | Mnemonic::Movsd | Mnemonic::Movsq => {
            format!("uint64_t v=lx_load(c,r6,{bytes});lx_store(c,r7,{bytes},v);")
        }
        Mnemonic::Lodsb | Mnemonic::Lodsw | Mnemonic::Lodsd | Mnemonic::Lodsq => {
            // `lodsd` writes EAX, which clears the upper half of RAX.
            let kept = if bytes < 4 {
                format!("r0&~lx_mask({})", bytes * 8)
            } else {
                "0".to_owned()
            };
            format!("uint64_t v=lx_load(c,r6,{bytes});r0=({kept})|v;")
        }
        Mnemonic::Stosb | Mnemonic::Stosw | Mnemonic::Stosd | Mnemonic::Stosq => {
            format!("lx_store(c,r7,{bytes},r0);")
        }
        Mnemonic::Cmpsb | Mnemonic::Cmpsw | Mnemonic::Cmpsd | Mnemonic::Cmpsq => {
            compare(bytes, true)
        }
        _ => compare(bytes, false),
    };
    let update = pointers(i.mnemonic(), bytes);
    let repeat = i.has_rep_prefix() || i.has_repe_prefix() || i.has_repne_prefix();
    let checks_zf = matches!(
        i.mnemonic(),
        Mnemonic::Cmpsb
            | Mnemonic::Cmpsw
            | Mnemonic::Cmpsd
            | Mnemonic::Cmpsq
            | Mnemonic::Scasb
            | Mnemonic::Scasw
            | Mnemonic::Scasd
            | Mnemonic::Scasq
    );
    let stop = if checks_zf && i.has_repe_prefix() {
        "if(!(lx_materialize(&F)&LX_ZF))break;"
    } else if checks_zf && i.has_repne_prefix() {
        "if(lx_materialize(&F)&LX_ZF)break;"
    } else {
        ""
    };
    Ok(Lowered::Code(format!(
        "{{uint64_t n={count};while(n){{n--;{body}{update}{stop}}}{}}}",
        if repeat { "r1=n;" } else { "" }
    )))
}

fn compare(bytes: u32, source: bool) -> String {
    let left = if source {
        "lx_load(c,r6,w)"
    } else {
        "r0&lx_mask(w*8)"
    };
    format!(
        "uint32_t w={bytes};uint64_t a={left},b=lx_load(c,r7,w),q=(a-b)&lx_mask(w*8);lx_flags(&F,LX_SUB,w*8,a,b,q,{ALL});"
    )
}

fn pointers(mnemonic: Mnemonic, bytes: u32) -> String {
    let step = format!("((lx_materialize(&F)&0x400)?-{bytes}:{bytes})");
    match mnemonic {
        Mnemonic::Movsb
        | Mnemonic::Movsw
        | Mnemonic::Movsd
        | Mnemonic::Movsq
        | Mnemonic::Cmpsb
        | Mnemonic::Cmpsw
        | Mnemonic::Cmpsd
        | Mnemonic::Cmpsq => {
            format!("r6+={step};r7+={step};")
        }
        Mnemonic::Lodsb | Mnemonic::Lodsw | Mnemonic::Lodsd | Mnemonic::Lodsq => {
            format!("r6+={step};")
        }
        _ => format!("r7+={step};"),
    }
}

fn element_bytes(mnemonic: Mnemonic) -> u32 {
    let name = format!("{mnemonic:?}");
    if name.ends_with('b') {
        1
    } else if name.ends_with('w') {
        2
    } else if name.ends_with('d') {
        4
    } else {
        8
    }
}
