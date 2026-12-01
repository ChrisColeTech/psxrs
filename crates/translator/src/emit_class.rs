use iced_x86::Instruction;

pub fn needs_fp(instruction: &Instruction) -> bool {
    let mnemonic = format!("{:?}", instruction.mnemonic());
    // `cvttss2si eax,[rcx]` has no vector register, but it uses MXCSR.
    let conversion = mnemonic.starts_with("Cvt") || mnemonic.starts_with("Vcvt");
    if conversion || matches!(mnemonic.as_str(), "Ldmxcsr" | "Stmxcsr") {
        return true;
    }
    (0..instruction.op_count()).any(|operand| {
        let register = format!("{:?}", instruction.op_register(operand));
        register.starts_with("XMM") || register.starts_with("YMM")
    })
}

pub fn needs_fma(instruction: &Instruction) -> bool {
    let mnemonic = format!("{:?}", instruction.mnemonic());
    mnemonic.starts_with("Vfm") || mnemonic.starts_with("Vfnm")
}
