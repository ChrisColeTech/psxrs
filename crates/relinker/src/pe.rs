use crate::RelinkError;
use crate::constants::{ENTRY_CODE, FILE_ALIGNMENT, PE_HEADER_OFFSET, SECTION_ALIGNMENT};

const OPTIONAL_SIZE: usize = 240;
const HEADER_SIZE: usize = 0x200;
const TEXT_RAW: usize = 0x200;
const PDATA_RAW: usize = 0x400;
const XDATA_RAW: usize = 0x600;
const FILE_SIZE: usize = 0x800;
const CHECKSUM_OFFSET: usize = 0xd8;

pub fn write(image_base: u64) -> Result<Vec<u8>, RelinkError> {
    if image_base & u64::from(SECTION_ALIGNMENT - 1) != 0 {
        return Err(RelinkError::new(
            "app.exe",
            image_base,
            "image base",
            "not section aligned",
        ));
    }
    let mut output = vec![0u8; FILE_SIZE];
    output[..2].copy_from_slice(b"MZ");
    put_u32(&mut output, 0x3c, PE_HEADER_OFFSET as u32);
    let pe = PE_HEADER_OFFSET;
    output[pe..pe + 4].copy_from_slice(b"PE\0\0");
    put_u16(&mut output, pe + 4, 0x8664);
    put_u16(&mut output, pe + 6, 3);
    put_u16(&mut output, pe + 20, OPTIONAL_SIZE as u16);
    put_u16(&mut output, pe + 22, 0x0022);
    let optional = pe + 24;
    put_u16(&mut output, optional, 0x20b);
    put_u32(&mut output, optional + 4, FILE_ALIGNMENT);
    put_u32(&mut output, optional + 16, 0x1000);
    put_u32(&mut output, optional + 20, 0x1000);
    put_u64(&mut output, optional + 24, image_base);
    put_u32(&mut output, optional + 32, SECTION_ALIGNMENT);
    put_u32(&mut output, optional + 36, FILE_ALIGNMENT);
    put_u16(&mut output, optional + 40, 6);
    put_u16(&mut output, optional + 48, 6);
    put_u32(&mut output, optional + 56, 0x4000);
    put_u32(&mut output, optional + 60, HEADER_SIZE as u32);
    put_u16(&mut output, optional + 68, 3);
    put_u16(&mut output, optional + 70, 0x0100);
    put_u64(&mut output, optional + 72, 0x10_0000);
    put_u64(&mut output, optional + 80, 0x1000);
    put_u64(&mut output, optional + 88, 0x10_0000);
    put_u64(&mut output, optional + 96, 0x1000);
    put_u32(&mut output, optional + 108, 16);
    put_u32(&mut output, optional + 112 + 3 * 8, 0x2000);
    put_u32(&mut output, optional + 116 + 3 * 8, 12);
    let sections = optional + OPTIONAL_SIZE;
    section(
        &mut output,
        sections,
        b".text\0\0\0",
        ENTRY_CODE.len() as u32,
        0x1000,
        TEXT_RAW as u32,
        0x6000_0020,
    );
    section(
        &mut output,
        sections + 40,
        b".pdata\0\0",
        12,
        0x2000,
        PDATA_RAW as u32,
        0x4000_0040,
    );
    section(
        &mut output,
        sections + 80,
        b".xdata\0\0",
        4,
        0x3000,
        XDATA_RAW as u32,
        0x4000_0040,
    );
    output[TEXT_RAW..TEXT_RAW + ENTRY_CODE.len()].copy_from_slice(ENTRY_CODE);
    put_u32(&mut output, PDATA_RAW, 0x1000);
    put_u32(&mut output, PDATA_RAW + 4, 0x1000 + ENTRY_CODE.len() as u32);
    put_u32(&mut output, PDATA_RAW + 8, 0x3000);
    output[XDATA_RAW..XDATA_RAW + 4].copy_from_slice(&[1, 0, 0, 0]);
    let checksum = checksum(&output, CHECKSUM_OFFSET);
    put_u32(&mut output, CHECKSUM_OFFSET, checksum);
    Ok(output)
}

fn section(
    output: &mut [u8],
    at: usize,
    name: &[u8; 8],
    virtual_size: u32,
    virtual_address: u32,
    raw: u32,
    characteristics: u32,
) {
    output[at..at + 8].copy_from_slice(name);
    put_u32(output, at + 8, virtual_size);
    put_u32(output, at + 12, virtual_address);
    put_u32(output, at + 16, FILE_ALIGNMENT);
    put_u32(output, at + 20, raw);
    put_u32(output, at + 36, characteristics);
}

fn checksum(bytes: &[u8], checksum_at: usize) -> u32 {
    let mut sum = 0u64;
    for (index, pair) in bytes.chunks(2).enumerate() {
        let at = index * 2;
        if (checksum_at..checksum_at + 4).contains(&at) {
            continue;
        }
        let word = u16::from_le_bytes([pair[0], pair.get(1).copied().unwrap_or(0)]);
        sum = (sum & 0xffff) + u64::from(word) + (sum >> 16);
    }
    sum = (sum & 0xffff) + (sum >> 16);
    sum = (sum & 0xffff) + (sum >> 16);
    (sum as u32).wrapping_add(bytes.len() as u32)
}

fn put_u16(output: &mut [u8], at: usize, value: u16) {
    output[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

fn put_u32(output: &mut [u8], at: usize, value: u32) {
    output[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

fn put_u64(output: &mut [u8], at: usize, value: u64) {
    output[at..at + 8].copy_from_slice(&value.to_le_bytes());
}
