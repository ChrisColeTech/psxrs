use iced_x86::Instruction;

pub fn needs_fma(instruction: &Instruction) -> bool {
    let mnemonic = format!("{:?}", instruction.mnemonic());
    mnemonic.starts_with("Vfm") || mnemonic.starts_with("Vfnm")
}
