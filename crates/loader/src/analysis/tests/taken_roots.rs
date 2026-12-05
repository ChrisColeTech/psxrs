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

/// A `lea` of code no instruction starts at is a root; one of a decoded instruction, one
/// outside the executable segment and a `lea` that is not RIP-relative are not.
#[test]
fn code_whose_address_is_taken_is_a_root() {
    let code = [
        0x48, 0x8d, 0x0d, 0x20, 0, 0, 0, // 0x1000: lea rcx,[rip+0x20] -> 0x1027
        0x48, 0x8d, 0x15, 0, 0, 0, 0, // 0x1007: lea rdx,[rip] -> 0x100e, decoded
        0x48, 0x8d, 0x05, 0, 0x10, 0, 0, // 0x100e: lea rax,[rip+0x1000] -> outside
        0x48, 0x8d, 0x41, 0x30, // 0x1015: lea rax,[rcx+0x30]
        0xc3, // 0x1019: ret
    ];
    let (image, data) = image(&code);
    let decoded: BTreeMap<u64, usize> = [
        (0x1000, 7),
        (0x1007, 7),
        (0x100e, 7),
        (0x1015, 4),
        (0x1019, 1),
    ]
    .into_iter()
    .collect();
    assert_eq!(taken_code_roots(&image, &data, &decoded), [0x1027]);
}
