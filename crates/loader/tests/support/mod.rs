#![allow(dead_code)]

pub fn elf(elf_type: u16, code: &[u8], dynamic: bool) -> Vec<u8> {
    let phnum = if dynamic { 3 } else { 1 };
    let mut data = vec![0u8; if dynamic { 0x600 } else { 0x200 + code.len() }];
    data[..4].copy_from_slice(b"\x7fELF");
    data[4] = 2;
    data[5] = 1;
    data[6] = 1;
    put16(&mut data, 0x10, elf_type);
    put16(&mut data, 0x12, 62);
    put32(&mut data, 0x14, 1);
    put64(&mut data, 0x18, 0x1000);
    put64(&mut data, 0x20, 0x40);
    put16(&mut data, 0x34, 64);
    put16(&mut data, 0x36, 56);
    put16(&mut data, 0x38, phnum);
    phdr(&mut data, 0x40, 1, 5, 0x200, 0x1000, code.len() as u64);
    data[0x200..0x200 + code.len()].copy_from_slice(code);
    if dynamic {
        phdr(&mut data, 0x78, 1, 6, 0x300, 0x2000, 0x300);
        phdr(&mut data, 0xb0, 2, 6, 0x300, 0x2000, 0xb0);
        dynamic_tables(&mut data);
    }
    data
}

fn dynamic_tables(data: &mut [u8]) {
    let entries = [
        (5i64, 0x20c0u64),
        (10, 29),
        (6, 0x2100),
        (11, 24),
        (4, 0x2180),
        (7, 0x21a0),
        (8, 24),
        (9, 24),
        (0x6100_0015, 0x0001_0001_0000_0009),
        (0x6100_000f, 0x0002_0101_0000_0013),
        (0, 0),
    ];
    for (index, (tag, value)) in entries.into_iter().enumerate() {
        put64(data, 0x300 + index * 16, tag as u64);
        put64(data, 0x308 + index * 16, value);
    }
    data[0x3c0..0x3dd].copy_from_slice(b"\0NID#B#C\0libKernel\0libkernel\0");
    put32(data, 0x418, 1);
    data[0x41c] = 0x12;
    put32(data, 0x430, 1);
    data[0x434] = 0x12;
    put16(data, 0x436, 1);
    put64(data, 0x438, 0x1000);
    put32(data, 0x480, 1);
    put32(data, 0x484, 3);
    put32(data, 0x488, 1);
    put32(data, 0x48c, 0);
    put32(data, 0x490, 0);
    put32(data, 0x494, 0);
    put64(data, 0x4a0, 0x1000);
    put64(data, 0x4a8, 1u64 << 32);
    put64(data, 0x4b0, 0x1000);
}

pub fn eh_elf() -> Vec<u8> {
    let mut data = elf(0xfe10, &[0xc3], false);
    data.resize(0x320, 0);
    put16(&mut data, 0x38, 3);
    phdr(&mut data, 0x78, 1, 4, 0x220, 0x3000, 0x100);
    phdr(&mut data, 0xb0, 0x6474_e550, 4, 0x2c0, 0x30a0, 20);

    put32(&mut data, 0x220, 15);
    put32(&mut data, 0x224, 0);
    data[0x228..0x233].copy_from_slice(&[1, b'z', b'L', b'R', 0, 1, 0x78, 16, 2, 0x1b, 0x1b]);
    put32(&mut data, 0x233, 17);
    put32(&mut data, 0x237, 0x17);
    put32(&mut data, 0x23b, (-0x201bi32) as u32);
    put32(&mut data, 0x23f, 1);
    data[0x243] = 4;
    put32(&mut data, 0x244, 0x2c);
    put32(&mut data, 0x248, 0);

    data[0x270..0x278].copy_from_slice(&[0xff, 0xff, 1, 4, 0, 1, 8, 0]);
    data[0x2c0..0x2c4].copy_from_slice(&[1, 0x1b, 0x03, 0x3b]);
    put32(&mut data, 0x2c4, (-0xa4i32) as u32);
    put32(&mut data, 0x2c8, 1);
    put32(&mut data, 0x2cc, (-0x20a0i32) as u32);
    put32(&mut data, 0x2d0, (-0x8di32) as u32);
    data
}

pub fn sce_elf() -> Vec<u8> {
    let mut data = elf(0xfe10, &[0xc3], true);
    put16(&mut data, 0x38, 4);
    phdr(&mut data, 0xe8, 0x6100_0000, 4, 0x3c0, 0, 0x100);
    put64(&mut data, 0xb0 + 32, 0xb0);
    put64(&mut data, 0xb0 + 40, 0xb0);
    let entries = [
        (0x6100_0035i64, 0u64),
        (0x6100_0037, 29),
        (0x6100_0039, 0x40),
        (0x6100_003b, 24),
        (0x6100_003f, 72),
        (0x6100_0025, 0xc0),
        (0x6100_002f, 0xe0),
        (0x6100_0031, 24),
        (0x6100_0033, 24),
        (0, 0),
    ];
    for (index, (tag, value)) in entries.into_iter().enumerate() {
        put64(&mut data, 0x300 + index * 16, tag as u64);
        put64(&mut data, 0x308 + index * 16, value);
    }
    data
}

fn phdr(data: &mut [u8], at: usize, kind: u32, flags: u32, off: u64, va: u64, size: u64) {
    put32(data, at, kind);
    put32(data, at + 4, flags);
    put64(data, at + 8, off);
    put64(data, at + 16, va);
    put64(data, at + 32, size);
    put64(data, at + 40, size);
    put64(data, at + 48, 0x10);
}

pub fn put16(data: &mut [u8], at: usize, value: u16) {
    data[at..at + 2].copy_from_slice(&value.to_le_bytes());
}

pub fn put32(data: &mut [u8], at: usize, value: u32) {
    data[at..at + 4].copy_from_slice(&value.to_le_bytes());
}

pub fn put64(data: &mut [u8], at: usize, value: u64) {
    data[at..at + 8].copy_from_slice(&value.to_le_bytes());
}
