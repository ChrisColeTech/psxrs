use crate::constants::{
    BINARY_INFO_BYTES, BINARY_INFO_SIGNATURE, DWORD_BYTES, PROGRAM_PROLOGUE_TOKEN,
    PROGRAM_SEARCH_BYTES,
};
use crate::model::EmbeddedProgram;

fn dword(bytes: &[u8], offset: usize) -> Option<u32> {
    let slice = bytes.get(offset..offset + DWORD_BYTES)?;
    <[u8; DWORD_BYTES]>::try_from(slice)
        .ok()
        .map(u32::from_le_bytes)
}

/// The record at a signature. Word 1 packs the kind (bits 2..=5) and the code length in bytes
/// (bits 8..=31); a 64-bit hash and a CRC follow the four usage bytes.
fn record(bytes: &[u8], signature: usize) -> Option<EmbeddedProgram> {
    bytes.get(signature..signature + BINARY_INFO_BYTES)?;
    let packed = dword(bytes, signature + 8)?;
    let code_bytes = (packed >> 8) as usize;
    let hash_low = u64::from(dword(bytes, signature + 16)?);
    let hash_high = u64::from(dword(bytes, signature + 20)?);
    let mut program = EmbeddedProgram {
        code_offset: None,
        info_offset: signature,
        code_bytes,
        kind: ((packed >> 2) & 0xf) as u8,
        version: bytes[signature + 7],
        hash: hash_high << 32 | hash_low,
        crc32: dword(bytes, signature + 24)?,
    };
    // A program opens with `s_mov_b32 vcc_hi, literal`, and its record sits (literal + 1) * 2
    // dwords after that first instruction, behind the code and its usage tables. The nearest
    // earlier token whose literal points exactly here, with room for the code, is the start.
    let window_start = signature.saturating_sub(PROGRAM_SEARCH_BYTES);
    let token = PROGRAM_PROLOGUE_TOKEN.to_le_bytes();
    program.code_offset = memchr::memmem::rfind_iter(&bytes[window_start..signature], &token)
        .map(|position| window_start + position)
        .find(|start| {
            let distance = dword(bytes, start + DWORD_BYTES)
                .and_then(|literal| (literal as usize).checked_add(1))
                .and_then(|pairs| pairs.checked_mul(2 * DWORD_BYTES));
            distance == Some(signature - start) && start + code_bytes <= signature
        });
    Some(program)
}

/// Finds every shader binary-info record in `bytes` and the code it describes. A record whose
/// code is not found directly before it is still returned, with no code offset, so a census can
/// count what it could not read.
pub(crate) fn find_programs(bytes: &[u8]) -> Vec<EmbeddedProgram> {
    memchr::memmem::find_iter(bytes, BINARY_INFO_SIGNATURE)
        .filter_map(|found| record(bytes, found))
        .collect()
}
