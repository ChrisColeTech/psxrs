//! Cache-control and wait instructions a Zen 2 build carries, and the x87 forms the first PS5
//! build named (`ffree`, `ficom`, `ficomp`).
//!
//! - `clflush`, `clflushopt`, `clwb`, `prefetcht1`, `prefetcht2`, `prefetchw`, `prefetchwt1`:
//!   no architectural effect a lifted program can see; nothing is emitted (AnyPS5 replaces the
//!   flushes with NOPs at relink time, docs/02 section 2.11).
//! - `clzero` (AMD): zeroes the 64-byte cache line that holds the address in rax.
//! - `monitorx` arms a wait on an address range and `mwaitx` waits for a store to it, an
//!   interrupt or its timer; a wait may end for reasons the program cannot see, so ending it at
//!   once (after a `pause`) is inside its contract. The title uses the pair in spin-wait loops
//!   that re-check their condition (5 sites).
//! - `lar` reads a segment descriptor's access rights; the lifted program has no descriptor
//!   table of the console's, so it is the named run-time trap (1 site), not a build refusal.

use iced_x86::{Instruction, Mnemonic, OpKind, Register};

use crate::TranslateError;
use crate::lower::Lowered;
use crate::operand::effective_address;

pub fn lower(i: &Instruction) -> Result<Lowered, TranslateError> {
    let code = match i.mnemonic() {
        Mnemonic::Clzero => {
            "{uint64_t a=r0&~63ull;for(int k=0;k<64;k+=8)lx_store(c,a+k,8,0);}".to_owned()
        }
        Mnemonic::Mwaitx => "_mm_pause();".to_owned(),
        Mnemonic::Lar => format!("lx_unsupported(c,0x{:x}ull,4);return;", i.ip()),
        Mnemonic::Ffree => {
            let slot = stack_register(i).unwrap_or(0);
            format!("lx_x87_tag(c,lx_x87_slot(c,{slot}),3);")
        }
        Mnemonic::Ficom | Mnemonic::Ficomp => {
            if i.op0_kind() != OpKind::Memory {
                return Err(TranslateError::new(
                    i.ip(),
                    "ficom",
                    "integer operand is not memory",
                ));
            }
            format!(
                "lx_x87_compare(c,lx_x87_get(c,0),lx_x87_load(c,{},{},1),0,{});",
                effective_address(i)?,
                i.memory_size().size(),
                (i.mnemonic() == Mnemonic::Ficomp) as u8
            )
        }
        _ => String::new(),
    };
    Ok(Lowered::Code(code))
}

fn stack_register(i: &Instruction) -> Option<u32> {
    let register = i.op0_register();
    (register >= Register::ST0 && register <= Register::ST7)
        .then(|| register as u32 - Register::ST0 as u32)
}
