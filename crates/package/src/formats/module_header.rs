//! Whether a file is a module, from its first bytes: a SELF's inner ELF header, or a plain ELF
//! header, of a 64-bit x86-64 file whose type is the consoles' module type (the same for both).

use crate::constants::module;
use crate::formats::selfelf;

/// `None` when the ELF header lies past the end of `prefix`.
pub fn is_module(prefix: &[u8]) -> Option<bool> {
    let at = if selfelf::is_self(prefix) {
        let count = prefix.get(0x18..0x1a)?;
        let count = usize::from(u16::from_le_bytes([count[0], count[1]]));
        module::SELF_ENTRY_BYTES * (count + 1)
    } else if selfelf::is_elf(prefix) {
        0
    } else {
        return Some(false);
    };
    let header = prefix.get(at..at + module::ELF_IDENTITY_BYTES)?;
    let machine = u16::from_le_bytes([header[0x12], header[0x13]]);
    Some(
        selfelf::is_elf(header)
            && header[4] == module::ELF_CLASS_64
            && machine == module::ELF_MACHINE_X86_64
            && selfelf::elf_type(header) == Some(module::ELF_TYPE_MODULE),
    )
}
