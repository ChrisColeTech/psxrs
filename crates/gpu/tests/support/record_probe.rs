//! A bisecting aid for `lane_records.rs`: where lane and wave differ, where in the program they
//! part. `PSXRS_LANE_RECORD_SHOW=1` prints the program and its descriptor reads;
//! `PSXRS_LANE_RECORD_CUT=<byte>` ends it at that instruction (a branch past the end becomes
//! `s_nop`); with `PSXRS_LANE_RECORD_PROBE=<vgpr>` too, each lane then stores VGPRs `vgpr` to
//! `vgpr + 3` at byte `16 * lane` of a probe buffer, through a V# at dword 64 of the table the
//! pointer in s[12:13] names.

use super::compute_dumps::Dumped;
use super::synthetic_record::Record;
use super::wave_programs;

/// The probe's epilogue (`llvm-mc -mcpu=bonaire`): `s_load_dwordx4 s[100:103], s[12:13],
/// 0x40`; `v_mbcnt_lo/hi_u32_b32 v63, -1` (the lane); `v_lshlrev_b32 v63, 4, v63`;
/// `s_waitcnt`; `buffer_store_dwordx4 v[r:r+3], v63, s[100:103], 0 offen`; `s_endpgm`.
const PROBE: [u32; 10] = [
    0xc0b2_0d40,
    0xd246_003f,
    0x0001_00c1,
    0xd248_003f,
    0x0002_7ec1,
    0x347e_7e84,
    0xbf8c_007f,
    0xe078_1000,
    0x8019_003f,
    0xbf81_0000,
];

pub fn show(dumped: &Dumped) {
    if std::env::var("PSXRS_LANE_RECORD_SHOW").is_err() {
        return;
    }
    let code = shader::disassemble(shader::Generation::Gfx7, &dumped.binary.code);
    for it in code.expect("decodes") {
        let (d, s, c) = (it.destination, it.sources, it.control);
        println!("  {:#06x} {} {d:?} {s:?} {c:?}", it.offset, it.mnemonic());
    }
    println!(
        "  reads {:?}",
        shader::dispatch_reads(&dumped.binary, dumped.resources)
    );
}

/// Cuts `code` and adds the probe, when asked; makes the probe's V#.
pub fn cut(code: &mut Vec<u8>, record: &mut Record) {
    let Ok(cut) = std::env::var("PSXRS_LANE_RECORD_CUT") else {
        return;
    };
    let cut: usize = cut.parse().expect("a byte");
    code.truncate(cut);
    for it in shader::disassemble(shader::Generation::Gfx7, code).expect("decodes") {
        if let shader::Control::Immediate(simm) = it.control {
            let target = it.offset as i64 + 4 + 4 * i64::from(simm as i16);
            if it.mnemonic().starts_with("s_cbranch") && target >= cut as i64 {
                code[it.offset..it.offset + 4].copy_from_slice(&0xbf80_0000u32.to_le_bytes());
            }
        }
    }
    let mut end = vec![0xbf81_0000u32];
    if let Ok(probe) = std::env::var("PSXRS_LANE_RECORD_PROBE") {
        let register: u32 = probe.parse().expect("a vgpr");
        end = PROBE.to_vec();
        end[8] |= register << 8;
        let at = record.area();
        let table = record.table(12, &[]);
        for (i, word) in (0..).zip(wave_programs::buffer(at, 0x400)) {
            record.words.insert(table + 0x100 + 4 * i, word);
        }
        println!("probe at {at:#x}");
    }
    code.extend(end.iter().flat_map(|it| it.to_le_bytes()));
}
