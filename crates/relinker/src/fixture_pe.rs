use crate::RelinkError;
use crate::fixture_code::{self, IMAGE_BASE, RDATA_RVA, TEXT_RVA};

const PE_AT: usize = 0x80;
const OPTIONAL_SIZE: usize = 240;
const HEADERS: usize = 0x400;
const TEXT_RAW: usize = 0x400;
const RDATA_RAW: usize = 0x800;
const PDATA_RAW: usize = 0xA00;
const XDATA_RAW: usize = 0xC00;
const DATA_RAW: usize = 0xE00;
const FILE_SIZE: usize = 0x1000;
const CHECKSUM_AT: usize = 0xD8;
const IAT_RVA: u32 = RDATA_RVA + 0x60;

pub fn write() -> Result<Vec<u8>, RelinkError> {
    let fixture = fixture_code::build(IAT_RVA, IAT_RVA + 8)?;
    if fixture.text.len() > 0x400 || fixture.data.len() > 0x200 {
        return Err(RelinkError::new(
            "fixture.exe",
            0,
            "fixture sections",
            "too large",
        ));
    }
    let rdata = imports();
    let mut output = vec![0u8; FILE_SIZE];
    output[..2].copy_from_slice(b"MZ");
    put32(&mut output, 0x3C, PE_AT as u32);
    output[PE_AT..PE_AT + 4].copy_from_slice(b"PE\0\0");
    put16(&mut output, PE_AT + 4, 0x8664);
    put16(&mut output, PE_AT + 6, 5);
    put16(&mut output, PE_AT + 20, OPTIONAL_SIZE as u16);
    put16(&mut output, PE_AT + 22, 0x0023);
    let optional = PE_AT + 24;
    put16(&mut output, optional, 0x20B);
    put32(&mut output, optional + 4, 0x200);
    put32(&mut output, optional + 8, 0x600);
    put32(&mut output, optional + 16, fixture.entry_rva);
    put32(&mut output, optional + 20, TEXT_RVA);
    put64(&mut output, optional + 24, IMAGE_BASE);
    put32(&mut output, optional + 32, 0x1000);
    put32(&mut output, optional + 36, 0x200);
    put16(&mut output, optional + 40, 6);
    put16(&mut output, optional + 48, 6);
    put32(&mut output, optional + 56, 0x6000);
    put32(&mut output, optional + 60, HEADERS as u32);
    put16(&mut output, optional + 68, 3);
    put16(&mut output, optional + 70, 0x0100);
    put64(&mut output, optional + 72, 0x10_0000);
    put64(&mut output, optional + 80, 0x1000);
    put64(&mut output, optional + 88, 0x10_0000);
    put64(&mut output, optional + 96, 0x1000);
    put32(&mut output, optional + 108, 16);
    directory(&mut output, optional, 1, RDATA_RVA, 40);
    directory(&mut output, optional, 3, 0x3000, 12);
    directory(&mut output, optional, 12, IAT_RVA, 24);
    let table = optional + OPTIONAL_SIZE;
    section(
        &mut output,
        table,
        b".text\0\0\0",
        fixture.text.len(),
        TEXT_RVA,
        TEXT_RAW,
        0x6000_0020,
    );
    section(
        &mut output,
        table + 40,
        b".rdata\0\0",
        rdata.len(),
        RDATA_RVA,
        RDATA_RAW,
        0x4000_0040,
    );
    section(
        &mut output,
        table + 80,
        b".pdata\0\0",
        12,
        0x3000,
        PDATA_RAW,
        0x4000_0040,
    );
    section(
        &mut output,
        table + 120,
        b".xdata\0\0",
        8,
        0x4000,
        XDATA_RAW,
        0x4000_0040,
    );
    section(
        &mut output,
        table + 160,
        b".data\0\0\0",
        fixture.data.len(),
        0x5000,
        DATA_RAW,
        0xC000_0040,
    );
    output[TEXT_RAW..TEXT_RAW + fixture.text.len()].copy_from_slice(&fixture.text);
    output[RDATA_RAW..RDATA_RAW + rdata.len()].copy_from_slice(&rdata);
    put32(&mut output, PDATA_RAW, fixture.entry_rva);
    put32(
        &mut output,
        PDATA_RAW + 4,
        TEXT_RVA + fixture.text.len() as u32,
    );
    put32(&mut output, PDATA_RAW + 8, 0x4000);
    output[XDATA_RAW..XDATA_RAW + 8].copy_from_slice(&[1, 4, 1, 0, 4, 0x62, 0, 0]);
    output[DATA_RAW..DATA_RAW + fixture.data.len()].copy_from_slice(&fixture.data);
    let checksum = checksum(&output);
    put32(&mut output, CHECKSUM_AT, checksum);
    Ok(output)
}

fn imports() -> Vec<u8> {
    let mut bytes = vec![0u8; 0xC0];
    let first_name = RDATA_RVA + 0x90;
    let second_name = RDATA_RVA + 0xA0;
    put32(&mut bytes, 0, RDATA_RVA + 0x40);
    put32(&mut bytes, 12, RDATA_RVA + 0x80);
    put32(&mut bytes, 16, IAT_RVA);
    put64(&mut bytes, 0x40, u64::from(first_name));
    put64(&mut bytes, 0x48, u64::from(second_name));
    put64(&mut bytes, 0x60, u64::from(first_name));
    put64(&mut bytes, 0x68, u64::from(second_name));
    bytes[0x80..0x8D].copy_from_slice(b"KERNEL32.dll\0");
    bytes[0x92..0x9F].copy_from_slice(b"GetStdHandle\0");
    bytes[0xA2..0xAC].copy_from_slice(b"WriteFile\0");
    bytes
}

fn directory(output: &mut [u8], optional: usize, index: usize, rva: u32, size: u32) {
    put32(output, optional + 112 + index * 8, rva);
    put32(output, optional + 116 + index * 8, size);
}

fn section(
    output: &mut [u8],
    at: usize,
    name: &[u8; 8],
    size: usize,
    rva: u32,
    raw: usize,
    flags: u32,
) {
    output[at..at + 8].copy_from_slice(name);
    put32(output, at + 8, size as u32);
    put32(output, at + 12, rva);
    put32(output, at + 16, 0x200);
    put32(output, at + 20, raw as u32);
    put32(output, at + 36, flags);
}

fn checksum(bytes: &[u8]) -> u32 {
    let mut sum = 0u64;
    for (index, pair) in bytes.chunks(2).enumerate() {
        if (CHECKSUM_AT..CHECKSUM_AT + 4).contains(&(index * 2)) {
            continue;
        }
        sum += u64::from(u16::from_le_bytes([
            pair[0],
            pair.get(1).copied().unwrap_or(0),
        ]));
        sum = (sum & 0xFFFF) + (sum >> 16);
    }
    sum = (sum & 0xFFFF) + (sum >> 16);
    (sum as u32).wrapping_add(bytes.len() as u32)
}

fn put16(bytes: &mut [u8], at: usize, value: u16) {
    bytes[at..at + 2].copy_from_slice(&value.to_le_bytes());
}
fn put32(bytes: &mut [u8], at: usize, value: u32) {
    bytes[at..at + 4].copy_from_slice(&value.to_le_bytes());
}
fn put64(bytes: &mut [u8], at: usize, value: u64) {
    bytes[at..at + 8].copy_from_slice(&value.to_le_bytes());
}
