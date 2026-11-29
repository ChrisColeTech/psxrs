use iced_x86::{Decoder, DecoderOptions};

use crate::fixture_code::{STATE_RVA, TEXT_RVA, TLS_POINTER_RVA};
use crate::{PatchClass, RelinkError, lower};

pub struct Code {
    pub code: Vec<u8>,
}

impl Code {
    pub fn new() -> Self {
        Self { code: Vec::new() }
    }

    pub fn position(&self) -> u32 {
        self.code.len() as u32
    }

    pub fn bytes(&mut self, bytes: &[u8]) {
        self.code.extend_from_slice(bytes);
    }

    pub fn flag_function(&mut self, flag: u8) -> u32 {
        let rva = TEXT_RVA + self.position();
        self.or_state(flag);
        self.code.push(0xC3);
        rva
    }

    pub fn lowered_function(
        &mut self,
        bytes: &[u8],
        class: PatchClass,
    ) -> Result<u32, RelinkError> {
        let rva = TEXT_RVA + self.position();
        let mut decoder = Decoder::with_ip(64, bytes, u64::from(rva), DecoderOptions::NONE);
        let instruction = decoder.decode();
        self.bytes(&lower::emit(
            class,
            &instruction,
            "fixture",
            u64::from(rva),
            0,
        )?);
        self.code.push(0xC3);
        Ok(rva)
    }

    pub fn fs_function(&mut self) -> Result<u32, RelinkError> {
        let rva = TEXT_RVA + self.position();
        let bytes = [0x64, 0x48, 0x8B, 0x04, 0x25, 0, 0, 0, 0];
        let mut decoder = Decoder::with_ip(64, &bytes, u64::from(rva), DecoderOptions::NONE);
        let instruction = decoder.decode();
        self.bytes(&lower::emit(
            PatchClass::FsMemory,
            &instruction,
            "fixture",
            u64::from(rva),
            u64::from(TLS_POINTER_RVA),
        )?);
        self.code.push(0xC3);
        Ok(rva)
    }

    pub fn red_zone_function(&mut self) -> u32 {
        let rva = TEXT_RVA + self.position();
        self.bytes(&[0x48, 0x8D, 0x64, 0x24, 0x80]);
        self.bytes(&[0x48, 0xC7, 0x44, 0x24, 0x78, 0x5A, 0x5A, 0, 0]);
        self.bytes(&[0x48, 0x81, 0x7C, 0x24, 0x78, 0x5A, 0x5A, 0, 0, 0x75, 8]);
        self.bytes(&[0x83, 0x0D]);
        self.displacement(STATE_RVA, 1);
        self.bytes(&[16]);
        self.bytes(&[0x48, 0x8D, 0xA4, 0x24, 0x80, 0, 0, 0, 0xC3]);
        rva
    }

    pub fn call(&mut self, target: u32) {
        self.code.push(0xE8);
        self.displacement(target, 0);
    }

    pub fn call_memory(&mut self, target: u32) {
        self.bytes(&[0xFF, 0x15]);
        self.displacement(target, 0);
    }

    pub fn lea_rax(&mut self, target: u32) {
        self.lea(0x48, 0x05, target);
    }

    pub fn lea(&mut self, rex: u8, modrm: u8, target: u32) {
        self.bytes(&[rex, 0x8D, modrm]);
        self.displacement(target, 0);
    }

    pub fn cmp_state(&mut self, value: u8) {
        self.bytes(&[0x83, 0x3D]);
        self.displacement(STATE_RVA, 1);
        self.code.push(value);
    }

    pub fn or_state(&mut self, value: u8) {
        self.bytes(&[0x83, 0x0D]);
        self.displacement(STATE_RVA, 1);
        self.code.push(value);
    }

    pub fn cmp_memory_zero(&mut self, target: u32) {
        self.bytes(&[0x48, 0x83, 0x3D]);
        self.displacement(target, 1);
        self.code.push(0);
    }

    pub fn load_xmm(&mut self, register: u8, target: u32) {
        self.bytes(&[0xF3, 0x0F, 0x6F, 0x05 | (register << 3)]);
        self.displacement(target, 0);
    }

    fn displacement(&mut self, target: u32, trailing: u32) {
        let next = TEXT_RVA + self.position() + 4 + trailing;
        self.bytes(&(target as i64 - i64::from(next)).to_le_bytes()[..4]);
    }

    pub fn short_jump(&mut self, opcode: u8) -> usize {
        self.bytes(&[opcode, 0]);
        self.code.len() - 1
    }

    pub fn patch_short(&mut self, at: usize) {
        self.code[at] = (self.code.len() - at - 1) as u8;
    }
}
