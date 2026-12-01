//! Builds the files PS5 shaders are stored in, around made-up programs.

/// `s_endpgm` and two dwords of `s_code_end`, so the debug block starts 4 bytes after the code.
pub const CODE: [u32; 3] = [0xbf81_0000, 0xbf9f_0000, 0xbf9f_0000];
pub const HASH: u32 = 0x1234_abcd;
const DEBUG_OFFSET: usize = 16;
pub const FOOTER_OFFSET: usize = 32;
const FOOTER_BYTES: usize = 48;

/// Where the tables are in the built object.
const CONTEXT: usize = 0x60;
const SHADER: usize = 0x68;
const SPECIALS: usize = 0x80;
const INPUTS: usize = 0xb0;
const OUTPUTS: usize = 0xb8;
const OBJECT_BYTES: usize = 0xc0;

pub fn put(bytes: &mut [u8], offset: usize, value: &[u8]) {
    bytes[offset..offset + value.len()].copy_from_slice(value);
}

fn words(bytes: &mut [u8], offset: usize, values: &[u32]) {
    for (index, value) in values.iter().enumerate() {
        put(bytes, offset + 4 * index, &value.to_le_bytes());
    }
}

/// The bytes from a program's first instruction to the end of its footer.
pub fn text(code: [u32; 3], hash: u32) -> Vec<u8> {
    let mut text = vec![0; FOOTER_OFFSET + FOOTER_BYTES];
    words(&mut text, 0, &code);
    put(&mut text, DEBUG_OFFSET, b"sl00");
    put(&mut text, FOOTER_OFFSET, b"barefoot");
    words(&mut text, FOOTER_OFFSET + 8, &[hash, 0, 1, 12]);
    text
}

/// A shader object of a stage (0 compute, 1 pixel, 2 geometry). `narrow` sets every stage's
/// 32-lane bit.
pub fn object(stage: u8, narrow: bool, hash: u32) -> Vec<u8> {
    let mut object = vec![0; OBJECT_BYTES];
    put(&mut object, 0, b"1234\x18\0\0\0");
    let pointers = [
        (0x18, CONTEXT),
        (0x20, SHADER),
        (0x28, SPECIALS),
        (0x30, INPUTS),
        (0x38, OUTPUTS),
    ];
    for (field, target) in pointers {
        put(&mut object, field, &((target - field) as u64).to_le_bytes());
    }
    let size = (FOOTER_OFFSET + FOOTER_BYTES) as u32;
    words(&mut object, 0x40, &[OBJECT_BYTES as u32, size]);
    words(&mut object, 0x50, &[2]);
    put(&mut object, 0x56, &[1, 0, 48, 0, stage, 1, 3]);
    let bit = |position: u32| u32::from(narrow) << position;
    words(&mut object, CONTEXT, &[0x1b6, 2 | bit(15)]);
    let checksum = [0x22a, 0x006, 0x080][usize::from(stage)];
    // The high byte of the footer's offset is not part of it.
    let place = 0x2100_0000 | FOOTER_OFFSET as u32;
    let registers = [0x8a, 7, checksum, place, checksum, hash];
    words(&mut object, SHADER, &registers);
    let specials = [
        0x25b,
        5,
        0x2d5,
        0x0200_2000 | bit(22),
        1 | bit(15),
        0x0009_0001,
    ];
    words(&mut object, SPECIALS, &specials);
    words(&mut object, SPECIALS + 0x20, &[0x29b, 2, 0x262, 3]);
    words(&mut object, INPUTS, &[0x0004_0f02, 0x110]);
    words(&mut object, OUTPUTS, &[0x0f]);
    object
}

/// An `.ags` file: an AMDGPU ELF with the two sections that matter and their names.
pub fn elf(text: &[u8], object: &[u8]) -> Vec<u8> {
    let names = b"\0.shader_text\0.shader_header\0.names\0";
    let sections: [(u32, &[u8]); 4] = [(0, &[]), (1, text), (14, object), (29, names)];
    let mut elf = vec![0; 64];
    put(&mut elf, 0, b"\x7fELF\x02\x01\x01");
    put(&mut elf, 0x12, &224_u16.to_le_bytes());
    put(&mut elf, 0x3a, &[64, 0, 4, 0, 3, 0]);
    let mut headers = Vec::new();
    for (name, contents) in sections {
        let mut header = vec![0; 64];
        put(&mut header, 0, &name.to_le_bytes());
        put(&mut header, 0x18, &(elf.len() as u64).to_le_bytes());
        put(&mut header, 0x20, &(contents.len() as u64).to_le_bytes());
        elf.extend_from_slice(contents);
        headers.extend(header);
    }
    let start = elf.len() as u64;
    put(&mut elf, 0x28, &start.to_le_bytes());
    elf.extend(headers);
    elf
}

fn chunk(tag: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut chunk = tag.to_vec();
    chunk.extend_from_slice(&(body.len() as u32).to_le_bytes());
    chunk.extend_from_slice(body);
    if body.len() % 2 == 1 {
        chunk.push(0);
    }
    chunk
}

/// A RIFF `SHDR` file: a chunk of odd length, then the `agc ` one with both stages.
pub fn effect(vertex: &[u8], pixel: &[u8]) -> Vec<u8> {
    let parts: [&[u8]; 4] = [b"vertex names", vertex, b"pixel", pixel];
    let mut body = Vec::new();
    let mut offset = 32;
    for part in parts {
        body.extend_from_slice(&(offset as u32).to_le_bytes());
        body.extend_from_slice(&(part.len() as u32).to_le_bytes());
        offset += part.len();
    }
    body.extend(parts.concat());
    let mut form = b"SHDR".to_vec();
    form.extend(chunk(b"gl  ", b"odd"));
    form.extend(chunk(b"agc ", &body));
    chunk(b"RIFF", &form)
}
