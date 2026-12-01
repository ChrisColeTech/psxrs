use iced_x86::Mnemonic;

pub const CF: u64 = 1 << 0;
pub const PF: u64 = 1 << 2;
pub const AF: u64 = 1 << 4;
pub const ZF: u64 = 1 << 6;
pub const SF: u64 = 1 << 7;
pub const OF: u64 = 1 << 11;
pub const ALL: u64 = CF | PF | AF | ZF | SF | OF;

/// Takes the six status flags a vector or x87 helper left in `c->rflags`. The others (the
/// direction flag) stay as the function has them: `c->rflags` is only current at a sync.
pub const FROM_CPU: &str = "F.old=(F.old&~0x8d5ull)|(c->rflags&0x8d5ull);F.defined=0;";

pub fn definition(mnemonic: Mnemonic) -> Option<(&'static str, u64)> {
    match mnemonic {
        Mnemonic::Add => Some(("LX_ADD", ALL)),
        Mnemonic::Sub | Mnemonic::Cmp | Mnemonic::Neg => Some(("LX_SUB", ALL)),
        // Their carry, overflow and adjust bits come from `lx_carry_bits`, as `right`.
        Mnemonic::Adc | Mnemonic::Sbb => Some(("LX_BIT", ALL)),
        Mnemonic::And | Mnemonic::Or | Mnemonic::Xor | Mnemonic::Test => {
            Some(("LX_LOGIC", CF | PF | ZF | SF | OF))
        }
        Mnemonic::Inc => Some(("LX_ADD", ALL & !CF)),
        Mnemonic::Dec => Some(("LX_SUB", ALL & !CF)),
        Mnemonic::Shl | Mnemonic::Sal | Mnemonic::Shr | Mnemonic::Sar => {
            Some(("LX_SHIFT", CF | PF | ZF | SF))
        }
        Mnemonic::Rol | Mnemonic::Ror | Mnemonic::Rcl | Mnemonic::Rcr => Some(("LX_ROTATE", CF)),
        Mnemonic::Mul | Mnemonic::Imul => Some(("LX_MUL", CF | OF)),
        Mnemonic::Bsf | Mnemonic::Bsr => Some(("LX_SCAN", ZF)),
        Mnemonic::Lzcnt | Mnemonic::Tzcnt => Some(("LX_COUNT", CF | ZF)),
        Mnemonic::Bt | Mnemonic::Btc | Mnemonic::Btr | Mnemonic::Bts => Some(("LX_BIT", CF)),
        _ => None,
    }
}

pub fn condition(mnemonic: Mnemonic) -> Option<&'static str> {
    match mnemonic {
        Mnemonic::Jo => Some("LX_O"),
        Mnemonic::Jno => Some("LX_NO"),
        Mnemonic::Jb => Some("LX_B"),
        Mnemonic::Jae => Some("LX_AE"),
        Mnemonic::Je => Some("LX_E"),
        Mnemonic::Jne => Some("LX_NE"),
        Mnemonic::Jbe => Some("LX_BE"),
        Mnemonic::Ja => Some("LX_A"),
        Mnemonic::Js => Some("LX_S"),
        Mnemonic::Jns => Some("LX_NS"),
        Mnemonic::Jp => Some("LX_P"),
        Mnemonic::Jnp => Some("LX_NP"),
        Mnemonic::Jl => Some("LX_L"),
        Mnemonic::Jge => Some("LX_GE"),
        Mnemonic::Jle => Some("LX_LE"),
        Mnemonic::Jg => Some("LX_G"),
        _ => None,
    }
}
