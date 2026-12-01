use iced_x86::{Instruction, Mnemonic};

use crate::TranslateError;
use crate::lower::Lowered;

pub fn lower(i: &Instruction) -> Option<Result<Lowered, TranslateError>> {
    let mnemonic = i.mnemonic();
    if crate::lower_string::is_string(i) {
        return Some(crate::lower_string::lower(i));
    }
    if crate::lower_atomic::is_locked(i) {
        return Some(crate::lower_atomic::locked(i));
    }
    if mnemonic == Mnemonic::Mov && crate::lower_misc::has_segment_register(i) {
        return Some(crate::lower_misc::segment_trap(i));
    }
    // Their targets have a selector, so they stop at run time, as `retf` does.
    if i.is_jmp_far_indirect() || i.is_call_far_indirect() {
        return Some(crate::lower_misc::lower(i));
    }
    let lowered = match mnemonic {
        Mnemonic::Andn | Mnemonic::Bextr | Mnemonic::Blsi | Mnemonic::Blsr => {
            crate::lower_bmi::lower(i)
        }
        Mnemonic::Xchg | Mnemonic::Xadd | Mnemonic::Cmpxchg | Mnemonic::Cmpxchg16b => {
            crate::lower_atomic::lower(i)
        }
        Mnemonic::Mulx
        | Mnemonic::Rorx
        | Mnemonic::Sarx
        | Mnemonic::Shlx
        | Mnemonic::Shrx
        | Mnemonic::Bzhi
        | Mnemonic::Pext
        | Mnemonic::Pdep
        | Mnemonic::Adcx
        | Mnemonic::Adox => crate::lower_bmi2::lower(i),
        Mnemonic::Clflush
        | Mnemonic::Clflushopt
        | Mnemonic::Clwb
        | Mnemonic::Clzero
        | Mnemonic::Prefetcht1
        | Mnemonic::Prefetcht2
        | Mnemonic::Prefetchw
        | Mnemonic::Prefetchwt1
        | Mnemonic::Monitorx
        | Mnemonic::Mwaitx
        | Mnemonic::Lar
        | Mnemonic::Ffree
        | Mnemonic::Ficom
        | Mnemonic::Ficomp => crate::lower_cache::lower(i),
        Mnemonic::Shld | Mnemonic::Shrd => crate::integer::double_shift(i),
        Mnemonic::Jrcxz | Mnemonic::Loop | Mnemonic::Loope | Mnemonic::Loopne => loop_branch(i),
        Mnemonic::Nop
        | Mnemonic::Pause
        | Mnemonic::Prefetchnta
        | Mnemonic::Prefetcht0
        | Mnemonic::Mfence
        | Mnemonic::Lfence
        | Mnemonic::Sfence
        | Mnemonic::Clc
        | Mnemonic::Stc
        | Mnemonic::Cmc
        | Mnemonic::Cld
        | Mnemonic::Std
        | Mnemonic::Cdq
        | Mnemonic::Cqo
        | Mnemonic::Cwd
        | Mnemonic::Cwde
        | Mnemonic::Cdqe
        | Mnemonic::Lahf
        | Mnemonic::Sahf
        | Mnemonic::Bswap
        | Mnemonic::Movbe
        | Mnemonic::Crc32
        | Mnemonic::Pushfq
        | Mnemonic::Popfq
        | Mnemonic::Rdtsc
        | Mnemonic::Rdtscp
        | Mnemonic::Wait
        | Mnemonic::Leave
        | Mnemonic::Enter
        | Mnemonic::Cpuid
        | Mnemonic::Hlt
        | Mnemonic::In
        | Mnemonic::Out
        | Mnemonic::Cli
        | Mnemonic::Sti
        | Mnemonic::Int
        | Mnemonic::Int1
        | Mnemonic::Int3
        | Mnemonic::Ud0
        | Mnemonic::Ud2
        | Mnemonic::Iretq
        | Mnemonic::Iretd
        | Mnemonic::Xlatb
        | Mnemonic::Sldt
        | Mnemonic::Str
        | Mnemonic::Lldt
        | Mnemonic::Getsec
        | Mnemonic::Retf => crate::lower_misc::lower(i),
        _ => return None,
    };
    Some(lowered)
}

fn loop_branch(i: &Instruction) -> Result<Lowered, TranslateError> {
    let expression = match i.mnemonic() {
        Mnemonic::Jrcxz => "r1==0".to_owned(),
        Mnemonic::Loop => "(--r1)!=0".to_owned(),
        Mnemonic::Loope => "(--r1)!=0&&(lx_materialize(&F)&LX_ZF)".to_owned(),
        _ => "(--r1)!=0&&!(lx_materialize(&F)&LX_ZF)".to_owned(),
    };
    Ok(Lowered::ExpressionBranch {
        expression,
        target: i.near_branch_target(),
    })
}
