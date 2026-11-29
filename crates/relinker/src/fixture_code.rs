use crate::constants::TRACE_TEXT;
use crate::fixture_emit::Code;
use crate::{PatchClass, RelinkError};

pub const IMAGE_BASE: u64 = 0x1_4000_0000;
pub const TEXT_RVA: u32 = 0x1000;
pub const RDATA_RVA: u32 = 0x2000;
pub const DATA_RVA: u32 = 0x5000;
pub const STATE_RVA: u32 = DATA_RVA;
pub const WRITTEN_RVA: u32 = DATA_RVA + 4;
pub const TCB_RVA: u32 = DATA_RVA + 8;
pub const TLS_POINTER_RVA: u32 = DATA_RVA + 16;
pub const NID_POINTER_RVA: u32 = DATA_RVA + 24;
pub const MESSAGE_RVA: u32 = DATA_RVA + 32;
const CLZERO_RVA: u32 = DATA_RVA + 128;
const SSE_DEST_RVA: u32 = DATA_RVA + 192;
const SSE_SOURCE_RVA: u32 = DATA_RVA + 208;

pub struct FixtureCode {
    pub text: Vec<u8>,
    pub data: Vec<u8>,
    pub entry_rva: u32,
}

pub fn build(get_std_handle_iat: u32, write_file_iat: u32) -> Result<FixtureCode, RelinkError> {
    let mut code = Code::new();
    let direct = code.flag_function(1);
    let indirect = code.flag_function(2);
    let nid = code.flag_function(8);
    let tls = code.fs_function()?;
    let red_zone = code.red_zone_function();
    let clzero = code.lowered_function(&[0x0F, 0x01, 0xFC], PatchClass::AmdOnly)?;
    let sse4a =
        code.lowered_function(&[0xF2, 0x0F, 0x78, 0xC1, 8, 8], PatchClass::Sse4aBitfield)?;
    let entry_rva = TEXT_RVA + code.position();
    code.bytes(&[0x48, 0x83, 0xEC, 0x38]);
    code.call(direct);
    code.lea_rax(indirect);
    code.bytes(&[0xFF, 0xD0]);
    code.call(tls);
    code.bytes(&[0x48, 0x3D, 0x78, 0x56, 0x34, 0x12]);
    let tls_failure = code.short_jump(0x75);
    code.or_state(4);
    code.call_memory(NID_POINTER_RVA);
    code.call(red_zone);
    code.lea_rax(CLZERO_RVA + 5);
    code.call(clzero);
    code.cmp_memory_zero(CLZERO_RVA);
    let clzero_failure = code.short_jump(0x75);
    code.or_state(32);
    code.load_xmm(0, SSE_DEST_RVA);
    code.load_xmm(1, SSE_SOURCE_RVA);
    code.call(sse4a);
    code.bytes(&[0x66, 0x48, 0x0F, 0x7E, 0xC0]);
    code.bytes(&[0x48, 0xBA]);
    code.bytes(&0x1122_3344_5566_AA88u64.to_le_bytes());
    code.bytes(&[0x48, 0x39, 0xD0]);
    let sse_failure = code.short_jump(0x75);
    code.or_state(64);
    code.cmp_state(0x7F);
    let failure_jump = code.short_jump(0x75);
    code.bytes(&[0xB9, 0xF5, 0xFF, 0xFF, 0xFF]);
    code.call_memory(get_std_handle_iat);
    code.bytes(&[0x48, 0x89, 0xC1]);
    code.lea(0x48, 0x15, MESSAGE_RVA);
    code.bytes(&[0x41, 0xB8]);
    code.bytes(&(TRACE_TEXT.len() as u32).to_le_bytes());
    code.lea(0x4C, 0x0D, WRITTEN_RVA);
    code.bytes(&[0x48, 0xC7, 0x44, 0x24, 0x20, 0, 0, 0, 0]);
    code.call_memory(write_file_iat);
    code.bytes(&[0x48, 0x83, 0xC4, 0x38, 0x31, 0xC0, 0xC3]);
    code.patch_short(failure_jump);
    code.patch_short(sse_failure);
    code.patch_short(clzero_failure);
    code.patch_short(tls_failure);
    code.bytes(&[0x48, 0x83, 0xC4, 0x38, 0xB8, 1, 0, 0, 0, 0xC3]);
    let mut data = vec![0u8; 224];
    data[8..16].copy_from_slice(&0x1234_5678u64.to_le_bytes());
    data[16..24].copy_from_slice(&(IMAGE_BASE + u64::from(TCB_RVA)).to_le_bytes());
    data[24..32].copy_from_slice(&(IMAGE_BASE + u64::from(nid)).to_le_bytes());
    data[32..32 + TRACE_TEXT.len()].copy_from_slice(TRACE_TEXT);
    data[128..192].fill(0xA5);
    data[192..200].copy_from_slice(&0x1122_3344_5566_7788u64.to_le_bytes());
    data[208..216].copy_from_slice(&0xAAu64.to_le_bytes());
    Ok(FixtureCode {
        text: code.code,
        data,
        entry_rva,
    })
}
