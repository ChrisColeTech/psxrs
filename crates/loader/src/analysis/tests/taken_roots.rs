use std::collections::BTreeMap;

use super::*;

const BASE: u64 = 0x1000;

/// A one-segment executable ELF with `code` at `BASE`, and its bytes.
fn image(code: &[u8]) -> (ElfImage, Vec<u8>) {
    let size = 0x40u64;
    let mut data = vec![0u8; 0x200 + size as usize];
    data[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    data[0x10..0x12].copy_from_slice(&0xfe10u16.to_le_bytes());
    data[0x12..0x14].copy_from_slice(&62u16.to_le_bytes());
    data[0x14..0x18].copy_from_slice(&1u32.to_le_bytes());
    data[0x18..0x20].copy_from_slice(&BASE.to_le_bytes());
    data[0x20..0x28].copy_from_slice(&0x40u64.to_le_bytes());
    data[0x34..0x36].copy_from_slice(&64u16.to_le_bytes());
    data[0x36..0x38].copy_from_slice(&56u16.to_le_bytes());
    data[0x38..0x3a].copy_from_slice(&1u16.to_le_bytes());
    data[0x40..0x44].copy_from_slice(&1u32.to_le_bytes());
    data[0x44..0x48].copy_from_slice(&5u32.to_le_bytes());
    data[0x48..0x50].copy_from_slice(&0x200u64.to_le_bytes());
    data[0x50..0x58].copy_from_slice(&BASE.to_le_bytes());
    data[0x60..0x68].copy_from_slice(&size.to_le_bytes());
    data[0x68..0x70].copy_from_slice(&size.to_le_bytes());
    data[0x70..0x78].copy_from_slice(&0x10u64.to_le_bytes());
    data[0x200..0x200 + code.len()].copy_from_slice(code);
    let image = crate::formats::parse("fixture.elf", &data).unwrap();
    (image, data)
}

/// A `lea` of a gap in the proven code is a root; one of a decoded instruction, of the inside of
/// one, of the segment past the code (a PS4 module's read-only data), of another segment, and a
/// `lea` that is not RIP-relative are not.
#[test]
fn code_whose_address_is_taken_is_a_root() {
    let mut code = vec![
        0x48, 0x8d, 0x0d, 0x20, 0, 0, 0, // 0x1000: lea rcx,[rip+0x20] -> 0x1027, a gap
        0x48, 0x8d, 0x15, 0, 0, 0, 0, // 0x1007: lea rdx,[rip] -> 0x100e, decoded
        0x48, 0x8d, 0x05, 0, 0x10, 0, 0, // 0x100e: lea rax,[rip+0x1000] -> outside
        0x48, 0x8d, 0x41, 0x30, // 0x1015: lea rax,[rcx+0x30]
        0x48, 0x8d, 0x35, 0x1a, 0, 0, 0, // 0x1019: lea rsi,[rip+0x1a] -> 0x103a, past code
        0x48, 0x8d, 0x3d, 0xe2, 0xff, 0xff, 0xff, // 0x1020: lea rdi,[rip-0x1e] -> 0x1009
    ];
    code.resize(0x30, 0xcc);
    code.push(0xc3); // 0x1030: ret
    let (image, data) = image(&code);
    let decoded: BTreeMap<u64, usize> = [
        (0x1000, 7),
        (0x1007, 7),
        (0x100e, 7),
        (0x1015, 4),
        (0x1019, 7),
        (0x1020, 7),
        (0x1030, 1),
    ]
    .into_iter()
    .collect();
    let span = 0x1000..0x1031;
    assert_eq!(taken_code_roots(&image, &data, &decoded, span), [0x1027]);
}
