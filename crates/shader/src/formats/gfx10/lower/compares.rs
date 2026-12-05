use crate::model::gfx10;

/// The compares that keep their numbers: 32-bit floats (0-15) and integers (0x80-0x87 signed,
/// 0xc0-0xc7 unsigned).
const GROUPS: [std::ops::Range<u16>; 3] = [0x00..0x10, 0x80..0x88, 0xc0..0xc8];

/// A compare that writes a mask (not `v_cmpx_*`, which writes only EXEC on gfx10): gfx10
/// numbers these as gfx7 does, with the same outcomes (`llvm-mc`'s gfx1013 and bonaire
/// encodings; `translate/compare`), so the gfx7 opcode is the same number.
pub(super) fn same_compare(operation: &gfx10::Operation) -> Option<u16> {
    let number = operation.number;
    let found = operation.class == "vopc" && !operation.writes_only_exec();
    (found && GROUPS.iter().any(|group| group.contains(&number))).then_some(number)
}
